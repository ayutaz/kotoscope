//! Reading generation evaluation.
//!
//! A case is correct at rank `r` when the `r`-th generated reading, normalized with
//! [`kotoscope_core::kana::normalize_reading`] (so katakana output is accepted), equals one
//! of the gold readings. Candidates that cannot be normalized stay in place (they occupy a
//! rank but never match) and are counted in `invalid_candidates`.

use crate::dataset::TermGold;
use crate::metrics::{mrr, top_k_accuracy};
use kotoscope_core::kana::normalize_reading;
use kotoscope_core::{KotoError, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Reading evaluation settings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReadingConfig {
    /// Name of the method / generator being evaluated.
    pub method: String,
    /// `k` values for Top-k accuracy (each `>= 1`).
    pub k_values: Vec<usize>,
}

impl Default for ReadingConfig {
    fn default() -> Self {
        Self {
            method: "unnamed".into(),
            k_values: vec![1, 3, 5],
        }
    }
}

/// Result for one term.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReadingCaseResult {
    /// Term id.
    pub id: String,
    /// Term project.
    pub project: String,
    /// Surface.
    pub surface: String,
    /// Kind label (if any).
    pub kind: Option<String>,
    /// Gold readings.
    pub gold: Vec<String>,
    /// Generated readings as returned (not normalized).
    pub candidates: Vec<String>,
    /// 1-based rank of the first correct reading.
    pub rank: Option<usize>,
    /// In-lexicon flag (if a lexicon predicate was given).
    pub in_lexicon: Option<bool>,
    /// Candidates that are not valid readings after normalization.
    pub invalid_candidates: usize,
}

/// Aggregated reading metrics.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReadingSummary {
    /// Number of terms.
    pub cases: usize,
    /// Top-k accuracy (Top-1 = 読み生成正解率).
    pub top_k: BTreeMap<usize, f64>,
    /// MRR (no cutoff).
    pub mrr: f64,
    /// Terms for which the generator returned nothing.
    pub empty_output_cases: usize,
    /// Total invalid candidates.
    pub invalid_candidates: usize,
}

/// Reading evaluation report for one method.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReadingReport {
    /// Method name.
    pub method: String,
    /// All terms.
    pub overall: ReadingSummary,
    /// Per kind (`"unknown"` when the kind is null).
    pub by_kind: BTreeMap<String, ReadingSummary>,
    /// `"in_lexicon"` / `"out_of_lexicon"` (empty when no predicate was given).
    pub by_lexicon: BTreeMap<String, ReadingSummary>,
    /// Per-term results in input order.
    pub cases: Vec<ReadingCaseResult>,
}

/// Evaluate `gen` (surface → readings, best first) with [`ReadingConfig::default`].
pub fn evaluate_reading(
    cases: &[TermGold],
    gen: impl Fn(&str) -> Vec<String>,
) -> Result<ReadingReport> {
    evaluate_reading_with(cases, gen, None, &ReadingConfig::default())
}

/// Evaluate `gen`; `is_in_lexicon(surface)` (optional) splits results into in-lexicon and
/// out-of-lexicon terms. Fails on an empty term list or a `k` of 0.
pub fn evaluate_reading_with(
    cases: &[TermGold],
    gen: impl Fn(&str) -> Vec<String>,
    is_in_lexicon: Option<&dyn Fn(&str) -> bool>,
    config: &ReadingConfig,
) -> Result<ReadingReport> {
    if cases.is_empty() {
        return Err(KotoError::invalid_input(
            "no terms to evaluate readings for",
        ));
    }
    if config.k_values.is_empty() || config.k_values.contains(&0) {
        return Err(KotoError::invalid_input(
            "k_values must be non-empty and >= 1",
        ));
    }
    let results: Vec<ReadingCaseResult> = cases
        .iter()
        .map(|t| {
            let candidates = gen(&t.surface);
            let normalized: Vec<Option<String>> = candidates
                .iter()
                .map(|c| normalize_reading(c).ok())
                .collect();
            let invalid_candidates = normalized.iter().filter(|n| n.is_none()).count();
            let rank = normalized
                .iter()
                .position(|n| matches!(n, Some(r) if t.readings.contains(r)))
                .map(|i| i + 1);
            ReadingCaseResult {
                id: t.id.clone(),
                project: t.project.clone(),
                surface: t.surface.clone(),
                kind: t.kind.clone(),
                gold: t.readings.clone(),
                candidates,
                rank,
                in_lexicon: is_in_lexicon.map(|f| f(&t.surface)),
                invalid_candidates,
            }
        })
        .collect();
    let all: Vec<&ReadingCaseResult> = results.iter().collect();
    let mut by_kind: BTreeMap<String, Vec<&ReadingCaseResult>> = BTreeMap::new();
    let mut by_lexicon: BTreeMap<String, Vec<&ReadingCaseResult>> = BTreeMap::new();
    for r in &results {
        by_kind
            .entry(r.kind.clone().unwrap_or_else(|| "unknown".into()))
            .or_default()
            .push(r);
        if let Some(inl) = r.in_lexicon {
            let key = if inl { "in_lexicon" } else { "out_of_lexicon" };
            by_lexicon.entry(key.into()).or_default().push(r);
        }
    }
    let ks = &config.k_values;
    Ok(ReadingReport {
        method: config.method.clone(),
        overall: summarize(&all, ks),
        by_kind: by_kind
            .into_iter()
            .map(|(k, v)| (k, summarize(&v, ks)))
            .collect(),
        by_lexicon: by_lexicon
            .into_iter()
            .map(|(k, v)| (k, summarize(&v, ks)))
            .collect(),
        cases: results,
    })
}

