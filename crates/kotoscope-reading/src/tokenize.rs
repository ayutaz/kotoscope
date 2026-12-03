//! Splitting a surface into readable units: camelCase / PascalCase / snake / kebab /
//! dots / spaces / digit boundaries / symbols / kana runs.

use std::ops::Range;

/// Kind of a token.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TokenKind {
    /// ASCII letters (one camelCase piece).
    Word,
    /// ASCII digits.
    Digits,
    /// Hiragana / katakana / `ー` run.
    Kana,
    /// Whitespace, `-`, `_`, `/` and other silent punctuation.
    Separator,
    /// `.`
    Dot,
    /// A symbol that is read aloud (`+ # & @ %`).
    Symbol,
    /// Anything we cannot read (kanji, emoji, ...).
    Unreadable,
}

/// A token: kind and byte range in the (normalized) surface.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Token {
    pub kind: TokenKind,
    pub range: Range<usize>,
}

/// Split `s` into tokens.
pub(crate) fn tokenize(s: &str) -> Vec<Token> {
    let chars: Vec<(usize, char)> = s.char_indices().collect();
    let end_of = |i: usize| chars.get(i).map_or(s.len(), |&(b, _)| b);
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let (start, c) = chars[i];
        let class = char_class(c);
        match class {
            TokenKind::Word | TokenKind::Digits | TokenKind::Kana | TokenKind::Unreadable => {
                let mut j = i + 1;
                while j < chars.len() && char_class(chars[j].1) == class {
                    j += 1;
                }
                if class == TokenKind::Word {
                    split_camel(&chars[i..j], end_of(j), &mut out);
                } else {
                    out.push(Token {
                        kind: class,
                        range: start..end_of(j),
                    });
                }
                i = j;
            }
            _ => {
                out.push(Token {
                    kind: class,
                    range: start..end_of(i + 1),
                });
                i += 1;
            }
        }
    }
    out
}

fn char_class(c: char) -> TokenKind {
    use kotoscope_core::kana::{is_choonpu, is_hiragana, is_katakana};
    if c.is_ascii_alphabetic() {
        TokenKind::Word
    } else if c.is_ascii_digit() {
        TokenKind::Digits
    } else if is_hiragana(c) || is_katakana(c) || is_choonpu(c) {
        TokenKind::Kana
    } else if c == '.' {
        TokenKind::Dot
    } else if matches!(c, '+' | '#' | '&' | '@' | '%') {
        TokenKind::Symbol
    } else if c.is_whitespace() || c.is_ascii_punctuation() || matches!(c, '・' | '･') {
        TokenKind::Separator
    } else {
        TokenKind::Unreadable
    }
}

/// Split an ASCII-letter run at camelCase boundaries:
/// `aB` → `a|B`, `ABc` → `A|Bc` (so `XMLHttp` → `XML|Http`).
fn split_camel(run: &[(usize, char)], end: usize, out: &mut Vec<Token>) {
    let mut seg_start = 0;
    for k in 1..run.len() {
        let prev = run[k - 1].1;
        let cur = run[k].1;
        let next_lower = run.get(k + 1).is_some_and(|&(_, n)| n.is_ascii_lowercase());
        let boundary = (prev.is_ascii_lowercase() && cur.is_ascii_uppercase())
            || (prev.is_ascii_uppercase() && cur.is_ascii_uppercase() && next_lower);
        if boundary {
            out.push(Token {
                kind: TokenKind::Word,
                range: run[seg_start].0..run[k].0,
            });
            seg_start = k;
        }
    }
    out.push(Token {
        kind: TokenKind::Word,
        range: run[seg_start].0..end,
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pieces(s: &str) -> Vec<(&str, TokenKind)> {
        tokenize(s)
            .into_iter()
            .map(|t| (&s[t.range.clone()], t.kind))
            .collect()
    }

    fn words(s: &str) -> Vec<&str> {
        pieces(s)
            .into_iter()
            .filter(|(_, k)| *k != TokenKind::Separator && *k != TokenKind::Dot)
            .map(|(w, _)| w)
            .collect()
    }

    #[test]
    fn camel_and_pascal() {
        assert_eq!(words("CoreML"), ["Core", "ML"]);
        assert_eq!(words("GitHub Actions"), ["Git", "Hub", "Actions"]);
        assert_eq!(words("XMLHttpRequest"), ["XML", "Http", "Request"]);
        assert_eq!(words("useState"), ["use", "State"]);
    }

    #[test]
    fn separators_digits_symbols() {
        use TokenKind::*;
        assert_eq!(
            pieces("llama.cpp"),
            [("llama", Word), (".", Dot), ("cpp", Word)]
        );
        assert_eq!(
            pieces("piper-plus"),
            [("piper", Word), ("-", Separator), ("plus", Word)]
        );
        assert_eq!(
            pieces("GPT-4o"),
            [("GPT", Word), ("-", Separator), ("4", Digits), ("o", Word)]
        );
        assert_eq!(pieces("C++"), [("C", Word), ("+", Symbol), ("+", Symbol)]);
        assert_eq!(pieces("C#"), [("C", Word), ("#", Symbol)]);
        assert_eq!(pieces("Python3"), [("Python", Word), ("3", Digits)]);
        assert_eq!(
            pieces("max_tokens"),
            [("max", Word), ("_", Separator), ("tokens", Word)]
        );
    }

    #[test]
    fn kana_and_unreadable() {
        use TokenKind::*;
        assert_eq!(pieces("Claudeさん"), [("Claude", Word), ("さん", Kana)]);
        assert_eq!(pieces("データー"), [("データー", Kana)]);
        assert_eq!(pieces("漢字"), [("漢字", Unreadable)]);
    }
}
