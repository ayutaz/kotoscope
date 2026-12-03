//! Schema and migrations, tracked with `PRAGMA user_version`.
//!
//! `MIGRATIONS[i]` upgrades the schema from version `i` to `i + 1`. Migrations are
//! append-only: never edit a released one, add a new one instead.

use crate::store::db_err;
use kotoscope_core::{KotoError, Result};
use rusqlite::{Connection, TransactionBehavior};

/// Schema version written by this build of the crate.
pub const SCHEMA_VERSION: u32 = MIGRATIONS.len() as u32;

const V1: &str = r#"
CREATE TABLE entries (
    id            INTEGER PRIMARY KEY,
    layer_kind    TEXT    NOT NULL,
    layer_scope   TEXT    NOT NULL DEFAULT '',
    surface       TEXT    NOT NULL,
    kind          TEXT    NOT NULL,
    weight        REAL    NOT NULL,
    enabled       INTEGER NOT NULL DEFAULT 1,
    origin        TEXT    NOT NULL CHECK (origin IN ('generated', 'user', 'imported')),
    user_locked   INTEGER NOT NULL DEFAULT 0,
    comment       TEXT,
    created_at    INTEGER NOT NULL,
    updated_at    INTEGER NOT NULL,
    UNIQUE (layer_kind, layer_scope, surface)
);

CREATE TABLE readings (
    entry_id   INTEGER NOT NULL REFERENCES entries(id) ON DELETE CASCADE,
    kana       TEXT    NOT NULL,
    source     TEXT    NOT NULL,
    confidence REAL    NOT NULL,
    rank       INTEGER NOT NULL,
    PRIMARY KEY (entry_id, rank)
) WITHOUT ROWID;
CREATE INDEX readings_by_kana ON readings (kana, entry_id);

CREATE TABLE provenance (
    entry_id  INTEGER NOT NULL REFERENCES entries(id) ON DELETE CASCADE,
    source_id TEXT    NOT NULL,
    path      TEXT,
    line      INTEGER,
    extractor TEXT    NOT NULL
);
CREATE INDEX provenance_by_entry ON provenance (entry_id);

CREATE TABLE layer_versions (
    layer_kind  TEXT    NOT NULL,
    layer_scope TEXT    NOT NULL DEFAULT '',
    version     INTEGER NOT NULL,
    updated_at  INTEGER NOT NULL,
    PRIMARY KEY (layer_kind, layer_scope)
) WITHOUT ROWID;

CREATE TABLE generation_history (
    id          INTEGER PRIMARY KEY,
    layer_kind  TEXT    NOT NULL,
    layer_scope TEXT    NOT NULL DEFAULT '',
    version     INTEGER NOT NULL,
    generator   TEXT    NOT NULL,
    added       INTEGER NOT NULL,
    updated     INTEGER NOT NULL,
    removed     INTEGER NOT NULL,
    unchanged   INTEGER NOT NULL,
    preserved   INTEGER NOT NULL,
    rejected    INTEGER NOT NULL,
    created_at  INTEGER NOT NULL
);
CREATE INDEX generation_history_by_layer ON generation_history (layer_kind, layer_scope, version);

CREATE TABLE projects (
    id         TEXT PRIMARY KEY,
    name       TEXT    NOT NULL,
    root       TEXT    NOT NULL,
    role       TEXT,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
) WITHOUT ROWID;

CREATE TABLE fingerprints (
    project_id       TEXT    NOT NULL,
    path             TEXT    NOT NULL,
    size             INTEGER NOT NULL,
    modified_unix_ms INTEGER NOT NULL,
    sha256           TEXT    NOT NULL,
    PRIMARY KEY (project_id, path)
) WITHOUT ROWID;

CREATE TABLE selections (
    scope     TEXT    NOT NULL,
    reading   TEXT    NOT NULL,
    surface   TEXT    NOT NULL,
    count     INTEGER NOT NULL,
    last_used INTEGER NOT NULL,
    PRIMARY KEY (scope, reading, surface)
) WITHOUT ROWID;
"#;

/// All migrations, in order.
pub(crate) const MIGRATIONS: &[&str] = &[V1];

