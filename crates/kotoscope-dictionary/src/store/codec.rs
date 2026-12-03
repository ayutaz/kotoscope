//! Conversions between domain types and their SQLite representation.

use kotoscope_core::{KotoError, Layer, LayerKind, ReadingSource, Result, Role, TermKind};
use rusqlite::types::Value;
use std::time::{SystemTime, UNIX_EPOCH};

/// Current time as Unix epoch milliseconds (0 if the clock is before 1970).
pub(crate) fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}

/// `(layer_kind, layer_scope)` columns of a layer. A missing scope is stored as `''`
/// so that the `UNIQUE (layer_kind, layer_scope, surface)` constraint holds.
pub(crate) fn layer_cols(layer: &Layer) -> (&'static str, &str) {
    (layer.kind.as_str(), layer.scope.as_deref().unwrap_or(""))
}

/// Inverse of [`layer_cols`].
pub(crate) fn layer_from_cols(kind: &str, scope: &str) -> Result<Layer> {
    let kind = LayerKind::parse(kind)
        .ok_or_else(|| KotoError::storage(format!("unknown layer kind {kind:?} in database")))?;
    Ok(Layer {
        kind,
        scope: (!scope.is_empty()).then(|| scope.to_string()),
    })
}

/// SQL condition (on alias `e`) matching any of `layers`, plus its parameters.
/// An empty slice yields a condition that matches nothing.
pub(crate) fn layers_cond(layers: &[Layer], params: &mut Vec<Value>) -> String {
    if layers.is_empty() {
        return "0".to_string();
    }
    let mut parts = Vec::with_capacity(layers.len());
    for layer in layers {
        let (k, s) = layer_cols(layer);
        params.push(Value::Text(k.to_string()));
        params.push(Value::Text(s.to_string()));
        parts.push(format!(
            "(e.layer_kind = ?{} AND e.layer_scope = ?{})",
            params.len() - 1,
            params.len()
        ));
    }
    format!("({})", parts.join(" OR "))
}

pub(crate) fn term_kind_from(s: &str) -> Result<TermKind> {
    TermKind::parse(s)
        .ok_or_else(|| KotoError::storage(format!("unknown term kind {s:?} in database")))
}

const SOURCES: [ReadingSource; 9] = [
    ReadingSource::Lexicon,
    ReadingSource::Rule,
    ReadingSource::Spelling,
    ReadingSource::Romaji,
    ReadingSource::Phoneme,
    ReadingSource::Morphology,
    ReadingSource::User,
    ReadingSource::Imported,
    ReadingSource::OfflineModel,
];

/// Stable string for a reading source (same spelling as its serde form).
pub(crate) fn source_str(s: ReadingSource) -> &'static str {
    match s {
        ReadingSource::Lexicon => "lexicon",
        ReadingSource::Rule => "rule",
        ReadingSource::Spelling => "spelling",
        ReadingSource::Romaji => "romaji",
        ReadingSource::Phoneme => "phoneme",
        ReadingSource::Morphology => "morphology",
        ReadingSource::User => "user",
        ReadingSource::Imported => "imported",
        ReadingSource::OfflineModel => "offline_model",
    }
}

pub(crate) fn source_from(s: &str) -> Result<ReadingSource> {
    SOURCES
        .into_iter()
        .find(|x| source_str(*x) == s)
        .ok_or_else(|| KotoError::storage(format!("unknown reading source {s:?} in database")))
}

pub(crate) fn role_from(s: Option<String>) -> Result<Option<Role>> {
    s.map(|s| {
        Role::parse(&s).ok_or_else(|| KotoError::storage(format!("unknown role {s:?} in database")))
    })
    .transpose()
}

/// Learning scope key: `project:<id>` or `global`.
pub(crate) fn selection_scope(project: Option<&kotoscope_core::ProjectId>) -> String {
    match project {
        Some(p) => format!("project:{p}"),
        None => "global".to_string(),
    }
}

/// Clamp to `[0, 1]`, mapping NaN to 0 (same policy as `Reading::new`).
pub(crate) fn unit(x: f32) -> f32 {
    if x.is_nan() {
        0.0
    } else {
        x.clamp(0.0, 1.0)
    }
}

/// Count stored as SQLite INTEGER → `usize` (negative values are corruption).
pub(crate) fn count(v: i64) -> Result<usize> {
    usize::try_from(v).map_err(|_| KotoError::storage(format!("negative count {v} in database")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use kotoscope_core::ErrorCode;

    #[test]
    fn layer_columns_roundtrip() {
        for l in [Layer::global(), Layer::project("a"), Layer::user()] {
            let (k, s) = layer_cols(&l);
            assert_eq!(layer_from_cols(k, s).unwrap(), l);
        }
        assert_eq!(
            layer_from_cols("nope", "").unwrap_err().code,
            ErrorCode::Storage
        );
    }

    #[test]
    fn sources_roundtrip_and_match_serde() {
        for s in SOURCES {
            assert_eq!(source_from(source_str(s)).unwrap(), s);
            let json = serde_json::to_string(&s).unwrap();
            assert_eq!(json, format!("\"{}\"", source_str(s)));
        }
        assert!(source_from("x").is_err());
    }

    #[test]
    fn decoding_corrupt_values_fails_as_storage() {
        assert_eq!(term_kind_from("x").unwrap_err().code, ErrorCode::Storage);
        assert_eq!(
            role_from(Some("x".into())).unwrap_err().code,
            ErrorCode::Storage
        );
        assert_eq!(role_from(None).unwrap(), None);
        assert_eq!(count(-1).unwrap_err().code, ErrorCode::Storage);
    }

    #[test]
    fn unit_clamps() {
        assert_eq!(unit(f32::NAN), 0.0);
        assert_eq!(unit(-1.0), 0.0);
        assert_eq!(unit(2.0), 1.0);
        assert_eq!(unit(0.5), 0.5);
    }

    #[test]
    fn empty_layer_condition_matches_nothing() {
        let mut p = Vec::new();
        assert_eq!(layers_cond(&[], &mut p), "0");
        assert!(p.is_empty());
        let c = layers_cond(&[Layer::global(), Layer::project("x")], &mut p);
        assert_eq!(p.len(), 4);
        assert!(c.contains("?3") && c.contains("?4"));
    }

    #[test]
    fn clock_is_after_2020() {
        assert!(now_ms() > 1_577_836_800_000);
    }
}
