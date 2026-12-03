//! The exporter: turns dictionary entries into rows / records and writes them.

use crate::rules::{
    check_confidence, check_generic_reading, check_ime_reading, check_surface, ime_rules,
    macos_quote, sanitize, ImeRules, Limit, GENERIC_SURFACE,
};
use crate::schema::{
    ExportDocument, ExportReading, ExportRecord, CSV_COLUMNS, FORMAT_ID, SCHEMA_VERSION,
};
use crate::{pos_for, ExportFormat, ExportOptions, ExportReport, Field, SkipReason, SkippedEntry};
use kotoscope_core::{DictEntry, ErrorCode, KotoError, Result};
use std::io::Write;

/// Header comment lines of the tab-separated formats.
pub(crate) const MOZC_HEADER: &[&str] = &[
    "# KotoScope export (Mozc)",
    "# 列: 読み, 単語, 品詞, コメント（タブ区切り、UTF-8）",
];
pub(crate) const GOOGLE_HEADER: &[&str] = &[
    "# KotoScope export (Google日本語入力)",
    "# 列: 読み, 単語, 品詞, コメント（タブ区切り、UTF-8）",
];
pub(crate) const MSIME_HEADER: &[&str] = &[
    "!Microsoft IME Dictionary Tool",
    "!Version:",
    "!Format:WORDLIST",
    "!User Dictionary Name: KotoScope",
    "",
];
pub(crate) const ATOK_HEADER: &[&str] = &["!!ATOK_TANGO_TEXT_HEADER_1", "!!KotoScope export"];

const PLIST_PROLOGUE: &str = concat!(
    "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n",
    "<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" ",
    "\"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n",
    "<plist version=\"1.0\">\n",
);

pub(crate) fn export(
    entries: &[DictEntry],
    format: ExportFormat,
    opts: &ExportOptions,
    w: &mut dyn Write,
) -> Result<ExportReport> {
    let mut report = ExportReport::default();
    match ime_rules(format) {
        Some(rules) => {
            let rows = ime_rows(entries, format, &rules, opts, &mut report);
            let rows = finish_rows(rows, format, rules.max_entries, &mut report);
            write_ime(format, &rows, w)?;
            report.written = rows.len();
        }
        None => {
            let records = generic_records(entries, opts, &mut report)?;
            write_generic(format, &records, w)?;
            report.written = records.len();
        }
    }
    Ok(report)
}

fn skip(report: &mut ExportReport, surface: &str, reading: &str, reason: SkipReason) {
    report.skipped.push(SkippedEntry {
        surface: surface.to_string(),
        reading: reading.to_string(),
        reason,
    });
}

fn primary_kana(e: &DictEntry) -> &str {
    e.readings.first().map(|r| r.kana.as_str()).unwrap_or("")
}

/// One line of an IME file. Field order = sort order (reading, then surface).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Row {
    pub reading: String,
    pub surface: String,
    pub pos: &'static str,
    pub comment: Option<String>,
}

/// `<entry comment> / KotoScope <layer> <kind>`, with control characters removed.
fn build_comment(e: &DictEntry) -> String {
    let mut parts = Vec::new();
    if let Some(c) = e.comment.as_deref().map(sanitize).filter(|c| !c.is_empty()) {
        parts.push(c);
    }
    parts.push(sanitize(&format!(
        "KotoScope {} {}",
        sanitize(&e.layer.to_string()),
        e.kind.as_str()
    )));
    parts.join(" / ")
}

