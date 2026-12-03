//! Per-format limits and row checks shared by the exporter and the validator.

use crate::{ExportFormat, Field, LengthUnit, SkipReason};
use kotoscope_core::kana::{is_choonpu, is_hiragana, MAX_READING_CHARS, MAX_SURFACE_CHARS};

/// Mozc `kMaxStringSize` (bytes, per field).
pub(crate) const MOZC_MAX_FIELD_BYTES: usize = 300;
/// Mozc `kMaxEntrySize` (entries per dictionary).
pub(crate) const MOZC_MAX_ENTRIES: usize = 1_000_000;
/// macOS 追加辞書: maximum characters per line.
pub(crate) const MACOS_TEXT_MAX_LINE_CHARS: usize = 127;
/// Length limit of a surface in the generic formats (same as kotoscope-core).
pub(crate) const GENERIC_SURFACE: Limit = Limit::Chars(MAX_SURFACE_CHARS);

/// A length limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Limit {
    Bytes(usize),
    Chars(usize),
}

impl Limit {
    pub(crate) fn max(self) -> usize {
        match self {
            Limit::Bytes(n) | Limit::Chars(n) => n,
        }
    }

    pub(crate) fn unit(self) -> LengthUnit {
        match self {
            Limit::Bytes(_) => LengthUnit::Bytes,
            Limit::Chars(_) => LengthUnit::Chars,
        }
    }

    fn size_of(self, c: char) -> usize {
        match self {
            Limit::Bytes(_) => c.len_utf8(),
            Limit::Chars(_) => 1,
        }
    }

    pub(crate) fn measure(self, s: &str) -> usize {
        match self {
            Limit::Bytes(_) => s.len(),
            Limit::Chars(_) => s.chars().count(),
        }
    }

    pub(crate) fn check(self, field: Field, s: &str) -> Result<(), SkipReason> {
        let actual = self.measure(s);
        if actual > self.max() {
            Err(SkipReason::TooLong {
                field,
                limit: self.max(),
                actual,
                unit: self.unit(),
            })
        } else {
            Ok(())
        }
    }

    /// Longest prefix of `s` (on a char boundary) that fits.
    pub(crate) fn truncate(self, s: &str) -> &str {
        let mut used = 0;
        let mut end = 0;
        for (i, c) in s.char_indices() {
            used += self.size_of(c);
            if used > self.max() {
                break;
            }
            end = i + c.len_utf8();
        }
        &s[..end]
    }
}

/// Rules of an IME format (everything except the generic formats).
#[derive(Debug, Clone, Copy)]
pub(crate) struct ImeRules {
    pub reading: Limit,
    pub surface: Limit,
    /// Limit of the comment column; `None` if the format has no such column or no
    /// per-field limit (macOS 追加辞書 memo is limited by the line length).
    pub comment: Option<Limit>,
    /// Whether the format has a comment / memo column at all.
    pub has_comment: bool,
    pub line_chars: Option<usize>,
    /// A line starting with this character is a comment for the importer.
    pub comment_marker: Option<char>,
    pub max_entries: Option<usize>,
}

/// Mozc / Google 日本語入力 (Mozc `ValidateEntry`, `kMaxEntrySize`).
pub(crate) const MOZC_RULES: ImeRules = ImeRules {
    reading: Limit::Bytes(MOZC_MAX_FIELD_BYTES),
    surface: Limit::Bytes(MOZC_MAX_FIELD_BYTES),
    comment: Some(Limit::Bytes(MOZC_MAX_FIELD_BYTES)),
    has_comment: true,
    line_chars: None,
    comment_marker: Some('#'),
    max_entries: Some(MOZC_MAX_ENTRIES),
};

/// Microsoft IME. The vendor limits are unconfirmed, so the strictest known values
/// are used: reading 32 chars (ATOK / macOS), surface and comment 60 chars
/// (community reports).
pub(crate) const MSIME_RULES: ImeRules = ImeRules {
    reading: Limit::Chars(32),
    surface: Limit::Chars(60),
    comment: Some(Limit::Chars(60)),
    has_comment: true,
    line_chars: None,
    comment_marker: Some('!'),
    max_entries: None,
};

