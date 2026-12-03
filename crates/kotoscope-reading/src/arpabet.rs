//! ARPAbet (CMUdict phoneme set) → hiragana conversion rules.
//!
//! The rules follow common Japanese loanword (katakana) conventions:
//! post-vocalic R lengthens the vowel (`server` → さーばー), short stressed vowels
//! before a final stop geminate (`cat` → きゃっと), and the spelling is used as a
//! hint for ambiguous vowels (schwa written `o` → お, as in `computer` → こんぴゅーたー).

/// ARPAbet consonants.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Cons {
    B,
    Ch,
    D,
    Dh,
    F,
    G,
    Hh,
    Jh,
    K,
    L,
    M,
    N,
    Ng,
    P,
    R,
    S,
    Sh,
    T,
    Th,
    V,
    W,
    Y,
    Z,
    Zh,
}

/// ARPAbet vowels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Vow {
    Aa,
    Ae,
    Ah,
    Ao,
    Aw,
    Ay,
    Eh,
    Er,
    Ey,
    Ih,
    Iy,
    Ow,
    Oy,
    Uh,
    Uw,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Unit {
    C(Cons),
    /// Vowel with stress (0, 1, 2).
    V(Vow, u8),
}

fn parse_phone(p: &str) -> Option<Unit> {
    let (base, stress) = match p.as_bytes().last() {
        Some(d @ b'0'..=b'2') => (&p[..p.len() - 1], d - b'0'),
        _ => (p, 1),
    };
    let v = |v| Some(Unit::V(v, stress));
    let c = |c| Some(Unit::C(c));
    match base {
        "AA" => v(Vow::Aa),
        "AE" => v(Vow::Ae),
        "AH" => v(Vow::Ah),
        "AO" => v(Vow::Ao),
        "AW" => v(Vow::Aw),
        "AY" => v(Vow::Ay),
        "EH" => v(Vow::Eh),
        "ER" => v(Vow::Er),
        "EY" => v(Vow::Ey),
        "IH" => v(Vow::Ih),
        "IY" => v(Vow::Iy),
        "OW" => v(Vow::Ow),
        "OY" => v(Vow::Oy),
        "UH" => v(Vow::Uh),
        "UW" => v(Vow::Uw),
        "B" => c(Cons::B),
        "CH" => c(Cons::Ch),
        "D" => c(Cons::D),
        "DH" => c(Cons::Dh),
        "F" => c(Cons::F),
        "G" => c(Cons::G),
        "HH" => c(Cons::Hh),
        "JH" => c(Cons::Jh),
        "K" => c(Cons::K),
        "L" => c(Cons::L),
        "M" => c(Cons::M),
        "N" => c(Cons::N),
        "NG" => c(Cons::Ng),
        "P" => c(Cons::P),
        "R" => c(Cons::R),
        "S" => c(Cons::S),
        "SH" => c(Cons::Sh),
        "T" => c(Cons::T),
        "TH" => c(Cons::Th),
        "V" => c(Cons::V),
        "W" => c(Cons::W),
        "Y" => c(Cons::Y),
        "Z" => c(Cons::Z),
        "ZH" => c(Cons::Zh),
        _ => None,
    }
}

fn is_vowel(u: Option<&Unit>) -> bool {
    matches!(u, Some(Unit::V(..)))
}

