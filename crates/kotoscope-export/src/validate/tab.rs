//! Tab-separated IME formats: Mozc / Google 日本語入力, Microsoft IME, ATOK.

use super::{
    check_length, check_safe_reading, check_text_field, decode_utf16, decode_utf8, guess_ime_type,
    split_lines, Issues, MozcImeType,
};
use crate::export::{ATOK_HEADER, MSIME_HEADER};
use crate::pos::accepted_pos;
use crate::rules::{ImeRules, Limit, MOZC_MAX_ENTRIES};
use crate::ExportFormat;
use kotoscope_core::kana::to_hiragana;
use std::collections::HashSet;
use unicode_normalization::UnicodeNormalization;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ReadingRule {
    /// Mozc GUI rule (`IsValidReading`) after Mozc's reading normalization.
    MozcGui,
    /// KotoScope safe rule: hiragana + `ー` (Microsoft IME, unconfirmed vendor rule).
    Safe,
    /// ATOK: kana, ASCII letters and digits; not starting with `ー゛゜`.
    Atok,
}

struct Spec {
    format: ExportFormat,
    rules: ImeRules,
    reading_rule: ReadingRule,
    pos: Vec<&'static str>,
    max_cols: usize,
    extra_cols_is_error: bool,
}

pub(super) fn inspect(
    format: ExportFormat,
    rules: ImeRules,
    bytes: &[u8],
    issues: &mut Issues,
) -> usize {
    let spec = Spec {
        format,
        rules,
        reading_rule: match format {
            ExportFormat::MicrosoftIme => ReadingRule::Safe,
            ExportFormat::Atok => ReadingRule::Atok,
            _ => ReadingRule::MozcGui,
        },
        pos: accepted_pos(format),
        max_cols: if format == ExportFormat::Atok { 10 } else { 4 },
        extra_cols_is_error: format != ExportFormat::Mozc
            && format != ExportFormat::GoogleJapaneseInput,
    };
    let is_mozc = !spec.extra_cols_is_error;
    let text = if is_mozc {
        decode_mozc(bytes, issues)
    } else {
        decode_utf16le_bom(bytes, issues)
    };
    let Some(text) = text else {
        return 0;
    };
    if !is_mozc {
        check_crlf(&text, issues);
    }
    let lines = split_lines(&text);
    check_first_line(&spec, lines.first().map(|l| l.1).unwrap_or(""), issues);

    let mut entries = 0;
    let mut seen = HashSet::new();
    for (no, line) in lines {
        if line.is_empty() || is_comment_line(&spec, no, line, issues) {
            continue;
        }
        let cols: Vec<&str> = line.split('\t').collect();
        if cols.len() < 3 {
            issues.error(
                Some(no),
                "columns",
                format!("列が {} 個しかない（読み・単語・品詞の 3 列が必要。Mozc はこの行を黙って捨てる）", cols.len()),
            );
            continue;
        }
        entries += 1;
        if cols.len() > spec.max_cols {
            let msg = format!("列が {} 個ある（{} 列まで）", cols.len(), spec.max_cols);
            if spec.extra_cols_is_error {
                issues.error(Some(no), "columns", msg);
            } else {
                issues.warn(
                    Some(no),
                    "columns",
                    format!("{msg}。5 列目以降は無視される"),
                );
            }
        }
        check_row(&spec, no, &cols, &mut seen, issues);
    }
    if is_mozc && entries > MOZC_MAX_ENTRIES {
        issues.error(
            None,
            "too_many",
            format!("語数 {entries} が Mozc の上限 {MOZC_MAX_ENTRIES} を超える"),
        );
    }
    entries
}

/// Mozc accepts UTF-16 (with BOM) and UTF-8 (BOM optional). Shift_JIS is not checked.
fn decode_mozc(bytes: &[u8], issues: &mut Issues) -> Option<String> {
    match bytes {
        [0xFF, 0xFE, rest @ ..] => decode_utf16(rest, true, issues),
        [0xFE, 0xFF, rest @ ..] => decode_utf16(rest, false, issues),
        [0xEF, 0xBB, 0xBF, rest @ ..] => decode_utf8(rest, issues),
        _ => {
            let decoded = decode_utf8(bytes, issues);
            if decoded.is_none() {
                issues.error(None, "encoding", "Mozc はこのファイルを Shift_JIS とみなす。KotoScope の検証は UTF-8 / UTF-16 だけに対応する");
            }
            decoded
        }
    }
}

fn decode_utf16le_bom(bytes: &[u8], issues: &mut Issues) -> Option<String> {
    match bytes {
        [0xFF, 0xFE, rest @ ..] => decode_utf16(rest, true, issues),
        _ => {
            issues.error(None, "bom", "先頭が UTF-16LE の BOM（FF FE）でない");
            None
        }
    }
}

