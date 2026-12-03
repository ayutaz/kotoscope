//! Native KotoScope JSONL import / export.
//!
//! Line 1 is the header `{"format":"kotoscope-dictionary","version":1}`; every following
//! non-blank line is one serialized [`DictEntry`] (layer and provenance included).

use super::codec::now_ms;
use super::entries::{bump_version, clean_entry, insert_entry, load_one, replace_entry};
use super::{db_err, Store};
use crate::model::{ImportReport, LineRejection, Origin};
use kotoscope_core::{DictEntry, KotoError, Layer, Result};
use rusqlite::TransactionBehavior;
use serde::{Deserialize, Serialize};
use std::io::{BufRead, Write};

/// Value of the header's `format` field.
pub const JSONL_FORMAT: &str = "kotoscope-dictionary";
/// Highest header `version` this build reads and the one it writes.
pub const JSONL_VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
struct Header {
    format: String,
    version: u32,
}

/// Read one line as UTF-8 without its line terminator. `Ok(None)` at end of input.
fn next_line(
    r: &mut dyn BufRead,
    buf: &mut Vec<u8>,
) -> Result<Option<std::result::Result<String, String>>> {
    buf.clear();
    if r.read_until(b'\n', buf)? == 0 {
        return Ok(None);
    }
    while matches!(buf.last(), Some(b'\n' | b'\r')) {
        buf.pop();
    }
    Ok(Some(
        String::from_utf8(std::mem::take(buf)).map_err(|_| "line is not valid UTF-8".to_string()),
    ))
}

fn parse_header(line: Option<std::result::Result<String, String>>) -> Result<()> {
    let line = line
        .ok_or_else(|| KotoError::parse("empty input: missing KotoScope JSONL header"))?
        .map_err(KotoError::parse)?;
    let line = line.trim_start_matches('\u{FEFF}');
    let header: Header = serde_json::from_str(line).map_err(|e| {
        KotoError::parse(format!("invalid KotoScope JSONL header: {e}")).with_source(e)
    })?;
    if header.format != JSONL_FORMAT {
        return Err(KotoError::parse(format!(
            "unexpected format {:?} (expected {JSONL_FORMAT:?})",
            header.format
        )));
    }
    if header.version > JSONL_VERSION {
        return Err(KotoError::unsupported(format!(
            "KotoScope JSONL version {} is newer than supported version {JSONL_VERSION}",
            header.version
        )));
    }
    Ok(())
}

impl Store {
    /// Write the entries of `layers` (including disabled ones, so rejections survive a
    /// backup) as KotoScope JSONL. Returns the number of entries written.
    ///
    /// # Errors
    /// `io` if writing fails; `storage` on database failure.
    pub fn export_jsonl(&self, layers: &[Layer], w: &mut dyn Write) -> Result<usize> {
        let entries = self.entries_for_layers(layers)?;
        let header = Header {
            format: JSONL_FORMAT.to_string(),
            version: JSONL_VERSION,
        };
        let mut line = serde_json::to_string(&header)
            .map_err(|e| KotoError::internal("serialize JSONL header").with_source(e))?;
        line.push('\n');
        w.write_all(line.as_bytes())?;
        for e in &entries {
            let mut line = serde_json::to_string(e).map_err(|err| {
                KotoError::internal("serialize dictionary entry").with_source(err)
            })?;
            line.push('\n');
            w.write_all(line.as_bytes())?;
        }
        w.flush()?;
        Ok(entries.len())
    }

