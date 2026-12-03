//! The KotoScope generic export schema shared by the CSV, JSON and JSONL formats.

use kotoscope_core::{Provenance, ReadingSource, TermKind};
use serde::{Deserialize, Serialize};

/// Value of [`ExportDocument::format`].
pub const FORMAT_ID: &str = "kotoscope-export";
/// Current schema version ([`ExportDocument::version`]).
pub const SCHEMA_VERSION: u32 = 1;
/// CSV column names, in order.
pub const CSV_COLUMNS: [&str; 8] = [
    "surface",
    "reading",
    "readings",
    "kind",
    "layer",
    "weight",
    "provenance",
    "comment",
];

/// Top-level JSON document: `{"format":"kotoscope-export","version":1,"entries":[...]}`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExportDocument {
    /// Always [`FORMAT_ID`].
    pub format: String,
    /// Always [`SCHEMA_VERSION`].
    pub version: u32,
    /// The entries, sorted by reading then surface.
    pub entries: Vec<ExportRecord>,
}

/// One exported entry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExportRecord {
    /// 表記.
    pub surface: String,
    /// Primary reading (always equal to `readings[0].kana`).
    pub reading: String,
    /// Exported readings, best first.
    pub readings: Vec<ExportReading>,
    /// Term kind (`TermKind` in snake_case).
    pub kind: TermKind,
    /// Layer as `kind` or `kind:scope` (e.g. `project:kotoscope`).
    pub layer: String,
    /// Importance weight in `[0, 1]`.
    pub weight: f32,
    /// Where the term came from.
    pub provenance: Vec<Provenance>,
    /// Entry comment, present only with `include_comment`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub comment: Option<String>,
}

/// One reading of an [`ExportRecord`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExportReading {
    /// Hiragana reading.
    pub kana: String,
    /// How the reading was produced.
    pub source: ReadingSource,
    /// Confidence in `[0, 1]`.
    pub confidence: f32,
}
