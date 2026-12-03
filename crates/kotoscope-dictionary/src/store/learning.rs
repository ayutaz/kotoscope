//! Learned candidate selections, isolated per project.

use super::codec::{now_ms, selection_scope};
use super::{db_err, Store};
use crate::model::ResetScope;
use kotoscope_core::kana::{normalize_reading, normalize_surface};
use kotoscope_core::{ActiveContext, Result};
use rusqlite::params;

impl Store {
    /// Record that the user picked `surface` for `reading` in context `ctx`.
    ///
    /// Nothing is stored (and `Ok(false)` is returned) unless
    /// `ctx.sensitivity.allows_learning()`; password and unknown fields never learn.
    /// Selections are stored per project (`ctx.project`), or in the global scope when no
    /// project is active, and are never visible from another scope.
    ///
    /// # Errors
    /// `invalid_input` for an invalid reading or surface; `storage` on database failure.
    pub fn record_selection(
        &self,
        ctx: &ActiveContext,
        reading: &str,
        surface: &str,
    ) -> Result<bool> {
        if !ctx.sensitivity.allows_learning() {
            return Ok(false);
        }
        let reading = normalize_reading(reading)?;
        let surface = normalize_surface(surface)?;
        let scope = selection_scope(ctx.project.as_ref());
        let conn = self.lock()?;
        conn.prepare_cached(
            "INSERT INTO selections (scope, reading, surface, count, last_used) \
             VALUES (?1, ?2, ?3, 1, ?4) ON CONFLICT (scope, reading, surface) DO UPDATE SET \
             count = selections.count + 1, last_used = excluded.last_used",
        )
        .and_then(|mut st| st.execute(params![scope, reading, surface, now_ms()]))
        .map_err(db_err("record selection"))?;
        Ok(true)
    }

    /// Learned `(surface, count)` pairs for `reading` in the scope of `ctx` only
    /// (its project, or global when none), most selected first.
    ///
    /// # Errors
    /// `invalid_input` for an invalid reading; `storage` on database failure.
    pub fn selection_counts(
        &self,
        ctx: &ActiveContext,
        reading: &str,
    ) -> Result<Vec<(String, u32)>> {
        let reading = normalize_reading(reading)?;
        let scope = selection_scope(ctx.project.as_ref());
        let conn = self.lock()?;
        let mut st = conn
            .prepare_cached(
                "SELECT surface, count FROM selections WHERE scope = ?1 AND reading = ?2 \
                 ORDER BY count DESC, surface",
            )
            .map_err(db_err("prepare selection query"))?;
        let rows = st
            .query_map(params![scope, reading], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))
            })
            .map_err(db_err("read selections"))?;
        rows.map(|r| {
            r.map(|(s, c)| (s, u32::try_from(c).unwrap_or(u32::MAX)))
                .map_err(db_err("read selection row"))
        })
        .collect()
    }

    /// Delete learned selections in `scope`; returns the number of deleted rows.
    ///
    /// # Errors
    /// `storage` on database failure.
    pub fn reset_learning(&self, scope: ResetScope) -> Result<usize> {
        let conn = self.lock()?;
        let n = match scope {
            ResetScope::All => conn.execute("DELETE FROM selections", []),
            ResetScope::Global => conn.execute(
                "DELETE FROM selections WHERE scope = ?1",
                [selection_scope(None)],
            ),
            ResetScope::Project(id) => conn.execute(
                "DELETE FROM selections WHERE scope = ?1",
                [selection_scope(Some(&id))],
            ),
        }
        .map_err(db_err("reset learning"))?;
        Ok(n)
    }
}
