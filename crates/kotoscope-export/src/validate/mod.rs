//! Validation of exported files against each format's import rules.
//!
//! The Mozc / Google rules re-implement Mozc's importer (`GuessIMEType`, the
//! part-of-speech table, `ValidateEntry` limits) and the GUI reading rule. The
//! other IME formats are checked against the documented rules plus KotoScope's
//! safe-side policy where the vendor rules are unconfirmed (see the README).

mod generic;
mod macos;
mod tab;

use crate::rules::{
    is_forbidden_control, is_safe_reading_char, Limit, ATOK_RULES, MOZC_RULES, MSIME_RULES,
};
use crate::ExportFormat;
use kotoscope_core::{KotoError, Result};

/// IME type as guessed by Mozc's importer (`GuessIMEType`) from the first line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MozcImeType {
    /// Mozc / Google 日本語入力 text.
    Mozc,
    /// Microsoft IME text.
    MsIme,
    /// ATOK word file.
    Atok,
    /// Kotoeri CSV.
    Kotoeri,
    /// Gboard dictionary (third column is a locale, not a part of speech).
    Gboard,
    /// Not recognized (`IMPORT_NOT_SUPPORTED`).
    NotSupported,
}

/// Re-implementation of Mozc's `GuessIMEType` (looks only at the first line).
///
/// Order of the checks (Mozc `user_dictionary_importer.cc`):
/// `!microsoft ime` → MS-IME; `!!dicut<N>` with N ≥ 11 → ATOK (else unsupported);
/// `!!atok_tango_text_header` → ATOK; quoted line without TAB → Kotoeri;
/// `# gboard dictionary version:1` → Gboard; `#` prefix or a TAB → Mozc.
pub fn guess_ime_type(first_line: &str) -> MozcImeType {
    let lower = first_line.to_ascii_lowercase();
    if lower.starts_with("!microsoft ime") {
        return MozcImeType::MsIme;
    }
    if let Some(version) = lower.strip_prefix("!!dicut").filter(|v| !v.is_empty()) {
        return match version.parse::<i64>() {
            Ok(v) if v >= 11 => MozcImeType::Atok,
            _ => MozcImeType::NotSupported,
        };
    }
    if lower.starts_with("!!atok_tango_text_header") {
        return MozcImeType::Atok;
    }
    if first_line.len() >= 2
        && first_line.starts_with('"')
        && first_line.ends_with('"')
        && !first_line.contains('\t')
    {
        return MozcImeType::Kotoeri;
    }
    if lower.starts_with("# gboard dictionary version:1") {
        return MozcImeType::Gboard;
    }
    if first_line.starts_with('#') || first_line.contains('\t') {
        return MozcImeType::Mozc;
    }
    MozcImeType::NotSupported
}

/// Severity of a [`ValidationIssue`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Severity {
    /// The file would fail to import or would lose rows.
    Error,
    /// The file imports, but something is suspicious.
    Warning,
}

/// One problem found by [`inspect`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationIssue {
    /// 1-based line number, when the problem belongs to a line.
    pub line: Option<usize>,
    /// Error or warning.
    pub severity: Severity,
    /// Stable machine-readable code (e.g. `"pos"`, `"length"`, `"header"`).
    pub code: &'static str,
    /// Human-readable explanation (Japanese).
    pub message: String,
}

/// Result of validating a file.
#[derive(Debug, Clone, PartialEq)]
pub struct ValidationReport {
    /// The format the file was checked against.
    pub format: ExportFormat,
    /// Number of data rows / records found.
    pub entries: usize,
    /// Every problem found, in file order.
    pub issues: Vec<ValidationIssue>,
}

impl ValidationReport {
    /// `true` when there is no [`Severity::Error`] issue.
    pub fn is_valid(&self) -> bool {
        !self.issues.iter().any(|i| i.severity == Severity::Error)
    }

    /// Error issues only.
    pub fn errors(&self) -> impl Iterator<Item = &ValidationIssue> {
        self.issues.iter().filter(|i| i.severity == Severity::Error)
    }

    /// Codes of all issues (handy in tests and CI output).
    pub fn codes(&self) -> Vec<&'static str> {
        self.issues.iter().map(|i| i.code).collect()
    }
}