fn ime_rows(
    entries: &[DictEntry],
    format: ExportFormat,
    rules: &ImeRules,
    opts: &ExportOptions,
    report: &mut ExportReport,
) -> Vec<Row> {
    let mut rows = Vec::new();
    for e in entries {
        if !e.enabled {
            report.disabled += 1;
            continue;
        }
        if let Err(reason) = check_surface(&e.surface, rules.surface) {
            skip(report, &e.surface, primary_kana(e), reason);
            continue;
        }
        if e.readings.is_empty() {
            let reason = SkipReason::Empty {
                field: Field::Reading,
            };
            skip(report, &e.surface, "", reason);
            continue;
        }
        let comment = (opts.include_comment && rules.has_comment).then(|| {
            let c = build_comment(e);
            match rules.comment {
                Some(limit) => limit.truncate(&c).trim_end().to_string(),
                None => c,
            }
        });
        let take = if opts.all_readings {
            e.readings.len()
        } else {
            1
        };
        for r in e.readings.iter().take(take) {
            let checked = check_confidence(r.confidence, opts.min_confidence)
                .and_then(|()| check_ime_reading(&r.kana, rules));
            if let Err(reason) = checked {
                skip(report, &e.surface, &r.kana, reason);
                continue;
            }
            let mut row = Row {
                reading: r.kana.clone(),
                surface: e.surface.clone(),
                pos: pos_for(e.kind, format),
                comment: comment.clone().filter(|c| !c.is_empty()),
            };
            if let Some(max) = rules.line_chars {
                if let Err(reason) = fit_macos_line(&mut row, max) {
                    skip(report, &e.surface, &r.kana, reason);
                    continue;
                }
            }
            rows.push(row);
        }
    }
    rows
}

/// Drops the memo when the line is too long; fails if it is still too long.
fn fit_macos_line(row: &mut Row, max: usize) -> std::result::Result<(), SkipReason> {
    if macos_line(row).chars().count() > max {
        row.comment = None;
    }
    let actual = macos_line(row).chars().count();
    if actual > max {
        return Err(SkipReason::TooLong {
            field: Field::Line,
            limit: max,
            actual,
            unit: Limit::Chars(max).unit(),
        });
    }
    Ok(())
}

pub(crate) fn macos_line(row: &Row) -> String {
    let mut line = format!(
        "{},{},{}",
        macos_quote(&row.reading),
        macos_quote(&row.surface),
        row.pos
    );
    if let Some(c) = &row.comment {
        line.push_str(",,");
        line.push_str(&macos_quote(c));
    }
    line
}

/// Sorts, removes duplicates and applies the entry limit.
fn finish_rows(
    mut rows: Vec<Row>,
    format: ExportFormat,
    max_entries: Option<usize>,
    report: &mut ExportReport,
) -> Vec<Row> {
    rows.sort();
    let same = |a: &Row, b: &Row| {
        a.reading == b.reading
            && a.surface == b.surface
            && (format == ExportFormat::MacosUserDictionaryPlist || a.pos == b.pos)
    };
    let mut kept: Vec<Row> = Vec::with_capacity(rows.len());
    for row in rows {
        match kept.last() {
            Some(prev) if same(prev, &row) => {
                skip(report, &row.surface, &row.reading, SkipReason::Duplicate)
            }
            _ => kept.push(row),
        }
    }
    if let Some(limit) = max_entries {
        apply_limit(&mut kept, limit, report);
    }
    kept
}

fn apply_limit(rows: &mut Vec<Row>, limit: usize, report: &mut ExportReport) {
    if rows.len() > limit {
        for row in rows.drain(limit..) {
            skip(
                report,
                &row.surface,
                &row.reading,
                SkipReason::TooManyEntries { limit },
            );
        }
    }
}

/// Writes text lines in UTF-8 or UTF-16LE with the given newline.
struct LineWriter<'a> {
    w: &'a mut dyn Write,
    utf16: bool,
    newline: &'static str,
}

impl<'a> LineWriter<'a> {
    fn new(w: &'a mut dyn Write, utf16: bool, newline: &'static str) -> Result<Self> {
        if utf16 {
            w.write_all(&[0xFF, 0xFE])?;
        }
        Ok(Self { w, utf16, newline })
    }

    fn line(&mut self, s: &str) -> Result<()> {
        let mut text = String::with_capacity(s.len() + 2);
        text.push_str(s);
        text.push_str(self.newline);
        if self.utf16 {
            let bytes: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
            self.w.write_all(&bytes)?;
        } else {
            self.w.write_all(text.as_bytes())?;
        }
        Ok(())
    }
}

