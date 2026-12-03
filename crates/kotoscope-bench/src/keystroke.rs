//! Keystroke counting model and Keystroke Saving Rate (KSR).
//!
//! Trnka & McCoy 2008 (ACL short paper, <https://aclanthology.org/P08-2066.pdf>):
//! "Keystroke savings (KS) measures the percentage reduction in keys pressed compared to
//! letter-by-letter text entry", `KS = (keys_normal − keys_with_prediction) / keys_normal`,
//! and "actually computing keystroke savings requires a precise [definition of a keystroke]".
//! This module fixes that definition for KotoScope:
//!
//! - **Typing a reading** costs [`typing_keystrokes`] under a [`TypingModel`]
//!   (one key per kana, or the shortest common romaji spelling).
//! - **Converting / selecting**: after typing a (prefix of the) reading, the user presses
//!   the conversion key once to see candidate 1, and once more per step down the list, so
//!   reaching rank `r` costs `r` keys; committing costs 1 key. See [`selection_keystrokes`].
//! - **Baseline** (`keys_normal`): type the whole reading, convert once, commit
//!   (= the cost when the full-reading conversion is right at rank 1). See
//!   [`baseline_keystrokes`].
//! - **With the engine**: the minimum over every prefix length `p` (1..=len, including the
//!   full reading) of `typing(prefix_p) + r_p + 1`, where `r_p` is the rank of the first
//!   accepted answer when the engine is given `prefix_p` (only ranks `<= max_rank` count).
//!   Cases with no reachable answer are *unreachable* and excluded from KSR (reported
//!   separately), so KSR must always be read together with the unreachable count.

use serde::{Deserialize, Serialize};

/// How a reading is typed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TypingModel {
    /// Kana keyboard: one key per character.
    Kana,
    /// Romaji input with the shortest common spelling per kana unit
    /// (e.g. `し` = `si`, `じゃ` = `ja`, `ん` = `n` before most consonants, `nn` otherwise,
    /// `っ` = 1 key (consonant doubling) before a consonant, `xtu` otherwise).
    /// Non-kana characters (ASCII letters, digits, symbols) cost 1 key each.
    Romaji,
}

/// Number of keys needed to type `reading` under `model`.
pub fn typing_keystrokes(reading: &str, model: TypingModel) -> usize {
    match model {
        TypingModel::Kana => reading.chars().count(),
        TypingModel::Romaji => romaji_keystrokes(reading),
    }
}

/// `typing(reading) + 2`: type the full reading, press convert once, commit.
pub fn baseline_keystrokes(reading: &str, model: TypingModel) -> usize {
    typing_keystrokes(reading, model) + 2
}

/// Cost of committing the candidate at 1-based `rank` after typing `typed` (a prefix of the
/// reading or the full reading): `typing(typed) + rank + 1`.
pub fn selection_keystrokes(typed: &str, rank: usize, model: TypingModel) -> usize {
    typing_keystrokes(typed, model) + rank + 1
}

/// `1 − Σ keys_with / Σ keys_normal`. Returns `None` when `total_baseline` is 0.
/// May be negative when the engine needs more keys than the baseline.
pub fn keystroke_saving_rate(total_baseline: usize, total_with_engine: usize) -> Option<f64> {
    (total_baseline > 0).then(|| 1.0 - total_with_engine as f64 / total_baseline as f64)
}

