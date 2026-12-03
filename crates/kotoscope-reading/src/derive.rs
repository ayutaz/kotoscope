//! Readings for words missing from the pronunciation dictionary that can be derived
//! from known words: inflection (`sharding` = shard + -ing), prefixes (`debounce` =
//! de- + bounce) and two-word compounds (`lockfile` = lock + file).

use crate::phoneme::PhonemeDict;

/// A derived reading with a relative score in `[0, 1]`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Derived {
    pub kana: String,
    pub score: f32,
}

/// Derive readings for a lowercase ASCII word. `known` returns a reading for a
/// whole known word (lexicon or dictionary), used for compound parts.
pub(crate) fn derive(
    word: &str,
    dict: &PhonemeDict,
    known: &dyn Fn(&str) -> Option<String>,
) -> Vec<Derived> {
    let mut out: Vec<Derived> = Vec::new();
    if let Some(k) = inflect(word, dict) {
        out.push(Derived {
            kana: k,
            score: 0.6,
        });
    }
    // reading of a remainder: a known word or an inflection of one
    let rest_kana = |w: &str| known(w).or_else(|| inflect(w, dict));
    for &(pre, pre_kana) in PREFIXES {
        if let Some(rest) = word.strip_prefix(pre) {
            if rest.len() >= 3 {
                if let Some(k) = rest_kana(rest) {
                    out.push(Derived {
                        kana: format!("{pre_kana}{k}"),
                        score: 0.55,
                    });
                }
            }
        }
    }
    let mut splits: Vec<(usize, Derived)> = Vec::new();
    for k in 3..=word.len().saturating_sub(3) {
        let (l, r) = word.split_at(k);
        if let (Some(lk), Some(rk)) = (known(l), rest_kana(r)) {
            // English compounds rarely start their second half with a vowel letter
            let score = if r.starts_with(['a', 'e', 'i', 'o', 'u']) {
                0.4
            } else {
                0.5
            };
            splits.push((
                k.min(word.len() - k),
                Derived {
                    kana: format!("{lk}{rk}"),
                    score,
                },
            ));
        }
    }
    // prefer balanced splits (both halves long)
    splits.sort_by(|a, b| b.0.cmp(&a.0));
    out.extend(splits.into_iter().map(|(_, d)| d));
    out.sort_by(|a, b| b.score.total_cmp(&a.score));
    let mut seen = std::collections::HashSet::new();
    out.retain(|d| seen.insert(d.kana.clone()));
    out.truncate(3);
    out
}

/// Two-letter consonant clusters that can begin an English word.
const VALID_ONSETS: &[&str] = &[
    "bl", "br", "ch", "cl", "cr", "dr", "dw", "fl", "fr", "gh", "gl", "gn", "gr", "kl", "kn", "kr",
    "ph", "pl", "pn", "pr", "ps", "sc", "sh", "sk", "sl", "sm", "sn", "sp", "st", "sv", "sw", "th",
    "tr", "tw", "wh", "wr", "zh",
];

/// An unknown word that starts with a consonant pair no English word starts with, read as
/// a spelled abbreviation + a known word (`tsconfig` = TS + config, `gcloud` = G + cloud).
/// The shortest abbreviation (1–3 letters) whose remainder is a known word wins.
pub(crate) fn spelled_prefix(word: &str, known: &dyn Fn(&str) -> Option<String>) -> Option<String> {
    let b = word.as_bytes();
    let cluster = b.iter().take_while(|c| !b"aeiouy".contains(c)).count();
    if cluster < 2 || !b.iter().all(u8::is_ascii_lowercase) {
        return None;
    }
    if VALID_ONSETS.contains(&&word[..2]) {
        return None;
    }
    (1..=cluster.min(3)).find_map(|k| {
        let (abbr, rest) = word.split_at(k);
        if rest.len() < 3 {
            return None;
        }
        let rest_kana = known(rest)?;
        let spelled = crate::spelling::spell(abbr).into_iter().next()?;
        Some(format!("{spelled}{rest_kana}"))
    })
}

/// Prefixes with their conventional readings.
const PREFIXES: &[(&str, &str)] = &[
    ("anti", "あんち"),
    ("auto", "おーと"),
    ("back", "ばっく"),
    ("bio", "ばいお"),
    ("co", "こ"),
    ("cross", "くろす"),
    ("cyber", "さいばー"),
    ("de", "で"),
    ("dis", "でぃす"),
    ("down", "だうん"),
    ("eco", "えこ"),
    ("geo", "じお"),
    ("giga", "ぎが"),
    ("hyper", "はいぱー"),
    ("in", "いん"),
    ("inter", "いんたー"),
    ("mega", "めが"),
    ("meta", "めた"),
    ("micro", "まいくろ"),
    ("mis", "みす"),
    ("multi", "まるち"),
    ("non", "のん"),
    ("off", "おふ"),
    ("on", "おん"),
    ("out", "あうと"),
    ("over", "おーばー"),
    ("post", "ぽすと"),
    ("pre", "ぷれ"),
    ("pre", "ぷり"),
    ("re", "り"),
    ("self", "せるふ"),
    ("semi", "せみ"),
    ("sub", "さぶ"),
    ("super", "すーぱー"),
    ("tele", "てれ"),
    ("un", "あん"),
    ("under", "あんだー"),
    ("up", "あっぷ"),
];