/// Bring `conn` up to `migrations.len()`.
///
/// Each pending migration runs in its own transaction together with the
/// `user_version` bump, so a crash never leaves a half-applied step.
/// A database newer than this build is refused with [`kotoscope_core::ErrorCode::Unsupported`].
pub(crate) fn migrate(conn: &mut Connection, migrations: &[&str]) -> Result<u32> {
    let target = u32::try_from(migrations.len())
        .map_err(|_| KotoError::internal("too many schema migrations"))?;
    let current = user_version(conn)?;
    if current > target {
        return Err(KotoError::unsupported(format!(
            "dictionary database schema version {current} is newer than supported version {target}; \
             upgrade KotoScope"
        )));
    }
    for (version, sql) in (current..target).zip(&migrations[current as usize..]) {
        let tx = conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(db_err("begin migration"))?;
        tx.execute_batch(sql)
            .map_err(db_err("apply schema migration"))?;
        // PRAGMA does not accept bound parameters; `version + 1` is an integer we control.
        tx.execute_batch(&format!("PRAGMA user_version = {}", version + 1))
            .map_err(db_err("set schema version"))?;
        tx.commit().map_err(db_err("commit migration"))?;
    }
    Ok(target)
}

/// Current `user_version` of `conn`.
pub(crate) fn user_version(conn: &Connection) -> Result<u32> {
    let v: i64 = conn
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .map_err(db_err("read schema version"))?;
    u32::try_from(v).map_err(|_| KotoError::storage(format!("invalid schema version {v}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use kotoscope_core::ErrorCode;

    fn tables(conn: &Connection) -> Vec<String> {
        let mut st = conn
            .prepare("SELECT name FROM sqlite_master WHERE type = 'table' ORDER BY name")
            .unwrap();
        st.query_map([], |r| r.get(0))
            .unwrap()
            .collect::<std::result::Result<_, _>>()
            .unwrap()
    }

    #[test]
    fn fresh_database_gets_all_migrations() {
        let mut c = Connection::open_in_memory().unwrap();
        assert_eq!(migrate(&mut c, MIGRATIONS).unwrap(), SCHEMA_VERSION);
        assert_eq!(user_version(&c).unwrap(), SCHEMA_VERSION);
        let t = tables(&c);
        for name in [
            "entries",
            "readings",
            "provenance",
            "layer_versions",
            "generation_history",
            "projects",
            "fingerprints",
            "selections",
        ] {
            assert!(t.iter().any(|x| x == name), "missing table {name}");
        }
    }

    #[test]
    fn only_pending_migrations_run() {
        let mut c = Connection::open_in_memory().unwrap();
        let m1 = "CREATE TABLE a (x INTEGER);";
        let m2 = "CREATE TABLE b (y INTEGER); INSERT INTO a VALUES (1);";
        assert_eq!(migrate(&mut c, &[m1]).unwrap(), 1);
        // Re-running m1 would fail ("table a already exists"), so success proves it is skipped.
        assert_eq!(migrate(&mut c, &[m1, m2]).unwrap(), 2);
        assert_eq!(migrate(&mut c, &[m1, m2]).unwrap(), 2);
        let n: i64 = c
            .query_row("SELECT COUNT(*) FROM a", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 1);
        assert_eq!(tables(&c), ["a", "b"]);
    }

    #[test]
    fn failed_migration_is_rolled_back() {
        let mut c = Connection::open_in_memory().unwrap();
        let m1 = "CREATE TABLE a (x INTEGER);";
        let bad = "CREATE TABLE b (y INTEGER); THIS IS NOT SQL;";
        assert_eq!(migrate(&mut c, &[m1]).unwrap(), 1);
        let err = migrate(&mut c, &[m1, bad]).unwrap_err();
        assert_eq!(err.code, ErrorCode::Storage);
        assert_eq!(user_version(&c).unwrap(), 1);
        assert_eq!(tables(&c), ["a"]);
    }

    #[test]
    fn newer_database_is_refused() {
        let mut c = Connection::open_in_memory().unwrap();
        c.execute_batch("PRAGMA user_version = 5").unwrap();
        let err = migrate(&mut c, &["SELECT 1;"]).unwrap_err();
        assert_eq!(err.code, ErrorCode::Unsupported);
    }
}
