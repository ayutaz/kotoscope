//! Golden tests: the whole output of every format for a fixed fixture.

mod common;

use common::*;
use kotoscope_export::{validate, ExportFormat, ExportOptions, ExportReport};

/// Renders bytes + report so that encodings and line endings are visible in the snapshot.
fn render(format: ExportFormat, bytes: &[u8], report: &ExportReport) -> String {
    let encoding = match bytes {
        [0xFF, 0xFE, ..] => "UTF-16LE with BOM (FF FE)",
        [0xEF, 0xBB, 0xBF, ..] => "UTF-8 with BOM",
        _ => "UTF-8 without BOM",
    };
    let body = text(format, bytes).replace("\r\n", "␍\n");
    let mut out = format!("format: {format}\nencoding: {encoding}\n--- file (␍ = CR) ---\n{body}");
    out.push_str("--- report ---\n");
    out.push_str(&format!(
        "written: {}\ndisabled: {}\n",
        report.written, report.disabled
    ));
    for s in &report.skipped {
        out.push_str(&format!(
            "skipped: {:?} {:?}: {}\n",
            s.surface, s.reading, s.reason
        ));
    }
    out
}

fn golden(format: ExportFormat, opts: &ExportOptions) -> String {
    let (bytes, report) = run(&fixture(), format, opts);
    let v = validate(format, &bytes)
        .unwrap_or_else(|e| panic!("{format}: own output must validate: {e}"));
    assert_eq!(v.entries, report.written, "{format}");
    render(format, &bytes, &report)
}

#[test]
fn golden_mozc() {
    insta::assert_snapshot!(golden(ExportFormat::Mozc, &fixture_options()));
}

#[test]
fn golden_mozc_default_options() {
    insta::assert_snapshot!(golden(ExportFormat::Mozc, &ExportOptions::default()));
}

#[test]
fn golden_google() {
    insta::assert_snapshot!(golden(
        ExportFormat::GoogleJapaneseInput,
        &fixture_options()
    ));
}

#[test]
fn golden_microsoft_ime() {
    insta::assert_snapshot!(golden(ExportFormat::MicrosoftIme, &fixture_options()));
}

#[test]
fn golden_macos_plist() {
    insta::assert_snapshot!(golden(
        ExportFormat::MacosUserDictionaryPlist,
        &fixture_options()
    ));
}

#[test]
fn golden_macos_text() {
    insta::assert_snapshot!(golden(
        ExportFormat::MacosTextDictionary,
        &fixture_options()
    ));
}

#[test]
fn golden_atok() {
    insta::assert_snapshot!(golden(ExportFormat::Atok, &fixture_options()));
}

#[test]
fn golden_csv() {
    insta::assert_snapshot!(golden(ExportFormat::Csv, &fixture_options()));
}

#[test]
fn golden_json() {
    insta::assert_snapshot!(golden(ExportFormat::Json, &fixture_options()));
}

#[test]
fn golden_jsonl() {
    insta::assert_snapshot!(golden(ExportFormat::Jsonl, &fixture_options()));
}