fn check_crlf(text: &str, issues: &mut Issues) {
    let bytes = text.as_bytes();
    let mut line = 1;
    for (i, b) in bytes.iter().enumerate() {
        let bad = match b {
            b'\n' => i == 0 || bytes[i - 1] != b'\r',
            b'\r' => bytes.get(i + 1) != Some(&b'\n'),
            _ => false,
        };
        if bad {
            issues.error(Some(line), "newline", "改行が CRLF でない");
            return;
        }
        if *b == b'\n' {
            line += 1;
        }
    }
}

fn is_atok_header(line: &str) -> bool {
    line.strip_prefix("!!")
        .is_some_and(|rest| rest.eq_ignore_ascii_case("ATOK_TANGO_TEXT_HEADER_1"))
}

fn check_first_line(spec: &Spec, first: &str, issues: &mut Issues) {
    let guessed = guess_ime_type(first);
    match spec.format {
        ExportFormat::MicrosoftIme => {
            if first != MSIME_HEADER[0] {
                issues.error(Some(1), "header", format!("1 行目が {:?} でない", MSIME_HEADER[0]));
            }
        }
        ExportFormat::Atok => {
            if !is_atok_header(first) {
                issues.error(Some(1), "header", format!("1 行目が {:?} でない（! は 2 つ）", ATOK_HEADER[0]));
            }
        }
        _ => match guessed {
            MozcImeType::Mozc => {}
            MozcImeType::Gboard => issues.error(
                Some(1),
                "gboard",
                "1 行目のせいで Mozc が Gboard 形式と判定する（3 列目が品詞でなくロケールとして読まれる）",
            ),
            other => issues.error(
                Some(1),
                "ime_type",
                format!("Mozc の自動判定が Mozc 形式にならない（{other:?}）。1 行目は # で始めるか、タブを含める"),
            ),
        },
    }
}

/// Handles comment lines. Returns `true` when the line is not a data row.
fn is_comment_line(spec: &Spec, no: usize, line: &str, issues: &mut Issues) -> bool {
    let marker = match spec.format {
        ExportFormat::Atok => {
            if line.starts_with("!!") {
                return true;
            }
            if line.starts_with('!') {
                issues.error(
                    Some(no),
                    "comment_row",
                    "行頭の ! が 1 つだけ（ATOK は注釈行と見なさず、Mozc はコメントとして捨てる）",
                );
                return true;
            }
            return false;
        }
        ExportFormat::MicrosoftIme => '!',
        _ => '#',
    };
    if !line.starts_with(marker) {
        return false;
    }
    let cols: Vec<&str> = line.split('\t').collect();
    if cols.len() >= 3 && spec.pos.contains(&normalize_pos(spec, cols[2]).as_str()) {
        issues.error(
            Some(no),
            "comment_row",
            format!("読みが {marker:?} で始まるデータ行はコメントとして捨てられる"),
        );
    }
    true
}

fn normalize_pos(spec: &Spec, pos: &str) -> String {
    match spec.reading_rule {
        ReadingRule::MozcGui => mozc_normalize_pos(pos),
        _ => pos.to_string(),
    }
}

fn check_row(
    spec: &Spec,
    no: usize,
    cols: &[&str],
    seen: &mut HashSet<(String, String, String)>,
    issues: &mut Issues,
) {
    let line = Some(no);
    let (reading, surface, pos) = (cols[0], cols[1], cols[2]);
    let comment = cols.get(3).copied();
    check_text_field(reading, "読み", true, line, issues);
    check_text_field(surface, "単語", true, line, issues);
    if let Some(c) = comment {
        check_text_field(c, "コメント", false, line, issues);
    }

    let normalized = match spec.reading_rule {
        ReadingRule::MozcGui => {
            let n = mozc_normalize_reading(reading);
            if let Some(c) = n.chars().find(|c| !is_mozc_reading_char(*c)) {
                issues.error(
                    line,
                    "reading_char",
                    format!("読みに Mozc で入力できない文字 {c:?} を含む"),
                );
            }
            check_length(reading, spec.rules.reading, "読み", line, issues);
            n
        }
        ReadingRule::Safe => {
            if !reading.is_empty() {
                check_safe_reading(reading, spec.rules.reading, line, issues);
            }
            reading.to_string()
        }
        ReadingRule::Atok => {
            check_atok_reading(reading, spec.rules.reading, line, issues);
            reading.to_string()
        }
    };
    check_length(surface, spec.rules.surface, "単語", line, issues);
    if let (Some(c), Some(limit)) = (comment, spec.rules.comment) {
        check_length(c, limit, "コメント", line, issues);
    }

    let pos_n = normalize_pos(spec, pos);
    if pos_n.is_empty() {
        issues.error(line, "pos", "品詞が空（Mozc はこの行を捨てる）");
    } else if !spec.pos.contains(&pos_n.as_str()) {
        issues.error(
            line,
            "pos",
            format!("品詞 {pos:?} は {} 形式の許可リストに無い", spec.format),
        );
    }
    if !seen.insert((normalized, surface.to_string(), pos_n)) {
        issues.warn(
            line,
            "duplicate",
            "同じ読み・単語・品詞の行が前にある（取り込み時に読み飛ばされる）",
        );
    }
}

