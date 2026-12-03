//! Entry validation, canonical merging, and row-level persistence helpers.

use super::codec::{layer_cols, layer_from_cols, source_from, source_str, term_kind_from, unit};
use super::db_err;
use crate::model::Origin;
use kotoscope_core::kana::{normalize_reading, normalize_surface};
use kotoscope_core::{DictEntry, KotoError, Layer, Provenance, Reading, Result};
use rusqlite::types::Value;
use rusqlite::{params, params_from_iter, Connection, OptionalExtension};
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

/// An entry as stored, with the bookkeeping columns that are not part of [`DictEntry`].
#[derive(Debug, Clone)]
pub(crate) struct StoredEntry {
    pub id: i64,
    pub origin: Origin,
    /// The user disabled the entry or corrected one of its readings.
    pub locked: bool,
    pub entry: DictEntry,
}

impl StoredEntry {
    /// Entries a generator or an import must not overwrite.
    pub fn is_user_owned(&self) -> bool {
        self.origin == Origin::User || self.locked
    }
}

/// Validate and normalize an entry for storage. Returns a human readable reason on failure.
///
/// Surfaces and readings go through the core normalizers; duplicate readings within the
/// entry keep their first occurrence; weight and confidences are clamped to `[0, 1]`;
/// provenance is sorted and deduplicated (its order carries no meaning).
pub(crate) fn clean_entry(e: &DictEntry) -> std::result::Result<DictEntry, String> {
    if !e.layer.is_well_formed() {
        return Err(format!("malformed layer {}", e.layer));
    }
    let surface = normalize_surface(&e.surface).map_err(|err| err.message)?;
    if e.readings.is_empty() {
        return Err(format!("entry {surface:?} has no reading"));
    }
    let mut readings: Vec<Reading> = Vec::with_capacity(e.readings.len());
    for r in &e.readings {
        let kana = normalize_reading(&r.kana).map_err(|err| err.message)?;
        if readings.iter().all(|x| x.kana != kana) {
            readings.push(Reading {
                kana,
                source: r.source,
                confidence: unit(r.confidence),
            });
        }
    }
    let mut provenance = e.provenance.clone();
    sort_provenance(&mut provenance);
    Ok(DictEntry {
        surface,
        readings,
        kind: e.kind,
        layer: e.layer.clone(),
        weight: unit(e.weight),
        provenance,
        enabled: e.enabled,
        comment: e.comment.clone(),
    })
}

fn prov_key(p: &Provenance) -> (&str, Option<&str>, Option<u32>, &str) {
    (&p.source_id, p.path.as_deref(), p.line, &p.extractor)
}

fn sort_provenance(p: &mut Vec<Provenance>) {
    p.sort_by(|a, b| prov_key(a).cmp(&prov_key(b)));
    p.dedup();
}

fn reading_rank(a: &Reading, b: &Reading) -> Ordering {
    a.confidence
        .total_cmp(&b.confidence)
        .then_with(|| source_str(a.source).cmp(source_str(b.source)))
}

/// Merge `other` (same layer and surface) into `base`, independently of argument order:
/// readings are unioned (per kana the highest confidence wins) and ordered by confidence
/// then kana; weight takes the max, kind the min, comment the smallest, enabled is OR-ed,
/// provenance is unioned.
pub(crate) fn merge_into(base: &mut DictEntry, other: DictEntry) {
    for r in other.readings {
        match base.readings.iter_mut().find(|x| x.kana == r.kana) {
            Some(x) => {
                if reading_rank(&r, x) == Ordering::Greater {
                    *x = r;
                }
            }
            None => base.readings.push(r),
        }
    }
    base.readings.sort_by(|a, b| {
        b.confidence
            .total_cmp(&a.confidence)
            .then_with(|| a.kana.cmp(&b.kana))
    });
    base.weight = base.weight.max(other.weight);
    base.kind = base.kind.min(other.kind);
    base.enabled |= other.enabled;
    base.comment = match (base.comment.take(), other.comment) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, b) => a.or(b),
    };
    base.provenance.extend(other.provenance);
    sort_provenance(&mut base.provenance);
}

const ENTRY_COLS: &str = "e.id, e.layer_kind, e.layer_scope, e.surface, e.kind, e.weight, \
                          e.enabled, e.comment, e.origin, e.user_locked";

