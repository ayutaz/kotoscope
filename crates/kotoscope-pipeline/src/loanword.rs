//! Suppress generic English words that shadow common katakana loanwords.
//!
//! Measured on the KotoScope-Bench dev split (azooKey `anco`, sentence-level conversion):
//! registering `footer` under `ふったー` makes the IME output `footer` where Japanese text
//! writes `フッター`. Such words are left to the base IME. Proper nouns (`React`, `Rust`) and
//! identifiers (`FormData`, `astro.config.mjs`) are kept.

use kotoscope_core::{kana::to_katakana, Reading, TermKind};
use std::collections::HashSet;
use std::sync::OnceLock;

/// Common katakana words (see `data/common-katakana.txt.gz` and its header for the source).
pub struct CommonKatakana {
    words: HashSet<String>,
}

impl CommonKatakana {
    /// Parse the text form (`#` comments, one word per line).
    pub fn from_text(text: &str) -> Self {
        let words = text
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .map(str::to_string)
            .collect();
        Self { words }
    }

    /// The embedded list (decompressed once).
    pub fn embedded() -> &'static CommonKatakana {
        static LIST: OnceLock<CommonKatakana> = OnceLock::new();
        LIST.get_or_init(|| {
            use std::io::Read;
            let gz: &[u8] = include_bytes!("../data/common-katakana.txt.gz");
            let mut text = String::new();
            // The file is generated and checked in; a decode failure is a build defect, and an
            // empty list only disables the filter (tested in `embedded_list_is_loaded`).
            let _ = flate2::read::GzDecoder::new(gz).read_to_string(&mut text);
            CommonKatakana::from_text(&text)
        })
    }

    /// Number of words.
    pub fn len(&self) -> usize {
        self.words.len()
    }

    /// `true` when the list is empty.
    pub fn is_empty(&self) -> bool {
        self.words.is_empty()
    }

    /// `true` when `katakana` is a common word.
    pub fn contains(&self, katakana: &str) -> bool {
        self.words.contains(katakana)
    }
}

/// A single plain word: ASCII letters (optionally hyphen-joined), no capital after the first
/// character. `footer`, `Rendering`, `server-side` qualify; `FormData`, `CR`, `index.astro`,
/// `is:inline`, `E2E` do not.
pub fn is_plain_word(surface: &str) -> bool {
    !surface.is_empty()
        && surface.split('-').all(|part| {
            let mut chars = part.chars();
            matches!(chars.next(), Some(c) if c.is_ascii_alphabetic())
                && chars.all(|c| c.is_ascii_lowercase())
        })
}

/// Decide whether an entry should be left to the base IME. `is_proper_noun` answers from a
/// curated lexicon (e.g. languages, products, companies).
pub fn shadows_loanword(
    surface: &str,
    kind: TermKind,
    readings: &[Reading],
    common: &CommonKatakana,
    is_proper_noun: &dyn Fn(&str) -> bool,
) -> bool {
    if !is_plain_word(surface) || is_proper_noun(surface) {
        return false;
    }
    // Package / project names written with a capital are proper nouns in this project.
    let capitalized = surface
        .chars()
        .next()
        .is_some_and(|c| c.is_ascii_uppercase());
    if capitalized
        && matches!(
            kind,
            TermKind::Library | TermKind::Project | TermKind::Product
        )
    {
        return false;
    }
    readings
        .iter()
        .any(|r| common.contains(&to_katakana(&r.kana)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use kotoscope_core::ReadingSource;

    fn r(kana: &str) -> Reading {
        Reading::new(kana, ReadingSource::Phoneme, 0.6).unwrap()
    }

    fn list() -> CommonKatakana {
        CommonKatakana::from_text("# header\nフッター\nレンダリング\nラスト\nバベル\nデナイ\n")
    }

    const NONE: &dyn Fn(&str) -> bool = &|_| false;

    #[test]
    fn plain_words() {
        for w in ["footer", "Rendering", "server-side", "On-demand"] {
            assert!(is_plain_word(w), "{w}");
        }
        for w in [
            "FormData",
            "CR",
            "index.astro",
            "is:inline",
            "E2E",
            "",
            "-x",
            "getX",
        ] {
            assert!(!is_plain_word(w), "{w}");
        }
    }

    #[test]
    fn generic_words_matching_common_katakana_are_shadowed() {
        let l = list();
        assert!(shadows_loanword(
            "footer",
            TermKind::TechTerm,
            &[r("ふったー")],
            &l,
            NONE
        ));
        assert!(shadows_loanword(
            "Rendering",
            TermKind::Type,
            &[r("れんだりんぐ")],
            &l,
            NONE
        ));
        assert!(shadows_loanword(
            "deny",
            TermKind::TechTerm,
            &[r("でない"), r("でにー")],
            &l,
            NONE
        ));
        // Reading not a common katakana word → kept.
        assert!(!shadows_loanword(
            "svelte",
            TermKind::TechTerm,
            &[r("すべると")],
            &l,
            NONE
        ));
    }

    #[test]
    fn proper_nouns_and_identifiers_are_kept() {
        let l = list();
        let lex = |s: &str| s == "Rust";
        assert!(!shadows_loanword(
            "Rust",
            TermKind::TechTerm,
            &[r("らすと")],
            &l,
            &lex
        ));
        assert!(!shadows_loanword(
            "Babel",
            TermKind::Library,
            &[r("ばべる")],
            &l,
            NONE
        ));
        // A lowercase package name is not treated as a proper noun by the capital rule.
        assert!(shadows_loanword(
            "babel",
            TermKind::Library,
            &[r("ばべる")],
            &l,
            NONE
        ));
        assert!(!shadows_loanword(
            "FormData",
            TermKind::Type,
            &[r("ふったー")],
            &l,
            NONE
        ));
    }

    #[test]
    fn embedded_list_is_loaded() {
        let l = CommonKatakana::embedded();
        assert!(l.len() > 10_000, "{}", l.len());
        assert!(l.contains("フォールバック"));
        assert!(!l.contains("スベルト"));
    }
}
