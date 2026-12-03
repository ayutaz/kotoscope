//! Built-in reading lexicon (`data/lexicon.tsv`) and user overrides.

use kotoscope_core::kana::{normalize_reading, normalize_surface, variant_key};
use std::collections::HashMap;

/// A surface → readings table with exact and folded (variant-key) lookup.
#[derive(Debug, Clone, Default)]
pub(crate) struct Lexicon {
    readings: Vec<Vec<String>>,
    exact: HashMap<String, usize>,
    folded: HashMap<String, usize>,
    /// Category note (third TSV column) per entry index, when present.
    notes: HashMap<usize, String>,
}

/// How a lexicon lookup matched.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Match {
    /// Same surface, byte for byte.
    Exact,
    /// Same [`kotoscope_core::kana::variant_key`] (case / separators differ).
    Folded,
}

impl Lexicon {
    /// Parse `表記<TAB>読み1[,読み2...][<TAB>備考]` lines. `#` starts a comment line.
    /// Invalid readings are skipped; returns the lexicon and the number of skipped items.
    pub(crate) fn parse_tsv(text: &str) -> (Self, usize) {
        let mut skipped = 0;
        let mut pairs = Vec::new();
        let mut notes: Vec<(String, Option<String>)> = Vec::new();
        for line in text.lines() {
            let line = line.trim_end_matches('\r');
            if line.trim().is_empty() || line.starts_with('#') {
                continue;
            }
            let mut cols = line.split('\t');
            let (Some(surface), Some(readings)) = (cols.next(), cols.next()) else {
                skipped += 1;
                continue;
            };
            let mut ok = Vec::new();
            for r in readings.split(',') {
                match normalize_reading(r) {
                    Ok(r) => ok.push(r),
                    Err(_) => skipped += 1,
                }
            }
            let note = cols.next().map(str::trim).filter(|n| !n.is_empty());
            notes.push((surface.trim().to_string(), note.map(str::to_string)));
            pairs.push((surface.trim().to_string(), ok));
        }
        let mut lex = Self::from_pairs(pairs);
        for (surface, note) in notes {
            let (Some(note), Ok(surface)) = (note, normalize_surface(&surface)) else {
                continue;
            };
            if let Some(&i) = lex.exact.get(&surface) {
                lex.notes.entry(i).or_insert(note);
            }
        }
        (lex, skipped)
    }

    /// Category note and the lexicon's own spelling of `surface` (exact, then folded match).
    pub(crate) fn note(&self, surface: &str) -> Option<(&str, &str)> {
        let i = match self.exact.get(surface) {
            Some(&i) => i,
            None => *self.folded.get(&variant_key(surface))?,
        };
        let note = self.notes.get(&i)?;
        let spelling = self
            .exact
            .iter()
            .find(|(_, &j)| j == i)
            .map(|(s, _)| s.as_str())?;
        Some((note.as_str(), spelling))
    }

    /// Build from (surface, readings) pairs; readings are normalized, invalid ones dropped.
    pub(crate) fn from_pairs(pairs: impl IntoIterator<Item = (String, Vec<String>)>) -> Self {
        let mut lex = Self::default();
        for (surface, readings) in pairs {
            let Ok(surface) = normalize_surface(&surface) else {
                continue;
            };
            let readings: Vec<String> = readings
                .iter()
                .filter_map(|r| normalize_reading(r).ok())
                .collect();
            if readings.is_empty() {
                continue;
            }
            let idx = match lex.exact.get(&surface) {
                Some(&i) => i,
                None => {
                    lex.readings.push(Vec::new());
                    let i = lex.readings.len() - 1;
                    lex.exact.insert(surface.clone(), i);
                    lex.folded.entry(variant_key(&surface)).or_insert(i);
                    i
                }
            };
            for r in readings {
                if !lex.readings[idx].contains(&r) {
                    lex.readings[idx].push(r);
                }
            }
        }
        lex
    }

    /// Look up a surface.
    pub(crate) fn get(&self, surface: &str) -> Option<(&[String], Match)> {
        if let Some(&i) = self.exact.get(surface) {
            return Some((&self.readings[i], Match::Exact));
        }
        let key = variant_key(surface);
        if key.is_empty() {
            return None;
        }
        self.folded
            .get(&key)
            .map(|&i| (self.readings[i].as_slice(), Match::Folded))
    }

    /// Number of entries.
    pub(crate) fn len(&self) -> usize {
        self.readings.len()
    }

    /// All (surface, readings) pairs, in insertion order.
    pub(crate) fn pairs(&self) -> Vec<(String, Vec<String>)> {
        let mut v: Vec<(&String, usize)> = self.exact.iter().map(|(s, &i)| (s, i)).collect();
        v.sort_by_key(|&(_, i)| i);
        v.into_iter()
            .map(|(s, i)| (s.clone(), self.readings[i].clone()))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_tsv_with_comments_and_multiple_readings() {
        let (lex, skipped) = Lexicon::parse_tsv(
            "# header\nSQL\tえすきゅーえる,シークェル\tacronym\nbad\tabc\n\nAzure\tあじゅーる,あずーる\n",
        );
        assert_eq!(skipped, 1);
        assert_eq!(lex.len(), 2);
        let (r, m) = lex.get("SQL").unwrap();
        assert_eq!(r, ["えすきゅーえる", "しーくぇる"]);
        assert_eq!(m, Match::Exact);
        let (_, m) = lex.get("sql").unwrap();
        assert_eq!(m, Match::Folded);
        assert!(lex.get("NoSQL").is_none());
    }

    #[test]
    fn duplicate_surfaces_merge_readings() {
        let lex = Lexicon::from_pairs([
            ("GIF".to_string(), vec!["じふ".to_string()]),
            (
                "GIF".to_string(),
                vec!["ぎふ".to_string(), "じふ".to_string()],
            ),
        ]);
        assert_eq!(lex.get("GIF").unwrap().0, ["じふ", "ぎふ"]);
    }

    fn builtin() -> Lexicon {
        Lexicon::parse_tsv(include_str!("../data/lexicon.tsv")).0
    }

    /// -er / -or / -ar loanwords list the form with the final ー first.
    #[test]
    fn builtin_agent_nouns_list_the_long_vowel_first() {
        for (surface, rs) in builtin().pairs() {
            let lower = surface.to_ascii_lowercase();
            if !(lower.ends_with("er") || lower.ends_with("or") || lower.ends_with("ar")) {
                continue;
            }
            for (k, r) in rs.iter().enumerate() {
                let long = format!("{r}ー");
                if let Some(j) = rs.iter().position(|x| *x == long) {
                    assert!(j < k, "{surface}: {rs:?}");
                }
            }
        }
    }

    /// A letter J spelled じぇー is preceded by the same reading with じぇい.
    #[test]
    fn builtin_letter_j_lists_jei_first() {
        for (surface, rs) in builtin().pairs() {
            for (k, r) in rs.iter().enumerate() {
                if r.contains("じぇー") {
                    let jei = r.replace("じぇー", "じぇい");
                    let j = rs.iter().position(|x| *x == jei);
                    assert!(j.is_some_and(|j| j < k), "{surface}: {rs:?}");
                }
            }
        }
    }
}
