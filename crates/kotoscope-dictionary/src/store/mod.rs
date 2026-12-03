//! The SQLite-backed [`Store`].

mod codec;
mod entries;
mod generation;
mod jsonl;
mod learning;
mod projects;
mod query;
mod user;

use crate::schema::{self, MIGRATIONS};
use kotoscope_core::{KotoError, Result};
use rusqlite::{Connection, OpenFlags, Transaction, TransactionBehavior};
use std::path::Path;
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

/// How long a writer waits for another connection's write lock before failing.
const BUSY_TIMEOUT: Duration = Duration::from_secs(5);

/// Map a rusqlite error to a [`KotoError`] with code `storage`, keeping the source.
pub(crate) fn db_err(what: &'static str) -> impl Fn(rusqlite::Error) -> KotoError {
    move |e| KotoError::storage(format!("failed to {what}: {e}")).with_source(e)
}

/// Persistent, layered dictionary store backed by one SQLite database.
///
/// A `Store` owns one connection guarded by a mutex, so it is `Send + Sync` and can be
/// shared behind an `Arc`. Several `Store`s (or processes) may open the same file: the
/// database runs in WAL mode, so readers are never blocked by a writer (e.g. the IME keeps
/// looking up candidates while `apply_generation` rewrites a layer).
///
/// Every multi-statement mutation runs in a single `BEGIN IMMEDIATE` transaction.
pub struct Store {
    conn: Mutex<Connection>,
}

impl std::fmt::Debug for Store {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Store").finish_non_exhaustive()
    }
}

impl Store {
    /// Open (or create) the database at `path` and migrate it to [`crate::SCHEMA_VERSION`].
    ///
    /// Missing parent directories are created. On Unix the database file is created with
    /// mode `0600` (and tightened to `0600` if it is group/world accessible); SQLite gives
    /// the `-wal`/`-shm` files the same mode. The connection uses WAL journaling,
    /// `synchronous = NORMAL`, a busy timeout, foreign keys and `secure_delete`.
    ///
    /// # Errors
    /// `storage` if the file is not a database or cannot be opened, `unsupported` if it was
    /// written by a newer schema version, `io` for filesystem failures.
    pub fn open(path: &Path) -> Result<Self> {
        prepare_file(path)?;
        let flags = OpenFlags::SQLITE_OPEN_READ_WRITE
            | OpenFlags::SQLITE_OPEN_CREATE
            | OpenFlags::SQLITE_OPEN_NO_MUTEX;
        let conn = Connection::open_with_flags(path, flags).map_err(db_err("open database"))?;
        Self::init(conn, true)
    }

    /// Open a private in-memory database (for tests and ephemeral sessions).
    ///
    /// # Errors
    /// `storage` if SQLite cannot allocate the database.
    pub fn open_in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory().map_err(db_err("open in-memory database"))?;
        Self::init(conn, false)
    }

    fn init(mut conn: Connection, file_backed: bool) -> Result<Self> {
        conn.busy_timeout(BUSY_TIMEOUT)
            .map_err(db_err("set busy timeout"))?;
        conn.execute_batch("PRAGMA foreign_keys = ON; PRAGMA secure_delete = ON;")
            .map_err(db_err("configure connection"))?;
        if file_backed {
            let mode: String = conn
                .query_row("PRAGMA journal_mode = WAL", [], |r| r.get(0))
                .map_err(db_err("enable WAL journal"))?;
            if !mode.eq_ignore_ascii_case("wal") {
                return Err(KotoError::storage(format!(
                    "database refused WAL journal mode (got {mode})"
                )));
            }
            conn.execute_batch("PRAGMA synchronous = NORMAL;")
                .map_err(db_err("configure synchronous mode"))?;
        }
        schema::migrate(&mut conn, MIGRATIONS)?;
        conn.set_prepared_statement_cache_capacity(64);
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    /// Lock the connection.
    pub(crate) fn lock(&self) -> Result<MutexGuard<'_, Connection>> {
        self.conn
            .lock()
            .map_err(|_| KotoError::internal("dictionary store mutex poisoned"))
    }

    /// Run `f` in a write transaction (`BEGIN IMMEDIATE`) and commit if it succeeds.
    /// Any error rolls the whole transaction back.
    pub(crate) fn write<T>(&self, f: impl FnOnce(&Transaction<'_>) -> Result<T>) -> Result<T> {
        let mut conn = self.lock()?;
        let tx = conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(db_err("begin write transaction"))?;
        let out = f(&tx)?;
        tx.commit().map_err(db_err("commit transaction"))?;
        Ok(out)
    }

    /// Run `f` in a read transaction so multi-query reads see one consistent snapshot.
    pub(crate) fn read<T>(&self, f: impl FnOnce(&Transaction<'_>) -> Result<T>) -> Result<T> {
        let mut conn = self.lock()?;
        let tx = conn
            .transaction_with_behavior(TransactionBehavior::Deferred)
            .map_err(db_err("begin read transaction"))?;
        let out = f(&tx)?;
        tx.commit().map_err(db_err("end read transaction"))?;
        Ok(out)
    }
}

/// Create parent directories and the database file with private permissions.
fn prepare_file(path: &Path) -> Result<()> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        if !parent.exists() {
            let mut b = std::fs::DirBuilder::new();
            b.recursive(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::DirBuilderExt;
                b.mode(0o700);
            }
            b.create(parent)?;
        }
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
        if path.exists() {
            let meta = std::fs::metadata(path)?;
            if meta.is_file() && meta.permissions().mode() & 0o077 != 0 {
                std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
            }
        } else {
            std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(path)?;
        }
    }
    Ok(())
}