/// Inflectional / derivational suffixes: (spelling, phonemes). `None` phonemes = voicing
/// depends on the stem (`-s`, `-ed`).
const SUFFIXES: &[(&str, Option<&str>)] = &[
    ("ings", Some("IH0 NG Z")),
    ("ing", Some("IH0 NG")),
    ("ers", Some("ER0 Z")),
    ("er", Some("ER0")),
    ("ments", Some("M AH0 N T S")),
    ("ment", Some("M AH0 N T")),
    ("ness", Some("N AH0 S")),
    ("less", Some("L AH0 S")),
    ("able", Some("AH0 B AH0 L")),
    ("ful", Some("F UH0 L")),
    ("ly", Some("L IY0")),
    ("es", Some("IH0 Z")),
    ("ed", None),
    ("s", None),
];

/// Reading of `word` as stem + suffix, if the stem is in the dictionary.
fn inflect(word: &str, dict: &PhonemeDict) -> Option<String> {
    for &(suf, phones) in SUFFIXES {
        let Some(base) = word.strip_suffix(suf) else {
            continue;
        };
        if base.len() < 3 {
            continue;
        }
        let b = base.as_bytes();
        let mut stems = vec![base.to_string(), format!("{base}e")];
        if b.len() >= 2 && b[b.len() - 1] == b[b.len() - 2] {
            stems.push(base[..base.len() - 1].to_string());
        }
        for stem in stems {
            let prons = dict.lookup(&stem);
            let Some(pron) = prons.first() else {
                continue;
            };
            let last = pron.split_whitespace().last().unwrap_or("");
            let suffix = match (suf, phones) {
                (_, Some(p)) => p,
                ("ed", None) => match last {
                    "T" | "D" => "IH0 D",
                    "P" | "K" | "S" | "SH" | "CH" | "F" | "TH" => "T",
                    _ => "D",
                },
                _ => match last {
                    "S" | "Z" | "SH" | "ZH" | "CH" | "JH" => "IH0 Z",
                    "P" | "T" | "K" | "F" | "TH" => "S",
                    _ => "Z",
                },
            };
            let vowel_initial = suffix.starts_with(['A', 'E', 'I', 'O', 'U']);
            if last == "R" && vowel_initial {
                // keep the stem's own form: share + -ing → しぇあ + りんぐ
                let stem_kana = crate::arpabet::arpabet_to_kana(pron, Some(&stem))?;
                let suf_kana = crate::arpabet::arpabet_to_kana(&format!("R {suffix}"), None)?;
                return Some(format!("{stem_kana}{suf_kana}"));
            }
            return crate::arpabet::arpabet_to_kana(&format!("{pron} {suffix}"), Some(word));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dict() -> PhonemeDict {
        PhonemeDict::parse(
            "shard\tSH AA1 R D\nrun\tR AH1 N\nshare\tSH EH1 R\nbounce\tB AW1 N S\nsell\tS EH1 L\nlock\tL AA1 K\nfile\tF AY1 L\nounce\tAW1 N S\ndeb\tD EH1 B\nups\tAH1 P S\nell\tEH1 L\nboard\tB AO1 R D\nboarding\tB AO1 R D IH0 NG\n",
        )
    }

    fn known(d: &PhonemeDict) -> impl Fn(&str) -> Option<String> + '_ {
        move |w: &str| {
            let p = d.lookup(w);
            crate::arpabet::arpabet_to_kana(p.first()?, Some(w))
        }
    }

    fn top(w: &str) -> String {
        let d = dict();
        let k = known(&d);
        derive(w, &d, &k)
            .first()
            .map(|x| x.kana.clone())
            .unwrap_or_default()
    }

    #[test]
    fn inflections_are_converted_jointly() {
        assert_eq!(top("sharding"), "しゃーでぃんぐ");
        assert_eq!(top("runner"), "らなー");
        assert_eq!(top("sharing"), "しぇありんぐ");
        assert_eq!(top("shards"), "しゃーず");
    }

    #[test]
    fn prefixes_beat_odd_splits() {
        assert_eq!(top("debounce"), "でばうんす");
        assert_eq!(top("upsell"), "あっぷせる");
        assert_eq!(top("onboarding"), "おんぼーでぃんぐ");
    }

    #[test]
    fn spelled_prefix_needs_an_impossible_onset_and_a_known_rest() {
        let d = dict();
        let k = known(&d);
        assert_eq!(
            spelled_prefix("tslock", &k).as_deref(),
            Some("てぃーえすろっく")
        );
        assert_eq!(spelled_prefix("gfile", &k).as_deref(), Some("じーふぁいる"));
        // `sh` can begin an English word; the rest must be known
        assert_eq!(spelled_prefix("shlock", &k), None);
        assert_eq!(spelled_prefix("tszzz", &k), None);
        assert_eq!(spelled_prefix("lock", &k), None);
    }

    #[test]
    fn two_word_compounds() {
        assert_eq!(top("lockfile"), "ろっくふぁいる");
        assert!(derive("zzzzzz", &dict(), &known(&dict())).is_empty());
    }
}