/// Kana for consonant + vowel (`a i u e o`). `None` consonant = bare vowel.
fn cv(c: Option<Cons>, v: char) -> &'static str {
    let row: [&'static str; 5] = match c {
        None => ["あ", "い", "う", "え", "お"],
        Some(Cons::K) => ["か", "き", "く", "け", "こ"],
        Some(Cons::G) => ["が", "ぎ", "ぐ", "げ", "ご"],
        Some(Cons::S | Cons::Th) => ["さ", "し", "す", "せ", "そ"],
        Some(Cons::Z | Cons::Dh) => ["ざ", "じ", "ず", "ぜ", "ぞ"],
        Some(Cons::T) => ["た", "てぃ", "とぅ", "て", "と"],
        Some(Cons::D) => ["だ", "でぃ", "どぅ", "で", "ど"],
        Some(Cons::N) => ["な", "に", "ぬ", "ね", "の"],
        Some(Cons::Ng) => ["が", "ぎ", "ぐ", "げ", "ご"],
        Some(Cons::Hh) => ["は", "ひ", "ふ", "へ", "ほ"],
        Some(Cons::M) => ["ま", "み", "む", "め", "も"],
        Some(Cons::Y) => ["や", "い", "ゆ", "いぇ", "よ"],
        Some(Cons::R | Cons::L) => ["ら", "り", "る", "れ", "ろ"],
        Some(Cons::W) => ["わ", "うぃ", "う", "うぇ", "うぉ"],
        Some(Cons::P) => ["ぱ", "ぴ", "ぷ", "ぺ", "ぽ"],
        Some(Cons::B | Cons::V) => ["ば", "び", "ぶ", "べ", "ぼ"],
        Some(Cons::F) => ["ふぁ", "ふぃ", "ふ", "ふぇ", "ふぉ"],
        Some(Cons::Sh) => ["しゃ", "し", "しゅ", "しぇ", "しょ"],
        Some(Cons::Zh | Cons::Jh) => ["じゃ", "じ", "じゅ", "じぇ", "じょ"],
        Some(Cons::Ch) => ["ちゃ", "ち", "ちゅ", "ちぇ", "ちょ"],
    };
    let i = match v {
        'a' => 0,
        'i' => 1,
        'u' => 2,
        'e' => 3,
        _ => 4,
    };
    row[i]
}

/// Consonant + y-glide + vowel (`cute` → きゅ). `None` if there is no natural kana.
fn palatal(c: Cons, v: char) -> Option<String> {
    let small = match v {
        'a' => "ゃ",
        'u' => "ゅ",
        'o' => "ょ",
        _ => return None,
    };
    let head = match c {
        Cons::K => "き",
        Cons::G => "ぎ",
        Cons::P => "ぴ",
        Cons::B | Cons::V => "び",
        Cons::M => "み",
        Cons::N => "に",
        Cons::Hh => "ひ",
        Cons::R | Cons::L => "り",
        Cons::D => "で",
        Cons::F => "ふ",
        Cons::S | Cons::Th => "し",
        Cons::Z | Cons::Dh => "じ",
        Cons::T => "ち",
        Cons::Sh | Cons::Zh | Cons::Ch | Cons::Jh => return Some(cv(Some(c), v).to_string()),
        Cons::Ng | Cons::W | Cons::Y => return None,
    };
    Some(format!("{head}{small}"))
}

/// Kana for a consonant with no following vowel (epenthetic vowel).
fn lone(c: Cons, next: Option<&Unit>) -> &'static str {
    match c {
        Cons::K => "く",
        Cons::G => "ぐ",
        Cons::S | Cons::Th => "す",
        Cons::Z | Cons::Dh => "ず",
        Cons::T => "と",
        Cons::D => "ど",
        Cons::P => "ぷ",
        Cons::B | Cons::V => "ぶ",
        Cons::F => "ふ",
        Cons::Sh => "しゅ",
        Cons::Zh => "じゅ",
        Cons::Ch => "ち",
        Cons::Jh => "じ",
        Cons::M => match next {
            Some(Unit::C(Cons::P | Cons::B | Cons::M)) => "ん",
            _ => "む",
        },
        Cons::N => "ん",
        Cons::Ng => match next {
            Some(Unit::C(Cons::K | Cons::G)) => "ん",
            _ => "んぐ",
        },
        Cons::L | Cons::R => "る",
        Cons::Hh => "ふ",
        Cons::W => "う",
        Cons::Y => "い",
    }
}

/// Spelling vowel groups aligned one-to-one with the vowel phonemes, if possible.
fn align_hints(spelling: &str, n_vowels: usize) -> Option<Vec<(usize, usize)>> {
    let b = spelling.as_bytes();
    if b.is_empty() || !b.iter().all(u8::is_ascii_lowercase) {
        return None;
    }
    let is_v = |i: usize| b.get(i).is_some_and(|c| b"aeiou".contains(c));
    let mut groups: Vec<(usize, usize)> = Vec::new();
    let mut i = 0;
    while i < b.len() {
        let y_vowel = b[i] == b'y' && i > 0 && !is_v(i + 1);
        if is_v(i) || y_vowel {
            let s = i;
            i += 1;
            while i < b.len()
                && (is_v(i) || (b[i] == b'y' && !is_v(i + 1)) || (b[i] == b'w' && !is_v(i + 1)))
            {
                i += 1;
            }
            groups.push((s, i));
        } else {
            i += 1;
        }
    }
    if groups.len() == n_vowels {
        return Some(groups);
    }
    // Silent final e (`make`, `makes`, `used`).
    if groups.len() == n_vowels + 1 {
        if let Some(&(s, e)) = groups.last() {
            let tail = &spelling[s..];
            let silent = e - s == 1
                && b[s] == b'e'
                && s > 0
                && !is_v(s - 1)
                && matches!(tail, "e" | "es" | "ed");
            if silent {
                groups.truncate(n_vowels);
                return Some(groups);
            }
        }
    }
    None
}