/// ATOK (official help: reading 32, word 100, comment 100 chars).
pub(crate) const ATOK_RULES: ImeRules = ImeRules {
    reading: Limit::Chars(32),
    surface: Limit::Chars(100),
    comment: Some(Limit::Chars(100)),
    has_comment: true,
    line_chars: None,
    comment_marker: Some('!'),
    max_entries: None,
};

/// macOS 追加辞書 (Apple guide: reading 32, word 64, line 127 chars).
pub(crate) const MACOS_TEXT_RULES: ImeRules = ImeRules {
    reading: Limit::Chars(32),
    surface: Limit::Chars(64),
    comment: None,
    has_comment: true,
    line_chars: Some(MACOS_TEXT_MAX_LINE_CHARS),
    comment_marker: None,
    max_entries: None,
};

/// macOS ユーザ辞書 plist. No documented limits: the 追加辞書 limits of the same
/// input method are used as the safe side.
pub(crate) const MACOS_PLIST_RULES: ImeRules = ImeRules {
    reading: Limit::Chars(32),
    surface: Limit::Chars(64),
    comment: None,
    has_comment: false,
    line_chars: None,
    comment_marker: None,
    max_entries: None,
};

pub(crate) fn ime_rules(format: ExportFormat) -> Option<ImeRules> {
    match format {
        ExportFormat::Mozc | ExportFormat::GoogleJapaneseInput => Some(MOZC_RULES),
        ExportFormat::MicrosoftIme => Some(MSIME_RULES),
        ExportFormat::Atok => Some(ATOK_RULES),
        ExportFormat::MacosTextDictionary => Some(MACOS_TEXT_RULES),
        ExportFormat::MacosUserDictionaryPlist => Some(MACOS_PLIST_RULES),
        ExportFormat::Csv | ExportFormat::Json | ExportFormat::Jsonl => None,
    }
}

/// Control characters, plus Unicode line / paragraph separators (some importers
/// split lines on them).
pub(crate) fn is_forbidden_control(c: char) -> bool {
    c.is_control() || matches!(c, '\u{2028}' | '\u{2029}')
}

/// Characters that are not allowed in XML 1.0 even though they are valid Rust chars.
pub(crate) fn is_xml_noncharacter(c: char) -> bool {
    matches!(c, '\u{FFFE}' | '\u{FFFF}')
}

/// Reading characters accepted by every IME format (KotoScope safe policy):
/// hiragana U+3041..U+3096 and `ー`.
pub(crate) fn is_safe_reading_char(c: char) -> bool {
    matches!(c, '\u{3041}'..='\u{3096}') || is_choonpu(c)
}

/// Checks a surface: not blank, no control characters, no XML non-characters,
/// within `limit`.
pub(crate) fn check_surface(s: &str, limit: Limit) -> Result<(), SkipReason> {
    if s.trim().is_empty() {
        return Err(SkipReason::Empty {
            field: Field::Surface,
        });
    }
    if s.chars().any(is_forbidden_control) {
        return Err(SkipReason::ControlCharacter {
            field: Field::Surface,
        });
    }
    if let Some(ch) = s.chars().find(|c| is_xml_noncharacter(*c)) {
        return Err(SkipReason::InvalidCharacter {
            field: Field::Surface,
            ch,
        });
    }
    limit.check(Field::Surface, s)
}

