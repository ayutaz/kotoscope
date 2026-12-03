//! Segmentation of a composition into conversion segments, including modeless English
//! detection.
//!
//! # Modeless English rules (誤爆防止)
//!
//! 1. A composition made only of literal characters (typed after Shift+letter) that
//!    contains a letter is one English segment.
//! 2. Otherwise an English span is created only around a **literal ASCII letter** (a key the
//!    romaji table could not convert, e.g. the `r` in `くべrねてs`). Valid romaji alone
//!    (`make` → `まけ`, `kube` → `くべ`) never becomes an English span.
//! 3. The span is the longest ASCII-dictionary word ([`ConversionEngine::convert_ascii`]
//!    exact match) that covers the literal and consists of letters only. Without a
//!    dictionary match, the span runs from the start of the letter-only word (stopping at
//!    punctuation, digits or the previous span) to the literal, merging adjacent spans.
//! 4. If the whole composition is valid romaji of 3+ letters and is an *exact* ASCII
//!    dictionary key, the English forms are appended **after** the kana candidates (the
//!    kana reading stays first).

use kotoscope_core::kana::variant_key;
use kotoscope_protocol::CandidateDto;

use crate::engine::{dedup_candidates, ConversionEngine, ENGINE_SOURCE};
use crate::romaji::{kana_to_romaji, Atom, AtomKind};
use crate::width::to_fullwidth_ascii;

/// Longest English word (in atoms) searched in the ASCII dictionary.
pub(crate) const MAX_ENGLISH_ATOMS: usize = 32;
/// Minimum length of valid romaji for rule 4.
pub(crate) const MIN_EXACT_ASCII_LEN: usize = 3;

/// A conversion segment: a range of atoms and its candidates.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ConvSeg {
    pub start: usize,
    pub end: usize,
    /// Hiragana reading, or the typed keys for English segments.
    pub reading: String,
    /// Never empty.
    pub candidates: Vec<CandidateDto>,
    pub selected: usize,
    pub english: bool,
    /// Created from prediction (Tab): the candidate's own reading is reported on commit.
    pub predicted: bool,
}

impl ConvSeg {
    fn new(start: usize, end: usize, reading: String, mut candidates: Vec<CandidateDto>) -> Self {
        if candidates.is_empty() {
            candidates.push(generated(&reading, reading.clone(), "ひらがな"));
        }
        ConvSeg {
            start,
            end,
            reading,
            candidates,
            selected: 0,
            english: false,
            predicted: false,
        }
    }

    pub fn selected_candidate(&self) -> Option<&CandidateDto> {
        self.candidates.get(self.selected)
    }

    /// Text shown / committed for this segment.
    pub fn surface(&self) -> &str {
        self.selected_candidate()
            .map(|c| c.surface.as_str())
            .unwrap_or(&self.reading)
    }

    /// Reading reported to the commit observer.
    pub fn commit_reading(&self) -> &str {
        match self.selected_candidate() {
            Some(c) if self.predicted && !c.reading.is_empty() => &c.reading,
            _ => &self.reading,
        }
    }

    /// Select the candidate with `surface`, adding it if missing.
    pub fn select_or_push(&mut self, surface: String, annotation: &str) {
        match self.candidates.iter().position(|c| c.surface == surface) {
            Some(i) => self.selected = i,
            None => {
                self.candidates
                    .push(generated(&self.reading, surface, annotation));
                self.selected = self.candidates.len() - 1;
            }
        }
    }

    fn shifted(mut self, base: usize) -> Self {
        self.start += base;
        self.end += base;
        self
    }
}

pub(crate) fn generated(reading: &str, surface: String, annotation: &str) -> CandidateDto {
    CandidateDto {
        surface,
        reading: reading.to_string(),
        annotation: Some(annotation.to_string()),
        source: ENGINE_SOURCE.to_string(),
        score: 0.0,
    }
}

/// Displayed characters of `atoms`.
pub(crate) fn kana_text(atoms: &[Atom]) -> String {
    atoms.iter().map(|a| a.text).collect()
}

/// Typed keys of `atoms[start..end]`. A multi-character syllable cut by the range
/// (e.g. only `き` of `きゃ`) is spelled from its kana instead.
pub(crate) fn raw_text(atoms: &[Atom], start: usize, end: usize) -> String {
    let mut out = String::new();
    let mut i = start;
    while i < end {
        let mut j = i + 1;
        while j < atoms.len() && atoms[j].raw.is_empty() {
            j += 1;
        }
        if !atoms[i].raw.is_empty() && j <= end {
            out.push_str(&atoms[i].raw);
            i = j;
        } else {
            let g = j.min(end);
            out.push_str(&kana_to_romaji(&kana_text(&atoms[i..g])));
            i = g;
        }
    }
    out
}

