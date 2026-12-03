//! Japanese reading (hiragana) generation for English words, technical terms and
//! proper nouns, e.g. `PostgreSQL` → ぽすとぐれすきゅーえる, `llama.cpp` → らましーぴーぴー.
//!
//! See the crate README for the methods and data sources.

#![warn(missing_docs)]

mod arpabet;
mod derive;
pub mod eval;
mod lexicon;
mod number;
mod phoneme;
mod romaji;
mod rule;
mod spelling;
mod tokenize;

pub use phoneme::PhonemeDict;

use kotoscope_core::kana::{normalize_surface, to_hiragana};
use kotoscope_core::{Reading, ReadingSource};
use lexicon::{Lexicon, Match};
use std::sync::{Arc, OnceLock};
use tokenize::{tokenize, Token, TokenKind};
use unicode_normalization::UnicodeNormalization;

/// Which generation methods are enabled. Used to measure each method separately.
///
/// Segmentation, kana conversion, numbers and symbols are always active.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Methods {
    /// Built-in lexicon (`data/lexicon.tsv`). User overrides are always active.
    pub lexicon: bool,
    /// Letter-by-letter alphabet readings.
    pub spelling: bool,
    /// Romaji → hiragana.
    pub romaji: bool,
    /// Rule-based English spelling → kana.
    pub rule: bool,
    /// Pronunciation dictionary (CMUdict) → kana.
    pub phoneme: bool,
}

impl Methods {
    /// Every method enabled (the default).
    pub const ALL: Methods = Methods {
        lexicon: true,
        spelling: true,
        romaji: true,
        rule: true,
        phoneme: true,
    };
    /// Every method disabled.
    pub const NONE: Methods = Methods {
        lexicon: false,
        spelling: false,
        romaji: false,
        rule: false,
        phoneme: false,
    };
}

impl Default for Methods {
    fn default() -> Self {
        Methods::ALL
    }
}

/// The method that produced one part of a reading.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Method {
    /// User override.
    User,
    /// Built-in lexicon, exact surface match.
    Lexicon,
    /// Built-in lexicon, case / separator-insensitive match.
    LexiconFolded,
    /// Alphabet spelling.
    Spelling,
    /// Romaji.
    Romaji,
    /// Rule-based English.
    Rule,
    /// Pronunciation dictionary.
    Phoneme,
    /// Pronunciation dictionary, word split into two known words.
    PhonemeCompound,
    /// Hiragana / katakana input.
    Kana,
    /// Number read in English.
    NumberEn,
    /// Number read in Japanese.
    NumberJa,
    /// A symbol read aloud (`+` → ぷらす).
    Symbol,
    /// A separator that is not read.
    Silent,
}

impl Method {
    /// The [`ReadingSource`] this method maps to, `None` for structural parts
    /// (kana, numbers, symbols, separators).
    pub fn source(self) -> Option<ReadingSource> {
        match self {
            Method::User => Some(ReadingSource::User),
            Method::Lexicon | Method::LexiconFolded => Some(ReadingSource::Lexicon),
            Method::Spelling => Some(ReadingSource::Spelling),
            Method::Romaji => Some(ReadingSource::Romaji),
            Method::Rule => Some(ReadingSource::Rule),
            Method::Phoneme | Method::PhonemeCompound => Some(ReadingSource::Phoneme),
            Method::Kana
            | Method::NumberEn
            | Method::NumberJa
            | Method::Symbol
            | Method::Silent => None,
        }
    }
}

/// One segment of a generated reading.
#[derive(Debug, Clone, PartialEq)]
pub struct TracePart {
    /// The part of the (NFKC-normalized) surface.
    pub surface: String,
    /// Its reading (may be empty for silent separators).
    pub kana: String,
    /// How it was read.
    pub method: Method,
    /// Confidence of this part in `[0, 1]`.
    pub confidence: f32,
}

/// Explanation of how a reading was built: the segmentation and each part's method.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Trace {
    /// Parts in surface order.
    pub parts: Vec<TracePart>,
}

/// Which pronunciation dictionary a generator uses.
#[derive(Debug, Clone)]
enum PhonemeChoice {
    Embedded,
    Custom(Arc<PhonemeDict>),
}

