//! Read-only queries: bulk loads, reading lookup, search and layer metadata.

use super::codec::{count, layer_cols, layer_from_cols, layers_cond};
use super::entries::{current_version, dedup_ids, load_ids, load_one, load_where, version_from};
use super::{db_err, Store};
use crate::model::{GenerationRecord, LayerSummary, Origin};
use kotoscope_core::kana::{normalize_reading, normalize_surface};
use kotoscope_core::{DictEntry, Layer, Result};
use rusqlite::types::Value;
use rusqlite::{params, params_from_iter};

/// Upper bound for prefix ranges: sorts after every character a reading can contain.
const PREFIX_END: char = '\u{10FFFF}';

impl Store {
    /// All entries of `layer` (enabled or not), sorted by surface.
    ///
    /// # Errors
    /// `storage` on database failure.
    pub fn entries(&self, layer: &Layer) -> Result<Vec<DictEntry>> {
        self.entries_for_layers(std::slice::from_ref(layer))
    }

    /// All entries of the given layers (enabled or not), sorted by layer then surface.
    /// Used by the ranking engine to build its in-memory index.
    ///
    /// # Errors
    /// `storage` on database failure.
    pub fn entries_for_layers(&self, layers: &[Layer]) -> Result<Vec<DictEntry>> {
        let mut params = Vec::new();
        let cond = layers_cond(layers, &mut params);
        self.read(|tx| {
            Ok(
                load_where(tx, &cond, &params, "e.layer_kind, e.layer_scope, e.surface")?
                    .into_iter()
                    .map(|s| s.entry)
                    .collect(),
            )
        })
    }

    /// Origin of the entry `surface` in `layer`, or `None` if there is no such entry.
    ///
    /// # Errors
    /// `invalid_input` if `surface` is not a valid surface; `storage` on database failure.
    pub fn entry_origin(&self, layer: &Layer, surface: &str) -> Result<Option<Origin>> {
        let surface = normalize_surface(surface)?;
        let conn = self.lock()?;
        Ok(load_one(&conn, layer, &surface)?.map(|s| s.origin))
    }

    /// Enabled entries of `layers` having a reading equal to (or, with `prefix`, starting
    /// with) `reading`, at most `limit` of them, each entry once.
    ///
    /// `reading` is normalized first, so katakana and half-width input match. Results are
    /// ordered by matching reading (shorter / lexicographically smaller first), then weight
    /// (higher first), then surface. Final candidate ranking is the ranking crate's job.
    ///
    /// # Errors
    /// `invalid_input` if `reading` is not a valid reading; `storage` on database failure.
    pub fn lookup_reading(
        &self,
        reading: &str,
        layers: &[Layer],
        prefix: bool,
        limit: usize,
    ) -> Result<Vec<DictEntry>> {
        let kana = normalize_reading(reading)?;
        if limit == 0 || layers.is_empty() {
            return Ok(Vec::new());
        }
        let upper = if prefix {
            format!("{kana}{PREFIX_END}")
        } else {
            format!("{kana}\u{0}")
        };
        let mut params = vec![Value::Text(kana), Value::Text(upper)];
        let cond = layers_cond(layers, &mut params);
        self.read(|tx| {
            let mut st = tx
                .prepare_cached(&format!(
                    // CROSS JOIN pins the join order: walk the reading index range first
                    // (a few rows) instead of every entry of the requested layers.
                    "SELECT r.entry_id FROM readings r CROSS JOIN entries e ON e.id = r.entry_id \
                     WHERE r.kana >= ?1 AND r.kana < ?2 AND e.enabled = 1 AND {cond} \
                     ORDER BY r.kana, e.weight DESC, e.surface"
                ))
                .map_err(db_err("prepare lookup"))?;
            let mut rows = st
                .query(params_from_iter(&params))
                .map_err(db_err("lookup reading"))?;
            // Stream rows and stop as soon as `limit` distinct entries are found.
            let mut ids = Vec::with_capacity(limit);
            while ids.len() < limit {
                let Some(row) = rows.next().map_err(db_err("read lookup row"))? else {
                    break;
                };
                let id: i64 = row.get(0).map_err(db_err("decode lookup row"))?;
                if !ids.contains(&id) {
                    ids.push(id);
                }
            }
            load_ids(tx, &ids)
        })
    }

