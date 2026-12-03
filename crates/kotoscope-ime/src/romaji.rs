//! Romaji → kana conversion.
//!
//! The conversion table ([`TABLE`]) is data written for KotoScope (it is not copied from
//! Mozc or any other IME). Conversion is incremental: keys are fed one at a time into a
//! *pending* buffer, and complete syllables are emitted as [`Atom`]s. Keys that cannot
//! start any table entry stay as [`AtomKind::Literal`] ASCII, which is how
//! modeless English input (`kubernetes` → `くべrねてs`) is detected later.
//!
//! Rules on top of the table:
//! - a doubled consonant (`kka`, `tte`, also `tch`) emits `っ`;
//! - `n` followed by a key that cannot continue a な-row syllable emits `ん`
//!   (`kanji` → `かんじ`); `nn`, `n'` and `xn` are explicit `ん`;
//! - uppercase ASCII is folded to lowercase (the composer handles Shift+letter itself).

use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

/// Kind of a composed unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AtomKind {
    /// Produced by the romaji table (kana, `ー`, `、`, `。`, symbols).
    Kana,
    /// Typed character that could not be converted (stray consonant, digit, other).
    Literal,
}

/// One displayed character of the composition and the keys that produced it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Atom {
    /// Displayed character (hiragana for kana atoms).
    pub text: char,
    /// Typed keys. Empty for the 2nd+ character of a multi-character output
    /// (e.g. `ゃ` in `きゃ`, whose keys `kya` are stored on `き`).
    pub raw: String,
    /// Origin of the atom.
    pub kind: AtomKind,
}

impl Atom {
    /// A literal (unconverted) character typed as-is.
    pub fn literal(c: char) -> Self {
        Atom {
            text: c,
            raw: c.to_string(),
            kind: AtomKind::Literal,
        }
    }

    /// `true` for an unconverted ASCII letter (the signal for modeless English input).
    pub fn is_literal_letter(&self) -> bool {
        self.kind == AtomKind::Literal && self.text.is_ascii_alphabetic()
    }
}

