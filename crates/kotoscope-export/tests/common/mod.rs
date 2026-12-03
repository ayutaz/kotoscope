#![allow(dead_code)]

use kotoscope_core::{DictEntry, Layer, Provenance, Reading, ReadingSource, TermKind};
use kotoscope_export::{export, ExportFormat, ExportOptions, ExportReport};

pub fn reading(kana: &str, confidence: f32) -> Reading {
    Reading {
        kana: kana.to_string(),
        source: ReadingSource::Lexicon,
        confidence,
    }
}

pub fn entry(surface: &str, readings: &[(&str, f32)], kind: TermKind) -> DictEntry {
    DictEntry {
        surface: surface.to_string(),
        readings: readings.iter().map(|(k, c)| reading(k, *c)).collect(),
        kind,
        layer: Layer::project("demo"),
        weight: 0.5,
        provenance: Vec::new(),
        enabled: true,
        comment: None,
    }
}

pub fn simple(surface: &str, kana: &str, kind: TermKind) -> DictEntry {
    entry(surface, &[(kana, 0.9)], kind)
}

pub fn run(
    entries: &[DictEntry],
    format: ExportFormat,
    opts: &ExportOptions,
) -> (Vec<u8>, ExportReport) {
    let mut out = Vec::new();
    let report = export(entries, format, opts, &mut out).expect("export must succeed");
    (out, report)
}

/// Decodes the output of a format to text (UTF-16LE with BOM or UTF-8).
pub fn text(format: ExportFormat, bytes: &[u8]) -> String {
    match format {
        ExportFormat::MicrosoftIme | ExportFormat::Atok => {
            assert_eq!(&bytes[..2], &[0xFF, 0xFE], "UTF-16LE BOM");
            let units: Vec<u16> = bytes[2..]
                .chunks_exact(2)
                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                .collect();
            String::from_utf16(&units).expect("valid UTF-16")
        }
        _ => String::from_utf8(bytes.to_vec()).expect("valid UTF-8"),
    }
}

/// Data rows of a tab-separated IME file (comment lines removed).
pub fn data_lines(format: ExportFormat, bytes: &[u8]) -> Vec<String> {
    text(format, bytes)
        .lines()
        .map(|l| l.trim_end_matches('\r').to_string())
        .filter(|l| !l.is_empty() && !l.starts_with('#') && !l.starts_with('!'))
        .collect()
}

pub fn encode_utf16le_bom(s: &str) -> Vec<u8> {
    let mut v = vec![0xFF, 0xFE];
    for u in s.encode_utf16() {
        v.extend_from_slice(&u.to_le_bytes());
    }
    v
}

/// The fixture used by the golden tests.
pub fn fixture() -> Vec<DictEntry> {
    let mut pg = entry(
        "PostgreSQL",
        &[("ぽすとぐれすきゅーえる", 0.95), ("ぽすぐれ", 0.6)],
        TermKind::Library,
    );
    pg.comment = Some("DB製品名".to_string());
    pg.weight = 0.8;
    pg.provenance = vec![Provenance {
        source_id: "demo".to_string(),
        path: Some("Cargo.toml".to_string()),
        line: Some(3),
        extractor: "cargo_toml".to_string(),
    }];
    let mut pg_user = simple("PostgreSQL", "ぽすとぐれすきゅーえる", TermKind::Library);
    pg_user.layer = Layer::user();
    let mut disabled = simple("無効語", "むこうご", TermKind::Other);
    disabled.enabled = false;
    let mut tab_comment = simple("要件定義", "ようけんていぎ", TermKind::BusinessTerm);
    tab_comment.comment = Some("業務\t用語".to_string());
    vec![
        pg,
        simple("C++", "しーぷらすぷらす", TermKind::TechTerm),
        simple("Node.js", "のーどじぇいえす", TermKind::Library),
        entry("山田太郎", &[("やまだたろう", 1.0)], TermKind::Person),
        simple("コトスコープ社", "ことすこーぷしゃ", TermKind::Organization),
        tab_comment,
        simple("AT&T", "えーてぃーあんどてぃー", TermKind::Brand),
        simple("Code Review, v2", "こーどれびゅー", TermKind::TechTerm),
        simple("\"quoted\"", "くおーてっど", TermKind::Other),
        simple("KotoScope", "ことすこーぷ", TermKind::Project),
        simple("KotoScope Cloud", "ことすこーぷくらうど", TermKind::Product),
        disabled,
        simple("tab\tword", "たぶ", TermKind::Other),
        entry("低信頼語", &[("ていしんらいご", 0.1)], TermKind::Other),
        simple("漢字読み", "漢字", TermKind::Other),
        pg_user,
    ]
}

pub fn fixture_options() -> ExportOptions {
    ExportOptions {
        include_comment: true,
        all_readings: true,
        min_confidence: 0.3,
    }
}