/// Atom that can be part of an English word: typed with letters only.
fn is_word_atom(a: &Atom) -> bool {
    if a.raw.is_empty() {
        a.kind == AtomKind::Kana
    } else {
        a.raw.chars().all(|c| c.is_ascii_alphabetic())
    }
}

/// Lowercase ASCII key of an ASCII-dictionary candidate.
fn ascii_key(c: &CandidateDto) -> Option<String> {
    if !c.reading.is_empty() && c.reading.is_ascii() {
        return Some(c.reading.to_ascii_lowercase());
    }
    let k = variant_key(&c.surface);
    k.is_ascii().then_some(k)
}

/// `true` if `c` is an exact ASCII-dictionary match for `typed`.
pub(crate) fn is_exact(c: &CandidateDto, typed: &str) -> bool {
    ascii_key(c).is_some_and(|k| k == typed.to_ascii_lowercase())
}

/// `(start, end, fallback)` English spans (rules 2–3).
fn english_spans<E: ConversionEngine>(
    engine: &E,
    atoms: &[Atom],
    limit: usize,
) -> Vec<(usize, usize, bool)> {
    let n = atoms.len();
    let mut offs = Vec::with_capacity(n + 1);
    let mut raw = String::new();
    for a in atoms {
        offs.push(raw.len());
        raw.push_str(&a.raw.to_ascii_lowercase());
    }
    offs.push(raw.len());

    let mut spans: Vec<(usize, usize, bool)> = Vec::new();
    let mut prev_end = 0;
    for l in 0..n {
        if l < prev_end || !atoms[l].is_literal_letter() {
            continue;
        }
        let lo = prev_end.max((l + 1).saturating_sub(MAX_ENGLISH_ATOMS));
        let mut word_start = l;
        while word_start > lo && is_word_atom(&atoms[word_start - 1]) {
            word_start -= 1;
        }
        let found = (word_start..=l)
            .filter(|&s| !atoms[s].raw.is_empty())
            .find_map(|s| {
                let typed = &raw[offs[s]..offs[l + 1]];
                engine
                    .convert_ascii(typed, limit)
                    .iter()
                    .filter_map(|c| {
                        let key = ascii_key(c)?;
                        if key.len() < typed.len() || !raw[offs[s]..].starts_with(&key) {
                            return None;
                        }
                        let end_off = offs[s] + key.len();
                        let j = (l + 1..=n).rev().find(|&j| offs[j] == end_off)?;
                        (j - s <= MAX_ENGLISH_ATOMS && atoms[s..j].iter().all(is_word_atom))
                            .then_some(j)
                    })
                    .max()
                    .map(|j| (s, j))
            });
        match found {
            Some((s, e)) => {
                spans.push((s, e, false));
                prev_end = e;
            }
            None => {
                match spans.last_mut() {
                    Some(last) if last.2 && last.1 == word_start => last.1 = l + 1,
                    _ => spans.push((word_start, l + 1, true)),
                }
                prev_end = l + 1;
            }
        }
    }
    spans
}

/// One English segment for `atoms[start..end]`: exact dictionary forms → as typed →
/// other dictionary forms → full-width → the kana display.
pub(crate) fn english_segment<E: ConversionEngine>(
    engine: &E,
    atoms: &[Atom],
    start: usize,
    end: usize,
    limit: usize,
) -> ConvSeg {
    let typed = raw_text(atoms, start, end);
    let display = kana_text(&atoms[start..end]);
    let (exact, other): (Vec<_>, Vec<_>) = engine
        .convert_ascii(&typed, limit)
        .into_iter()
        .partition(|c| is_exact(c, &typed));
    let mut c = exact;
    c.push(generated(&typed, typed.clone(), "英字"));
    c.extend(other);
    c.push(generated(&typed, to_fullwidth_ascii(&typed), "全角英数"));
    c.push(generated(&typed, display, "入力表示"));
    dedup_candidates(&mut c);
    let mut seg = ConvSeg::new(start, end, typed, c);
    seg.english = true;
    seg
}

/// A single segment for `atoms[start..end]` (used for resizing and F6–F10).
pub(crate) fn segment_for_range<E: ConversionEngine>(
    engine: &E,
    atoms: &[Atom],
    start: usize,
    end: usize,
    limit: usize,
) -> ConvSeg {
    if atoms[start..end].iter().any(Atom::is_literal_letter) {
        english_segment(engine, atoms, start, end, limit)
    } else {
        let reading = kana_text(&atoms[start..end]);
        let c = engine.convert_segment(&reading);
        ConvSeg::new(start, end, reading, c)
    }
}

fn kana_region<E: ConversionEngine>(
    engine: &E,
    atoms: &[Atom],
    start: usize,
    end: usize,
) -> Vec<ConvSeg> {
    let reading = kana_text(&atoms[start..end]);
    let res = engine.convert(&reading);
    let joined: String = res.iter().map(|r| r.reading.as_str()).collect();
    if joined != reading || res.iter().any(|r| r.reading.is_empty()) {
        // The engine broke its contract: fall back to one segment.
        let c = engine.convert_segment(&reading);
        return vec![ConvSeg::new(start, end, reading, c)];
    }
    let mut pos = start;
    res.into_iter()
        .map(|r| {
            let len = r.reading.chars().count();
            let seg = ConvSeg::new(pos, pos + len, r.reading, r.candidates);
            pos += len;
            seg
        })
        .collect()
}