/// The romaji table: `(keys, kana)`. Keys are lowercase ASCII.
///
/// When several keys produce the same kana, the **first** one is used for the reverse
/// conversion ([`kana_to_romaji`]), so Hepburn spellings come first.
#[rustfmt::skip]
pub const TABLE: &[(&str, &str)] = &[
    // vowels
    ("a", "あ"), ("i", "い"), ("u", "う"), ("e", "え"), ("o", "お"),
    // k
    ("ka", "か"), ("ki", "き"), ("ku", "く"), ("ke", "け"), ("ko", "こ"),
    ("kya", "きゃ"), ("kyi", "きぃ"), ("kyu", "きゅ"), ("kye", "きぇ"), ("kyo", "きょ"),
    // s
    ("sa", "さ"), ("shi", "し"), ("si", "し"), ("su", "す"), ("se", "せ"), ("so", "そ"),
    ("sha", "しゃ"), ("shu", "しゅ"), ("she", "しぇ"), ("sho", "しょ"),
    ("sya", "しゃ"), ("syi", "しぃ"), ("syu", "しゅ"), ("sye", "しぇ"), ("syo", "しょ"),
    // t
    ("ta", "た"), ("chi", "ち"), ("ti", "ち"), ("tsu", "つ"), ("tu", "つ"), ("te", "て"), ("to", "と"),
    ("cha", "ちゃ"), ("chu", "ちゅ"), ("che", "ちぇ"), ("cho", "ちょ"),
    ("tya", "ちゃ"), ("tyi", "ちぃ"), ("tyu", "ちゅ"), ("tye", "ちぇ"), ("tyo", "ちょ"),
    ("cya", "ちゃ"), ("cyi", "ちぃ"), ("cyu", "ちゅ"), ("cye", "ちぇ"), ("cyo", "ちょ"),
    ("tsa", "つぁ"), ("tsi", "つぃ"), ("tse", "つぇ"), ("tso", "つぉ"),
    ("tha", "てゃ"), ("thi", "てぃ"), ("thu", "てゅ"), ("the", "てぇ"), ("tho", "てょ"),
    ("twa", "とぁ"), ("twi", "とぃ"), ("twu", "とぅ"), ("twe", "とぇ"), ("two", "とぉ"),
    // n
    ("na", "な"), ("ni", "に"), ("nu", "ぬ"), ("ne", "ね"), ("no", "の"),
    ("nya", "にゃ"), ("nyi", "にぃ"), ("nyu", "にゅ"), ("nye", "にぇ"), ("nyo", "にょ"),
    ("nn", "ん"), ("n'", "ん"), ("xn", "ん"),
    // h / f
    ("ha", "は"), ("hi", "ひ"), ("fu", "ふ"), ("hu", "ふ"), ("he", "へ"), ("ho", "ほ"),
    ("hya", "ひゃ"), ("hyi", "ひぃ"), ("hyu", "ひゅ"), ("hye", "ひぇ"), ("hyo", "ひょ"),
    ("fa", "ふぁ"), ("fi", "ふぃ"), ("fe", "ふぇ"), ("fo", "ふぉ"),
    ("fya", "ふゃ"), ("fyu", "ふゅ"), ("fyo", "ふょ"),
    // m
    ("ma", "ま"), ("mi", "み"), ("mu", "む"), ("me", "め"), ("mo", "も"),
    ("mya", "みゃ"), ("myi", "みぃ"), ("myu", "みゅ"), ("mye", "みぇ"), ("myo", "みょ"),
    // y
    ("ya", "や"), ("yu", "ゆ"), ("yo", "よ"), ("ye", "いぇ"),
    // r
    ("ra", "ら"), ("ri", "り"), ("ru", "る"), ("re", "れ"), ("ro", "ろ"),
    ("rya", "りゃ"), ("ryi", "りぃ"), ("ryu", "りゅ"), ("rye", "りぇ"), ("ryo", "りょ"),
    // w
    ("wa", "わ"), ("wo", "を"), ("wi", "うぃ"), ("we", "うぇ"),
    ("wha", "うぁ"), ("whi", "うぃ"), ("whu", "う"), ("whe", "うぇ"), ("who", "うぉ"),
    ("wyi", "ゐ"), ("wye", "ゑ"),
    // g
    ("ga", "が"), ("gi", "ぎ"), ("gu", "ぐ"), ("ge", "げ"), ("go", "ご"),
    ("gya", "ぎゃ"), ("gyi", "ぎぃ"), ("gyu", "ぎゅ"), ("gye", "ぎぇ"), ("gyo", "ぎょ"),
    ("gwa", "ぐぁ"),
    // z / j
    ("za", "ざ"), ("ji", "じ"), ("zi", "じ"), ("zu", "ず"), ("ze", "ぜ"), ("zo", "ぞ"),
    ("ja", "じゃ"), ("ju", "じゅ"), ("je", "じぇ"), ("jo", "じょ"),
    ("jya", "じゃ"), ("jyi", "じぃ"), ("jyu", "じゅ"), ("jye", "じぇ"), ("jyo", "じょ"),
    ("zya", "じゃ"), ("zyi", "じぃ"), ("zyu", "じゅ"), ("zye", "じぇ"), ("zyo", "じょ"),
    // d
    ("da", "だ"), ("di", "ぢ"), ("du", "づ"), ("de", "で"), ("do", "ど"),
    ("dya", "ぢゃ"), ("dyi", "ぢぃ"), ("dyu", "ぢゅ"), ("dye", "ぢぇ"), ("dyo", "ぢょ"),
    ("dha", "でゃ"), ("dhi", "でぃ"), ("dhu", "でゅ"), ("dhe", "でぇ"), ("dho", "でょ"),
    ("dwa", "どぁ"), ("dwi", "どぃ"), ("dwu", "どぅ"), ("dwe", "どぇ"), ("dwo", "どぉ"),
    // b / p
    ("ba", "ば"), ("bi", "び"), ("bu", "ぶ"), ("be", "べ"), ("bo", "ぼ"),
    ("bya", "びゃ"), ("byi", "びぃ"), ("byu", "びゅ"), ("bye", "びぇ"), ("byo", "びょ"),
    ("pa", "ぱ"), ("pi", "ぴ"), ("pu", "ぷ"), ("pe", "ぺ"), ("po", "ぽ"),
    ("pya", "ぴゃ"), ("pyi", "ぴぃ"), ("pyu", "ぴゅ"), ("pye", "ぴぇ"), ("pyo", "ぴょ"),
    // v
    ("vu", "ゔ"), ("va", "ゔぁ"), ("vi", "ゔぃ"), ("ve", "ゔぇ"), ("vo", "ゔぉ"),
    ("vya", "ゔゃ"), ("vyu", "ゔゅ"), ("vyo", "ゔょ"),
    // q / c (non-Hepburn conveniences)
    ("qa", "くぁ"), ("qi", "くぃ"), ("qu", "く"), ("qe", "くぇ"), ("qo", "くぉ"),
    ("ca", "か"), ("ci", "し"), ("cu", "く"), ("ce", "せ"), ("co", "こ"),
    // small kana
    ("xa", "ぁ"), ("xi", "ぃ"), ("xu", "ぅ"), ("xe", "ぇ"), ("xo", "ぉ"),
    ("la", "ぁ"), ("li", "ぃ"), ("lu", "ぅ"), ("le", "ぇ"), ("lo", "ぉ"),
    ("xya", "ゃ"), ("xyu", "ゅ"), ("xyo", "ょ"), ("lya", "ゃ"), ("lyu", "ゅ"), ("lyo", "ょ"),
    ("xtu", "っ"), ("xtsu", "っ"), ("ltu", "っ"), ("ltsu", "っ"),
    ("xwa", "ゎ"), ("lwa", "ゎ"), ("xka", "ゕ"), ("xke", "ゖ"), ("lka", "ゕ"), ("lke", "ゖ"),
    // punctuation and symbols
    ("-", "ー"), (",", "、"), (".", "。"), ("[", "「"), ("]", "」"), ("/", "・"), ("~", "〜"),
    ("z/", "・"), ("z.", "…"), ("z,", "‥"), ("z-", "〜"), ("z[", "『"), ("z]", "』"),
    ("zh", "←"), ("zj", "↓"), ("zk", "↑"), ("zl", "→"),
];

