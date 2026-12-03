//! Export results: what was written and what was skipped (and why).

use std::fmt;

/// A field of a dictionary row.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Field {
    /// 読み.
    Reading,
    /// 表記（単語）.
    Surface,
    /// コメント / メモ.
    Comment,
    /// The whole line.
    Line,
}

impl Field {
    /// Japanese label used in messages.
    pub fn label(self) -> &'static str {
        match self {
            Field::Reading => "読み",
            Field::Surface => "表記",
            Field::Comment => "コメント",
            Field::Line => "行",
        }
    }
}

/// How a length limit is counted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LengthUnit {
    /// UTF-8 bytes.
    Bytes,
    /// Unicode scalar values.
    Chars,
}

/// Why a row was not written.
#[derive(Debug, Clone, PartialEq)]
pub enum SkipReason {
    /// The reading's confidence is below [`crate::ExportOptions::min_confidence`].
    BelowMinConfidence {
        /// Confidence of the reading.
        confidence: f32,
        /// Threshold in effect.
        min: f32,
    },
    /// The reading's confidence is NaN or outside `[0, 1]`.
    InvalidConfidence,
    /// The entry weight is NaN or outside `[0, 1]` (generic formats).
    InvalidWeight,
    /// The entry layer lacks a required scope or has a forbidden one (generic formats).
    InvalidLayer,
    /// A required field is empty.
    Empty {
        /// Which field.
        field: Field,
    },
    /// A field contains a control character (TAB, CR, LF, ...).
    ControlCharacter {
        /// Which field.
        field: Field,
    },
    /// The reading starts with the format's comment marker (`#` or `!`), so the
    /// IME would treat the row as a comment and drop it.
    CommentMarkerAtLineStart {
        /// The marker.
        marker: char,
    },
    /// A character that the target format does not accept.
    InvalidCharacter {
        /// Which field.
        field: Field,
        /// The first offending character.
        ch: char,
    },
    /// The reading starts with a character that cannot start a reading (`ー` etc.).
    InvalidReadingStart {
        /// The offending first character.
        ch: char,
    },
    /// A field exceeds the format's length limit.
    TooLong {
        /// Which field.
        field: Field,
        /// The limit.
        limit: usize,
        /// The actual length.
        actual: usize,
        /// How both numbers are counted.
        unit: LengthUnit,
    },
    /// The same row (same reading, surface and part of speech) was already written.
    Duplicate,
    /// The format's maximum number of entries was reached.
    TooManyEntries {
        /// The limit.
        limit: usize,
    },
}

impl fmt::Display for SkipReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SkipReason::BelowMinConfidence { confidence, min } => {
                write!(f, "読みの確信度 {confidence} が下限 {min} 未満")
            }
            SkipReason::InvalidConfidence => f.write_str("読みの確信度が 0〜1 の数でない"),
            SkipReason::InvalidWeight => f.write_str("重みが 0〜1 の数でない"),
            SkipReason::InvalidLayer => f.write_str("層の種類とスコープが合わない"),
            SkipReason::Empty { field } => write!(f, "{}が空", field.label()),
            SkipReason::ControlCharacter { field } => {
                write!(f, "{}に制御文字（タブ・改行など）を含む", field.label())
            }
            SkipReason::CommentMarkerAtLineStart { marker } => {
                write!(f, "読みが {marker:?} で始まり、コメント行として捨てられる")
            }
            SkipReason::InvalidCharacter { field, ch } => {
                write!(f, "{}にこの形式で使えない文字 {ch:?} を含む", field.label())
            }
            SkipReason::InvalidReadingStart { ch } => {
                write!(f, "読みの先頭に {ch:?} は置けない")
            }
            SkipReason::TooLong {
                field,
                limit,
                actual,
                unit,
            } => {
                let u = match unit {
                    LengthUnit::Bytes => "バイト",
                    LengthUnit::Chars => "文字",
                };
                write!(
                    f,
                    "{}が長すぎる（{actual}{u} > 上限 {limit}{u}）",
                    field.label()
                )
            }
            SkipReason::Duplicate => f.write_str("同じ行がすでにある"),
            SkipReason::TooManyEntries { limit } => {
                write!(f, "1 辞書の語数の上限 {limit} を超えた")
            }
        }
    }
}

/// A row that was not written.
#[derive(Debug, Clone, PartialEq)]
pub struct SkippedEntry {
    /// Surface of the entry.
    pub surface: String,
    /// The reading of the row (empty if the entry had no reading).
    pub reading: String,
    /// Why it was skipped.
    pub reason: SkipReason,
}

/// Result of [`crate::export`].
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ExportReport {
    /// Number of rows (IME formats) or records (generic formats) written.
    pub written: usize,
    /// Number of disabled entries that were left out on purpose.
    pub disabled: usize,
    /// Rows that were not written: input order first, then duplicates and rows over
    /// the format's entry limit.
    pub skipped: Vec<SkippedEntry>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_reason_has_a_message() {
        let reasons = [
            SkipReason::BelowMinConfidence {
                confidence: 0.1,
                min: 0.5,
            },
            SkipReason::InvalidConfidence,
            SkipReason::InvalidWeight,
            SkipReason::InvalidLayer,
            SkipReason::Empty {
                field: Field::Comment,
            },
            SkipReason::ControlCharacter { field: Field::Line },
            SkipReason::CommentMarkerAtLineStart { marker: '#' },
            SkipReason::InvalidCharacter {
                field: Field::Reading,
                ch: '漢',
            },
            SkipReason::InvalidReadingStart { ch: 'ー' },
            SkipReason::TooLong {
                field: Field::Surface,
                limit: 300,
                actual: 303,
                unit: LengthUnit::Bytes,
            },
            SkipReason::TooLong {
                field: Field::Reading,
                limit: 32,
                actual: 33,
                unit: LengthUnit::Chars,
            },
            SkipReason::Duplicate,
            SkipReason::TooManyEntries { limit: 1_000_000 },
        ];
        let messages: Vec<String> = reasons.iter().map(|r| r.to_string()).collect();
        for m in &messages {
            assert!(!m.is_empty());
        }
        assert_eq!(messages[4], "コメントが空");
        assert_eq!(messages[5], "行に制御文字（タブ・改行など）を含む");
        assert_eq!(messages[9], "表記が長すぎる（303バイト > 上限 300バイト）");
        assert_eq!(messages[10], "読みが長すぎる（33文字 > 上限 32文字）");
        let unique: std::collections::HashSet<_> = messages.iter().collect();
        assert_eq!(unique.len(), messages.len());
    }
}