/// Checks `bytes` against `format`'s rules and returns every issue found.
pub fn inspect(format: ExportFormat, bytes: &[u8]) -> ValidationReport {
    let mut issues = Issues::default();
    let entries = match format {
        ExportFormat::Mozc | ExportFormat::GoogleJapaneseInput => {
            tab::inspect(format, MOZC_RULES, bytes, &mut issues)
        }
        ExportFormat::MicrosoftIme => tab::inspect(format, MSIME_RULES, bytes, &mut issues),
        ExportFormat::Atok => tab::inspect(format, ATOK_RULES, bytes, &mut issues),
        ExportFormat::MacosTextDictionary => macos::inspect_text(bytes, &mut issues),
        ExportFormat::MacosUserDictionaryPlist => macos::inspect_plist(bytes, &mut issues),
        ExportFormat::Csv => generic::inspect_csv(bytes, &mut issues),
        ExportFormat::Json => generic::inspect_json(bytes, &mut issues),
        ExportFormat::Jsonl => generic::inspect_jsonl(bytes, &mut issues),
    };
    ValidationReport {
        format,
        entries,
        issues: issues.0,
    }
}

/// Like [`inspect`], but fails with [`kotoscope_core::ErrorCode::Parse`] when the
/// file has at least one error. Warnings are kept in the returned report.
pub fn validate(format: ExportFormat, bytes: &[u8]) -> Result<ValidationReport> {
    const SHOWN: usize = 10;
    let report = inspect(format, bytes);
    if report.is_valid() {
        return Ok(report);
    }
    let errors: Vec<&ValidationIssue> = report.errors().collect();
    let mut shown: Vec<String> = errors.iter().take(SHOWN).map(|i| i.to_string()).collect();
    if errors.len() > SHOWN {
        shown.push(format!("ほか {} 件", errors.len() - SHOWN));
    }
    Err(KotoError::parse(format!(
        "{format} 形式の検証で {} 件のエラー: {}",
        errors.len(),
        shown.join("; ")
    )))
}

impl std::fmt::Display for ValidationIssue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.line {
            Some(line) => write!(f, "{line} 行目 [{}] {}", self.code, self.message),
            None => write!(f, "[{}] {}", self.code, self.message),
        }
    }
}

/// Collects issues.
#[derive(Default)]
pub(crate) struct Issues(Vec<ValidationIssue>);

impl Issues {
    pub(crate) fn error(
        &mut self,
        line: Option<usize>,
        code: &'static str,
        message: impl Into<String>,
    ) {
        self.push(line, Severity::Error, code, message);
    }

    pub(crate) fn warn(
        &mut self,
        line: Option<usize>,
        code: &'static str,
        message: impl Into<String>,
    ) {
        self.push(line, Severity::Warning, code, message);
    }

    fn push(
        &mut self,
        line: Option<usize>,
        severity: Severity,
        code: &'static str,
        message: impl Into<String>,
    ) {
        self.0.push(ValidationIssue {
            line,
            severity,
            code,
            message: message.into(),
        });
    }
}

/// Splits on CRLF, LF or a lone CR (like Mozc). Returns 1-based line numbers.
/// A trailing newline does not produce an empty last line.
pub(crate) fn split_lines(text: &str) -> Vec<(usize, &str)> {
    let bytes = text.as_bytes();
    let mut lines = Vec::new();
    let (mut start, mut i) = (0, 0);
    while i < bytes.len() {
        match bytes[i] {
            b'\r' | b'\n' => {
                lines.push((lines.len() + 1, &text[start..i]));
                i += if bytes[i] == b'\r' && bytes.get(i + 1) == Some(&b'\n') {
                    2
                } else {
                    1
                };
                start = i;
            }
            _ => i += 1,
        }
    }
    if start < bytes.len() {
        lines.push((lines.len() + 1, &text[start..]));
    }
    lines
}