struct Index {
    exact: HashMap<&'static str, &'static str>,
    /// Proper prefixes of table keys (keys that must wait for more input).
    prefixes: HashSet<&'static str>,
    /// kana → preferred keys.
    reverse: HashMap<&'static str, &'static str>,
}

fn index() -> &'static Index {
    static INDEX: OnceLock<Index> = OnceLock::new();
    INDEX.get_or_init(|| {
        let mut exact = HashMap::with_capacity(TABLE.len());
        let mut prefixes = HashSet::new();
        let mut reverse = HashMap::new();
        for (key, kana) in TABLE {
            exact.insert(*key, *kana);
            reverse.entry(*kana).or_insert(*key);
            for (i, _) in key.char_indices().skip(1) {
                prefixes.insert(&key[..i]);
            }
        }
        Index {
            exact,
            prefixes,
            reverse,
        }
    })
}

fn is_consonant(c: char) -> bool {
    c.is_ascii_lowercase() && !matches!(c, 'a' | 'i' | 'u' | 'e' | 'o')
}

fn emit_kana(kana: &str, raw: &str, out: &mut Vec<Atom>) {
    for (i, ch) in kana.chars().enumerate() {
        out.push(Atom {
            text: ch,
            raw: if i == 0 {
                raw.to_string()
            } else {
                String::new()
            },
            kind: AtomKind::Kana,
        });
    }
}