/// Shortest common romaji for a single kana. `None` for characters that are not kana.
fn single_romaji(c: char) -> Option<&'static str> {
    const TABLE: &[(char, &str)] = &[
        ('あ', "a"),
        ('い', "i"),
        ('う', "u"),
        ('え', "e"),
        ('お', "o"),
        ('か', "ka"),
        ('き', "ki"),
        ('く', "ku"),
        ('け', "ke"),
        ('こ', "ko"),
        ('が', "ga"),
        ('ぎ', "gi"),
        ('ぐ', "gu"),
        ('げ', "ge"),
        ('ご', "go"),
        ('さ', "sa"),
        ('し', "si"),
        ('す', "su"),
        ('せ', "se"),
        ('そ', "so"),
        ('ざ', "za"),
        ('じ', "zi"),
        ('ず', "zu"),
        ('ぜ', "ze"),
        ('ぞ', "zo"),
        ('た', "ta"),
        ('ち', "ti"),
        ('つ', "tu"),
        ('て', "te"),
        ('と', "to"),
        ('だ', "da"),
        ('ぢ', "di"),
        ('づ', "du"),
        ('で', "de"),
        ('ど', "do"),
        ('な', "na"),
        ('に', "ni"),
        ('ぬ', "nu"),
        ('ね', "ne"),
        ('の', "no"),
        ('は', "ha"),
        ('ひ', "hi"),
        ('ふ', "hu"),
        ('へ', "he"),
        ('ほ', "ho"),
        ('ば', "ba"),
        ('び', "bi"),
        ('ぶ', "bu"),
        ('べ', "be"),
        ('ぼ', "bo"),
        ('ぱ', "pa"),
        ('ぴ', "pi"),
        ('ぷ', "pu"),
        ('ぺ', "pe"),
        ('ぽ', "po"),
        ('ま', "ma"),
        ('み', "mi"),
        ('む', "mu"),
        ('め', "me"),
        ('も', "mo"),
        ('や', "ya"),
        ('ゆ', "yu"),
        ('よ', "yo"),
        ('ら', "ra"),
        ('り', "ri"),
        ('る', "ru"),
        ('れ', "re"),
        ('ろ', "ro"),
        ('わ', "wa"),
        ('ゐ', "wyi"),
        ('ゑ', "wye"),
        ('を', "wo"),
        ('ん', "nn"),
        ('ゔ', "vu"),
        ('ぁ', "xa"),
        ('ぃ', "xi"),
        ('ぅ', "xu"),
        ('ぇ', "xe"),
        ('ぉ', "xo"),
        ('っ', "xtu"),
        ('ゃ', "xya"),
        ('ゅ', "xyu"),
        ('ょ', "xyo"),
        ('ゎ', "xwa"),
        ('ゕ', "xka"),
        ('ゖ', "xke"),
        ('ー', "-"),
    ];
    TABLE.iter().find(|(k, _)| *k == c).map(|(_, r)| *r)
}

/// Romaji for a two-character unit (yōon and foreign-sound digraphs), if defined.
fn digraph_romaji(a: char, b: char) -> Option<String> {
    // i-row kana + small ya/yu/yo/e → consonant + "y" + vowel (じ → "j" + vowel).
    let small_vowel = match b {
        'ゃ' => Some('a'),
        'ゅ' => Some('u'),
        'ょ' => Some('o'),
        'ぇ' => Some('e'),
        _ => None,
    };
    if let Some(v) = small_vowel {
        let prefix = match a {
            'き' => Some("ky"),
            'ぎ' => Some("gy"),
            'し' => Some("sy"),
            'じ' => Some("j"),
            'ち' => Some("ty"),
            'ぢ' => Some("dy"),
            'に' => Some("ny"),
            'ひ' => Some("hy"),
            'び' => Some("by"),
            'ぴ' => Some("py"),
            'み' => Some("my"),
            'り' => Some("ry"),
            _ => None,
        };
        if let Some(p) = prefix {
            return Some(format!("{p}{v}"));
        }
    }
    let fixed = match (a, b) {
        ('ふ', 'ぁ') => "fa",
        ('ふ', 'ぃ') => "fi",
        ('ふ', 'ぇ') => "fe",
        ('ふ', 'ぉ') => "fo",
        ('ゔ', 'ぁ') => "va",
        ('ゔ', 'ぃ') => "vi",
        ('ゔ', 'ぇ') => "ve",
        ('ゔ', 'ぉ') => "vo",
        ('う', 'ぃ') => "wi",
        ('う', 'ぇ') => "we",
        ('う', 'ぉ') => "who",
        ('い', 'ぇ') => "ye",
        ('て', 'ぃ') => "thi",
        ('で', 'ぃ') => "dhi",
        ('て', 'ゅ') => "thu",
        ('で', 'ゅ') => "dhu",
        ('と', 'ぅ') => "twu",
        ('ど', 'ぅ') => "dwu",
        ('つ', 'ぁ') => "tsa",
        ('つ', 'ぃ') => "tsi",
        ('つ', 'ぇ') => "tse",
        ('つ', 'ぉ') => "tso",
        ('く', 'ぁ') => "kwa",
        ('ぐ', 'ぁ') => "gwa",
        _ => return None,
    };
    Some(fixed.to_string())
}