fn check_reading_with(
    r: &str,
    marker: Option<char>,
    allowed: impl Fn(char) -> bool,
    limit: Limit,
) -> Result<(), SkipReason> {
    if r.is_empty() {
        return Err(SkipReason::Empty {
            field: Field::Reading,
        });
    }
    if r.chars().any(is_forbidden_control) {
        return Err(SkipReason::ControlCharacter {
            field: Field::Reading,
        });
    }
    if let Some(marker) = marker.filter(|m| r.starts_with(*m)) {
        return Err(SkipReason::CommentMarkerAtLineStart { marker });
    }
    if let Some(ch) = r.chars().find(|c| !allowed(*c)) {
        return Err(SkipReason::InvalidCharacter {
            field: Field::Reading,
            ch,
        });
    }
    if let Some(ch) = r.chars().next().filter(|c| is_choonpu(*c)) {
        return Err(SkipReason::InvalidReadingStart { ch });
    }
    limit.check(Field::Reading, r)
}

/// Reading check for IME formats (safe policy + the format's comment marker and limit).
pub(crate) fn check_ime_reading(r: &str, rules: &ImeRules) -> Result<(), SkipReason> {
    check_reading_with(r, rules.comment_marker, is_safe_reading_char, rules.reading)
}

/// Reading check for the generic formats (same as `kana::is_valid_reading`).
pub(crate) fn check_generic_reading(r: &str) -> Result<(), SkipReason> {
    check_reading_with(
        r,
        None,
        |c| is_hiragana(c) || is_choonpu(c),
        Limit::Chars(MAX_READING_CHARS),
    )
}

pub(crate) fn check_confidence(confidence: f32, min: f32) -> Result<(), SkipReason> {
    if !(0.0..=1.0).contains(&confidence) {
        return Err(SkipReason::InvalidConfidence);
    }
    if confidence < min {
        return Err(SkipReason::BelowMinConfidence { confidence, min });
    }
    Ok(())
}

/// Replaces control characters with spaces and trims.
pub(crate) fn sanitize(s: &str) -> String {
    s.chars()
        .map(|c| {
            if is_forbidden_control(c) || is_xml_noncharacter(c) {
                ' '
            } else {
                c
            }
        })
        .collect::<String>()
        .trim()
        .to_string()
}

/// macOS 追加辞書: a field must be quoted when it contains `,`, `"` or whitespace.
pub(crate) fn macos_needs_quote(s: &str) -> bool {
    s.chars().any(|c| c == ',' || c == '"' || c.is_whitespace())
}

/// Quotes a macOS 追加辞書 field when needed (`"` doubled, CSV style).
pub(crate) fn macos_quote(s: &str) -> String {
    if macos_needs_quote(s) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn truncate_respects_char_boundaries() {
        assert_eq!(Limit::Bytes(4).truncate("あいう"), "あ");
        assert_eq!(Limit::Bytes(6).truncate("あいう"), "あい");
        assert_eq!(Limit::Chars(2).truncate("あいう"), "あい");
        assert_eq!(Limit::Chars(5).truncate("あい"), "あい");
        assert_eq!(Limit::Bytes(0).truncate("a"), "");
    }

    #[test]
    fn confidence_checks() {
        assert!(check_confidence(0.5, 0.5).is_ok());
        assert_eq!(
            check_confidence(f32::NAN, 0.0),
            Err(SkipReason::InvalidConfidence)
        );
        assert_eq!(
            check_confidence(1.1, 0.0),
            Err(SkipReason::InvalidConfidence)
        );
        assert!(matches!(
            check_confidence(0.2, 0.5),
            Err(SkipReason::BelowMinConfidence { .. })
        ));
    }

    #[test]
    fn sanitize_and_quote() {
        assert_eq!(sanitize("\ta\u{2028}b\n"), "a b");
        assert_eq!(macos_quote("abc"), "abc");
        assert_eq!(macos_quote("a b"), "\"a b\"");
        assert_eq!(macos_quote("a\"b"), "\"a\"\"b\"");
    }

    #[test]
    fn surface_checks() {
        let l = Limit::Chars(3);
        assert_eq!(
            check_surface("  ", l),
            Err(SkipReason::Empty {
                field: Field::Surface
            })
        );
        assert!(check_surface("abc", l).is_ok());
        assert!(matches!(
            check_surface("abcd", l),
            Err(SkipReason::TooLong { .. })
        ));
    }
}