/// A reading generator: surface → readings, best first.
pub type ReadingGenerator<'a> = &'a dyn Fn(&str) -> Vec<String>;

/// Evaluate several named methods on the same terms (方式別).
pub fn evaluate_reading_methods(
    cases: &[TermGold],
    methods: &[(&str, ReadingGenerator<'_>)],
    is_in_lexicon: Option<&dyn Fn(&str) -> bool>,
    k_values: &[usize],
) -> Result<Vec<ReadingReport>> {
    methods
        .iter()
        .map(|(name, gen)| {
            let config = ReadingConfig {
                method: (*name).to_string(),
                k_values: k_values.to_vec(),
            };
            evaluate_reading_with(cases, gen, is_in_lexicon, &config)
        })
        .collect()
}

fn summarize(results: &[&ReadingCaseResult], k_values: &[usize]) -> ReadingSummary {
    let ranks: Vec<Option<usize>> = results.iter().map(|r| r.rank).collect();
    ReadingSummary {
        cases: results.len(),
        top_k: k_values
            .iter()
            .map(|k| (*k, top_k_accuracy(&ranks, *k).unwrap_or(0.0)))
            .collect(),
        mrr: mrr(&ranks, None).unwrap_or(0.0),
        empty_output_cases: results.iter().filter(|r| r.candidates.is_empty()).count(),
        invalid_candidates: results.iter().map(|r| r.invalid_candidates).sum(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dataset::{Annotation, Split};

    fn term(id: &str, surface: &str, readings: &[&str], kind: Option<&str>) -> TermGold {
        TermGold {
            id: id.into(),
            project: "p".into(),
            split: Split::Test,
            surface: surface.into(),
            readings: readings.iter().map(|s| s.to_string()).collect(),
            kind: kind.map(Into::into),
            evidence: vec![],
            annotation: Annotation::CrossChecked,
        }
    }

    fn terms() -> Vec<TermGold> {
        vec![
            term(
                "t1",
                "Kubernetes",
                &["くばねてぃす", "くーべねてぃす"],
                Some("product"),
            ),
            term("t2", "RAG", &["らぐ"], Some("abbreviation")),
            term("t3", "冪等性", &["べきとうせい"], None),
        ]
    }

    fn gen(surface: &str) -> Vec<String> {
        let v: &[&str] = match surface {
            "Kubernetes" => &["クバネティス"],
            "RAG" => &["あーるえーじー", "らぐ"],
            "冪等性" => &["xyz"],
            _ => &[],
        };
        v.iter().map(|s| s.to_string()).collect()
    }

    fn approx(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn hand_computed_reading_accuracy() {
        let r = evaluate_reading(&terms(), gen).unwrap();
        let o = &r.overall;
        assert_eq!(o.cases, 3);
        assert!(approx(o.top_k[&1], 1.0 / 3.0));
        assert!(approx(o.top_k[&3], 2.0 / 3.0));
        assert!(approx(o.mrr, 0.5));
        assert_eq!(o.invalid_candidates, 1);
        assert_eq!(r.cases[0].rank, Some(1), "katakana output is normalized");
        assert_eq!(r.cases[1].rank, Some(2));
        assert_eq!(r.cases[2].rank, None);
        let kinds: Vec<&str> = r.by_kind.keys().map(String::as_str).collect();
        assert_eq!(kinds, vec!["abbreviation", "product", "unknown"]);
        assert!(r.by_lexicon.is_empty());
    }

    #[test]
    fn splits_in_and_out_of_lexicon() {
        let lex = |s: &str| s == "Kubernetes";
        let r =
            evaluate_reading_with(&terms(), gen, Some(&lex), &ReadingConfig::default()).unwrap();
        let inl = &r.by_lexicon["in_lexicon"];
        let out = &r.by_lexicon["out_of_lexicon"];
        assert_eq!((inl.cases, out.cases), (1, 2));
        assert!(approx(inl.top_k[&1], 1.0));
        assert!(approx(out.top_k[&1], 0.0));
        assert!(approx(out.top_k[&3], 0.5));
        assert_eq!(r.cases[0].in_lexicon, Some(true));
    }

    #[test]
    fn evaluates_several_methods() {
        let none = |_: &str| Vec::<String>::new();
        let methods: [(&str, ReadingGenerator<'_>); 2] = [("table", &gen), ("empty", &none)];
        let reports = evaluate_reading_methods(&terms(), &methods, None, &[1]).unwrap();
        assert_eq!(reports.len(), 2);
        assert_eq!(reports[0].method, "table");
        assert_eq!(reports[1].overall.empty_output_cases, 3);
        assert!(approx(reports[1].overall.top_k[&1], 0.0));
    }

    #[test]
    fn rejects_empty_input_and_zero_k() {
        assert!(evaluate_reading(&[], gen).is_err());
        let cfg = ReadingConfig {
            method: "m".into(),
            k_values: vec![0],
        };
        assert!(evaluate_reading_with(&terms(), gen, None, &cfg).is_err());
    }
}
