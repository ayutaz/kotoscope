//! Romaji (Hepburn / Kunrei-shiki) detection and conversion: `sushi` → すし.

/// Convert a word written entirely in romaji to hiragana.
/// Returns `None` if any part of the word is not valid romaji.
#[cfg(test)]
pub(crate) fn romaji_to_hiragana(word: &str) -> Option<String> {
    parse(word).map(|p| p.kana)
}

/// Result of parsing a romaji word.
struct Parsed {
    kana: String,
    /// Number of syllables (morae excluding ん / っ).
    syllables: usize,
    /// Contains spellings that are distinctly Japanese (tsu, shi, chi, ky-, gemination, ...).
    strong: bool,
}

/// Syllable table: (romaji, kana). Longest match wins.
const TABLE: &[(&str, &str)] = &[
    // three letters
    ("kya", "きゃ"),
    ("kyu", "きゅ"),
    ("kyo", "きょ"),
    ("gya", "ぎゃ"),
    ("gyu", "ぎゅ"),
    ("gyo", "ぎょ"),
    ("sha", "しゃ"),
    ("shi", "し"),
    ("shu", "しゅ"),
    ("she", "しぇ"),
    ("sho", "しょ"),
    ("sya", "しゃ"),
    ("syu", "しゅ"),
    ("syo", "しょ"),
    ("cha", "ちゃ"),
    ("chi", "ち"),
    ("chu", "ちゅ"),
    ("che", "ちぇ"),
    ("cho", "ちょ"),
    ("tya", "ちゃ"),
    ("tyu", "ちゅ"),
    ("tyo", "ちょ"),
    ("tsu", "つ"),
    ("zya", "じゃ"),
    ("zyu", "じゅ"),
    ("zyo", "じょ"),
    ("nya", "にゃ"),
    ("nyu", "にゅ"),
    ("nyo", "にょ"),
    ("hya", "ひゃ"),
    ("hyu", "ひゅ"),
    ("hyo", "ひょ"),
    ("bya", "びゃ"),
    ("byu", "びゅ"),
    ("byo", "びょ"),
    ("pya", "ぴゃ"),
    ("pyu", "ぴゅ"),
    ("pyo", "ぴょ"),
    ("mya", "みゃ"),
    ("myu", "みゅ"),
    ("myo", "みょ"),
    ("rya", "りゃ"),
    ("ryu", "りゅ"),
    ("ryo", "りょ"),
    // two letters
    ("ka", "か"),
    ("ki", "き"),
    ("ku", "く"),
    ("ke", "け"),
    ("ko", "こ"),
    ("ga", "が"),
    ("gi", "ぎ"),
    ("gu", "ぐ"),
    ("ge", "げ"),
    ("go", "ご"),
    ("sa", "さ"),
    ("si", "し"),
    ("su", "す"),
    ("se", "せ"),
    ("so", "そ"),
    ("za", "ざ"),
    ("zi", "じ"),
    ("zu", "ず"),
    ("ze", "ぜ"),
    ("zo", "ぞ"),
    ("ja", "じゃ"),
    ("ji", "じ"),
    ("ju", "じゅ"),
    ("je", "じぇ"),
    ("jo", "じょ"),
    ("ta", "た"),
    ("ti", "ち"),
    ("tu", "つ"),
    ("te", "て"),
    ("to", "と"),
    ("da", "だ"),
    ("di", "ぢ"),
    ("du", "づ"),
    ("de", "で"),
    ("do", "ど"),
    ("na", "な"),
    ("ni", "に"),
    ("nu", "ぬ"),
    ("ne", "ね"),
    ("no", "の"),
    ("ha", "は"),
    ("hi", "ひ"),
    ("hu", "ふ"),
    ("he", "へ"),
    ("ho", "ほ"),
    ("fa", "ふぁ"),
    ("fi", "ふぃ"),
    ("fu", "ふ"),
    ("fe", "ふぇ"),
    ("fo", "ふぉ"),
    ("ba", "ば"),
    ("bi", "び"),
    ("bu", "ぶ"),
    ("be", "べ"),
    ("bo", "ぼ"),
    ("pa", "ぱ"),
    ("pi", "ぴ"),
    ("pu", "ぷ"),
    ("pe", "ぺ"),
    ("po", "ぽ"),
    ("ma", "ま"),
    ("mi", "み"),
    ("mu", "む"),
    ("me", "め"),
    ("mo", "も"),
    ("ya", "や"),
    ("yu", "ゆ"),
    ("yo", "よ"),
    ("ra", "ら"),
    ("ri", "り"),
    ("ru", "る"),
    ("re", "れ"),
    ("ro", "ろ"),
    ("wa", "わ"),
    ("wo", "を"),
    // vowels
    ("a", "あ"),
    ("i", "い"),
    ("u", "う"),
    ("e", "え"),
    ("o", "お"),
];