/// Generates hiragana readings for a surface string.
///
/// Cheap to clone; the built-in lexicon and the embedded pronunciation dictionary are
/// shared process-wide and loaded lazily.
#[derive(Debug, Clone)]
pub struct ReadingGenerator {
    lexicon: &'static Lexicon,
    overrides: Arc<Lexicon>,
    phoneme: PhonemeChoice,
    methods: Methods,
    max_candidates: usize,
}

impl Default for ReadingGenerator {
    fn default() -> Self {
        Self::new()
    }
}

/// Number of partial hypotheses kept per position in the beam search.
const BEAM: usize = 8;
/// Longest token span looked up in the lexicon.
const MAX_SPAN: usize = 8;

/// The built-in lexicon, parsed once.
fn builtin_lexicon() -> &'static Lexicon {
    static LEX: OnceLock<Lexicon> = OnceLock::new();
    LEX.get_or_init(|| Lexicon::parse_tsv(include_str!("../data/lexicon.tsv")).0)
}

/// One candidate reading for a part of the surface.
#[derive(Debug, Clone)]
struct Cand {
    kana: String,
    method: Method,
    confidence: f32,
}

impl Cand {
    fn new(kana: impl Into<String>, method: Method, confidence: f32) -> Self {
        Self {
            kana: kana.into(),
            method,
            confidence,
        }
    }
}

/// A partial hypothesis in the beam search.
#[derive(Debug, Clone)]
struct Hyp {
    kana: String,
    score: f32,
    parts: Vec<TracePart>,
}

/// Sort by score (desc) then kana, drop duplicate kana, keep `n`.
fn prune(hyps: &mut Vec<Hyp>, n: usize) {
    hyps.sort_by(|a, b| {
        b.score
            .total_cmp(&a.score)
            .then_with(|| a.kana.cmp(&b.kana))
    });
    let mut seen = std::collections::HashSet::new();
    hyps.retain(|h| seen.insert(h.kana.clone()));
    hyps.truncate(n);
}

impl ReadingGenerator {
    /// Default maximum number of candidates returned by [`generate`](Self::generate).
    pub const DEFAULT_MAX_CANDIDATES: usize = 4;

    /// Create a generator with the built-in lexicon and (if the `embedded-cmudict`
    /// feature is on) the embedded pronunciation dictionary. No network access.
    ///
    /// The pronunciation dictionary is decompressed on first use; call
    /// [`warm_up`](Self::warm_up) to do it ahead of time.
    pub fn new() -> Self {
        Self {
            lexicon: builtin_lexicon(),
            overrides: Arc::new(Lexicon::default()),
            phoneme: PhonemeChoice::Embedded,
            methods: Methods::ALL,
            max_candidates: Self::DEFAULT_MAX_CANDIDATES,
        }
    }

    /// Add user overrides (highest priority). Readings may be hiragana or katakana;
    /// invalid ones are ignored. Overrides also apply inside compounds.
    pub fn with_overrides(
        mut self,
        overrides: impl IntoIterator<Item = (String, Vec<String>)>,
    ) -> Self {
        let mut pairs: Vec<(String, Vec<String>)> = self.overrides.pairs();
        pairs.extend(overrides);
        self.overrides = Arc::new(Lexicon::from_pairs(pairs));
        self
    }

    /// Set the maximum number of returned candidates (at least 1).
    pub fn with_max_candidates(mut self, n: usize) -> Self {
        self.max_candidates = n.max(1);
        self
    }

    /// Enable / disable methods (for evaluation).
    pub fn with_methods(mut self, methods: Methods) -> Self {
        self.methods = methods;
        self
    }

    /// Use a different pronunciation dictionary (e.g. loaded with [`PhonemeDict::from_path`]).
    pub fn with_phoneme_dict(mut self, dict: PhonemeDict) -> Self {
        self.phoneme = PhonemeChoice::Custom(Arc::new(dict));
        self
    }

    /// Load lazily initialized resources now (the embedded pronunciation dictionary).
    pub fn warm_up(&self) {
        let _ = self.phoneme_dict();
    }

    /// Number of entries in the built-in lexicon.
    pub fn lexicon_len(&self) -> usize {
        self.lexicon.len()
    }

    /// `true` if `surface` (or its case/separator variant) is in the built-in lexicon.
    pub fn lexicon_contains(&self, surface: &str) -> bool {
        self.lexicon.get(surface).is_some()
    }

