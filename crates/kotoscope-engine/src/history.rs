//! Learned selection counts kept in memory, per project scope.
//!
//! The hot path must not query SQLite (AGENTS.md 3.2), so the engine loads every learned
//! selection once (at open / reload) and updates its copy when it records a new one.
//!
//! `kotoscope-dictionary` only offers `Store::selection_counts(ctx, reading)` (one reading
//! at a time), so [`load_all`] reads the `selections` table (schema v1, documented in the
//! dictionary crate's README) with a separate **read-only** connection. Moving this into a
//! `Store` method is proposed in the crate README.

use kotoscope_core::{KotoError, ProjectId, Result};
use kotoscope_ranking::SelectionHistory;
use rusqlite::{Connection, OpenFlags};
use std::collections::HashMap;
use std::path::Path;

type Counts = HashMap<String, HashMap<String, u32>>;

/// Selection counts by scope: no project (`global`) or one project.
#[derive(Debug, Default, Clone)]
pub(crate) struct Histories {
    global: Counts,
    projects: HashMap<String, Counts>,
}

/// One scope's counts, borrowed for a lookup.
pub(crate) struct ScopeHistory<'a>(Option<&'a Counts>);

impl SelectionHistory for ScopeHistory<'_> {
    fn count(&self, reading: &str, surface: &str) -> u32 {
        self.0
            .and_then(|m| m.get(reading))
            .and_then(|m| m.get(surface))
            .copied()
            .unwrap_or(0)
    }
}

impl Histories {
    pub fn view(&self, project: Option<&ProjectId>) -> ScopeHistory<'_> {
        ScopeHistory(match project {
            None => Some(&self.global),
            Some(p) => self.projects.get(p.as_str()),
        })
    }

    fn scope_mut(&mut self, project: Option<&ProjectId>) -> &mut Counts {
        match project {
            None => &mut self.global,
            Some(p) => self.projects.entry(p.as_str().to_string()).or_default(),
        }
    }

    fn add(&mut self, project: Option<&ProjectId>, reading: &str, surface: &str, n: u32) {
        let slot = self
            .scope_mut(project)
            .entry(reading.to_string())
            .or_default()
            .entry(surface.to_string())
            .or_insert(0);
        *slot = slot.saturating_add(n);
    }

    /// One more selection (mirrors `Store::record_selection`).
    pub fn record(&mut self, project: Option<&ProjectId>, reading: &str, surface: &str) {
        self.add(project, reading, surface, 1);
    }
}

/// Change marker of the `selections` table: (rows, total count, latest use).
pub(crate) type SelectionsMark = (i64, i64, i64);

fn open_read_only(db: &Path) -> Result<Connection> {
    Connection::open_with_flags(
        db,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(|e| KotoError::storage(format!("open {} read-only: {e}", db.display())).with_source(e))
}

fn storage(what: &'static str) -> impl Fn(rusqlite::Error) -> KotoError {
    move |e| KotoError::storage(format!("{what}: {e}")).with_source(e)
}

/// Cheap marker that changes whenever selections are added, counted up or deleted.
pub(crate) fn selections_mark(db: &Path) -> Result<SelectionsMark> {
    let conn = open_read_only(db)?;
    conn.query_row(
        "SELECT COUNT(*), COALESCE(SUM(count), 0), COALESCE(MAX(last_used), 0) FROM selections",
        [],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )
    .map_err(storage("read selections marker"))
}

/// Every learned selection in the database, by scope.
///
/// # Errors
/// `storage` on database failure or an unknown scope string.
pub(crate) fn load_all(db: &Path) -> Result<(Histories, SelectionsMark)> {
    let conn = open_read_only(db)?;
    // One read transaction: the marker and the rows describe the same snapshot.
    conn.execute_batch("BEGIN DEFERRED")
        .map_err(storage("begin read"))?;
    let mark = conn
        .query_row(
            "SELECT COUNT(*), COALESCE(SUM(count), 0), COALESCE(MAX(last_used), 0) FROM selections",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .map_err(storage("read selections marker"))?;
    let mut st = conn
        .prepare("SELECT scope, reading, surface, count FROM selections")
        .map_err(storage("prepare selections"))?;
    let rows = st
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, i64>(3)?,
            ))
        })
        .map_err(storage("read selections"))?;
    let mut h = Histories::default();
    for row in rows {
        let (scope, reading, surface, count) = row.map_err(storage("read selection row"))?;
        let project = parse_scope(&scope)?;
        let n = u32::try_from(count.max(0)).unwrap_or(u32::MAX);
        h.add(project.as_ref(), &reading, &surface, n);
    }
    Ok((h, mark))
}

/// Inverse of the dictionary crate's `selection_scope`: `global` or `project:<id>`.
fn parse_scope(scope: &str) -> Result<Option<ProjectId>> {
    if scope == "global" {
        return Ok(None);
    }
    match scope.strip_prefix("project:") {
        Some(id) => ProjectId::new(id).map(Some).map_err(|e| {
            KotoError::storage(format!("invalid selection scope {scope:?}")).with_source(e)
        }),
        None => Err(KotoError::storage(format!(
            "unknown selection scope {scope:?}"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kotoscope_core::{ActiveContext, InputSensitivity};
    use kotoscope_dictionary::Store;

    fn ctx(p: Option<&str>) -> ActiveContext {
        ActiveContext {
            project: p.map(|p| ProjectId::new(p).unwrap()),
            sensitivity: InputSensitivity::Normal,
            ..Default::default()
        }
    }

    #[test]
    fn loads_what_the_store_recorded_per_scope() {
        let d = tempfile::tempdir().unwrap();
        let db = d.path().join("kotoscope.db");
        let s = Store::open(&db).unwrap();
        for _ in 0..3 {
            s.record_selection(&ctx(Some("alpha")), "らぐ", "RAG")
                .unwrap();
        }
        s.record_selection(&ctx(None), "らぐ", "ラグ").unwrap();
        let (h, mark) = load_all(&db).unwrap();
        let alpha = ProjectId::new("alpha").unwrap();
        let beta = ProjectId::new("beta").unwrap();
        assert_eq!(h.view(Some(&alpha)).count("らぐ", "RAG"), 3);
        assert_eq!(h.view(Some(&alpha)).count("らぐ", "ラグ"), 0);
        assert_eq!(h.view(None).count("らぐ", "ラグ"), 1);
        assert_eq!(h.view(Some(&beta)).count("らぐ", "RAG"), 0);
        assert_eq!(mark.0, 2);
        assert_eq!(mark.1, 4);
        assert_eq!(selections_mark(&db).unwrap(), mark);
        s.record_selection(&ctx(None), "らぐ", "ラグ").unwrap();
        assert_ne!(selections_mark(&db).unwrap(), mark);
    }

    #[test]
    fn record_counts_up_in_memory() {
        let mut h = Histories::default();
        let alpha = ProjectId::new("alpha").unwrap();
        h.record(Some(&alpha), "らぐ", "RAG");
        h.record(Some(&alpha), "らぐ", "RAG");
        assert_eq!(h.view(Some(&alpha)).count("らぐ", "RAG"), 2);
        assert_eq!(h.view(None).count("らぐ", "RAG"), 0);
    }

    #[test]
    fn unknown_scopes_are_errors() {
        assert_eq!(parse_scope("global").unwrap(), None);
        assert!(parse_scope("project:Bad Id").is_err());
        assert!(parse_scope("team:x").is_err());
    }
}
