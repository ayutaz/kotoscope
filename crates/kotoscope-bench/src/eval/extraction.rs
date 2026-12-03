//! Term extraction evaluation (P/R/F1 and P@k on normalized surface keys).

use crate::dataset::TermGold;
use crate::metrics::{precision_at_k, set_prf, term_key, SetPrf};
use kotoscope_core::{KotoError, Result};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Recall restricted to gold terms of one kind.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KindRecall {
    /// Gold terms of this kind (unique keys).
    pub gold: usize,
    /// Of which were predicted.
    pub found: usize,
    /// `found / gold`.
    pub recall: Option<f64>,
}

/// Term extraction report.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExtractionReport {
    /// Name of the extractor (set by the caller; `"unnamed"` by default).
    pub system: String,
    /// Projects present in the gold set.
    pub projects: Vec<String>,
    /// Unique gold keys.
    pub gold_terms: usize,
    /// Unique predicted keys.
    pub predicted_terms: usize,
    /// Set-based precision / recall / F1.
    pub prf: SetPrf,
    /// P@k for each requested `k`.
    pub precision_at_k: BTreeMap<usize, f64>,
    /// Recall per gold kind (`"unknown"` when null).
    pub recall_by_kind: BTreeMap<String, KindRecall>,
    /// Gold surfaces that were not predicted (first surface per key, sorted by key).
    pub missed: Vec<String>,
    /// Predicted surfaces that are not gold (first surface per key, in prediction order).
    pub false_positives: Vec<String>,
}

/// Evaluate a ranked list of predicted surfaces against `gold`. Matching uses
/// [`term_key`] (NFKC, lowercase, separators removed). Callers should pass the gold terms
/// of the project(s) the prediction was made for. Fails if any `k` is 0.
pub fn evaluate_extraction(
    gold: &[TermGold],
    predicted: &[String],
    k_values: &[usize],
) -> Result<ExtractionReport> {
    if k_values.contains(&0) {
        return Err(KotoError::invalid_input("k must be >= 1 for P@k"));
    }
    let gold_surfaces: Vec<&str> = gold.iter().map(|t| t.surface.as_str()).collect();
    let prf = set_prf(&gold_surfaces, predicted);
    let mut precision_at = BTreeMap::new();
    for k in k_values {
        let v = precision_at_k(&gold_surfaces, predicted, *k)
            .ok_or_else(|| KotoError::internal("P@k undefined for k >= 1"))?;
        precision_at.insert(*k, v);
    }
    // first surface / kind per key
    let mut gold_by_key: BTreeMap<String, (&str, String)> = BTreeMap::new();
    for t in gold {
        gold_by_key.entry(term_key(&t.surface)).or_insert((
            t.surface.as_str(),
            t.kind.clone().unwrap_or_else(|| "unknown".into()),
        ));
    }
    let mut pred_by_key: BTreeMap<String, &str> = BTreeMap::new();
    let mut pred_order: Vec<String> = Vec::new();
    for p in predicted {
        let key = term_key(p);
        if !pred_by_key.contains_key(&key) {
            pred_by_key.insert(key.clone(), p.as_str());
            pred_order.push(key);
        }
    }
    let mut recall_by_kind: BTreeMap<String, KindRecall> = BTreeMap::new();
    let mut missed = Vec::new();
    // Each gold key counts once, under the kind of its first occurrence.
    for (key, (surface, kind)) in &gold_by_key {
        let entry = recall_by_kind.entry(kind.clone()).or_insert(KindRecall {
            gold: 0,
            found: 0,
            recall: None,
        });
        entry.gold += 1;
        if pred_by_key.contains_key(key) {
            entry.found += 1;
        } else {
            missed.push((*surface).to_string());
        }
    }
    for kr in recall_by_kind.values_mut() {
        kr.recall = (kr.gold > 0).then(|| kr.found as f64 / kr.gold as f64);
    }
    let false_positives = pred_order
        .iter()
        .filter(|k| !gold_by_key.contains_key(*k))
        .map(|k| pred_by_key[k].to_string())
        .collect();
    let projects: BTreeSet<String> = gold.iter().map(|t| t.project.clone()).collect();
    Ok(ExtractionReport {
        system: "unnamed".into(),
        projects: projects.into_iter().collect(),
        gold_terms: gold_by_key.len(),
        predicted_terms: pred_by_key.len(),
        prf,
        precision_at_k: precision_at,
        recall_by_kind,
        missed,
        false_positives,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dataset::{Annotation, Split};

    fn term(id: &str, surface: &str, kind: Option<&str>) -> TermGold {
        TermGold {
            id: id.into(),
            project: "k8s".into(),
            split: Split::Test,
            surface: surface.into(),
            readings: vec!["あ".into()],
            kind: kind.map(Into::into),
            evidence: vec![],
            annotation: Annotation::Derived,
        }
    }

    #[test]
    fn hand_computed_extraction_metrics() {
        let gold = [
            term("t1", "Kubernetes", Some("product")),
            term("t2", "kubectl", Some("command")),
            term("t3", "Pod", None),
        ];
        let pred: Vec<String> = ["kubernetes", "Helm", "kubectl", "Kubernetes"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let r = evaluate_extraction(&gold, &pred, &[1, 2, 3]).unwrap();
        assert_eq!(r.projects, vec!["k8s"]);
        assert_eq!((r.gold_terms, r.predicted_terms), (3, 3));
        assert_eq!(r.prf.true_positives, 2);
        assert!((r.prf.precision.unwrap() - 2.0 / 3.0).abs() < 1e-12);
        assert!((r.prf.recall.unwrap() - 2.0 / 3.0).abs() < 1e-12);
        assert_eq!(r.precision_at_k[&1], 1.0);
        assert_eq!(r.precision_at_k[&2], 0.5);
        assert!((r.precision_at_k[&3] - 2.0 / 3.0).abs() < 1e-12);
        assert_eq!(r.missed, vec!["Pod"]);
        assert_eq!(r.false_positives, vec!["Helm"]);
        assert_eq!(r.recall_by_kind["product"].recall, Some(1.0));
        assert_eq!(r.recall_by_kind["unknown"].found, 0);
        assert_eq!(r.recall_by_kind["unknown"].recall, Some(0.0));
    }

    #[test]
    fn duplicate_gold_surfaces_count_once() {
        let mut t2 = term("t2", "Kubernetes", Some("product"));
        t2.project = "other".into();
        let gold = [
            term("t1", "Kubernetes", Some("product")),
            t2,
            term("t3", "kubernetes", None),
        ];
        let r = evaluate_extraction(&gold, &["k8s".to_string()], &[1]).unwrap();
        assert_eq!(r.gold_terms, 1);
        assert_eq!(r.recall_by_kind.len(), 1);
        assert_eq!(r.recall_by_kind["product"].gold, 1);
        assert_eq!(r.missed, vec!["Kubernetes"]);
        assert_eq!(r.projects, vec!["k8s", "other"]);
    }

    #[test]
    fn zero_k_is_rejected() {
        let gold = [term("t1", "Pod", None)];
        assert!(evaluate_extraction(&gold, &[], &[0]).is_err());
        let r = evaluate_extraction(&gold, &[], &[1]).unwrap();
        assert_eq!(r.prf.precision, None);
        assert_eq!(r.precision_at_k[&1], 0.0);
    }
}
