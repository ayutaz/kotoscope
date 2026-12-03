//! Character-width and case conversions used by F7–F10 and the generated candidates.

use kotoscope_core::kana::to_katakana;

/// Convert printable ASCII to full-width forms (`a` → `ａ`, space → U+3000).
/// Other characters are kept.
pub fn to_fullwidth_ascii(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            ' ' => '\u{3000}',
            '!'..='~' => char::from_u32(c as u32 + 0xFEE0).unwrap_or(c),
            _ => c,
        })
        .collect()
}

const FULL_KATAKANA: &str =
    "アイウエオカキクケコサシスセソタチツテトナニヌネノハヒフヘホマミムメモヤユヨラリルレロワヲンァィゥェォッャュョヮヵヶヰヱー、。「」・";
const HALF_KATAKANA: &str = "ｱｲｳｴｵｶｷｸｹｺｻｼｽｾｿﾀﾁﾂﾃﾄﾅﾆﾇﾈﾉﾊﾋﾌﾍﾎﾏﾐﾑﾒﾓﾔﾕﾖﾗﾘﾙﾚﾛﾜｦﾝｧｨｩｪｫｯｬｭｮﾜｶｹｲｴｰ､｡｢｣･";
const VOICED: &str = "ガギグゲゴザジズゼゾダヂヅデドバビブベボ";
const SEMI_VOICED: &str = "パピプペポ";

fn half_of(c: char) -> Option<char> {
    FULL_KATAKANA
        .chars()
        .position(|f| f == c)
        .and_then(|i| HALF_KATAKANA.chars().nth(i))
}

/// Convert hiragana / katakana (and Japanese punctuation) to half-width katakana.
/// Voiced kana become two characters (`ガ` → `ｶﾞ`). Other characters are kept.
pub fn to_halfwidth_katakana(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in to_katakana(s).chars() {
        let (base, mark) = if c == 'ヴ' {
            ('ウ', Some('ﾞ'))
        } else if VOICED.contains(c) {
            (char::from_u32(c as u32 - 1).unwrap_or(c), Some('ﾞ'))
        } else if SEMI_VOICED.contains(c) {
            (char::from_u32(c as u32 - 2).unwrap_or(c), Some('ﾟ'))
        } else {
            (c, None)
        };
        out.push(half_of(base).unwrap_or(base));
        if let Some(m) = mark {
            out.push(m);
        }
    }
    out
}

fn capitalized(s: &str) -> String {
    let lower = s.to_lowercase();
    let mut chars = lower.chars();
    match chars.next() {
        Some(f) => f.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// Next form in the case cycle `lower → UPPER → Capitalized → lower` of `base`
/// (used by repeated F9 / F10). Unknown `current` restarts at lowercase.
pub fn cycle_ascii_case(current: &str, base: &str) -> String {
    let mut forms = vec![base.to_lowercase(), base.to_uppercase(), capitalized(base)];
    forms.dedup();
    if forms.len() > 1 && forms.first() == forms.last() {
        forms.pop();
    }
    match forms.iter().position(|f| f == current) {
        Some(i) => forms[(i + 1) % forms.len()].clone(),
        None => forms.swap_remove(0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fullwidth_ascii() {
        assert_eq!(
            to_fullwidth_ascii("abc XYZ 123!~"),
            "ａｂｃ\u{3000}ＸＹＺ\u{3000}１２３！～"
        );
        assert_eq!(to_fullwidth_ascii("あ"), "あ");
    }

    #[test]
    fn halfwidth_katakana_with_voicing_marks() {
        assert_eq!(to_halfwidth_katakana("がっこう"), "ｶﾞｯｺｳ");
        assert_eq!(to_halfwidth_katakana("パーティー、。"), "ﾊﾟｰﾃｨｰ､｡");
        assert_eq!(to_halfwidth_katakana("ゔ「・」"), "ｳﾞ｢･｣");
        assert_eq!(to_halfwidth_katakana("abc漢"), "abc漢");
    }

    #[test]
    fn case_cycle_lower_upper_capitalized() {
        assert_eq!(cycle_ascii_case("", "github"), "github");
        assert_eq!(cycle_ascii_case("github", "github"), "GITHUB");
        assert_eq!(cycle_ascii_case("GITHUB", "github"), "Github");
        assert_eq!(cycle_ascii_case("Github", "github"), "github");
        assert_eq!(
            cycle_ascii_case("ｇｉｔｈｕｂ", "ｇｉｔｈｕｂ"),
            "ＧＩＴＨＵＢ"
        );
        assert_eq!(cycle_ascii_case("anything", "GitHub"), "github");
    }
}