    /// Import KotoScope JSONL. Valid lines are upserted with origin `imported` into their
    /// own layer, or into `target` when given. Invalid lines (bad JSON, invalid reading,
    /// malformed layer, ...) are skipped and reported with their 1-based line number.
    /// Entries the user owns (added, corrected or disabled) are not overwritten and are
    /// counted as `skipped`. With `dry_run`, the import runs in a transaction that is
    /// rolled back, so the report is exact but nothing is written.
    ///
    /// # Errors
    /// `parse` for a missing or invalid header, `unsupported` for a newer format version,
    /// `invalid_input` for a malformed `target`, `io` if reading fails, `storage` on
    /// database failure (nothing is written in that case).
    pub fn import_jsonl(
        &self,
        r: &mut dyn BufRead,
        target: Option<&Layer>,
        dry_run: bool,
    ) -> Result<ImportReport> {
        if let Some(t) = target.filter(|t| !t.is_well_formed()) {
            return Err(KotoError::invalid_input(format!(
                "malformed target layer {t}"
            )));
        }
        let mut buf = Vec::new();
        parse_header(next_line(r, &mut buf)?)?;

        let mut conn = self.lock()?;
        let tx = conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(db_err("begin import transaction"))?;
        let mut report = ImportReport {
            dry_run,
            ..ImportReport::default()
        };
        let mut touched: Vec<Layer> = Vec::new();
        let now = now_ms();
        let mut line_no = 1;
        while let Some(line) = next_line(r, &mut buf)? {
            line_no += 1;
            let parsed = line.and_then(|text| {
                if text.trim().is_empty() {
                    return Ok(None);
                }
                let mut e: DictEntry =
                    serde_json::from_str(&text).map_err(|e| format!("invalid entry: {e}"))?;
                if let Some(t) = target {
                    e.layer = t.clone();
                }
                clean_entry(&e).map(Some)
            });
            let entry = match parsed {
                Ok(Some(e)) => e,
                Ok(None) => continue,
                Err(reason) => {
                    report.rejected.push(LineRejection {
                        line: line_no,
                        reason,
                    });
                    continue;
                }
            };
            match load_one(&tx, &entry.layer, &entry.surface)? {
                None => {
                    insert_entry(&tx, &entry, Origin::Imported, now)?;
                    report.added += 1;
                }
                Some(old) if old.is_user_owned() => {
                    report.skipped += 1;
                    continue;
                }
                Some(old) if old.entry == entry => {
                    report.unchanged += 1;
                    continue;
                }
                Some(old) => {
                    replace_entry(&tx, old.id, &entry, Origin::Imported, false, now)?;
                    report.updated += 1;
                }
            }
            if !touched.contains(&entry.layer) {
                touched.push(entry.layer);
            }
        }
        for layer in &touched {
            bump_version(&tx, layer, now)?;
        }
        if dry_run {
            tx.rollback().map_err(db_err("roll back dry-run import"))?;
        } else {
            tx.commit().map_err(db_err("commit import"))?;
        }
        Ok(report)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn invalid_utf8_line_is_rejected_not_fatal() {
        let store = Store::open_in_memory().unwrap();
        let mut input = format!("{{\"format\":\"{JSONL_FORMAT}\",\"version\":1}}\r\n").into_bytes();
        input.extend_from_slice(&[0xff, 0xfe, b'\n']);
        let r = store
            .import_jsonl(&mut Cursor::new(input), None, false)
            .unwrap();
        assert_eq!(r.rejected.len(), 1);
        assert_eq!(r.rejected[0].line, 2);
    }

    #[test]
    fn header_with_bom_and_crlf_is_accepted() {
        let store = Store::open_in_memory().unwrap();
        let input = format!("\u{FEFF}{{\"format\":\"{JSONL_FORMAT}\",\"version\":1}}\r\n");
        let r = store
            .import_jsonl(&mut Cursor::new(input), None, false)
            .unwrap();
        assert_eq!(r, ImportReport::default());
    }

    #[test]
    fn non_utf8_header_is_a_parse_error() {
        let store = Store::open_in_memory().unwrap();
        let err = store
            .import_jsonl(&mut Cursor::new(vec![0xffu8, b'\n']), None, false)
            .unwrap_err();
        assert_eq!(err.code, kotoscope_core::ErrorCode::Parse);
    }
}