    /// `true` if the built-in lexicon lists `surface` as a proper noun: a product, company,
    /// service, library, framework, language, OS, database, etc. Categories that mix
    /// generic vocabulary (`ai`, `format`, `infra`, `sec`, `net`) count only when the
    /// lexicon spells the entry with a capital. Generic categories (`concept`, `it`,
    /// `business`, `marketing`, ...) never count. Used to keep proper nouns that happen to
    /// read like common katakana words (`Rust` / `ラスト`).
    pub fn is_known_proper_noun(&self, surface: &str) -> bool {
        const PROPER: &[&str] = &[
            "tool", "company", "service", "lib", "product", "lang", "cloud", "saas", "fw", "brand",
            "hardware", "os", "db", "org",
        ];
        const MIXED: &[&str] = &["ai", "format", "infra", "sec", "net"];
        match self.lexicon.note(surface) {
            Some((note, _)) if PROPER.contains(&note) => true,
            Some((note, spelling)) if MIXED.contains(&note) => {
                spelling.chars().next().is_some_and(char::is_uppercase)
            }
            _ => false,
        }
    }

    fn phoneme_dict(&self) -> Option<&PhonemeDict> {
        match &self.phoneme {
            PhonemeChoice::Embedded => PhonemeDict::embedded(),
            PhonemeChoice::Custom(d) => Some(d),
        }
    }

    /// Generate readings: confidence descending, no duplicate kana, at most
    /// `max_candidates`. Empty if the surface cannot be read (e.g. contains kanji).
    pub fn generate(&self, surface: &str) -> Vec<Reading> {
        self.generate_with_trace(surface)
            .into_iter()
            .map(|(r, _)| r)
            .collect()
    }

    /// Like [`generate`](Self::generate), with an explanation for each reading.
    pub fn generate_with_trace(&self, surface: &str) -> Vec<(Reading, Trace)> {
        let Ok(surface) = normalize_surface(surface) else {
            return Vec::new();
        };
        let s: String = surface.nfkc().collect();
        let tokens = tokenize(&s);
        if tokens.is_empty() || tokens.iter().any(|t| t.kind == TokenKind::Unreadable) {
            return Vec::new();
        }
        let mut beams: Vec<Vec<Hyp>> = vec![Vec::new(); tokens.len() + 1];
        beams[0].push(Hyp {
            kana: String::new(),
            score: 1.0,
            parts: Vec::new(),
        });
        for i in 0..tokens.len() {
            prune(&mut beams[i], BEAM);
            if beams[i].is_empty() {
                continue;
            }
            let cur = std::mem::take(&mut beams[i]);
            for (j, cands) in self.span_candidates(&s, &tokens, i) {
                let text = &s[tokens[i].range.start..tokens[j - 1].range.end];
                for h in &cur {
                    for c in &cands {
                        let mut parts = h.parts.clone();
                        parts.push(TracePart {
                            surface: text.to_string(),
                            kana: c.kana.clone(),
                            method: c.method,
                            confidence: c.confidence,
                        });
                        beams[j].push(Hyp {
                            kana: format!("{}{}", h.kana, c.kana),
                            score: h.score * c.confidence,
                            parts,
                        });
                    }
                }
            }
        }
        let mut finals = std::mem::take(&mut beams[tokens.len()]);
        prune(&mut finals, BEAM);
        let mut out = Vec::new();
        for h in finals {
            let source = overall_source(&h.parts);
            if let Ok(r) = Reading::new(&h.kana, source, h.score) {
                if out.iter().all(|(o, _): &(Reading, Trace)| o.kana != r.kana) {
                    out.push((r, Trace { parts: h.parts }));
                }
            }
        }
        out.sort_by(|a, b| {
            b.0.confidence
                .total_cmp(&a.0.confidence)
                .then_with(|| a.0.kana.cmp(&b.0.kana))
        });
        out.truncate(self.max_candidates);
        out
    }

