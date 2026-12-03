//! KotoScope generic formats (CSV / JSON / JSONL).

use super::{decode_utf8, split_lines, Issues};
use crate::rules::{check_generic_reading, check_surface, GENERIC_SURFACE};
use crate::schema::{
    ExportDocument, ExportReading, ExportRecord, CSV_COLUMNS, FORMAT_ID, SCHEMA_VERSION,
};
use kotoscope_core::{Layer, LayerKind, Provenance, TermKind};
use std::collections::HashSet;

type Seen = HashSet<(String, String, TermKind, String)>;

/// Parses `kind` or `kind:scope` (the `Display` form of [`Layer`]).
pub(crate) fn parse_layer(s: &str) -> Option<Layer> {
    let (kind, scope) = match s.split_once(':') {
        Some((k, scope)) => (k, Some(scope.to_string())),
        None => (s, None),
    };
    let layer = Layer {
        kind: LayerKind::parse(kind)?,
        scope,
    };
    layer.is_well_formed().then_some(layer)
}

fn check_record(rec: &ExportRecord, line: Option<usize>, seen: &mut Seen, issues: &mut Issues) {
    if let Err(reason) = check_surface(&rec.surface, GENERIC_SURFACE) {
        issues.error(line, "surface", format!("表記: {reason}"));
    }
    match rec.readings.first() {
        None => issues.error(line, "reading", "readings が空"),
        Some(first) if first.kana != rec.reading => {
            issues.error(line, "reading", "reading が readings[0].kana と一致しない")
        }
        Some(_) => {}
    }
    for r in &rec.readings {
        if let Err(reason) = check_generic_reading(&r.kana) {
            issues.error(line, "reading", format!("読み {:?}: {reason}", r.kana));
        }
        if !(0.0..=1.0).contains(&r.confidence) {
            issues.error(
                line,
                "reading",
                format!("読み {:?} の確信度が 0〜1 でない", r.kana),
            );
        }
    }
    if parse_layer(&rec.layer).is_none() {
        issues.error(line, "layer", format!("層 {:?} を解釈できない", rec.layer));
    }
    if !(0.0..=1.0).contains(&rec.weight) {
        issues.error(
            line,
            "weight",
            format!("重み {} が 0〜1 でない", rec.weight),
        );
    }
    if !seen.insert((
        rec.reading.clone(),
        rec.surface.clone(),
        rec.kind,
        rec.layer.clone(),
    )) {
        issues.warn(
            line,
            "duplicate",
            "同じ読み・表記・種類・層のレコードが前にある",
        );
    }
}

pub(super) fn inspect_json(bytes: &[u8], issues: &mut Issues) -> usize {
    let doc: ExportDocument = match serde_json::from_slice(bytes) {
        Ok(d) => d,
        Err(e) => {
            issues.error(Some(e.line()), "json", format!("JSON を解釈できない: {e}"));
            return 0;
        }
    };
    if doc.format != FORMAT_ID {
        issues.error(
            None,
            "header",
            format!("format が {FORMAT_ID:?} でない（{:?}）", doc.format),
        );
    }
    if doc.version != SCHEMA_VERSION {
        issues.error(
            None,
            "header",
            format!("version {} は未対応（{SCHEMA_VERSION} のみ）", doc.version),
        );
    }
    let mut seen = Seen::new();
    for rec in &doc.entries {
        check_record(rec, None, &mut seen, issues);
    }
    doc.entries.len()
}

pub(super) fn inspect_jsonl(bytes: &[u8], issues: &mut Issues) -> usize {
    let Some(text) = decode_utf8(bytes, issues) else {
        return 0;
    };
    let mut seen = Seen::new();
    let mut entries = 0;
    for (no, line) in split_lines(&text) {
        if line.trim().is_empty() {
            issues.warn(Some(no), "blank_line", "空行がある");
            continue;
        }
        entries += 1;
        match serde_json::from_str::<ExportRecord>(line) {
            Ok(rec) => check_record(&rec, Some(no), &mut seen, issues),
            Err(e) => issues.error(Some(no), "json", format!("JSON を解釈できない: {e}")),
        }
    }
    entries
}

fn csv_record(
    row: &csv::StringRecord,
    line: Option<usize>,
    issues: &mut Issues,
) -> Option<ExportRecord> {
    let get = |i: usize| row.get(i).unwrap_or("");
    let mut bad = |what: &str, detail: String| {
        issues.error(line, "field", format!("{what} を解釈できない: {detail}"));
    };
    let readings: Vec<ExportReading> = match serde_json::from_str(get(2)) {
        Ok(r) => r,
        Err(e) => {
            bad("readings", e.to_string());
            return None;
        }
    };
    let Some(kind) = TermKind::parse(get(3)) else {
        bad("kind", format!("{:?}", get(3)));
        return None;
    };
    let weight: f32 = match get(5).parse() {
        Ok(w) => w,
        Err(e) => {
            bad("weight", format!("{:?}: {e}", get(5)));
            return None;
        }
    };
    let provenance: Vec<Provenance> = match serde_json::from_str(get(6)) {
        Ok(p) => p,
        Err(e) => {
            bad("provenance", e.to_string());
            return None;
        }
    };
    Some(ExportRecord {
        surface: get(0).to_string(),
        reading: get(1).to_string(),
        readings,
        kind,
        layer: get(4).to_string(),
        weight,
        provenance,
        comment: Some(get(7)).filter(|c| !c.is_empty()).map(str::to_string),
    })
}

pub(super) fn inspect_csv(bytes: &[u8], issues: &mut Issues) -> usize {
    let mut reader = csv::ReaderBuilder::new()
        .has_headers(true)
        .from_reader(bytes);
    match reader.headers() {
        Ok(h) if h.iter().eq(CSV_COLUMNS.iter().copied()) => {}
        Ok(h) => {
            issues.error(
                Some(1),
                "header",
                format!(
                    "見出し行が {:?} でない（{:?}）",
                    CSV_COLUMNS.join(","),
                    h.iter().collect::<Vec<_>>().join(",")
                ),
            );
            return 0;
        }
        Err(e) => {
            issues.error(Some(1), "csv", format!("CSV を解釈できない: {e}"));
            return 0;
        }
    }
    let mut seen = Seen::new();
    let mut entries = 0;
    for result in reader.records() {
        let row = match result {
            Ok(r) => r,
            Err(e) => {
                let line = e
                    .position()
                    .map(|p| usize::try_from(p.line()).unwrap_or(usize::MAX));
                issues.error(line, "csv", format!("CSV を解釈できない: {e}"));
                continue;
            }
        };
        entries += 1;
        let line = row
            .position()
            .map(|p| usize::try_from(p.line()).unwrap_or(usize::MAX));
        if let Some(rec) = csv_record(&row, line, issues) {
            check_record(&rec, line, &mut seen, issues);
        }
    }
    entries
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layer_parsing() {
        assert_eq!(parse_layer("project:a:b"), Some(Layer::project("a:b")));
        assert_eq!(parse_layer("user"), Some(Layer::user()));
        assert_eq!(parse_layer("user:x"), None);
        assert_eq!(parse_layer("project:"), None);
        assert_eq!(parse_layer("zzz"), None);
    }

    #[test]
    fn invalid_utf8_jsonl_and_blank_lines() {
        let mut issues = Issues::default();
        assert_eq!(inspect_jsonl(b"\xff", &mut issues), 0);
        assert_eq!(issues.0[0].code, "encoding");
        let mut issues = Issues::default();
        inspect_jsonl(b"\n", &mut issues);
        assert_eq!(issues.0[0].code, "blank_line");
    }
}