/// Load entries matching `cond` (an SQL condition on alias `e`), ordered by `order`.
///
/// Runs three queries (entries, readings, provenance); call it inside a transaction when a
/// consistent snapshot matters.
pub(crate) fn load_where(
    conn: &Connection,
    cond: &str,
    params: &[Value],
    order: &str,
) -> Result<Vec<StoredEntry>> {
    let mut readings: HashMap<i64, Vec<Reading>> = HashMap::new();
    {
        let mut st = conn
            .prepare_cached(&format!(
                "SELECT r.entry_id, r.kana, r.source, r.confidence FROM readings r \
                 JOIN entries e ON e.id = r.entry_id WHERE {cond} ORDER BY r.entry_id, r.rank"
            ))
            .map_err(db_err("prepare readings query"))?;
        let mut rows = st
            .query(params_from_iter(params))
            .map_err(db_err("query readings"))?;
        while let Some(row) = rows.next().map_err(db_err("read reading row"))? {
            let id: i64 = row.get(0).map_err(db_err("decode reading"))?;
            let kana: String = row.get(1).map_err(db_err("decode reading"))?;
            let source: String = row.get(2).map_err(db_err("decode reading"))?;
            let confidence: f64 = row.get(3).map_err(db_err("decode reading"))?;
            readings.entry(id).or_default().push(Reading {
                kana,
                source: source_from(&source)?,
                confidence: confidence as f32,
            });
        }
    }
    let mut provenance: HashMap<i64, Vec<Provenance>> = HashMap::new();
    {
        let mut st = conn
            .prepare_cached(&format!(
                "SELECT p.entry_id, p.source_id, p.path, p.line, p.extractor FROM provenance p \
                 JOIN entries e ON e.id = p.entry_id WHERE {cond} ORDER BY p.entry_id, p.rowid"
            ))
            .map_err(db_err("prepare provenance query"))?;
        let mut rows = st
            .query(params_from_iter(params))
            .map_err(db_err("query provenance"))?;
        while let Some(row) = rows.next().map_err(db_err("read provenance row"))? {
            let id: i64 = row.get(0).map_err(db_err("decode provenance"))?;
            provenance.entry(id).or_default().push(Provenance {
                source_id: row.get(1).map_err(db_err("decode provenance"))?,
                path: row.get(2).map_err(db_err("decode provenance"))?,
                line: row.get(3).map_err(db_err("decode provenance"))?,
                extractor: row.get(4).map_err(db_err("decode provenance"))?,
            });
        }
    }
    let mut st = conn
        .prepare_cached(&format!(
            "SELECT {ENTRY_COLS} FROM entries e WHERE {cond} ORDER BY {order}"
        ))
        .map_err(db_err("prepare entries query"))?;
    let mut rows = st
        .query(params_from_iter(params))
        .map_err(db_err("query entries"))?;
    let mut out = Vec::new();
    while let Some(row) = rows.next().map_err(db_err("read entry row"))? {
        let id: i64 = row.get(0).map_err(db_err("decode entry"))?;
        let kind: String = row.get(1).map_err(db_err("decode entry"))?;
        let scope: String = row.get(2).map_err(db_err("decode entry"))?;
        let term_kind: String = row.get(4).map_err(db_err("decode entry"))?;
        let weight: f64 = row.get(5).map_err(db_err("decode entry"))?;
        let origin: String = row.get(8).map_err(db_err("decode entry"))?;
        out.push(StoredEntry {
            id,
            origin: Origin::parse(&origin).ok_or_else(|| {
                KotoError::storage(format!("unknown origin {origin:?} in database"))
            })?,
            locked: row.get(9).map_err(db_err("decode entry"))?,
            entry: DictEntry {
                surface: row.get(3).map_err(db_err("decode entry"))?,
                readings: readings.remove(&id).unwrap_or_default(),
                kind: term_kind_from(&term_kind)?,
                layer: layer_from_cols(&kind, &scope)?,
                weight: weight as f32,
                provenance: provenance.remove(&id).unwrap_or_default(),
                enabled: row.get(6).map_err(db_err("decode entry"))?,
                comment: row.get(7).map_err(db_err("decode entry"))?,
            },
        });
    }
    Ok(out)
}

/// Load one entry by `(layer, surface)` (surface already normalized).
pub(crate) fn load_one(
    conn: &Connection,
    layer: &Layer,
    surface: &str,
) -> Result<Option<StoredEntry>> {
    let (k, s) = layer_cols(layer);
    let params = [
        Value::Text(k.to_string()),
        Value::Text(s.to_string()),
        Value::Text(surface.to_string()),
    ];
    let mut v = load_where(
        conn,
        "e.layer_kind = ?1 AND e.layer_scope = ?2 AND e.surface = ?3",
        &params,
        "e.id",
    )?;
    Ok(v.pop())
}