/// Spellings that English words rarely contain.
const STRONG: &[&str] = &[
    "tsu", "shi", "chi", "fu", "kya", "kyu", "kyo", "gyo", "ryu", "ryo", "nyu", "hyo", "sho", "ji",
];

fn parse(word: &str) -> Option<Parsed> {
    let w = word.to_ascii_lowercase();
    if w.is_empty() || !w.bytes().all(|b| b.is_ascii_lowercase() || b == b'\'') {
        return None;
    }
    let b = w.as_bytes();
    let mut i = 0;
    let mut kana = String::new();
    let mut syllables = 0;
    let mut strong = false;
    while i < b.len() {
        let c = b[i];
        if c == b'\'' {
            // `kan'i`: only valid right after n
            if i == 0 || b[i - 1] != b'n' {
                return None;
            }
            i += 1;
            continue;
        }
        let next = b.get(i + 1).copied();
        // syllabic n / m: before a consonant (not y), before ' or at the end; `nn` before a vowel.
        if c == b'n' || c == b'm' {
            let is_vowel = |x: u8| b"aeiou".contains(&x);
            let syllabic = match next {
                None => c == b'n',
                Some(b'\'') => c == b'n',
                Some(n) if c == b'm' => matches!(n, b'b' | b'p' | b'm'),
                // `nn`: the first n is ん, the second starts the next syllable.
                Some(b'n') => c == b'n',
                Some(n) => !is_vowel(n) && n != b'y',
            };
            if syllabic {
                kana.push('ん');
                i += 1;
                continue;
            }
        }
        // gemination: doubled consonant (or tch / cch) → っ
        if let Some(n) = next {
            let doubled = n == c && !b"aeioun".contains(&c);
            let tch = c == b't' && n == b'c' && b.get(i + 2) == Some(&b'h');
            if doubled || tch {
                kana.push('っ');
                strong = true;
                i += 1;
                continue;
            }
        }
        let rest = &w[i..];
        let (rom, k) = TABLE.iter().find(|(r, _)| rest.starts_with(r))?;
        if STRONG.contains(rom) {
            strong = true;
        }
        kana.push_str(k);
        syllables += 1;
        i += rom.len();
    }
    (syllables > 0).then_some(Parsed {
        kana,
        syllables,
        strong,
    })
}

/// Heuristic confidence that `word` is Japanese romaji rather than English.
/// `known_english` = the word is in the English pronunciation dictionary.
pub(crate) fn romaji_confidence(word: &str, known_english: bool) -> Option<(String, f32)> {
    let p = parse(word)?;
    let ends_like_japanese = word
        .bytes()
        .last()
        .is_some_and(|b| b"aeioun".contains(&b.to_ascii_lowercase()));
    let conf = match (known_english, p.strong, p.syllables) {
        // Not an English word and parses as romaji: most likely Japanese.
        (false, _, n) if n >= 2 && ends_like_japanese => 0.7,
        (false, _, _) => 0.45,
        // Known English word, but with distinctly Japanese spellings (sushi, tsunami).
        (true, true, n) if n >= 2 && ends_like_japanese => 0.62,
        (true, _, n) if n >= 3 && ends_like_japanese => 0.4,
        (true, _, _) => 0.2,
    };
    Some((p.kana, conf))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_hepburn_and_kunrei() {
        let cases = [
            ("sushi", "すし"),
            ("tsunami", "つなみ"),
            ("kotoba", "ことば"),
            ("mottainai", "もったいない"),
            ("toukyou", "とうきょう"),
            ("shinbun", "しんぶん"),
            ("shimbun", "しんぶん"),
            ("kan'i", "かんい"),
            ("konnichiwa", "こんにちわ"),
            ("matcha", "まっちゃ"),
            ("tyotto", "ちょっと"),
            ("hu", "ふ"),
            ("si", "し"),
            ("Toyota", "とよた"),
        ];
        for (w, k) in cases {
            assert_eq!(romaji_to_hiragana(w).as_deref(), Some(k), "{w}");
        }
    }

    #[test]
    fn rejects_non_romaji() {
        for w in ["mozc", "throttle", "rust", "cpp", "", "x", "cat"] {
            assert_eq!(romaji_to_hiragana(w), None, "{w}");
        }
    }

    #[test]
    fn japanese_looking_words_score_higher_than_english_ones() {
        let (_, ja) = romaji_confidence("mottainai", false).unwrap();
        let (_, en) = romaji_confidence("make", true).unwrap();
        assert!(ja > en, "{ja} vs {en}");
        assert!(romaji_confidence("mozc", false).is_none());
    }
}
