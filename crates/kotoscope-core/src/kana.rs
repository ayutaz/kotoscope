//! Kana / reading / surface normalization.
//!
//! Readings stored by KotoScope are always **hiragana** (plus `ー`). Use
//! [`normalize_reading`] at every boundary (import, user edit, generator output).

use crate::error::{KotoError, Result};
use unicode_normalization::UnicodeNormalization;

/// Maximum reading length (in chars) accepted by KotoScope. Mozc-family importers
/// reject overly long readings, so we keep a conservative limit.
pub const MAX_READING_CHARS: usize = 64;
/// Maximum surface length (in chars).
pub const MAX_SURFACE_CHARS: usize = 128;

/// `true` for hiragana letters (ぁ..ゖ), iteration marks ゝゞ and ゔ.
pub fn is_hiragana(c: char) -> bool {
    matches!(c, '\u{3041}'..='\u{3096}' | '\u{309D}' | '\u{309E}')
}

/// `true` for full-width katakana letters (ァ..ヺ) and iteration marks ヽヾ.
pub fn is_katakana(c: char) -> bool {
    matches!(c, '\u{30A1}'..='\u{30FA}' | '\u{30FD}' | '\u{30FE}')
}

/// `true` for the prolonged sound mark `ー`.
pub fn is_choonpu(c: char) -> bool {
    c == '\u{30FC}'
}

/// `true` for CJK unified ideographs (incl. ext. A) and `々`.
pub fn is_kanji(c: char) -> bool {
    matches!(c, '\u{4E00}'..='\u{9FFF}' | '\u{3400}'..='\u{4DBF}' | '\u{F900}'..='\u{FAFF}' | '々')
}

/// Convert katakana to hiragana. Characters without a hiragana counterpart
/// (ヷ..ヺ, ー, non-kana) are kept as-is.
pub fn to_hiragana(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '\u{30A1}'..='\u{30F6}' | '\u{30FD}' | '\u{30FE}' => {
                char::from_u32(c as u32 - 0x60).unwrap_or(c)
            }
            _ => c,
        })
        .collect()
}

/// Convert hiragana to katakana.
pub fn to_katakana(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '\u{3041}'..='\u{3096}' | '\u{309D}' | '\u{309E}' => {
                char::from_u32(c as u32 + 0x60).unwrap_or(c)
            }
            _ => c,
        })
        .collect()
}

/// `true` if `s` is a valid normalized KotoScope reading:
/// non-empty, at most [`MAX_READING_CHARS`], only hiragana and `ー`,
/// and not starting with `ー`.
pub fn is_valid_reading(s: &str) -> bool {
    let n = s.chars().count();
    if n == 0 || n > MAX_READING_CHARS {
        return false;
    }
    if s.starts_with('\u{30FC}') {
        return false;
    }
    s.chars().all(|c| is_hiragana(c) || is_choonpu(c))
}

/// Normalize a reading: NFKC (half-width kana → full-width), katakana → hiragana,
/// strip whitespace and middle dots (`・`), wave dash `〜` → `ー`, then validate.
pub fn normalize_reading(input: &str) -> Result<String> {
    let nfkc: String = input.nfkc().collect();
    let cleaned: String = nfkc
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '・' && *c != '･')
        .map(|c| match c {
            '〜' | '～' | '~' | '-' | '－' | '―' | '‐' => '\u{30FC}',
            _ => c,
        })
        .collect();
    let hira = to_hiragana(&cleaned);
    if is_valid_reading(&hira) {
        Ok(hira)
    } else {
        Err(KotoError::invalid_input(format!(
            "invalid reading {input:?}: readings must be 1..={MAX_READING_CHARS} kana characters"
        )))
    }
}