/// Load entries by id, preserving the order of `ids`.
pub(crate) fn load_ids(conn: &Connection, ids: &[i64]) -> Result<Vec<DictEntry>> {
    let mut out = Vec::with_capacity(ids.len());
    for id in ids {
        if let Some(e) = load_where(conn, "e.id = ?1", &[Value::Integer(*id)], "e.id")?.pop() {
            out.push(e.entry);
        }
    }
    Ok(out)
}

fn write_children(conn: &Connection, id: i64, e: &DictEntry) -> Result<()> {
    let mut st = conn
        .prepare_cached(
            "INSERT INTO readings (entry_id, kana, source, confidence, rank) VALUES (?1, ?2, ?3, ?4, ?5)",
        )
        .map_err(db_err("prepare reading insert"))?;
    for (rank, r) in e.readings.iter().enumerate() {
        st.execute(params![
            id,
            r.kana,
            source_str(r.source),
            f64::from(r.confidence),
            rank as i64
        ])
        .map_err(db_err("insert reading"))?;
    }
    let mut st = conn
        .prepare_cached(
            "INSERT INTO provenance (entry_id, source_id, path, line, extractor) VALUES (?1, ?2, ?3, ?4, ?5)",
        )
        .map_err(db_err("prepare provenance insert"))?;
    for p in &e.provenance {
        st.execute(params![id, p.source_id, p.path, p.line, p.extractor])
            .map_err(db_err("insert provenance"))?;
    }
    Ok(())
}

fn delete_children(conn: &Connection, id: i64) -> Result<()> {
    conn.prepare_cached("DELETE FROM readings WHERE entry_id = ?1")
        .and_then(|mut st| st.execute([id]))
        .map_err(db_err("delete readings"))?;
    conn.prepare_cached("DELETE FROM provenance WHERE entry_id = ?1")
        .and_then(|mut st| st.execute([id]))
        .map_err(db_err("delete provenance"))?;
    Ok(())
}

/// Insert a cleaned entry.
pub(crate) fn insert_entry(
    conn: &Connection,
    e: &DictEntry,
    origin: Origin,
    now: i64,
) -> Result<i64> {
    let (k, s) = layer_cols(&e.layer);
    conn.prepare_cached(
        "INSERT INTO entries (layer_kind, layer_scope, surface, kind, weight, enabled, origin, \
         user_locked, comment, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 0, ?8, ?9, ?9)",
    )
    .and_then(|mut st| {
        st.execute(params![
            k,
            s,
            e.surface,
            e.kind.as_str(),
            f64::from(e.weight),
            e.enabled,
            origin.as_str(),
            e.comment,
            now
        ])
    })
    .map_err(db_err("insert entry"))?;
    let id = conn.last_insert_rowid();
    write_children(conn, id, e)?;
    Ok(id)
}

/// Replace the content of entry `id` with a cleaned entry, setting its origin and lock flag.
pub(crate) fn replace_entry(
    conn: &Connection,
    id: i64,
    e: &DictEntry,
    origin: Origin,
    locked: bool,
    now: i64,
) -> Result<()> {
    conn.prepare_cached(
        "UPDATE entries SET kind = ?2, weight = ?3, enabled = ?4, comment = ?5, origin = ?6, \
         user_locked = ?7, updated_at = ?8 WHERE id = ?1",
    )
    .and_then(|mut st| {
        st.execute(params![
            id,
            e.kind.as_str(),
            f64::from(e.weight),
            e.enabled,
            e.comment,
            origin.as_str(),
            locked,
            now
        ])
    })
    .map_err(db_err("update entry"))?;
    delete_children(conn, id)?;
    write_children(conn, id, e)
}

/// Delete entry `id` (readings and provenance cascade).
pub(crate) fn delete_entry(conn: &Connection, id: i64) -> Result<()> {
    conn.prepare_cached("DELETE FROM entries WHERE id = ?1")
        .and_then(|mut st| st.execute([id]))
        .map_err(db_err("delete entry"))?;
    Ok(())
}

/// Increment the version of `layer` and return the new value.
pub(crate) fn bump_version(conn: &Connection, layer: &Layer, now: i64) -> Result<u64> {
    let (k, s) = layer_cols(layer);
    let v: i64 = conn
        .query_row(
            "INSERT INTO layer_versions (layer_kind, layer_scope, version, updated_at) \
             VALUES (?1, ?2, 1, ?3) ON CONFLICT (layer_kind, layer_scope) DO UPDATE SET \
             version = layer_versions.version + 1, updated_at = excluded.updated_at RETURNING version",
            params![k, s, now],
            |r| r.get(0),
        )
        .map_err(db_err("bump layer version"))?;
    version_from(v)
}