/// Feed one typed character into `pending`, appending completed atoms to `out`.
///
/// After the call, `pending` holds keys that may still become a syllable (e.g. `k`, `ky`,
/// `n`). The displayed length (`out` + `pending`) grows by at most one per call.
pub fn feed(pending: &mut String, c: char, out: &mut Vec<Atom>) {
    pending.push(c.to_ascii_lowercase());
    resolve(pending, out, false);
}

/// Flush `pending` at the end of input: a lone `n` becomes `ん`, anything else that is not
/// a complete syllable becomes literal characters.
pub fn flush(pending: &mut String, out: &mut Vec<Atom>) {
    resolve(pending, out, true);
}

fn resolve(pending: &mut String, out: &mut Vec<Atom>, flushing: bool) {
    let idx = index();
    while let Some(first) = pending.chars().next() {
        if !flushing && idx.prefixes.contains(pending.as_str()) {
            return;
        }
        if let Some(kana) = idx.exact.get(pending.as_str()) {
            emit_kana(kana, pending, out);
            pending.clear();
            return;
        }
        let second = pending.chars().nth(1);
        if let Some(second) = second {
            if is_consonant(first)
                && first != 'n'
                && (second == first || (first, second) == ('t', 'c'))
            {
                emit_kana("っ", &first.to_string(), out);
                pending.remove(0);
                continue;
            }
        }
        // Longest complete syllable at the start (e.g. a key that is both exact and a prefix).
        let cuts: Vec<usize> = pending.char_indices().skip(1).map(|(i, _)| i).collect();
        let longest = cuts
            .into_iter()
            .rev()
            .find_map(|i| idx.exact.get(&pending[..i]).map(|kana| (i, *kana)));
        if let Some((len, kana)) = longest {
            let raw: String = pending.drain(..len).collect();
            emit_kana(kana, &raw, out);
            continue;
        }
        pending.remove(0);
        if first == 'n' {
            emit_kana("ん", "n", out);
        } else {
            out.push(Atom::literal(first));
        }
    }
}

/// Convert a whole romaji string (feed every character, then flush).
pub fn romaji_to_kana(input: &str) -> String {
    let mut pending = String::new();
    let mut out = Vec::with_capacity(input.len());
    for c in input.chars() {
        feed(&mut pending, c, &mut out);
    }
    flush(&mut pending, &mut out);
    out.iter().map(|a| a.text).collect()
}

fn reverse_unit(chars: &[char], i: usize, buf: &mut String) -> Option<(usize, &'static str)> {
    let idx = index();
    for len in [2usize, 1] {
        if i + len > chars.len() {
            continue;
        }
        buf.clear();
        buf.extend(&chars[i..i + len]);
        if let Some(key) = idx.reverse.get(buf.as_str()) {
            return Some((len, key));
        }
    }
    None
}