/// Normalize a surface (display form): NFC, trim, collapse internal whitespace runs
/// to a single ASCII space, and validate length / control characters.
///
/// NFC (not NFKC) is used on purpose: the surface is what the user sees, and
/// NFKC would e.g. turn `①` into `1`.
pub fn normalize_surface(input: &str) -> Result<String> {
    let nfc: String = input.nfc().collect();
    let mut out = String::with_capacity(nfc.len());
    let mut prev_space = false;
    for c in nfc.trim().chars() {
        if c.is_control() {
            return Err(KotoError::invalid_input(format!(
                "surface {input:?} contains control characters"
            )));
        }
        if c.is_whitespace() {
            if !prev_space {
                out.push(' ');
            }
            prev_space = true;
        } else {
            out.push(c);
            prev_space = false;
        }
    }
    let n = out.chars().count();
    if n == 0 || n > MAX_SURFACE_CHARS {
        return Err(KotoError::invalid_input(format!(
            "surface {input:?} must be 1..={MAX_SURFACE_CHARS} characters"
        )));
    }
    Ok(out)
}

/// Key used to detect *notation variants* (表記ゆれ) of the same term:
/// NFKC + lowercase + remove spaces, `-`, `_`, `.` and `・`.
/// `PostgreSQL`, `postgresql`, `Postgre SQL` share a key.
pub fn variant_key(surface: &str) -> String {
    surface
        .nfkc()
        .flat_map(|c| c.to_lowercase())
        .filter(|c| !c.is_whitespace() && !matches!(c, '-' | '_' | '.' | '・'))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn katakana_to_hiragana() {
        assert_eq!(to_hiragana("クバネテス"), "くばねてす");
        assert_eq!(to_hiragana("ポストグレス"), "ぽすとぐれす");
        assert_eq!(to_hiragana("ヴ"), "ゔ");
        assert_eq!(to_hiragana("データー"), "でーたー");
    }

    #[test]
    fn hiragana_to_katakana_roundtrip_basic() {
        assert_eq!(to_katakana("くろーどこーど"), "クロードコード");
    }

    #[test]
    fn normalize_reading_accepts_katakana_and_halfwidth() {
        assert_eq!(normalize_reading("オニックス").unwrap(), "おにっくす");
        assert_eq!(normalize_reading("ｵﾆｯｸｽ").unwrap(), "おにっくす");
        assert_eq!(normalize_reading(" ぎっと はぶ ").unwrap(), "ぎっとはぶ");
        assert_eq!(normalize_reading("ゼロ・ショット").unwrap(), "ぜろしょっと");
        assert_eq!(normalize_reading("ら〜ま").unwrap(), "らーま");
    }

    #[test]
    fn normalize_reading_rejects_non_kana() {
        assert!(normalize_reading("").is_err());
        assert!(normalize_reading("abc").is_err());
        assert!(normalize_reading("漢字").is_err());
        assert!(normalize_reading("ーあ").is_err());
        assert!(normalize_reading(&"あ".repeat(MAX_READING_CHARS + 1)).is_err());
    }

    #[test]
    fn surface_normalization() {
        assert_eq!(
            normalize_surface("  Claude   Code ").unwrap(),
            "Claude Code"
        );
        assert!(normalize_surface("a\u{0000}b").is_err());
        assert!(normalize_surface("   ").is_err());
    }

    #[test]
    fn variant_keys_group_notation_variants() {
        assert_eq!(variant_key("PostgreSQL"), variant_key("postgresql"));
        assert_eq!(variant_key("Zero-Shot"), variant_key("zero shot"));
        assert_eq!(variant_key("llama.cpp"), variant_key("llamacpp"));
        assert_ne!(variant_key("React"), variant_key("Redux"));
    }

    #[test]
    fn char_classes() {
        assert!(is_kanji('漢') && is_kanji('々'));
        assert!(!is_kanji('あ'));
        assert!(is_hiragana('ゔ') && !is_hiragana('ア'));
        assert!(is_katakana('ア') && !is_katakana('ー'));
    }

    proptest! {
        #[test]
        fn hiragana_katakana_roundtrip(s in "[ぁ-ゖ]{1,30}") {
            prop_assert_eq!(to_hiragana(&to_katakana(&s)), s);
        }

        #[test]
        fn normalized_readings_are_idempotent(s in "[ァ-ヶぁ-ゖ]{1,30}") {
            if let Ok(r) = normalize_reading(&s) {
                prop_assert!(is_valid_reading(&r));
                prop_assert_eq!(normalize_reading(&r).unwrap(), r);
            }
        }

        #[test]
        fn normalize_surface_never_panics(s in ".{0,200}") {
            let _ = normalize_surface(&s);
        }
    }
}