    /// Candidate readings for token spans starting at `i`: (end token index, candidates).
    fn span_candidates(&self, s: &str, tokens: &[Token], i: usize) -> Vec<(usize, Vec<Cand>)> {
        let mut out = Vec::new();
        let text_of = |i: usize, j: usize| &s[tokens[i].range.start..tokens[j - 1].range.end];
        let speakable = |t: &Token| !matches!(t.kind, TokenKind::Separator | TokenKind::Dot);
        // Multi-token spans: lexicon / overrides, and the pronunciation dictionary for
        // camelCase pieces written together (`YouTube`).
        if speakable(&tokens[i]) {
            for j in (i + 2)..=(i + MAX_SPAN).min(tokens.len()) {
                if !speakable(&tokens[j - 1]) {
                    continue;
                }
                let text = text_of(i, j);
                let mut cands = self.lexicon_candidates(text);
                let all_words = tokens[i..j].iter().all(|t| t.kind == TokenKind::Word);
                if all_words && self.methods.phoneme {
                    cands.extend(self.phoneme_candidates(text, 0.55, false));
                }
                add_vu_variants(text, &mut cands);
                if !cands.is_empty() {
                    out.push((j, cands));
                }
            }
        }
        let t = &tokens[i];
        let text = text_of(i, i + 1);
        let mut cands = match t.kind {
            TokenKind::Word => {
                // The first piece of a lowerCamelCase identifier is a verb (`useMemo`).
                let verb_position = i == 0
                    && text.starts_with(|c: char| c.is_ascii_lowercase())
                    && tokens.get(1).is_some_and(|n| {
                        n.kind == TokenKind::Word
                            && s[n.range.clone()].starts_with(|c: char| c.is_ascii_uppercase())
                    });
                let mut c = self.lexicon_candidates(text);
                c.extend(self.word_candidates(text, verb_position));
                c
            }
            TokenKind::Digits => {
                let mut c = self.lexicon_candidates(text);
                c.extend(number_candidates(s, tokens, i));
                c
            }
            TokenKind::Kana => vec![Cand::new(to_hiragana(text), Method::Kana, 1.0)],
            TokenKind::Separator => vec![Cand::new("", Method::Silent, 1.0)],
            TokenKind::Dot => {
                let between_digits = i > 0
                    && tokens[i - 1].kind == TokenKind::Digits
                    && tokens
                        .get(i + 1)
                        .is_some_and(|n| n.kind == TokenKind::Digits);
                if between_digits {
                    vec![
                        Cand::new("てん", Method::Symbol, 0.8),
                        Cand::new("ぽいんと", Method::Symbol, 0.6),
                    ]
                } else {
                    vec![
                        Cand::new("", Method::Silent, 1.0),
                        Cand::new("どっと", Method::Symbol, 0.35),
                    ]
                }
            }
            TokenKind::Symbol => symbol_candidates(text),
            TokenKind::Unreadable => Vec::new(),
        };
        if cands.is_empty() && t.kind == TokenKind::Word && self.methods.spelling {
            // last resort so that every ASCII word gets some reading
            cands = spelling::spell(text)
                .into_iter()
                .map(|k| Cand::new(k, Method::Spelling, 0.05))
                .collect();
        }
        if t.kind == TokenKind::Word {
            add_vu_variants(text, &mut cands);
        }
        if !cands.is_empty() {
            out.push((i + 1, cands));
        }
        out
    }

    /// User overrides and built-in lexicon hits for an exact span.
    fn lexicon_candidates(&self, text: &str) -> Vec<Cand> {
        let mut out = Vec::new();
        if let Some((rs, m)) = self.overrides.get(text) {
            let base = if m == Match::Exact { 1.0 } else { 0.98 };
            for (k, r) in rs.iter().enumerate() {
                out.push(Cand::new(r.clone(), Method::User, base - 0.02 * k as f32));
            }
        }
        if self.methods.lexicon {
            if let Some((rs, m)) = self.lexicon.get(text) {
                let (base, method) = match m {
                    Match::Exact => (0.95, Method::Lexicon),
                    Match::Folded => (0.9, Method::LexiconFolded),
                };
                for (k, r) in rs.iter().enumerate() {
                    let c = (base - 0.07 * k as f32).max(0.5);
                    out.push(Cand::new(r.clone(), method, c));
                }
            }
        }
        out
    }

    /// Pronunciation-dictionary readings of a whole ASCII word. In verb position the verb
    /// form of a noun / verb pair that differs only in a final S / Z comes first (`use`).
    fn phoneme_candidates(&self, word: &str, base: f32, verb: bool) -> Vec<Cand> {
        let Some(dict) = self.phoneme_dict() else {
            return Vec::new();
        };
        let lower = word.to_ascii_lowercase();
        let mut prons = dict.lookup(&lower);
        if verb {
            prefer_verb_form(&mut prons);
        }
        prons
            .iter()
            .enumerate()
            .filter_map(|(k, p)| {
                arpabet::arpabet_to_kana(p, Some(&lower))
                    .map(|kana| Cand::new(kana, Method::Phoneme, base - 0.1 * k as f32))
            })
            .collect()
    }

