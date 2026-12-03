//! Differential regeneration of a layer.

use super::codec::{layer_cols, now_ms};
use super::entries::{
    bump_version, clean_entry, delete_entry, insert_entry, load_where, merge_into, replace_entry,
};
use super::{db_err, Store};
use crate::model::{GenerationReport, Origin, Rejection};
use kotoscope_core::{DictEntry, KotoError, Layer, Result};
use rusqlite::params;
use rusqlite::types::Value;
use std::collections::{BTreeMap, HashMap};

impl Store {
    /// Replace the *generated* entries of `layer` with `entries`, in one transaction.
    ///
    /// * Every input entry is validated and normalized (surface and readings go through
    ///   `kotoscope_core::kana`). Entries with an invalid reading, no reading, an empty
    ///   surface or a layer different from `layer` are skipped and listed in
    ///   [`GenerationReport::rejected`] with a reason; the others are still applied.
    /// * Entries with the same normalized surface are merged (readings unioned, highest
    ///   weight kept), independently of input order.
    /// * Stored generated entries are added / updated / removed / left unchanged to match.
    /// * Entries the user added, corrected or disabled, and imported entries, are never
    ///   overwritten or removed (counted as `preserved` when the generator emits them).
    /// * The layer version is incremented and the run is appended to the generation history.
    ///
    /// # Errors
    /// `invalid_input` if `layer` is malformed; `storage` on database failure (nothing is
    /// written in that case).
    pub fn apply_generation(
        &self,
        layer: &Layer,
        entries: &[DictEntry],
        generator: &str,
    ) -> Result<GenerationReport> {
        if !layer.is_well_formed() {
            return Err(KotoError::invalid_input(format!("malformed layer {layer}")));
        }
        let mut rejected = Vec::new();
        let mut incoming: BTreeMap<String, DictEntry> = BTreeMap::new();
        for (index, e) in entries.iter().enumerate() {
            let cleaned = if e.layer != *layer {
                Err(format!(
                    "layer mismatch: entry belongs to {} but {layer} is being generated",
                    e.layer
                ))
            } else {
                clean_entry(e)
            };
            match cleaned {
                Ok(c) => match incoming.get_mut(&c.surface) {
                    Some(existing) => merge_into(existing, c),
                    None => {
                        incoming.insert(c.surface.clone(), c);
                    }
                },
                Err(reason) => rejected.push(Rejection {
                    index,
                    surface: e.surface.clone(),
                    reason,
                }),
            }
        }

        self.write(|tx| {
            let now = now_ms();
            let (k, s) = layer_cols(layer);
            let params = [Value::Text(k.to_string()), Value::Text(s.to_string())];
            let mut stored: HashMap<String, _> = load_where(
                tx,
                "e.layer_kind = ?1 AND e.layer_scope = ?2",
                &params,
                "e.id",
            )?
            .into_iter()
            .map(|se| (se.entry.surface.clone(), se))
            .collect();

            let mut report = GenerationReport {
                layer: layer.clone(),
                version: 0,
                added: 0,
                updated: 0,
                removed: 0,
                unchanged: 0,
                preserved: 0,
                rejected,
            };
            for (surface, new) in &incoming {
                match stored.remove(surface) {
                    None => {
                        insert_entry(tx, new, Origin::Generated, now)?;
                        report.added += 1;
                    }
                    Some(old) if old.is_user_owned() || old.origin != Origin::Generated => {
                        report.preserved += 1;
                    }
                    Some(old) if old.entry == *new => report.unchanged += 1,
                    Some(old) => {
                        replace_entry(tx, old.id, new, Origin::Generated, false, now)?;
                        report.updated += 1;
                    }
                }
            }
            for old in stored.into_values() {
                if old.origin == Origin::Generated && !old.locked {
                    delete_entry(tx, old.id)?;
                    report.removed += 1;
                }
            }
            report.version = bump_version(tx, layer, now)?;
            tx.execute(
                "INSERT INTO generation_history (layer_kind, layer_scope, version, generator, \
                 added, updated, removed, unchanged, preserved, rejected, created_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                params![
                    k,
                    s,
                    report.version as i64,
                    generator,
                    report.added as i64,
                    report.updated as i64,
                    report.removed as i64,
                    report.unchanged as i64,
                    report.preserved as i64,
                    report.rejected.len() as i64,
                    now
                ],
            )
            .map_err(db_err("record generation history"))?;
            Ok(report)
        })
    }
}