fn write_ime(format: ExportFormat, rows: &[Row], w: &mut dyn Write) -> Result<()> {
    let (header, utf16, newline): (&[&str], bool, &str) = match format {
        ExportFormat::Mozc => (MOZC_HEADER, false, "\n"),
        ExportFormat::GoogleJapaneseInput => (GOOGLE_HEADER, false, "\n"),
        ExportFormat::MicrosoftIme => (MSIME_HEADER, true, "\r\n"),
        ExportFormat::Atok => (ATOK_HEADER, true, "\r\n"),
        ExportFormat::MacosTextDictionary => {
            let mut lw = LineWriter::new(w, false, "\n")?;
            for row in rows {
                lw.line(&macos_line(row))?;
            }
            return Ok(());
        }
        ExportFormat::MacosUserDictionaryPlist => return write_plist(rows, w),
        ExportFormat::Csv | ExportFormat::Json | ExportFormat::Jsonl => {
            return Err(KotoError::internal(format!(
                "{format} is not an IME format"
            )))
        }
    };
    let mut lw = LineWriter::new(w, utf16, newline)?;
    for h in header {
        lw.line(h)?;
    }
    for row in rows {
        let mut line = format!("{}\t{}\t{}", row.reading, row.surface, row.pos);
        if let Some(c) = &row.comment {
            line.push('\t');
            line.push_str(c);
        }
        lw.line(&line)?;
    }
    Ok(())
}

fn xml_err(e: quick_xml::Error) -> KotoError {
    KotoError::new(ErrorCode::Io, format!("failed to write plist: {e}")).with_source(e)
}

fn write_plist(rows: &[Row], w: &mut dyn Write) -> Result<()> {
    use quick_xml::escape::partial_escape;
    use quick_xml::events::{BytesEnd, BytesStart, BytesText, Event};
    // Same layout as macOS's own export: <array> is not indented under <plist>.
    w.write_all(PLIST_PROLOGUE.as_bytes())?;
    let mut xw = quick_xml::Writer::new_with_indent(&mut *w, b'\t', 1);
    let mut ev = |e: Event<'_>| xw.write_event(e).map_err(xml_err);
    ev(Event::Start(BytesStart::new("array")))?;
    for row in rows {
        ev(Event::Start(BytesStart::new("dict")))?;
        for (key, value) in [("phrase", &row.surface), ("shortcut", &row.reading)] {
            ev(Event::Start(BytesStart::new("key")))?;
            ev(Event::Text(BytesText::from_escaped(key)))?;
            ev(Event::End(BytesEnd::new("key")))?;
            ev(Event::Start(BytesStart::new("string")))?;
            // Escape only `&`, `<` and `>` like Apple's plist writer.
            ev(Event::Text(BytesText::from_escaped(partial_escape(
                value.as_str(),
            ))))?;
            ev(Event::End(BytesEnd::new("string")))?;
        }
        ev(Event::End(BytesEnd::new("dict")))?;
    }
    ev(Event::End(BytesEnd::new("array")))?;
    w.write_all(b"\n</plist>\n")?;
    Ok(())
}