    /// Non-lexicon readings of one ASCII-letter token. `verb`: the token is in verb
    /// position (first piece of a lowerCamelCase identifier).
    fn word_candidates(&self, w: &str, verb: bool) -> Vec<Cand> {
        let m = self.methods;
        let len = w.len();
        let lower = w.to_ascii_lowercase();
        let all_upper = len >= 2 && w.bytes().all(|b| b.is_ascii_uppercase());
        let acronym = all_upper && len <= 6;
        let has_vowel = lower.bytes().any(|b| b"aeiouy".contains(&b));
        let mut out = Vec::new();
        if m.spelling {
            let conf = if len == 1 {
                0.8
            } else if acronym || (!has_vowel && len <= 5) {
                0.7
            } else if all_upper {
                0.25
            } else if len <= 3 {
                0.15
            } else {
                0.0
            };
            if conf > 0.0 {
                for (k, r) in spelling::spell(w).into_iter().enumerate() {
                    let c = if k == 0 { conf } else { conf * 0.6 };
                    out.push(Cand::new(r, Method::Spelling, c));
                }
            }
        }
        if len < 2 {
            return out;
        }
        let dict = self.phoneme_dict();
        let known_english = dict.is_some_and(|d| !d.lookup(&lower).is_empty());
        if m.phoneme {
            let base = if acronym { 0.4 } else { 0.6 };
            out.extend(self.phoneme_candidates(&lower, base, verb));
            if !known_english && len >= 5 {
                out.extend(self.compound_candidates(&lower));
            }
        }
        if m.romaji && !acronym {
            if let Some((kana, conf)) = romaji::romaji_confidence(&lower, known_english) {
                out.push(Cand::new(kana, Method::Romaji, conf));
            }
        }
        if m.rule {
            if let Some(kana) = rule::rule_to_kana(&lower) {
                out.push(Cand::new(
                    kana,
                    Method::Rule,
                    if acronym { 0.1 } else { 0.3 },
                ));
            }
        }
        out
    }

    /// Readings derived from known words for an unknown word: inflection
    /// (`sharding`), prefix (`debounce`) or two-word compound (`lockfile`).
    fn compound_candidates(&self, lower: &str) -> Vec<Cand> {
        let Some(dict) = self.phoneme_dict() else {
            return Vec::new();
        };
        let mut out = Vec::new();
        let known = |p: &str| -> Option<String> {
            if self.methods.lexicon {
                if let Some((rs, _)) = self.lexicon.get(p) {
                    return rs.first().cloned();
                }
            }
            let pron = dict.lookup(p);
            arpabet::arpabet_to_kana(pron.first()?, Some(p))
        };
        if self.methods.spelling {
            if let Some(k) = derive::spelled_prefix(lower, &known) {
                out.push(Cand::new(k, Method::PhonemeCompound, 0.5));
            }
        }
        out.extend(
            derive::derive(lower, dict, &known)
                .into_iter()
                .map(|d| Cand::new(d.kana, Method::PhonemeCompound, d.score)),
        );
        out
    }
}

/// Confidence factor of a ゔ variant relative to the ば-row reading it was made from.
const VU_FACTOR: f32 = 0.9;

/// Swap pronunciations so that the verb form comes first when the first two differ only
/// in a final S (noun) / Z (verb), as CMUdict lists `use`, `close`, `excuse`.
fn prefer_verb_form(prons: &mut [&str]) {
    if let [a, b, ..] = prons {
        if let (Some((ha, "S")), Some((hb, "Z"))) = (a.rsplit_once(' '), b.rsplit_once(' ')) {
            if ha == hb {
                prons.swap(0, 1);
            }
        }
    }
}