    /// Substring search over surfaces (ASCII case-insensitive) and readings, for
    /// dictionary management UIs. The query is also normalized as a reading, so
    /// `スコー` finds the reading `ことすこーぷ`. Disabled entries are included.
    /// `layers: None` searches every layer.
    ///
    /// # Errors
    /// `storage` on database failure.
    pub fn search(
        &self,
        query: &str,
        layers: Option<&[Layer]>,
        limit: usize,
    ) -> Result<Vec<DictEntry>> {
        let Ok(surface_needle) = normalize_surface(query) else {
            return Ok(Vec::new());
        };
        if limit == 0 {
            return Ok(Vec::new());
        }
        let reading_needle = normalize_reading(query).ok();
        let mut params = vec![
            Value::Text(surface_needle.to_ascii_lowercase()),
            reading_needle.map_or(Value::Null, Value::Text),
        ];
        let layer_cond = match layers {
            Some(l) => layers_cond(l, &mut params),
            None => "1".to_string(),
        };
        params.push(Value::Integer(i64::try_from(limit).unwrap_or(i64::MAX)));
        let limit_param = params.len();
        self.read(|tx| {
            let mut st = tx
                .prepare_cached(&format!(
                    "SELECT e.id FROM entries e WHERE {layer_cond} AND \
                     (instr(lower(e.surface), ?1) > 0 OR (?2 IS NOT NULL AND EXISTS \
                     (SELECT 1 FROM readings r WHERE r.entry_id = e.id AND instr(r.kana, ?2) > 0))) \
                     ORDER BY e.surface, e.layer_kind, e.layer_scope LIMIT ?{limit_param}"
                ))
                .map_err(db_err("prepare search"))?;
            let ids = st
                .query_map(params_from_iter(&params), |r| r.get::<_, i64>(0))
                .map_err(db_err("search entries"))?
                .collect::<std::result::Result<Vec<_>, _>>()
                .map_err(db_err("read search row"))?;
            load_ids(tx, &dedup_ids(ids, limit))
        })
    }

    /// Current version of `layer` (0 if the layer was never written).
    /// Incremented by every change to the layer, so callers can cache by version.
    ///
    /// # Errors
    /// `storage` on database failure.
    pub fn layer_version(&self, layer: &Layer) -> Result<u64> {
        let conn = self.lock()?;
        Ok(current_version(&conn, layer)?.unwrap_or(0))
    }

    /// One summary per known layer (layers with entries or a version), sorted by kind and scope.
    ///
    /// # Errors
    /// `storage` on database failure.
    pub fn list_layers(&self) -> Result<Vec<LayerSummary>> {
        self.read(|tx| {
            let mut st = tx
                .prepare_cached(
                    "SELECT k, s, SUM(n), SUM(en), MAX(v), MAX(u) FROM ( \
                       SELECT layer_kind AS k, layer_scope AS s, COUNT(*) AS n, \
                              SUM(enabled) AS en, 0 AS v, MAX(updated_at) AS u \
                       FROM entries GROUP BY layer_kind, layer_scope \
                       UNION ALL \
                       SELECT layer_kind, layer_scope, 0, 0, version, updated_at FROM layer_versions \
                     ) GROUP BY k, s ORDER BY k, s",
                )
                .map_err(db_err("prepare layer summary"))?;
            let rows = st
                .query_map([], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, i64>(2)?,
                        r.get::<_, i64>(3)?,
                        r.get::<_, i64>(4)?,
                        r.get::<_, Option<i64>>(5)?,
                    ))
                })
                .map_err(db_err("summarize layers"))?;
            let mut out = Vec::new();
            for row in rows {
                let (k, s, n, en, v, u) = row.map_err(db_err("read layer summary"))?;
                out.push(LayerSummary {
                    layer: layer_from_cols(&k, &s)?,
                    entries: count(n)?,
                    enabled_entries: count(en)?,
                    version: version_from(v)?,
                    updated_at: u,
                });
            }
            Ok(out)
        })
    }

    /// Generation history of `layer`, oldest first.
    ///
    /// # Errors
    /// `storage` on database failure.
    pub fn generation_history(&self, layer: &Layer) -> Result<Vec<GenerationRecord>> {
        let (k, s) = layer_cols(layer);
        let conn = self.lock()?;
        let mut st = conn
            .prepare_cached(
                "SELECT version, generator, added, updated, removed, unchanged, preserved, \
                 rejected, created_at FROM generation_history \
                 WHERE layer_kind = ?1 AND layer_scope = ?2 ORDER BY version, id",
            )
            .map_err(db_err("prepare history query"))?;
        let rows = st
            .query_map(params![k, s], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    [
                        r.get::<_, i64>(2)?,
                        r.get::<_, i64>(3)?,
                        r.get::<_, i64>(4)?,
                        r.get::<_, i64>(5)?,
                        r.get::<_, i64>(6)?,
                        r.get::<_, i64>(7)?,
                    ],
                    r.get::<_, i64>(8)?,
                ))
            })
            .map_err(db_err("read history"))?;
        let mut out = Vec::new();
        for row in rows {
            let (version, generator, c, created_at) = row.map_err(db_err("read history row"))?;
            out.push(GenerationRecord {
                version: version_from(version)?,
                generator,
                added: count(c[0])?,
                updated: count(c[1])?,
                removed: count(c[2])?,
                unchanged: count(c[3])?,
                preserved: count(c[4])?,
                rejected: count(c[5])?,
                created_at,
            });
        }
        Ok(out)
    }
}
