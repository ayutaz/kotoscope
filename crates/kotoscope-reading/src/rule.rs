//! Rule-based English spelling → pronunciation (for words missing from every dictionary).
//!
//! Spelling is mapped to an approximate ARPAbet sequence with suffix rules
//! (`-tion`, `-ing`, `-er`, `-ment`, `-ware`, `-ity`, ...), vowel digraphs, magic-e and
//! consonant digraphs, then converted with the same rules as the pronunciation
//! dictionary ([`crate::arpabet`]). Accuracy is low; callers give it a low confidence.

/// Suffixes (longest first) and their approximate phonemes.
const SUFFIXES: &[(&str, &str)] = &[
    ("ation", "EY1 SH AH0 N"),
    ("ssion", "SH AH0 N"),
    ("tion", "SH AH0 N"),
    ("sion", "ZH AH0 N"),
    ("ture", "CH ER0"),
    ("ware", "W EH1 R"),
    ("ment", "M AH0 N T"),
    ("ness", "N AH0 S"),
    ("less", "L AH0 S"),
    ("able", "AH0 B L"),
    ("ible", "IH0 B L"),
    ("ance", "AH0 N S"),
    ("ence", "AH0 N S"),
    ("ful", "F UH0 L"),
    ("ity", "IH0 T IH0"),
    ("ing", "IH0 NG"),
    ("ize", "AY2 Z"),
    ("ise", "AY2 Z"),
    ("ous", "AH0 S"),
    ("ive", "IH0 V"),
    ("age", "IH0 JH"),
    ("ism", "IH0 Z AH0 M"),
    ("ist", "IH0 S T"),
    ("ery", "ER0 IY0"),
    ("er", "ER0"),
    ("or", "ER0"),
    ("ly", "L IY0"),
    ("ic", "IH0 K"),
    ("al", "AH0 L"),
];

fn is_vowel_letter(c: u8) -> bool {
    b"aeiou".contains(&c)
}

/// Split known suffixes off the end (up to three levels: `middle|ware`).
fn split_suffixes(word: &str) -> (&str, Vec<&'static str>) {
    let mut stem = word;
    let mut suffixes = Vec::new();
    for _ in 0..3 {
        let b = stem.as_bytes();
        // syllabic -le after a consonant (`middle`, `table`)
        if b.len() >= 4 && stem.ends_with("le") && !is_vowel_letter(b[b.len() - 3]) {
            suffixes.push("L");
            stem = &stem[..stem.len() - 2];
            continue;
        }
        let found = SUFFIXES.iter().find(|(suf, _)| {
            stem.len() >= suf.len() + 2
                && stem.ends_with(suf)
                && stem[..stem.len() - suf.len()]
                    .bytes()
                    .any(|c| is_vowel_letter(c) || c == b'y')
        });
        match found {
            Some((suf, ph)) => {
                suffixes.push(ph);
                stem = &stem[..stem.len() - suf.len()];
            }
            None => break,
        }
    }
    suffixes.reverse();
    (stem, suffixes)
}