/// The ゔ form of a reading whose ば-row kana come from `v` (ば→ゔぁ, び→ゔぃ, べ→ゔぇ,
/// ぼ→ゔぉ). ぶ (a lone v, `native`) and び + small kana (`view` びゅー) are kept.
fn to_vu(kana: &str) -> Option<String> {
    let chars: Vec<char> = kana.chars().collect();
    let mut out = String::with_capacity(kana.len() + 6);
    let mut changed = false;
    for (k, &ch) in chars.iter().enumerate() {
        let small_next = chars
            .get(k + 1)
            .is_some_and(|n| matches!(n, 'ゃ' | 'ゅ' | 'ょ' | 'ぃ' | 'ぇ'));
        let vu = match ch {
            'ば' => Some("ゔぁ"),
            'び' if !small_next => Some("ゔぃ"),
            'べ' => Some("ゔぇ"),
            'ぼ' => Some("ゔぉ"),
            _ => None,
        };
        match vu {
            Some(v) => {
                out.push_str(v);
                changed = true;
            }
            None => out.push(ch),
        }
    }
    changed.then_some(out)
}

/// Add ゔ variants (lower confidence) for a span written with `v` and without `b`, so that
/// both ば-row and ゔ input (`vi` → ゔぃ) find the word. Spelled letters and user
/// overrides are left as they are.
fn add_vu_variants(text: &str, cands: &mut Vec<Cand>) {
    let has = |c: u8| text.bytes().any(|b| b.eq_ignore_ascii_case(&c));
    if !has(b'v') || has(b'b') {
        return;
    }
    let extra: Vec<Cand> = cands
        .iter()
        .filter(|c| !matches!(c.method, Method::Spelling | Method::User))
        .filter_map(|c| to_vu(&c.kana).map(|k| Cand::new(k, c.method, c.confidence * VU_FACTOR)))
        .collect();
    cands.extend(extra);
}

/// Readings of a symbol token.
fn symbol_candidates(sym: &str) -> Vec<Cand> {
    let list: &[(&str, f32)] = match sym {
        "+" => &[("ぷらす", 1.0)],
        "#" => &[("しゃーぷ", 0.9), ("はっしゅ", 0.4)],
        "&" => &[("あんど", 1.0)],
        "@" => &[("あっと", 1.0)],
        "%" => &[("ぱーせんと", 1.0)],
        _ => &[],
    };
    list.iter()
        .map(|&(k, c)| Cand::new(k, Method::Symbol, c))
        .collect()
}

/// Readings of a digit token, ordered by context: right after Latin letters
/// (`v2`, `GPT-4`, `Python3`) English comes first, otherwise Japanese.
fn number_candidates(s: &str, tokens: &[Token], i: usize) -> Vec<Cand> {
    let digits = &s[tokens[i].range.clone()];
    // fractional part of a decimal (`3.14`): digit by digit
    if i >= 2 && tokens[i - 1].kind == TokenKind::Dot && tokens[i - 2].kind == TokenKind::Digits {
        let mut c = Vec::new();
        if let Some(k) = number::ja_digits(digits) {
            c.push(Cand::new(k, Method::NumberJa, 0.8));
        }
        if let Some(k) = number::en_digits(digits) {
            c.push(Cand::new(k, Method::NumberEn, 0.6));
        }
        return c;
    }
    let after_latin = tokens[..i]
        .iter()
        .rev()
        .find(|t| t.kind != TokenKind::Separator)
        .is_some_and(|t| t.kind == TokenKind::Word);
    let value: Option<u64> = if digits.len() > 1 && digits.starts_with('0') {
        None
    } else {
        digits.parse().ok()
    };
    let en_card = value.and_then(number::en_cardinal);
    let ja_card = value.and_then(number::ja_cardinal);
    let mut c = Vec::new();
    let mut push = |k: Option<String>, m: Method, conf: f32| {
        if let Some(k) = k {
            c.push(Cand::new(k, m, conf));
        }
    };
    if after_latin && en_card.is_some() {
        push(en_card, Method::NumberEn, 0.9);
        push(ja_card, Method::NumberJa, 0.6);
        if digits.len() > 1 {
            push(number::en_digits(digits), Method::NumberEn, 0.5);
        }
    } else {
        push(ja_card, Method::NumberJa, 0.9);
        push(en_card, Method::NumberEn, 0.5);
        push(number::en_digits(digits), Method::NumberEn, 0.45);
        if value.is_none() || digits.len() > 1 {
            push(number::ja_digits(digits), Method::NumberJa, 0.4);
        }
    }
    c
}

/// The source of a whole reading: the least confident informative part decides.
fn overall_source(parts: &[TracePart]) -> ReadingSource {
    parts
        .iter()
        .filter_map(|p| p.method.source().map(|s| (s, p.confidence)))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map_or(ReadingSource::Rule, |(s, _)| s)
}