fn check_atok_reading(reading: &str, limit: Limit, line: Option<usize>, issues: &mut Issues) {
    let allowed = |c: char| {
        matches!(c, '\u{3041}'..='\u{3096}' | '\u{30A1}'..='\u{30FA}' | 'ー' | '゛' | '゜')
            || c.is_ascii_alphanumeric()
    };
    if let Some(c) = reading.chars().find(|c| !allowed(*c)) {
        issues.error(
            line,
            "reading_char",
            format!("読みに ATOK で使えない文字 {c:?} を含む（漢字・空白・記号は不可）"),
        );
    }
    if let Some(c) = reading
        .chars()
        .next()
        .filter(|c| matches!(c, 'ー' | '゛' | '゜'))
    {
        issues.error(
            line,
            "reading_start",
            format!("読みの先頭に {c:?} は置けない"),
        );
    }
    check_length(reading, limit, "読み", line, issues);
}

/// Full-width ASCII → half-width, half-width katakana → full-width (Mozc importer).
fn mozc_width_normalize(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut halfwidth = String::new();
    for c in s.chars() {
        if matches!(c, '\u{FF61}'..='\u{FF9F}') {
            halfwidth.push(c);
            continue;
        }
        if !halfwidth.is_empty() {
            out.extend(halfwidth.nfkc());
            halfwidth.clear();
        }
        out.push(match c {
            '\u{FF01}'..='\u{FF5E}' => char::from_u32(c as u32 - 0xFEE0).unwrap_or(c),
            _ => c,
        });
    }
    out.extend(halfwidth.nfkc());
    out
}

/// Mozc `NormalizeReading`: width normalization, katakana → hiragana, and voiced
/// sound mark composition (approximated with NFC).
fn mozc_normalize_reading(s: &str) -> String {
    to_hiragana(&mozc_width_normalize(s)).nfc().collect()
}

/// Mozc part-of-speech preprocessing: width normalization, drop `:locale`, strip one
/// trailing `$` and one trailing `*` (ATOK auto-registration marks).
fn mozc_normalize_pos(s: &str) -> String {
    let n = mozc_width_normalize(s);
    let mut p = n.split(':').next().unwrap_or("");
    let had_dollar = p.ends_with('$');
    p = p.strip_suffix('$').unwrap_or(p);
    p = p.strip_suffix('*').unwrap_or(p);
    if !had_dollar {
        p = p.strip_suffix('$').unwrap_or(p);
    }
    p.to_string()
}

/// Mozc `InternalValidateNormalizedReading`.
fn is_mozc_reading_char(c: char) -> bool {
    matches!(
        c,
        '\u{21}'..='\u{7E}'
            | '\u{3041}'..='\u{3096}'
            | '\u{309B}'..='\u{309C}'
            | '\u{30FB}'..='\u{30FC}'
            | '\u{3001}'..='\u{3002}'
            | '\u{300C}'..='\u{300F}'
            | '\u{301C}'
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pos_normalization() {
        assert_eq!(mozc_normalize_pos("名詞*"), "名詞");
        assert_eq!(mozc_normalize_pos("名詞$"), "名詞");
        assert_eq!(mozc_normalize_pos("名詞*$"), "名詞");
        assert_eq!(mozc_normalize_pos("名詞$*"), "名詞");
        assert_eq!(mozc_normalize_pos("名詞:ja-JP"), "名詞");
        assert_eq!(mozc_normalize_pos("名詞："), "名詞");
        assert_eq!(mozc_normalize_pos("ｻｼﾞｪｽﾄのみ"), "サジェストのみ");
    }

    #[test]
    fn reading_normalization() {
        assert_eq!(mozc_normalize_reading("ｶﾞｷﾞ"), "がぎ");
        assert_eq!(mozc_normalize_reading("ＡＢＣ"), "ABC");
        assert_eq!(mozc_normalize_reading("か\u{3099}"), "が");
        assert!(!is_mozc_reading_char(' '));
        assert!(is_mozc_reading_char('~'));
    }
}
