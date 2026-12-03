//! Dictionary exporters for existing IMEs (Mozc / Google 日本語入力, Microsoft IME,
//! macOS, ATOK) and KotoScope's own generic formats (CSV / JSON / JSONL).
//!
//! The specification of every IME format lives in
//! `docs/research/ime-dictionary-formats.md`; the crate README summarizes the
//! rules that are enforced here. All functions write to a caller-provided
//! [`std::io::Write`] and never open files themselves.
//!
//! ```
//! use kotoscope_core::{DictEntry, Layer, Reading, ReadingSource, TermKind};
//! use kotoscope_export::{export, validate, ExportFormat, ExportOptions};
//!
//! let reading = Reading::new("ぽすとぐれすきゅーえる", ReadingSource::Lexicon, 0.9)?;
//! let entry = DictEntry::new("PostgreSQL", vec![reading], TermKind::Library, Layer::project("demo"))?;
//!
//! let mut out = Vec::new();
//! let report = export(&[entry], ExportFormat::Mozc, &ExportOptions::default(), &mut out)?;
//! assert_eq!(report.written, 1);
//! assert!(String::from_utf8_lossy(&out).ends_with("ぽすとぐれすきゅーえる\tPostgreSQL\t固有名詞\n"));
//!
//! // The same checks CI runs on exported files.
//! assert_eq!(validate(ExportFormat::Mozc, &out)?.entries, 1);
//! # Ok::<(), kotoscope_core::KotoError>(())
//! ```

#![warn(missing_docs)]

mod export;
mod format;
mod pos;
mod report;
mod rules;
pub mod schema;
mod validate;

pub use format::ExportFormat;
pub use pos::{accepted_pos, pos_for};
pub use report::{ExportReport, Field, LengthUnit, SkipReason, SkippedEntry};
pub use validate::{
    guess_ime_type, inspect, validate, MozcImeType, Severity, ValidationIssue, ValidationReport,
};

use kotoscope_core::{DictEntry, Result};
use std::io::Write;

/// Options controlling [`export`].
#[derive(Debug, Clone, PartialEq)]
pub struct ExportOptions {
    /// Put a comment (the entry comment plus the KotoScope layer and kind) in the
    /// comment column of formats that have one.
    pub include_comment: bool,
    /// Also write the second and later readings of an entry (as separate rows in
    /// IME formats, inside `readings` in the generic formats).
    pub all_readings: bool,
    /// Readings whose confidence is below this value are not written.
    pub min_confidence: f32,
}

impl Default for ExportOptions {
    fn default() -> Self {
        Self {
            include_comment: false,
            all_readings: false,
            min_confidence: 0.0,
        }
    }
}

/// Writes `entries` to `w` in `format`.
///
/// Disabled entries are never written (they are counted in
/// [`ExportReport::disabled`]). Rows that would break the target IME (control
/// characters, over-long fields, readings the IME cannot type, duplicates, ...)
/// are not written and are listed in [`ExportReport::skipped`] with the reason.
/// The output is deterministic: rows are sorted by reading, then surface.
pub fn export(
    entries: &[DictEntry],
    format: ExportFormat,
    opts: &ExportOptions,
    w: &mut dyn Write,
) -> Result<ExportReport> {
    export::export(entries, format, opts, w)
}