/// Letter scanner for a stem without suffixes.
fn scan(stem: &str, word_end: bool, out: &mut Vec<&'static str>) {
    let b = stem.as_bytes();
    let n = b.len();
    let at = |i: usize| b.get(i).copied().unwrap_or(0);
    let starts = |i: usize, p: &str| stem[i..].starts_with(p);
    let mut i = 0;
    while i < n {
        let c = b[i];
        // multi-letter vowels
        if is_vowel_letter(c) || (c == b'y' && i > 0) {
            // magic e: V C e at the end of the word (`make`, `file`)
            let magic = word_end
                && i + 3 == n
                && at(i + 2) == b'e'
                && !matches!(at(i + 1), b'x' | b'w' | b'y' | b'r')
                && !is_vowel_letter(at(i + 1));
            if magic {
                let long = match c {
                    b'a' => "EY1",
                    b'i' | b'y' => "AY1",
                    b'o' => "OW1",
                    b'u' => "UW1",
                    _ => "IY1",
                };
                out.push(long);
                if let Some(p) = consonant(at(i + 1)) {
                    out.extend(p.split(' '));
                }
                i += 3;
                continue;
            }
            let (ph, len): (&'static str, usize) = if starts(i, "igh") {
                ("AY1", 3)
            } else if starts(i, "eau") {
                ("OW1", 3)
            } else if starts(i, "ee") || starts(i, "ea") {
                ("IY1", 2)
            } else if starts(i, "oo") {
                ("UW1", 2)
            } else if starts(i, "ou") {
                ("AW1", 2)
            } else if starts(i, "ow") {
                (if i + 2 == n { "OW1" } else { "AW1" }, 2)
            } else if starts(i, "ai") || starts(i, "ay") || starts(i, "ei") || starts(i, "ey") {
                ("EY1", 2)
            } else if starts(i, "oi") || starts(i, "oy") {
                ("OY1", 2)
            } else if starts(i, "au") || starts(i, "aw") {
                ("AO1", 2)
            } else if starts(i, "ue") || starts(i, "ew") || starts(i, "eu") {
                ("UW1", 2)
            } else if starts(i, "oa") {
                ("OW1", 2)
            } else if starts(i, "ie") {
                ("IY1", 2)
            } else if starts(i, "all") && i + 3 == n {
                ("AO1 L", 3)
            } else if starts(i, "alk") {
                ("AO1 K", 3)
            } else {
                // r-controlled vowels (not followed by another vowel)
                let r_ctrl = at(i + 1) == b'r' && !is_vowel_letter(at(i + 2));
                let final_letter = i + 1 == n && word_end;
                match (c, r_ctrl, final_letter) {
                    (b'a', true, _) => ("AA1 R", 2),
                    (b'o', true, _) => ("AO1 R", 2),
                    (b'e' | b'i' | b'u', true, _) => ("ER1", 2),
                    (b'a', _, true) => ("AH0", 1),
                    (b'o', _, true) => ("OW1", 1),
                    (b'i' | b'y', _, true) => ("IY0", 1),
                    (b'u', _, true) => ("UW1", 1),
                    (b'e', _, true) if n <= 2 => ("IY1", 1),
                    (b'e', _, true) => ("", 1),
                    (b'a', _, _) if out.last() == Some(&"W") => ("AA1", 1),
                    (b'a', _, _) => ("AE1", 1),
                    (b'e', _, _) => ("EH1", 1),
                    (b'i' | b'y', _, _) => ("IH1", 1),
                    (b'o', _, _) => ("AA1", 1),
                    _ => ("AH1", 1),
                }
            };
            if !ph.is_empty() {
                out.extend(ph.split(' '));
            }
            i += len;
            continue;
        }
        // consonants
        let (ph, len): (&'static str, usize) = if starts(i, "tch") {
            ("CH", 3)
        } else if starts(i, "sch") {
            ("S K", 3)
        } else if starts(i, "ch") {
            ("CH", 2)
        } else if starts(i, "sh") {
            ("SH", 2)
        } else if starts(i, "th") {
            ("TH", 2)
        } else if starts(i, "ph") {
            ("F", 2)
        } else if starts(i, "ck") {
            ("K", 2)
        } else if starts(i, "ng") {
            ("NG", 2)
        } else if starts(i, "qu") {
            ("K W", 2)
        } else if starts(i, "wh") {
            ("W", 2)
        } else if i == 0 && starts(i, "wr") {
            ("R", 2)
        } else if i == 0 && starts(i, "kn") {
            ("N", 2)
        } else if starts(i, "gh") {
            (if i == 0 { "G" } else { "" }, 2)
        } else if c == b'x' {
            (if i == 0 { "Z" } else { "K S" }, 1)
        } else if c == b'c' {
            (
                if matches!(at(i + 1), b'e' | b'i' | b'y') {
                    "S"
                } else {
                    "K"
                },
                1,
            )
        } else if c == b'g' {
            (
                if matches!(at(i + 1), b'e' | b'i' | b'y') {
                    "JH"
                } else {
                    "G"
                },
                1,
            )
        } else if c == b'y' {
            ("Y", 1)
        } else {
            (consonant(c).unwrap_or(""), 1)
        };
        if !ph.is_empty() {
            out.extend(ph.split(' '));
        }
        // doubled consonant letters read once
        let mut j = i + len;
        if len == 1 && at(j) == c {
            j += 1;
        }
        i = j;
    }
}

/// Plain single-letter consonants.
fn consonant(c: u8) -> Option<&'static str> {
    Some(match c {
        b'b' => "B",
        b'c' => "K",
        b'd' => "D",
        b'f' => "F",
        b'g' => "G",
        b'h' => "HH",
        b'j' => "JH",
        b'k' => "K",
        b'l' => "L",
        b'm' => "M",
        b'n' => "N",
        b'p' => "P",
        b'q' => "K",
        b'r' => "R",
        b's' => "S",
        b't' => "T",
        b'v' => "V",
        b'w' => "W",
        b'x' => "K S",
        b'y' => "Y",
        b'z' => "Z",
        _ => return None,
    })
}

/// Approximate ARPAbet for an English-looking ASCII word.
pub(crate) fn spelling_to_arpabet(word: &str) -> Option<String> {
    let w = word.to_ascii_lowercase();
    if w.is_empty() || !w.bytes().all(|b| b.is_ascii_lowercase()) {
        return None;
    }
    // plural / 3rd person -s
    let (body, plural) = if w.len() > 3
        && w.ends_with('s')
        && !w.ends_with("ss")
        && !w.ends_with("us")
        && !w.ends_with("is")
    {
        (&w[..w.len() - 1], true)
    } else {
        (w.as_str(), false)
    };
    let (stem, suffixes) = split_suffixes(body);
    let mut out: Vec<&'static str> = Vec::new();
    scan(stem, suffixes.is_empty(), &mut out);
    for s in &suffixes {
        out.extend(s.split(' '));
    }
    if plural {
        let voiceless = matches!(out.last(), Some(&("P" | "T" | "K" | "F" | "TH")));
        out.push(if voiceless { "S" } else { "Z" });
    }
    (!out.is_empty()).then(|| out.join(" "))
}

/// Rule-based reading of an English-looking ASCII word.
pub(crate) fn rule_to_kana(word: &str) -> Option<String> {
    let phones = spelling_to_arpabet(word)?;
    crate::arpabet::arpabet_to_kana(&phones, Some(&word.to_ascii_lowercase()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn common_patterns() {
        let cases = [
            ("test", "てすと"),
            ("stack", "すたっく"),
            ("string", "すとりんぐ"),
            ("action", "あくしょん"),
            ("helper", "へるぱー"),
            ("lockfile", "ろっくふぁいる"),
            ("middleware", "みどるうぇあ"),
            ("payment", "ぺいめんと"),
        ];
        for (w, k) in cases {
            assert_eq!(rule_to_kana(w).as_deref(), Some(k), "{w}");
        }
    }

    #[test]
    fn rejects_non_letters() {
        assert_eq!(rule_to_kana(""), None);
        assert_eq!(rule_to_kana("ab1"), None);
        assert!(spelling_to_arpabet("x").is_some());
    }
}