/// A generic record with its sort key and serialized form.
struct Prepared {
    key: (String, String, &'static str, String),
    json: String,
    record: ExportRecord,
}

fn generic_records(
    entries: &[DictEntry],
    opts: &ExportOptions,
    report: &mut ExportReport,
) -> Result<Vec<ExportRecord>> {
    let mut prepared = Vec::new();
    for e in entries {
        if !e.enabled {
            report.disabled += 1;
            continue;
        }
        let primary = primary_kana(e);
        let entry_check = check_surface(&e.surface, GENERIC_SURFACE)
            .and_then(|()| check_weight(e.weight))
            .and_then(|()| {
                if e.layer.is_well_formed() {
                    Ok(())
                } else {
                    Err(SkipReason::InvalidLayer)
                }
            });
        if let Err(reason) = entry_check {
            skip(report, &e.surface, primary, reason);
            continue;
        }
        let take = if opts.all_readings {
            e.readings.len()
        } else {
            1
        };
        let mut readings = Vec::new();
        let mut primary_failed = None;
        for (i, r) in e.readings.iter().take(take).enumerate() {
            let checked = check_confidence(r.confidence, opts.min_confidence)
                .and_then(|()| check_generic_reading(&r.kana));
            match checked {
                Ok(()) => readings.push(ExportReading {
                    kana: r.kana.clone(),
                    source: r.source,
                    confidence: r.confidence,
                }),
                Err(reason) if i == 0 => {
                    primary_failed = Some(reason);
                    break;
                }
                Err(reason) => skip(report, &e.surface, &r.kana, reason),
            }
        }
        if e.readings.is_empty() {
            primary_failed = Some(SkipReason::Empty {
                field: Field::Reading,
            });
        }
        if let Some(reason) = primary_failed {
            skip(report, &e.surface, primary, reason);
            continue;
        }
        let record = ExportRecord {
            surface: e.surface.clone(),
            reading: primary.to_string(),
            readings,
            kind: e.kind,
            layer: e.layer.to_string(),
            weight: e.weight,
            provenance: e.provenance.clone(),
            comment: if opts.include_comment {
                e.comment.clone()
            } else {
                None
            },
        };
        let json = serde_json::to_string(&record).map_err(json_err)?;
        prepared.push(Prepared {
            key: (
                record.reading.clone(),
                record.surface.clone(),
                record.kind.as_str(),
                record.layer.clone(),
            ),
            json,
            record,
        });
    }
    prepared.sort_by(|a, b| a.key.cmp(&b.key).then_with(|| a.json.cmp(&b.json)));
    let mut kept: Vec<Prepared> = Vec::with_capacity(prepared.len());
    for p in prepared {
        match kept.last() {
            Some(prev) if prev.key == p.key => skip(
                report,
                &p.record.surface,
                &p.record.reading,
                SkipReason::Duplicate,
            ),
            _ => kept.push(p),
        }
    }
    Ok(kept.into_iter().map(|p| p.record).collect())
}

fn check_weight(weight: f32) -> std::result::Result<(), SkipReason> {
    if (0.0..=1.0).contains(&weight) {
        Ok(())
    } else {
        Err(SkipReason::InvalidWeight)
    }
}

fn json_err(e: serde_json::Error) -> KotoError {
    KotoError::new(ErrorCode::Io, format!("failed to write JSON: {e}")).with_source(e)
}

fn csv_err(e: csv::Error) -> KotoError {
    KotoError::new(ErrorCode::Io, format!("failed to write CSV: {e}")).with_source(e)
}

fn write_generic(format: ExportFormat, records: &[ExportRecord], w: &mut dyn Write) -> Result<()> {
    match format {
        ExportFormat::Json => {
            let doc = ExportDocument {
                format: FORMAT_ID.to_string(),
                version: SCHEMA_VERSION,
                entries: records.to_vec(),
            };
            serde_json::to_writer_pretty(&mut *w, &doc).map_err(json_err)?;
            w.write_all(b"\n")?;
        }
        ExportFormat::Jsonl => {
            for r in records {
                serde_json::to_writer(&mut *w, r).map_err(json_err)?;
                w.write_all(b"\n")?;
            }
        }
        ExportFormat::Csv => {
            let mut cw = csv::WriterBuilder::new()
                .terminator(csv::Terminator::CRLF)
                .from_writer(&mut *w);
            cw.write_record(CSV_COLUMNS).map_err(csv_err)?;
            for r in records {
                let readings = serde_json::to_string(&r.readings).map_err(json_err)?;
                let provenance = serde_json::to_string(&r.provenance).map_err(json_err)?;
                let weight = r.weight.to_string();
                cw.write_record([
                    r.surface.as_str(),
                    r.reading.as_str(),
                    readings.as_str(),
                    r.kind.as_str(),
                    r.layer.as_str(),
                    weight.as_str(),
                    provenance.as_str(),
                    r.comment.as_deref().unwrap_or(""),
                ])
                .map_err(csv_err)?;
            }
            cw.flush()?;
        }
        _ => {
            return Err(KotoError::internal(format!(
                "{format} is not a generic format"
            )))
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(r: &str) -> Row {
        Row {
            reading: r.to_string(),
            surface: "S".to_string(),
            pos: "名詞",
            comment: None,
        }
    }

    #[test]
    fn entry_limit_skips_overflow_rows() {
        let mut rows = vec![row("あ"), row("い"), row("う")];
        let mut report = ExportReport::default();
        apply_limit(&mut rows, 2, &mut report);
        assert_eq!(rows.len(), 2);
        assert_eq!(report.skipped.len(), 1);
        assert_eq!(report.skipped[0].reading, "う");
        assert_eq!(
            report.skipped[0].reason,
            SkipReason::TooManyEntries { limit: 2 }
        );
    }

    #[test]
    fn writers_reject_mismatched_formats() {
        let mut out = Vec::new();
        assert!(write_ime(ExportFormat::Csv, &[], &mut out).is_err());
        assert!(write_generic(ExportFormat::Mozc, &[], &mut out).is_err());
    }
}