/// Realize a vowel: (vowel of the first mora, tail kana, is short).
fn vowel(
    v: Vow,
    stress: u8,
    hint: Option<&str>,
    r_colored: bool,
    is_final: bool,
    before_final_age: bool,
) -> (char, &'static str, bool) {
    let last = hint.and_then(|h| h.trim_end_matches(['w', 'y']).chars().last());
    let has = |c: char| hint.is_some_and(|h| h.contains(c));
    let r = |plain: &'static str, with_r: &'static str| if r_colored { with_r } else { plain };
    match v {
        Vow::Aa => {
            let base = if has('o') {
                'o'
            } else if has('a') || r_colored {
                'a'
            } else {
                'o'
            };
            (base, r("", "ー"), !r_colored)
        }
        Vow::Ae => ('a', r("", "ー"), !r_colored),
        Vow::Ah => {
            let base = if stress == 1 || hint == Some("ou") {
                'a'
            } else {
                match last {
                    Some('o') => 'o',
                    Some('e') => 'e',
                    Some('i') | Some('y') => 'i',
                    _ => 'a',
                }
            };
            (base, r("", "ー"), !r_colored)
        }
        Vow::Ao => {
            if r_colored {
                ('o', "ー", false)
            } else if hint == Some("o") {
                ('o', "", true)
            } else {
                ('o', "ー", false)
            }
        }
        Vow::Aw => ('a', r("う", "うあー"), false),
        Vow::Ay => ('a', r("い", "いあー"), false),
        Vow::Eh => ('e', r("", "あ"), !r_colored),
        Vow::Er => {
            let base = if stress == 0 && last == Some('o') && !is_final {
                'o'
            } else {
                'a'
            };
            (base, "ー", false)
        }
        Vow::Ey => {
            let diph = is_final || hint.is_some_and(|h| h.contains('y') || h.contains('i'));
            (
                'e',
                if r_colored {
                    "あ"
                } else if diph {
                    "い"
                } else {
                    "ー"
                },
                false,
            )
        }
        Vow::Ih => {
            if before_final_age {
                ('e', "ー", false)
            } else if stress == 0 && last == Some('e') {
                ('e', r("", "あ"), !r_colored)
            } else {
                ('i', r("", "あ"), !r_colored)
            }
        }
        Vow::Iy => {
            if r_colored {
                ('i', "あ", false)
            } else if stress > 0 || is_final {
                ('i', "ー", false)
            } else {
                ('i', "", false)
            }
        }
        Vow::Ow => {
            if r_colored {
                ('o', "ー", false)
            } else if (is_final && stress != 1 && hint == Some("o")) || (stress == 0 && !is_final) {
                ('o', "", false)
            } else {
                ('o', "ー", false)
            }
        }
        Vow::Oy => ('o', "い", false),
        Vow::Uh => ('u', r("", "あ"), !r_colored),
        Vow::Uw => {
            if r_colored {
                ('u', "あ", false)
            } else if stress > 0 || is_final {
                ('u', "ー", false)
            } else {
                ('u', "", false)
            }
        }
    }
}

/// Spelling letters that signal a geminate (っ) for a consonant in mid-word position.
fn doubled_spelling(c: Cons) -> &'static [&'static str] {
    match c {
        Cons::K => &["ck", "kk", "cc"],
        Cons::P => &["pp"],
        Cons::T => &["tt"],
        Cons::S | Cons::Sh => &["ss"],
        Cons::Ch => &["tch"],
        _ => &[],
    }
}