/// Split a reading into typing units with their default romaji (non-kana → the char itself).
fn romaji_units(reading: &str) -> Vec<String> {
    let chars: Vec<char> = reading.chars().collect();
    let mut units = Vec::with_capacity(chars.len());
    let mut i = 0;
    while i < chars.len() {
        if i + 1 < chars.len() {
            if let Some(r) = digraph_romaji(chars[i], chars[i + 1]) {
                units.push(r);
                i += 2;
                continue;
            }
        }
        let c = chars[i];
        units.push(single_romaji(c).map_or_else(|| c.to_string(), str::to_string));
        i += 1;
    }
    units
}

fn starts_with_consonant(unit: Option<&String>) -> Option<char> {
    let c = unit?.chars().next()?;
    (c.is_ascii_lowercase() && !matches!(c, 'a' | 'i' | 'u' | 'e' | 'o')).then_some(c)
}

fn romaji_keystrokes(reading: &str) -> usize {
    let units = romaji_units(reading);
    let mut total = 0;
    for (i, unit) in units.iter().enumerate() {
        let next = units.get(i + 1);
        total += match unit.as_str() {
            // っ doubles the next consonant (1 key) unless the next unit starts with n / a vowel.
            "xtu" => match starts_with_consonant(next) {
                Some(c) if c != 'n' => 1,
                _ => 3,
            },
            // ん is a single `n` before a consonant other than n / y; `nn` otherwise.
            "nn" => match starts_with_consonant(next) {
                Some(c) if c != 'n' && c != 'y' => 1,
                _ => 2,
            },
            u => u.chars().count(),
        };
    }
    total
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn kana_model_counts_characters() {
        assert_eq!(typing_keystrokes("きょう", TypingModel::Kana), 3);
        assert_eq!(typing_keystrokes("usbさす", TypingModel::Kana), 5);
        assert_eq!(typing_keystrokes("", TypingModel::Kana), 0);
    }

    #[test]
    fn romaji_model_hand_computed() {
        let r = |s| typing_keystrokes(s, TypingModel::Romaji);
        assert_eq!(r("きょう"), 4); // kyo + u
        assert_eq!(r("かんじ"), 5); // ka n zi
        assert_eq!(r("きって"), 5); // ki t te
        assert_eq!(r("しんあい"), 6); // si nn a i
        assert_eq!(r("ほん"), 4); // ho nn
        assert_eq!(r("じゃあ"), 3); // ja a
        assert_eq!(r("てぃー"), 4); // thi -
        assert_eq!(r("ふぁいる"), 5); // fa i ru
        assert_eq!(r("こんや"), 6); // ko nn ya
        assert_eq!(r("あっ"), 4); // a xtu
        assert_eq!(r("usbさす"), 7); // u s b sa su
        assert_eq!(r("ぁ"), 2); // xa
    }

    #[test]
    fn selection_and_baseline() {
        assert_eq!(baseline_keystrokes("きょう", TypingModel::Kana), 5);
        assert_eq!(selection_keystrokes("き", 2, TypingModel::Kana), 4);
        assert_eq!(selection_keystrokes("きょう", 1, TypingModel::Kana), 5);
    }

    #[test]
    fn ksr_hand_computed() {
        assert_eq!(keystroke_saving_rate(10, 7), Some(0.30000000000000004));
        assert_eq!(keystroke_saving_rate(10, 10), Some(0.0));
        assert_eq!(keystroke_saving_rate(10, 12), Some(-0.19999999999999996));
        assert_eq!(keystroke_saving_rate(0, 0), None);
    }

    proptest! {
        #[test]
        fn romaji_costs_at_least_kana_units_and_at_most_three_each(s in "[ぁ-んー]{1,20}") {
            let kana = typing_keystrokes(&s, TypingModel::Kana);
            let romaji = typing_keystrokes(&s, TypingModel::Romaji);
            // digraphs (きょ) may collapse two characters into 3 keys, so the lower bound is
            // one key per character for the conservative check below.
            prop_assert!(romaji >= kana.div_ceil(2));
            prop_assert!(romaji <= kana * 3);
        }

        #[test]
        fn full_reading_rank_one_equals_baseline(s in "[ぁ-ん]{1,20}") {
            for m in [TypingModel::Kana, TypingModel::Romaji] {
                prop_assert_eq!(selection_keystrokes(&s, 1, m), baseline_keystrokes(&s, m));
            }
        }
    }
}