/// Reverse conversion (kana → romaji) used for the half-/full-width alphanumeric
/// candidates of a kana reading. Uses Hepburn spellings, `っ` doubles the next consonant,
/// `ん` is `n` (or `n'` before a vowel or `y`). Other characters are kept as-is.
pub fn kana_to_romaji(kana: &str) -> String {
    let chars: Vec<char> = kana.chars().collect();
    let mut out = String::with_capacity(chars.len() * 2);
    let mut buf = String::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == 'っ' || c == 'ん' {
            let next = reverse_unit(&chars, i + 1, &mut buf).and_then(|(_, k)| k.chars().next());
            match (c, next) {
                ('っ', Some(n)) if is_consonant(n) => out.push(n),
                ('っ', _) => out.push_str("xtu"),
                (_, Some('a' | 'i' | 'u' | 'e' | 'o' | 'y')) => out.push_str("n'"),
                _ => out.push('n'),
            }
            i += 1;
            continue;
        }
        match reverse_unit(&chars, i, &mut buf) {
            Some((len, key)) => {
                out.push_str(key);
                i += len;
            }
            None => {
                out.push(c);
                i += 1;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn k(s: &str) -> String {
        romaji_to_kana(s)
    }

    #[test]
    fn vowels_and_basic_rows() {
        assert_eq!(k("aiueo"), "あいうえお");
        assert_eq!(k("kakikukeko"), "かきくけこ");
        assert_eq!(k("sashisuseso"), "さしすせそ");
        assert_eq!(k("tachitsuteto"), "たちつてと");
        assert_eq!(k("naninuneno"), "なにぬねの");
        assert_eq!(k("hahifuheho"), "はひふへほ");
        assert_eq!(k("mamimumemo"), "まみむめも");
        assert_eq!(k("yayuyo"), "やゆよ");
        assert_eq!(k("rarirurero"), "らりるれろ");
        assert_eq!(k("wawo"), "わを");
        assert_eq!(k("gagigugego"), "がぎぐげご");
        assert_eq!(k("zajizuzezo"), "ざじずぜぞ");
        assert_eq!(k("dadidudedo"), "だぢづでど");
        assert_eq!(k("babibubebo"), "ばびぶべぼ");
        assert_eq!(k("papipupepo"), "ぱぴぷぺぽ");
    }

    #[test]
    fn kunrei_and_alternative_spellings() {
        assert_eq!(k("sitihuzi"), "しちふじ");
        assert_eq!(k("syatyazya"), "しゃちゃじゃ");
        assert_eq!(k("tu"), "つ");
        assert_eq!(k("ca ci cu ce co"), "か し く せ こ");
    }

    #[test]
    fn youon() {
        assert_eq!(k("kyakyukyo"), "きゃきゅきょ");
        assert_eq!(k("shashushesho"), "しゃしゅしぇしょ");
        assert_eq!(k("chachucho"), "ちゃちゅちょ");
        assert_eq!(k("jajujo"), "じゃじゅじょ");
        assert_eq!(k("nyahyamyaryagyabyapya"), "にゃひゃみゃりゃぎゃびゃぴゃ");
        assert_eq!(k("thidhi"), "てぃでぃ");
        assert_eq!(k("fafifefo"), "ふぁふぃふぇふぉ");
        assert_eq!(k("vavivuvevo"), "ゔぁゔぃゔゔぇゔぉ");
        assert_eq!(k("wiwe"), "うぃうぇ");
    }

    #[test]
    fn n_handling() {
        assert_eq!(k("nn"), "ん");
        assert_eq!(k("n'a"), "んあ");
        assert_eq!(k("kanji"), "かんじ");
        assert_eq!(k("shinbun"), "しんぶん");
        assert_eq!(k("konnnichiha"), "こんにちは");
        assert_eq!(k("kinyuu"), "きにゅう");
        assert_eq!(k("xn"), "ん");
    }

    #[test]
    fn sokuon_by_doubled_consonant() {
        assert_eq!(k("kka"), "っか");
        assert_eq!(k("matte"), "まって");
        assert_eq!(k("zasshi"), "ざっし");
        assert_eq!(k("macchi"), "まっち");
        assert_eq!(k("matcha"), "まっちゃ");
        assert_eq!(k("ippai"), "いっぱい");
    }

    #[test]
    fn small_kana() {
        assert_eq!(k("xaxixuxexo"), "ぁぃぅぇぉ");
        assert_eq!(k("lalilulelo"), "ぁぃぅぇぉ");
        assert_eq!(k("xyaxyuxyo"), "ゃゅょ");
        assert_eq!(k("xtultuxtsu"), "っっっ");
        assert_eq!(k("xwa"), "ゎ");
    }

    #[test]
    fn symbols() {
        assert_eq!(k("ra-men"), "らーめん");
        assert_eq!(k("a,i."), "あ、い。");
        assert_eq!(k("z/z.z,z-"), "・…‥〜");
        assert_eq!(k("zhzjzkzl"), "←↓↑→");
        assert_eq!(k("[a]"), "「あ」");
    }

    #[test]
    fn unconvertible_letters_stay_as_ascii() {
        assert_eq!(k("kubernetes"), "くべrねてs");
        assert_eq!(k("q"), "q");
        assert_eq!(k("k1"), "k1");
        assert_eq!(k("123"), "123");
        assert_eq!(k("@"), "@");
    }

    #[test]
    fn pending_consonant_is_kept_until_flush() {
        let mut p = String::new();
        let mut out = Vec::new();
        feed(&mut p, 'k', &mut out);
        assert!(out.is_empty());
        assert_eq!(p, "k");
        feed(&mut p, 'y', &mut out);
        assert_eq!(p, "ky");
        feed(&mut p, 'a', &mut out);
        assert!(p.is_empty());
        let text: String = out.iter().map(|a| a.text).collect();
        assert_eq!(text, "きゃ");
        assert_eq!(out[0].raw, "kya");
        assert_eq!(out[1].raw, "");
        assert_eq!(out[0].kind, AtomKind::Kana);
    }

    #[test]
    fn flush_turns_trailing_n_into_kana_and_keeps_other_consonants() {
        let mut out = Vec::new();
        let mut p = "n".to_string();
        flush(&mut p, &mut out);
        assert!(p.is_empty());
        assert_eq!(out[0].text, 'ん');
        assert_eq!(out[0].raw, "n");

        let mut out = Vec::new();
        let mut p = "ky".to_string();
        flush(&mut p, &mut out);
        assert_eq!(out.iter().map(|a| a.text).collect::<String>(), "ky");
        assert!(out.iter().all(|a| a.kind == AtomKind::Literal));
    }

    #[test]
    fn raw_keys_are_preserved_for_sokuon() {
        let mut p = String::new();
        let mut out = Vec::new();
        for c in "kka".chars() {
            feed(&mut p, c, &mut out);
        }
        let raw: String = out.iter().map(|a| a.raw.as_str()).collect();
        assert_eq!(raw, "kka");
    }

    #[test]
    fn uppercase_is_folded() {
        assert_eq!(k("KA"), "か");
    }

    #[test]
    fn reverse_conversion() {
        assert_eq!(kana_to_romaji("かいしゃ"), "kaisha");
        assert_eq!(kana_to_romaji("しんぶん"), "shinbun");
        assert_eq!(kana_to_romaji("きんえん"), "kin'en");
        assert_eq!(kana_to_romaji("まって"), "matte");
        assert_eq!(kana_to_romaji("まっちゃ"), "maccha");
        assert_eq!(kana_to_romaji("らーめん"), "ra-men");
        assert_eq!(kana_to_romaji("っ"), "xtu");
        assert_eq!(kana_to_romaji("ん"), "n");
        assert_eq!(kana_to_romaji("こんにちは"), "konnichiha");
        assert_eq!(kana_to_romaji("きんゆう"), "kin'yuu");
        assert_eq!(kana_to_romaji("abc"), "abc");
        assert_eq!(kana_to_romaji("あ、"), "a,");
    }

    #[test]
    fn table_outputs_never_grow_the_preedit() {
        for (key, kana) in TABLE {
            assert!(
                kana.chars().count() <= key.chars().count(),
                "{key} -> {kana}"
            );
            assert!(key.chars().all(|c| c.is_ascii() && !c.is_ascii_uppercase()));
        }
    }

    #[test]
    fn table_keys_are_unique() {
        let mut keys: Vec<&str> = TABLE.iter().map(|(k, _)| *k).collect();
        keys.sort_unstable();
        let n = keys.len();
        keys.dedup();
        assert_eq!(n, keys.len());
    }
}