/// Convert space-separated ARPAbet phonemes (with stress digits) to hiragana.
/// `spelling` (lowercase ASCII) is used as a hint for vowels and gemination.
pub(crate) fn arpabet_to_kana(phones: &str, spelling: Option<&str>) -> Option<String> {
    let mut units = phones
        .split_whitespace()
        .map(parse_phone)
        .collect::<Option<Vec<Unit>>>()?;
    if units.is_empty() {
        return None;
    }
    let spelling = spelling.map(str::to_ascii_lowercase);
    let sp = spelling.as_deref().unwrap_or("");

    // ER before a vowel is schwa + onset R (`operation` → おぺれーしょん).
    let mut i = 0;
    while i + 1 < units.len() {
        if let Unit::V(Vow::Er, st) = units[i] {
            if is_vowel(units.get(i + 1)) {
                units[i] = Unit::V(Vow::Ah, st);
                units.insert(i + 1, Unit::C(Cons::R));
            }
        }
        i += 1;
    }

    let n_vowels = units.iter().filter(|u| matches!(u, Unit::V(..))).count();
    let hints = spelling.as_deref().and_then(|s| align_hints(s, n_vowels));
    let mut out = String::new();
    let mut vi = 0; // vowel index
    let mut prev_short = false;
    let mut prev_stress = 0u8;
    let mut i = 0;
    while i < units.len() {
        match units[i] {
            Unit::V(v, st) => {
                let (s, consumed) = emit_vowel(&units, i, None, v, st, hints.as_deref(), vi, sp);
                out.push_str(&s.0);
                prev_short = s.1;
                prev_stress = st;
                vi += 1;
                i += consumed;
            }
            Unit::C(c) => {
                // Gemination (っ) after a short vowel.
                if prev_short && i > 0 && is_vowel(units.get(i - 1)) {
                    let rest = &units[i + 1..];
                    let final_like = rest.iter().all(|u| matches!(u, Unit::C(Cons::S | Cons::Z)));
                    let gem = if final_like {
                        match c {
                            Cons::K | Cons::P | Cons::T | Cons::Ch | Cons::Sh | Cons::Jh => true,
                            // stressed final -d (`bed`), and -ted / -ded (`sorted` → そーてっど)
                            Cons::D => {
                                rest.is_empty()
                                    && (prev_stress > 0
                                        || (i >= 2
                                            && matches!(units[i - 2], Unit::C(Cons::T | Cons::D))
                                            && (sp.ends_with("ted") || sp.ends_with("ded"))))
                            }
                            _ => false,
                        }
                    } else {
                        prev_stress > 0 && doubled_spelling(c).iter().any(|d| sp.contains(d))
                    };
                    if gem {
                        out.push('っ');
                    }
                }
                prev_short = false;
                let next = units.get(i + 1);
                // final -ts → つ, final -dz → ず
                if i + 2 == units.len() {
                    if c == Cons::T && next == Some(&Unit::C(Cons::S)) {
                        out.push('つ');
                        i += 2;
                        continue;
                    }
                    if c == Cons::D && next == Some(&Unit::C(Cons::Z)) {
                        out.push('ず');
                        i += 2;
                        continue;
                    }
                }
                let glide_vowel = match (next, units.get(i + 2)) {
                    (Some(Unit::C(Cons::Y)), Some(&Unit::V(v, st))) if c != Cons::Y => {
                        Some((v, st))
                    }
                    _ => None,
                };
                if let Some((v, st)) = glide_vowel {
                    // C + Y + V → palatal (cute, computer)
                    let ((s, short), consumed) =
                        emit_vowel(&units, i + 2, Some(c), v, st, hints.as_deref(), vi, sp);
                    out.push_str(&s);
                    prev_short = short;
                    prev_stress = st;
                    vi += 1;
                    i += 2 + consumed;
                    continue;
                }
                // final -sm (`prism`, `-ism`): no vowel between Z and M → ずむ
                if c == Cons::Z
                    && next == Some(&Unit::V(Vow::Ah, 0))
                    && units.get(i + 2) == Some(&Unit::C(Cons::M))
                    && i + 3 == units.len()
                    && sp.ends_with("sm")
                {
                    out.push_str("ずむ");
                    vi += 1;
                    i += 3;
                    continue;
                }
                // syllabic -le (`table`, `bottleneck`): the schwa is spelled after the L
                if let (Some(Unit::V(Vow::Ah, 0)), Some(Unit::C(Cons::L))) =
                    (next, units.get(i + 2))
                {
                    let spelled_le =
                        hints
                            .as_deref()
                            .and_then(|h| h.get(vi))
                            .is_some_and(|&(a, b)| {
                                b == a + 1
                                    && &sp[a..b] == "e"
                                    && a >= 2
                                    && sp.as_bytes()[a - 1] == b'l'
                                    && !b"aeiou".contains(&sp.as_bytes()[a - 2])
                            });
                    if spelled_le {
                        out.push_str(lone(c, next));
                        vi += 1;
                        i += 2;
                        continue;
                    }
                }
                match next {
                    Some(Unit::V(v, st)) => {
                        let v = *v;
                        let st = *st;
                        let ((s, short), consumed) =
                            emit_vowel(&units, i + 1, Some(c), v, st, hints.as_deref(), vi, sp);
                        let s = if c == Cons::Ng { format!("ん{s}") } else { s };
                        out.push_str(&s);
                        prev_short = short;
                        prev_stress = st;
                        vi += 1;
                        i += 1 + consumed;
                    }
                    _ => {
                        // Post-vocalic R is handled with the vowel; a stray R reads る.
                        out.push_str(lone(c, next));
                        i += 1;
                    }
                }
            }
        }
    }
    (!out.is_empty()).then_some(out)
}