/// Split `atoms` into conversion segments. Ranges are offset by `base`.
pub(crate) fn plan<E: ConversionEngine>(
    engine: &E,
    atoms: &[Atom],
    base: usize,
    limit: usize,
) -> Vec<ConvSeg> {
    let n = atoms.len();
    if n == 0 {
        return Vec::new();
    }
    // Rule 1.
    if atoms.iter().all(|a| a.kind == AtomKind::Literal)
        && atoms.iter().any(Atom::is_literal_letter)
    {
        return vec![english_segment(engine, atoms, 0, n, limit).shifted(base)];
    }
    let mut segs = Vec::new();
    let mut pos = 0;
    for (s, e, _) in english_spans(engine, atoms, limit) {
        if pos < s {
            segs.extend(kana_region(engine, atoms, pos, s));
        }
        segs.push(english_segment(engine, atoms, s, e, limit));
        pos = e;
    }
    if pos < n {
        segs.extend(kana_region(engine, atoms, pos, n));
    }
    // Rule 4.
    if let [only] = segs.as_mut_slice() {
        if !only.english {
            let typed = raw_text(atoms, 0, n);
            if typed.len() >= MIN_EXACT_ASCII_LEN && typed.bytes().all(|b| b.is_ascii_alphabetic())
            {
                let exact: Vec<CandidateDto> = engine
                    .convert_ascii(&typed, limit)
                    .into_iter()
                    .filter(|c| is_exact(c, &typed))
                    .collect();
                if !exact.is_empty() {
                    only.candidates.extend(exact);
                    only.candidates
                        .push(generated(&typed, typed.clone(), "英字"));
                    dedup_candidates(&mut only.candidates);
                }
            }
        }
    }
    segs.into_iter().map(|s| s.shifted(base)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{DictionaryEngine, MemorySource};
    use crate::romaji::{feed, flush};

    fn atoms(s: &str) -> Vec<Atom> {
        let mut p = String::new();
        let mut out = Vec::new();
        for c in s.chars() {
            feed(&mut p, c, &mut out);
        }
        flush(&mut p, &mut out);
        out
    }

    #[test]
    fn raw_text_spells_partial_syllables_from_kana() {
        let a = atoms("kyakka");
        assert_eq!(raw_text(&a, 0, a.len()), "kyakka");
        assert_eq!(raw_text(&a, 0, 1), "ki");
        assert_eq!(raw_text(&a, 1, 2), "xya");
    }

    #[test]
    fn select_or_push_adds_missing_forms() {
        let mut s = ConvSeg::new(0, 1, "あ".into(), Vec::new());
        assert_eq!(s.surface(), "あ");
        s.select_or_push("ア".into(), "カタカナ");
        assert_eq!(s.surface(), "ア");
        s.select_or_push("あ".into(), "ひらがな");
        assert_eq!(s.selected, 0);
    }

    struct Broken;
    impl ConversionEngine for Broken {
        fn convert(&self, _: &str) -> Vec<crate::SegmentCandidates> {
            vec![crate::SegmentCandidates {
                reading: "ずれ".into(),
                candidates: Vec::new(),
            }]
        }
        fn convert_segment(&self, _: &str) -> Vec<CandidateDto> {
            Vec::new()
        }
        fn predict(&self, _: &str, _: usize) -> Vec<CandidateDto> {
            Vec::new()
        }
        fn convert_ascii(&self, _: &str, _: usize) -> Vec<CandidateDto> {
            Vec::new()
        }
    }

    #[test]
    fn engine_contract_violations_fall_back_to_one_kana_segment() {
        let a = atoms("aiu");
        let segs = plan(&Broken, &a, 0, 10);
        assert_eq!(segs.len(), 1);
        assert_eq!(segs[0].surface(), "あいう");
        assert_eq!((segs[0].start, segs[0].end), (0, 3));
    }

    #[test]
    fn exact_match_uses_reading_or_variant_key() {
        let mut c = generated("", "Git-Hub".into(), "");
        assert!(is_exact(&c, "GitHub"));
        c.reading = "github".into();
        assert!(is_exact(&c, "GITHUB"));
        assert!(!is_exact(&c, "git"));
    }

    #[test]
    fn plan_offsets_ranges() {
        let e = DictionaryEngine::new(MemorySource::new());
        let a = atoms("aiu");
        let segs = plan(&e, &a, 5, 10);
        assert_eq!((segs[0].start, segs[0].end), (5, 8));
        assert!(plan(&e, &[], 0, 10).is_empty());
    }
}