/// Decodes UTF-16 (after the BOM). Reports `encoding` errors.
pub(crate) fn decode_utf16(
    bytes: &[u8],
    little_endian: bool,
    issues: &mut Issues,
) -> Option<String> {
    if !bytes.len().is_multiple_of(2) {
        issues.error(None, "encoding", "UTF-16 のバイト数が奇数");
        return None;
    }
    let units = bytes.chunks_exact(2).map(|c| {
        if little_endian {
            u16::from_le_bytes([c[0], c[1]])
        } else {
            u16::from_be_bytes([c[0], c[1]])
        }
    });
    match char::decode_utf16(units).collect::<std::result::Result<String, _>>() {
        Ok(s) => Some(s),
        Err(e) => {
            issues.error(
                None,
                "encoding",
                format!(
                    "UTF-16 として不正（対になっていないサロゲート {:#06X}）",
                    e.unpaired_surrogate()
                ),
            );
            None
        }
    }
}

/// Decodes UTF-8 (without BOM handling). Reports `encoding` errors.
pub(crate) fn decode_utf8(bytes: &[u8], issues: &mut Issues) -> Option<String> {
    match std::str::from_utf8(bytes) {
        Ok(s) => Some(s.to_string()),
        Err(e) => {
            let line = bytes[..e.valid_up_to()]
                .iter()
                .filter(|b| **b == b'\n')
                .count()
                + 1;
            issues.error(
                Some(line),
                "encoding",
                format!("UTF-8 として不正（{} バイト目）", e.valid_up_to() + 1),
            );
            None
        }
    }
}

/// Checks a reading against the KotoScope safe rule (hiragana + `ー`, not starting
/// with `ー`) and `limit`.
pub(crate) fn check_safe_reading(
    reading: &str,
    limit: Limit,
    line: Option<usize>,
    issues: &mut Issues,
) {
    if reading.is_empty() {
        issues.error(line, "empty_field", "読みが空");
        return;
    }
    if let Some(c) = reading.chars().find(|c| !is_safe_reading_char(*c)) {
        issues.error(
            line,
            "reading_char",
            format!("読みに使えない文字 {c:?}（ひらがなと「ー」だけを許す）"),
        );
    } else if reading.starts_with('ー') {
        issues.error(line, "reading_start", "読みの先頭に「ー」は置けない");
    }
    check_length(reading, limit, "読み", line, issues);
}

/// Reports `length` when `s` exceeds `limit`.
pub(crate) fn check_length(
    s: &str,
    limit: Limit,
    label: &str,
    line: Option<usize>,
    issues: &mut Issues,
) {
    let actual = limit.measure(s);
    if actual > limit.max() {
        let unit = match limit {
            Limit::Bytes(_) => "バイト",
            Limit::Chars(_) => "文字",
        };
        issues.error(
            line,
            "length",
            format!(
                "{label}が長すぎる（{actual}{unit} > 上限 {}{unit}）",
                limit.max()
            ),
        );
    }
}

/// Reports `empty_field` / `control_char` for a surface-like field.
pub(crate) fn check_text_field(
    s: &str,
    label: &str,
    required: bool,
    line: Option<usize>,
    issues: &mut Issues,
) {
    if required && s.trim().is_empty() {
        issues.error(line, "empty_field", format!("{label}が空"));
    }
    if s.chars().any(is_forbidden_control) {
        issues.error(line, "control_char", format!("{label}に制御文字を含む"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_lines_handles_all_newlines() {
        assert_eq!(
            split_lines("a\r\nb\nc\rd"),
            vec![(1, "a"), (2, "b"), (3, "c"), (4, "d")]
        );
        assert_eq!(split_lines("a\n\nb\n"), vec![(1, "a"), (2, ""), (3, "b")]);
        assert!(split_lines("").is_empty());
    }

    #[test]
    fn validate_error_message_lists_issues() {
        let body = (0..12).map(|_| "あ\tA\t動物\n").collect::<String>();
        let bytes = format!("# h\n{body}").into_bytes();
        let err = validate(ExportFormat::Mozc, &bytes).unwrap_err();
        assert!(err.message.contains("12 件のエラー"), "{}", err.message);
        assert!(err.message.contains("ほか 2 件"), "{}", err.message);
        assert!(err.message.contains("2 行目 [pos]"), "{}", err.message);
    }

    #[test]
    fn utf16_big_endian_is_decoded() {
        let mut issues = Issues::default();
        let s = decode_utf16(&[0x30, 0x42], false, &mut issues);
        assert_eq!(s.as_deref(), Some("あ"));
    }
}