/// Emit a vowel at `units[i]`, optionally preceded by consonant `c` (with a y-glide when
/// `units[i - 1]` is Y and `c` is not Y). Returns ((kana, short), units consumed from `i`).
#[allow(clippy::too_many_arguments)]
fn emit_vowel(
    units: &[Unit],
    i: usize,
    c: Option<Cons>,
    v: Vow,
    st: u8,
    hints: Option<&[(usize, usize)]>,
    vi: usize,
    sp: &str,
) -> ((String, bool), usize) {
    let hint = hints
        .and_then(|h| h.get(vi))
        .and_then(|&(a, b)| sp.get(a..b));
    let next = units.get(i + 1);
    let r_colored = next == Some(&Unit::C(Cons::R)) && !is_vowel(units.get(i + 2));
    let consumed = if r_colored { 2 } else { 1 };
    let is_final = i + consumed == units.len();
    let before_final_age = v == Vow::Ih
        && st == 0
        && next == Some(&Unit::C(Cons::Jh))
        && i + 2 == units.len()
        && sp.ends_with("age");
    let (mut base, mut tail, mut short) = vowel(v, st, hint, r_colored, is_final, before_final_age);
    // EY right after another vowel is a diphthong (`create` → くりえいと, not くりえーと)
    if v == Vow::Ey && !r_colored && c.is_none() && i > 0 && is_vowel(units.get(i - 1)) {
        tail = "い";
    }
    // unstressed re- / pre- / be- before the stressed syllable read with い
    // (`return` → りたーん, `remark` → りまーく, `before` → びふぉあ); de- keeps え (デフォルト)
    let unstressed_prefix = vi == 0
        && st != 1
        && !r_colored
        && hint == Some("e")
        && matches!(v, Vow::Ih | Vow::Iy | Vow::Ah)
        && ["re", "pre", "be"].iter().any(|p| sp.starts_with(p))
        && units[i + consumed..]
            .iter()
            .any(|u| matches!(u, Unit::V(_, 1)));
    if unstressed_prefix {
        base = 'i';
        tail = "";
        short = false;
    }
    let rest = &units[i + consumed..];
    let only_plural_after = |from: usize| {
        units
            .get(from..)
            .is_some_and(|r| r.iter().all(|u| matches!(u, Unit::C(Cons::S | Cons::Z))))
    };
    // EY before N + JH is short (`change` → ちぇんじ, `danger` → でんじゃー)
    if v == Vow::Ey
        && !r_colored
        && rest.first() == Some(&Unit::C(Cons::N))
        && rest.get(1) == Some(&Unit::C(Cons::Jh))
    {
        tail = "";
    }
    // IY before a final plural -s keeps the final long vowel (`properties` → ...てぃーず)
    if v == Vow::Iy && !r_colored && !rest.is_empty() && only_plural_after(i + consumed) {
        tail = "ー";
    }
    // unstressed UW + final L (+ plural) is long (`modules` → もじゅーるず)
    if v == Vow::Uw
        && st == 0
        && rest.first() == Some(&Unit::C(Cons::L))
        && only_plural_after(i + consumed + 1)
    {
        tail = "ー";
    }
    // secondary-stress OW before the main stress is short (`notification` → のてぃ...)
    if v == Vow::Ow && st == 2 && !r_colored && rest.iter().any(|u| matches!(u, Unit::V(_, 1))) {
        tail = "";
    }
    // `watch`, `want`: /wɑ/ is written ウォ
    if c == Some(Cons::W) && v == Vow::Aa && !r_colored {
        base = 'o';
    }
    // final -ore (`core`, `store`, `more`) is written オア
    // ... except -fore, read like `for` (`before` → びふぉー)
    if v == Vow::Ao && r_colored && is_final && sp.ends_with("ore") && !sp.ends_with("fore") {
        tail = "あ";
    }
    // -en after a labial / velar (`token`, `open`, `seven`) is written ウン
    let final_n = next == Some(&Unit::C(Cons::N))
        && units[i + 2..]
            .iter()
            .all(|u| matches!(u, Unit::C(Cons::S | Cons::Z)));
    if v == Vow::Ah
        && st == 0
        && hint == Some("e")
        && final_n
        && matches!(
            c,
            Some(Cons::K | Cons::P | Cons::G | Cons::B | Cons::V | Cons::F)
        )
    {
        base = 'u';
    }
    let glide = i >= 1 && units[i - 1] == Unit::C(Cons::Y) && c.is_some_and(|c| c != Cons::Y);
    // spelling-driven y-glide: `new` → にゅー
    let ew_glide = v == Vow::Uw
        && matches!(
            c,
            Some(
                Cons::N
                    | Cons::D
                    | Cons::T
                    | Cons::M
                    | Cons::P
                    | Cons::B
                    | Cons::F
                    | Cons::K
                    | Cons::V
                    | Cons::Hh
            )
        )
        && hint.is_some_and(|h| matches!(h, "ew" | "eu" | "u" | "ue"));
    let mut s = String::new();
    let head = match c {
        Some(c) if glide || ew_glide => palatal(c, base),
        Some(Cons::K) if v == Vow::Ae && st == 1 && !r_colored => Some("きゃ".to_string()),
        Some(Cons::G) if v == Vow::Ae && st == 1 && !r_colored => Some("ぎゃ".to_string()),
        _ => None,
    };
    match head {
        Some(h) => s.push_str(&h),
        None => {
            if glide {
                // no natural palatal: read the consonant and the glide separately
                if let Some(c) = c {
                    s.push_str(lone(c, Some(&Unit::C(Cons::Y))));
                }
                s.push_str(cv(Some(Cons::Y), base));
            } else {
                s.push_str(cv(c, base));
            }
        }
    }
    s.push_str(tail);
    ((s, short), consumed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn k(p: &str, w: &str) -> String {
        arpabet_to_kana(p, Some(w)).unwrap_or_default()
    }

    #[test]
    fn basic_words() {
        assert_eq!(k("K L AO1 D", "claude"), "くろーど");
        assert_eq!(k("P AY1 P ER0", "piper"), "ぱいぱー");
        assert_eq!(k("P L AH1 S", "plus"), "ぷらす");
        assert_eq!(k("D EY1 T AH0", "data"), "でーた");
        assert_eq!(k("S T R IH1 NG", "string"), "すとりんぐ");
        assert_eq!(k("S ER1 V ER0", "server"), "さーばー");
    }

    #[test]
    fn spelling_hints_and_palatalization() {
        assert_eq!(k("K AH0 M P Y UW1 T ER0", "computer"), "こんぴゅーたー");
        assert_eq!(k("AE1 K SH AH0 N", "action"), "あくしょん");
        assert_eq!(k("N UW1", "new"), "にゅー");
        assert_eq!(k("F AY1 ER0", "fire"), "ふぁいあー");
    }

    #[test]
    fn gemination() {
        assert_eq!(k("K AE1 T", "cat"), "きゃっと");
        assert_eq!(k("D AA1 K ER0", "docker"), "どっかー");
        assert_eq!(k("TH R AA1 T AH0 L", "throttle"), "すろっとる");
        assert_eq!(k("B AA1 K S", "box"), "ぼっくす");
    }

    #[test]
    fn ey_after_a_vowel_is_a_diphthong() {
        // hiatus: クリエイト, クリエイター
        assert_eq!(k("K R IY0 EY1 T", "create"), "くりえいと");
        assert_eq!(k("K R IY0 EY1 T ER0", "creator"), "くりえいたー");
        // after a consonant the long form stays
        assert_eq!(k("D EY1 T AH0", "data"), "でーた");
        assert_eq!(k("S T EY1 T", "state"), "すてーと");
    }

    #[test]
    fn unstressed_re_pre_be_read_with_i() {
        assert_eq!(k("R IH0 M AA1 R K", "remark"), "りまーく");
        assert_eq!(k("R IH0 T ER1 N", "return"), "りたーん");
        assert_eq!(k("R IY2 K W AY1 ER0", "require"), "りくわいあー");
        assert_eq!(k("B IH0 K AH1 M", "become"), "びかむ");
        assert_eq!(k("P R IY0 S EH1 T", "preset"), "ぷりせっと");
        // de- keeps え (デフォルト, デバッグ), stressed re- is unchanged
        assert!(k("D IH0 F AO1 L T", "default").starts_with("でふ"));
        assert_eq!(k("R EH1 N D ER0", "render"), "れんだー");
        // a full vowel with secondary stress is not the prefix (レトロスペクティブ)
        assert!(k("R EH2 T R AH0 S P EH1 K T IH0 V", "retrospective").starts_with("れ"));
    }

    #[test]
    fn past_tense_ted_ded_geminates() {
        // ソーテッド, ネステッド, アデッド
        assert_eq!(k("S AO1 R T IH0 D", "sorted"), "そーてっど");
        assert_eq!(k("N EH1 S T AH0 D", "nested"), "ねすてっど");
        assert_eq!(k("AE1 D AH0 D", "added"), "あでっど");
        assert_eq!(k("N IY1 D", "need"), "にーど");
        assert_eq!(k("HH IH1 D AH0 N", "hidden"), "ひでん");
    }

    #[test]
    fn ey_before_nj_is_short() {
        // チェンジ, レンジ, デンジャー; before N + T the diphthong stays (ペインター)
        assert_eq!(k("CH EY1 N JH", "change"), "ちぇんじ");
        assert_eq!(k("R EY1 N JH", "range"), "れんじ");
        assert_eq!(k("D EY1 N JH ER0", "danger"), "でんじゃー");
        assert_eq!(k("P EY1 N T ER0", "painter"), "ぺいんたー");
    }

    #[test]
    fn final_fore_reads_like_for() {
        assert_eq!(k("B IH0 F AO1 R", "before"), "びふぉー");
        assert_eq!(k("DH EH1 R F AO2 R", "therefore"), "ぜあふぉー");
        assert_eq!(k("K AO1 R", "core"), "こあ");
        assert_eq!(k("S T AO1 R", "store"), "すとあ");
    }

    #[test]
    fn plural_ies_keeps_the_long_vowel() {
        // プロパティーズ, ストーリーズ (the singular already ends in ー)
        assert_eq!(k("P R AA1 P ER0 T IY0 Z", "properties"), "ぷろぱーてぃーず");
        assert!(k("S T AO1 R IY0 Z", "stories").ends_with("りーず"));
        assert_eq!(k("P R AA1 P ER0 T IY0", "property"), "ぷろぱーてぃー");
    }

    #[test]
    fn final_sm_is_zumu() {
        // プリズム, レイシズム (-ism)
        assert_eq!(k("P R IH1 Z AH0 M", "prism"), "ぷりずむ");
        assert_eq!(k("R EY1 S IH2 Z AH0 M", "racism"), "れーしずむ");
    }

    #[test]
    fn unstressed_ule_is_long() {
        // モジュール(ズ), スケジュールズ
        assert_eq!(k("M AA1 JH UW0 L", "module"), "もじゅーる");
        assert_eq!(k("M AA1 JH UW0 L Z", "modules"), "もじゅーるず");
    }

    #[test]
    fn secondary_ow_before_the_main_stress_is_short() {
        // ノティフィケーション; a final OW2 is unchanged
        assert_eq!(
            k("N OW2 T AH0 F AH0 K EY1 SH AH0 N", "notification"),
            "のてぃふぃけーしょん"
        );
        assert!(k("M OW2 T AH0 V EY1 SH AH0 N", "motivation").starts_with("もて"));
        assert!(k("F OW1 T OW2", "photo").starts_with("ふぉー"));
    }

    #[test]
    fn rejects_unknown_phonemes() {
        assert_eq!(arpabet_to_kana("XX YY", None), None);
        assert_eq!(arpabet_to_kana("", None), None);
    }
}
