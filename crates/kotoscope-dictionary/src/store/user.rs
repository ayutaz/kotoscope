//! User operations: adding, disabling and correcting entries; deleting data.

use super::codec::{layer_cols, now_ms};
use super::entries::{
    bump_version, clean_entry, current_version, insert_entry, load_one, replace_entry,
};
use super::{db_err, Store};
use crate::model::Origin;
use kotoscope_core::kana::{normalize_reading, normalize_surface};
use kotoscope_core::{DictEntry, KotoError, Layer, Reading, ReadingSource, Result};
use rusqlite::params;

impl Store {
    /// Add (or replace) an entry on behalf of the user, in the entry's own layer
    /// (normally [`Layer::user`], but any well-formed layer is accepted).
    ///
    /// The entry is stored with origin `user`, so later generations never overwrite or
    /// remove it. The layer version is incremented.
    ///
    /// # Errors
    /// `invalid_input` for a malformed layer, an invalid surface or reading, or no reading;
    /// `storage` on database failure.
    pub fn add_user_entry(&self, entry: &DictEntry) -> Result<()> {
        let e = clean_entry(entry).map_err(KotoError::invalid_input)?;
        self.write(|tx| {
            let now = now_ms();
            match load_one(tx, &e.layer, &e.surface)? {
                Some(old) => replace_entry(tx, old.id, &e, Origin::User, false, now)?,
                None => {
                    insert_entry(tx, &e, Origin::User, now)?;
                }
            }
            bump_version(tx, &e.layer, now)?;
            Ok(())
        })
    }

    /// Enable or disable the entry `surface` that has the reading `reading` in `layer`.
    ///
    /// The choice is remembered: regenerating the layer never re-enables, overwrites or
    /// removes the entry. The layer version is incremented.
    ///
    /// # Errors
    /// `invalid_input` for an invalid surface or reading; `not_found` if no entry in
    /// `layer` has that surface and reading; `storage` on database failure.
    pub fn set_entry_enabled(
        &self,
        layer: &Layer,
        surface: &str,
        reading: &str,
        enabled: bool,
    ) -> Result<()> {
        let surface = normalize_surface(surface)?;
        let kana = normalize_reading(reading)?;
        self.write(|tx| {
            let old = load_one(tx, layer, &surface)?
                .filter(|s| s.entry.readings.iter().any(|r| r.kana == kana))
                .ok_or_else(|| {
                    KotoError::not_found(format!("no entry {surface:?} ({kana}) in {layer}"))
                })?;
            let now = now_ms();
            tx.execute(
                "UPDATE entries SET enabled = ?2, user_locked = 1, updated_at = ?3 WHERE id = ?1",
                params![old.id, enabled, now],
            )
            .map_err(db_err("update entry state"))?;
            bump_version(tx, layer, now)?;
            Ok(())
        })
    }

    /// Replace the reading `old` of entry `surface` in `layer` with `new`.
    ///
    /// The corrected reading keeps its position, gets source `user` and confidence 1;
    /// if `new` already was another reading of the entry, the duplicate is dropped.
    /// The entry becomes user-locked (kept across regenerations). Version is incremented.
    ///
    /// # Errors
    /// `invalid_input` for an invalid surface or reading; `not_found` if the entry or its
    /// reading `old` does not exist; `storage` on database failure.
    pub fn correct_reading(
        &self,
        layer: &Layer,
        surface: &str,
        old: &str,
        new: &str,
    ) -> Result<()> {
        let surface = normalize_surface(surface)?;
        let old = normalize_reading(old)?;
        let new = normalize_reading(new)?;
        self.write(|tx| {
            let stored = load_one(tx, layer, &surface)?
                .ok_or_else(|| KotoError::not_found(format!("no entry {surface:?} in {layer}")))?;
            if stored.entry.readings.iter().all(|r| r.kana != old) {
                return Err(KotoError::not_found(format!(
                    "entry {surface:?} in {layer} has no reading {old}"
                )));
            }
            let mut entry = stored.entry;
            entry.readings = entry
                .readings
                .into_iter()
                .filter_map(|r| {
                    if r.kana == old {
                        Some(Reading {
                            kana: new.clone(),
                            source: ReadingSource::User,
                            confidence: 1.0,
                        })
                    } else if r.kana == new {
                        None
                    } else {
                        Some(r)
                    }
                })
                .collect();
            let now = now_ms();
            replace_entry(tx, stored.id, &entry, stored.origin, true, now)?;
            bump_version(tx, layer, now)?;
            Ok(())
        })
    }

    /// Delete every entry of `layer` (any origin) and its generation history.
    /// Returns the number of deleted entries. The version keeps increasing so that
    /// caches keyed by version are invalidated.
    ///
    /// # Errors
    /// `storage` on database failure.
    pub fn delete_layer(&self, layer: &Layer) -> Result<usize> {
        let (k, s) = layer_cols(layer);
        self.write(|tx| {
            let n = tx
                .execute(
                    "DELETE FROM entries WHERE layer_kind = ?1 AND layer_scope = ?2",
                    params![k, s],
                )
                .map_err(db_err("delete layer entries"))?;
            tx.execute(
                "DELETE FROM generation_history WHERE layer_kind = ?1 AND layer_scope = ?2",
                params![k, s],
            )
            .map_err(db_err("delete layer history"))?;
            if n > 0 || current_version(tx, layer)?.is_some() {
                bump_version(tx, layer, now_ms())?;
            }
            Ok(n)
        })
    }

    /// Delete all data (entries, history, projects, fingerprints, learning), then `VACUUM`
    /// and truncate the WAL so no deleted content remains on disk.
    ///
    /// # Errors
    /// `storage` on database failure.
    pub fn purge_all(&self) -> Result<()> {
        self.write(|tx| {
            tx.execute_batch(
                "DELETE FROM readings; DELETE FROM provenance; DELETE FROM entries; \
                 DELETE FROM layer_versions; DELETE FROM generation_history; \
                 DELETE FROM projects; DELETE FROM fingerprints; DELETE FROM selections;",
            )
            .map_err(db_err("purge data"))
        })?;
        let conn = self.lock()?;
        conn.execute_batch("VACUUM;")
            .map_err(db_err("vacuum database"))?;
        conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))
            .map_err(db_err("checkpoint WAL"))?;
        Ok(())
    }
}