/// Current version of `layer`, 0 if it has none.
pub(crate) fn current_version(conn: &Connection, layer: &Layer) -> Result<Option<u64>> {
    let (k, s) = layer_cols(layer);
    let v: Option<i64> = conn
        .query_row(
            "SELECT version FROM layer_versions WHERE layer_kind = ?1 AND layer_scope = ?2",
            params![k, s],
            |r| r.get(0),
        )
        .optional()
        .map_err(db_err("read layer version"))?;
    v.map(version_from).transpose()
}

pub(crate) fn version_from(v: i64) -> Result<u64> {
    u64::try_from(v).map_err(|_| KotoError::storage(format!("negative layer version {v}")))
}

/// Remove duplicate ids while keeping first-seen order.
pub(crate) fn dedup_ids(ids: impl IntoIterator<Item = i64>, limit: usize) -> Vec<i64> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for id in ids {
        if out.len() >= limit {
            break;
        }
        if seen.insert(id) {
            out.push(id);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use kotoscope_core::{ReadingSource, TermKind};

    fn r(k: &str, c: f32) -> Reading {
        Reading::new(k, ReadingSource::Rule, c).unwrap()
    }

    fn e(readings: Vec<Reading>) -> DictEntry {
        DictEntry::new("X", readings, TermKind::Other, Layer::global()).unwrap()
    }

    #[test]
    fn merge_is_commutative() {
        let mut a = e(vec![r("あ", 0.2), r("い", 0.9)]);
        a.comment = Some("b".into());
        a.kind = TermKind::Type;
        let mut b = e(vec![r("あ", 0.5), r("う", 0.1)]);
        b.comment = Some("a".into());
        b.weight = 0.9;
        b.enabled = false;
        let mut ab = a.clone();
        merge_into(&mut ab, b.clone());
        let mut ba = b;
        merge_into(&mut ba, a);
        assert_eq!(ab, ba);
        let kana: Vec<_> = ab.readings.iter().map(|x| x.kana.as_str()).collect();
        assert_eq!(kana, ["い", "あ", "う"]);
        assert_eq!(ab.readings[1].confidence, 0.5);
        assert_eq!(ab.comment.as_deref(), Some("a"));
        assert_eq!(ab.kind, TermKind::Type);
        assert!(ab.enabled);
        assert_eq!(ab.weight, 0.9);
    }

    #[test]
    fn merge_keeps_single_comment() {
        let mut a = e(vec![r("あ", 0.2)]);
        let mut b = a.clone();
        b.comment = Some("c".into());
        merge_into(&mut a, b);
        assert_eq!(a.comment.as_deref(), Some("c"));
    }

    #[test]
    fn dedup_ids_keeps_order_and_limit() {
        assert_eq!(dedup_ids([3, 1, 3, 2, 1, 5], 3), [3, 1, 2]);
        assert!(dedup_ids([1], 0).is_empty());
    }

    #[test]
    fn corrupt_rows_are_reported_as_storage_errors() {
        let store = crate::Store::open_in_memory().unwrap();
        let conn = store.lock().unwrap();
        let g = clean_entry(&e(vec![r("あ", 0.2)])).unwrap();
        let id = insert_entry(&conn, &g, Origin::Generated, 1).unwrap();
        conn.execute("UPDATE entries SET origin = 'user' WHERE id = ?1", [id])
            .unwrap();
        assert!(load_one(&conn, &Layer::global(), "X")
            .unwrap()
            .unwrap()
            .is_user_owned());
        // Bypass the CHECK constraint to simulate a corrupt / foreign database.
        conn.execute_batch("PRAGMA ignore_check_constraints = ON")
            .unwrap();
        conn.execute("UPDATE entries SET origin = 'alien' WHERE id = ?1", [id])
            .unwrap();
        let err = load_one(&conn, &Layer::global(), "X").unwrap_err();
        assert_eq!(err.code, kotoscope_core::ErrorCode::Storage);
        conn.execute("UPDATE entries SET origin = 'user' WHERE id = ?1", [id])
            .unwrap();
        conn.execute("UPDATE readings SET source = 'alien'", [])
            .unwrap();
        assert!(load_one(&conn, &Layer::global(), "X").is_err());
        conn.execute(
            "INSERT INTO layer_versions VALUES ('global', '', -1, 0)",
            [],
        )
        .unwrap();
        assert!(current_version(&conn, &Layer::global()).is_err());
    }
}
