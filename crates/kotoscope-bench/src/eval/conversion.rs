//! Kana-kanji conversion evaluation.

use crate::dataset::{Category, ConversionCase, Split};
use crate::keystroke::{
    baseline_keystrokes, keystroke_saving_rate, selection_keystrokes, typing_keystrokes,
    TypingModel,
};
use crate::metrics::{
    bootstrap_mean_ci, first_correct_rank, latency_summary, macro_cer, micro_cer, min_cer, mrr,
    top_k_accuracy, CerParts, ConfidenceInterval, LatencySummary,
};
use kotoscope_core::{KotoError, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::time::Instant;

/// Group key used in [`ConversionReport::by_project`] for cases whose `project` is null.
pub const NO_PROJECT: &str = "(none)";

/// A kana-kanji conversion engine under test.
///
/// Implementations must be deterministic for a given input and must not learn from the
/// evaluation (the evaluator calls `convert` for the full input and, when KSR is enabled,
/// for every prefix of the input).
pub trait ConversionEngine {
    /// Engine name, unique within one comparison (e.g. `azookey@6da8174+kotoscope`).
    fn name(&self) -> &str;
    /// Candidates for `input` (hiragana, possibly with ASCII), best first.
    fn convert(&mut self, input: &str, left_context: Option<&str>) -> Vec<String>;
}

/// Bootstrap settings for confidence intervals.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BootstrapConfig {
    /// Number of resamples.
    pub resamples: usize,
    /// Confidence level in `(0, 1)`.
    pub confidence: f64,
    /// SplitMix64 seed (fixed for reproducibility).
    pub seed: u64,
}

impl Default for BootstrapConfig {
    fn default() -> Self {
        Self {
            resamples: 1000,
            confidence: 0.95,
            seed: 0x6B6F_746F_7363_6F70, // "kotoscop"
        }
    }
}

/// Conversion evaluation settings. Part of every report; comparisons require identical
/// settings (checked via [`ConversionConfig::fingerprint`]).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConversionConfig {
    /// `k` values for Top-k accuracy (each `1..=max_rank`).
    pub k_values: Vec<usize>,
    /// Candidates beyond this rank are ignored (MRR is MRR@max_rank).
    pub max_rank: usize,
    /// Typing model for KSR; `None` disables KSR (and the prefix conversions it needs).
    pub keystroke_model: Option<TypingModel>,
    /// Bootstrap CI settings; `None` disables confidence intervals.
    pub bootstrap: Option<BootstrapConfig>,
}

impl Default for ConversionConfig {
    fn default() -> Self {
        Self {
            k_values: vec![1, 3, 5],
            max_rank: 10,
            keystroke_model: Some(TypingModel::Romaji),
            bootstrap: Some(BootstrapConfig::default()),
        }
    }
}

impl ConversionConfig {
    /// sha256 (hex) of the canonical JSON of this config.
    pub fn fingerprint(&self) -> Result<String> {
        let json = serde_json::to_string(self)
            .map_err(|e| KotoError::internal(format!("cannot serialize config: {e}")))?;
        Ok(crate::dataset::sha256_hex(json.as_bytes()))
    }

    /// Reject settings that would make metrics meaningless.
    pub fn validate(&self) -> Result<()> {
        if self.max_rank == 0 {
            return Err(KotoError::invalid_input("max_rank must be >= 1"));
        }
        if self.k_values.is_empty() {
            return Err(KotoError::invalid_input("k_values must not be empty"));
        }
        if let Some(k) = self
            .k_values
            .iter()
            .find(|k| **k == 0 || **k > self.max_rank)
        {
            return Err(KotoError::invalid_input(format!(
                "k = {k} must be in 1..={} (max_rank)",
                self.max_rank
            )));
        }
        if let Some(b) = &self.bootstrap {
            if b.resamples == 0 || !(b.confidence > 0.0 && b.confidence < 1.0) {
                return Err(KotoError::invalid_input(
                    "bootstrap needs resamples >= 1 and confidence in (0, 1)",
                ));
            }
        }
        Ok(())
    }
}

/// KSR details for one case.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KsrCaseResult {
    /// Baseline keys (type full reading + convert + commit).
    pub baseline_keys: usize,
    /// Minimum keys with the engine (`None` = unreachable within `max_rank`).
    pub engine_keys: Option<usize>,
    /// Number of reading characters typed in the cheapest path.
    pub typed_chars: Option<usize>,
    /// Rank selected in the cheapest path.
    pub selected_rank: Option<usize>,
}

/// Result for one conversion case.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConversionCaseResult {
    /// Case id.
    pub id: String,
    /// Case category.
    pub category: Category,
    /// Case project.
    pub project: Option<String>,
    /// Case split.
    pub split: Split,
    /// Case annotation (e.g. `derived`, `synthetic-template`).
    pub annotation: String,
    /// Input reading.
    pub input: String,
    /// Left context.
    pub left_context: Option<String>,
    /// Accepted outputs.
    pub expected: Vec<String>,
    /// Candidates returned for the full input, truncated to `max_rank`.
    pub candidates: Vec<String>,
    /// Number of candidates returned before truncation.
    pub returned_candidates: usize,
    /// 1-based rank of the first accepted output within `candidates`.
    pub rank: Option<usize>,
    /// MinCER of the top-1 candidate (empty string if none); `None` if no reference is
    /// non-empty.
    pub cer: Option<CerParts>,
    /// Wall-clock time of the full-input `convert` call in nanoseconds.
    pub latency_ns: u64,
    /// KSR details (if enabled).
    pub ksr: Option<KsrCaseResult>,
}

/// Aggregated KSR.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KsrSummary {
    /// Typing model.
    pub model: TypingModel,
    /// Cases where an accepted output was reachable within `max_rank`.
    pub reachable_cases: usize,
    /// Cases where it was not (excluded from KSR).
    pub unreachable_cases: usize,
    /// Σ baseline keys over reachable cases.
    pub baseline_keys: usize,
    /// Σ engine keys over reachable cases (必要キー操作数の合計).
    pub engine_keys: usize,
    /// `1 − engine_keys / baseline_keys` over reachable cases.
    pub ksr: Option<f64>,
    /// Mean engine keys per reachable case (必要キー操作数の平均).
    pub mean_engine_keys: Option<f64>,
}

/// Aggregated metrics over a set of case results.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConversionSummary {
    /// Number of cases.
    pub cases: usize,
    /// Top-k accuracy for each configured `k`.
    pub top_k: BTreeMap<usize, f64>,
    /// MRR@max_rank.
    pub mrr: f64,
    /// Micro-averaged MinCER of the top-1 candidate.
    pub cer_micro: Option<f64>,
    /// Macro-averaged MinCER of the top-1 candidate.
    pub cer_macro: Option<f64>,
    /// Cases with a defined CER.
    pub cer_cases: usize,
    /// 誤変換率: share of cases whose top-1 candidate exists and is not accepted.
    pub misconversion_rate: f64,
    /// Share of cases with no candidate at all.
    pub no_candidate_rate: f64,
    /// KSR (if enabled).
    pub ksr: Option<KsrSummary>,
    /// Latency of full-input conversions.
    pub latency: Option<LatencySummary>,
    /// Bootstrap CI of Acc@1.
    pub acc1_ci: Option<ConfidenceInterval>,
    /// Bootstrap CI of MRR@max_rank.
    pub mrr_ci: Option<ConfidenceInterval>,
}

/// Full conversion report for one engine.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConversionReport {
    /// Engine name.
    pub engine: String,
    /// [`case_set_hash`] of the evaluated cases.
    pub case_set_hash: String,
    /// Settings used.
    pub config: ConversionConfig,
    /// [`ConversionConfig::fingerprint`].
    pub config_fingerprint: String,
    /// All cases.
    pub overall: ConversionSummary,
    /// Per category (key = category wire name).
    pub by_category: BTreeMap<String, ConversionSummary>,
    /// Per project ([`NO_PROJECT`] for cases without one), to see whether a single project
    /// dominates the result.
    pub by_project: BTreeMap<String, ConversionSummary>,
    /// Per annotation value, so synthetic cases can be reported separately from cases
    /// derived from real text.
    pub by_annotation: BTreeMap<String, ConversionSummary>,
    /// Per-case results in input order.
    pub cases: Vec<ConversionCaseResult>,
}

/// sha256 (hex) over the canonical JSON of every case, one per line, in the given order.
/// Two runs are comparable only if this hash is equal.
pub fn case_set_hash(cases: &[ConversionCase]) -> Result<String> {
    let mut lines = Vec::with_capacity(cases.len());
    for c in cases {
        lines
            .push(serde_json::to_string(c).map_err(|e| {
                KotoError::internal(format!("cannot serialize case {}: {e}", c.id))
            })?);
    }
    Ok(crate::dataset::sha256_hex(lines.join("\n").as_bytes()))
}

/// [`evaluate_conversion_with`] using [`ConversionConfig::default`].
pub fn evaluate_conversion(
    cases: &[ConversionCase],
    engine: &mut dyn ConversionEngine,
) -> Result<ConversionReport> {
    evaluate_conversion_with(cases, engine, &ConversionConfig::default())
}

/// Evaluate `engine` on `cases`. Fails on an empty case list or an invalid config.
pub fn evaluate_conversion_with(
    cases: &[ConversionCase],
    engine: &mut dyn ConversionEngine,
    config: &ConversionConfig,
) -> Result<ConversionReport> {
    if cases.is_empty() {
        return Err(KotoError::invalid_input("no conversion cases to evaluate"));
    }
    config.validate()?;
    let mut results = Vec::with_capacity(cases.len());
    for case in cases {
        results.push(evaluate_case(case, engine, config));
    }
    let all: Vec<&ConversionCaseResult> = results.iter().collect();
    let overall = summarize(&all, config);
    let by_category = summarize_groups(&results, config, |r| r.category.as_str().to_string());
    let by_annotation = summarize_groups(&results, config, |r| r.annotation.clone());
    let by_project = summarize_groups(&results, config, |r| {
        r.project.clone().unwrap_or_else(|| NO_PROJECT.to_string())
    });
    Ok(ConversionReport {
        engine: engine.name().to_string(),
        case_set_hash: case_set_hash(cases)?,
        config: config.clone(),
        config_fingerprint: config.fingerprint()?,
        overall,
        by_category,
        by_project,
        by_annotation,
        cases: results,
    })
}

/// Merge reports of the same engine evaluated on disjoint parts of a case set (e.g. one run
/// per project, each with that project's dictionary) into one report with recomputed
/// summaries. All parts must use identical settings. The merged `case_set_hash` is the
/// sha256 of the part hashes in order, so two engines merged over the same partition stay
/// comparable.
pub fn merge_conversion_reports(
    engine: &str,
    parts: Vec<ConversionReport>,
) -> Result<ConversionReport> {
    let first = parts
        .first()
        .ok_or_else(|| KotoError::invalid_input("no reports to merge"))?;
    let config = first.config.clone();
    let fingerprint = first.config_fingerprint.clone();
    if let Some(bad) = parts.iter().find(|p| p.config_fingerprint != fingerprint) {
        return Err(KotoError::invalid_input(format!(
            "cannot merge reports with different settings ({} vs {})",
            bad.engine, first.engine
        )));
    }
    let hash_input: String = parts
        .iter()
        .map(|p| p.case_set_hash.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    let case_set_hash = crate::dataset::sha256_hex(format!("merged:{hash_input}").as_bytes());
    let results: Vec<ConversionCaseResult> = parts.into_iter().flat_map(|p| p.cases).collect();
    let all: Vec<&ConversionCaseResult> = results.iter().collect();
    let overall = summarize(&all, &config);
    let by_category = summarize_groups(&results, &config, |r| r.category.as_str().to_string());
    let by_annotation = summarize_groups(&results, &config, |r| r.annotation.clone());
    let by_project = summarize_groups(&results, &config, |r| {
        r.project.clone().unwrap_or_else(|| NO_PROJECT.to_string())
    });
    Ok(ConversionReport {
        engine: engine.to_string(),
        case_set_hash,
        config,
        config_fingerprint: fingerprint,
        overall,
        by_category,
        by_project,
        by_annotation,
        cases: results,
    })
}

fn summarize_groups(
    results: &[ConversionCaseResult],
    config: &ConversionConfig,
    key: impl Fn(&ConversionCaseResult) -> String,
) -> BTreeMap<String, ConversionSummary> {
    let mut groups: BTreeMap<String, Vec<&ConversionCaseResult>> = BTreeMap::new();
    for r in results {
        groups.entry(key(r)).or_default().push(r);
    }
    groups
        .into_iter()
        .map(|(k, v)| (k, summarize(&v, config)))
        .collect()
}

/// Summarize a subset of case results.
pub(crate) fn summarize(
    results: &[&ConversionCaseResult],
    config: &ConversionConfig,
) -> ConversionSummary {
    let n = results.len();
    let ranks: Vec<Option<usize>> = results.iter().map(|r| r.rank).collect();
    let rate = |count: usize| if n == 0 { 0.0 } else { count as f64 / n as f64 };
    let top_k = config
        .k_values
        .iter()
        .map(|k| (*k, top_k_accuracy(&ranks, *k).unwrap_or(0.0)))
        .collect();
    let cer_parts: Vec<CerParts> = results.iter().filter_map(|r| r.cer).collect();
    let misconversions = results
        .iter()
        .filter(|r| !r.candidates.is_empty() && r.rank != Some(1))
        .count();
    let no_candidates = results.iter().filter(|r| r.candidates.is_empty()).count();
    let latencies: Vec<u64> = results.iter().map(|r| r.latency_ns).collect();
    let ksr = config.keystroke_model.map(|model| {
        let reachable: Vec<&KsrCaseResult> = results
            .iter()
            .filter_map(|r| r.ksr.as_ref())
            .filter(|k| k.engine_keys.is_some())
            .collect();
        let baseline_keys: usize = reachable.iter().map(|k| k.baseline_keys).sum();
        let engine_keys: usize = reachable.iter().filter_map(|k| k.engine_keys).sum();
        KsrSummary {
            model,
            reachable_cases: reachable.len(),
            unreachable_cases: n - reachable.len(),
            baseline_keys,
            engine_keys,
            ksr: keystroke_saving_rate(baseline_keys, engine_keys),
            mean_engine_keys: (!reachable.is_empty())
                .then(|| engine_keys as f64 / reachable.len() as f64),
        }
    });
    let (acc1_ci, mrr_ci) = match &config.bootstrap {
        Some(b) => {
            let acc: Vec<f64> = ranks
                .iter()
                .map(|r| if *r == Some(1) { 1.0 } else { 0.0 })
                .collect();
            let rr: Vec<f64> = ranks
                .iter()
                .map(|r| r.map_or(0.0, |x| 1.0 / x as f64))
                .collect();
            (
                bootstrap_mean_ci(&acc, b.resamples, b.confidence, b.seed),
                bootstrap_mean_ci(&rr, b.resamples, b.confidence, b.seed),
            )
        }
        None => (None, None),
    };
    ConversionSummary {
        cases: n,
        top_k,
        mrr: mrr(&ranks, Some(config.max_rank)).unwrap_or(0.0),
        cer_micro: micro_cer(&cer_parts),
        cer_macro: macro_cer(&cer_parts),
        cer_cases: cer_parts.len(),
        misconversion_rate: rate(misconversions),
        no_candidate_rate: rate(no_candidates),
        ksr,
        latency: latency_summary(&latencies),
        acc1_ci,
        mrr_ci,
    }
}

fn evaluate_case(
    case: &ConversionCase,
    engine: &mut dyn ConversionEngine,
    config: &ConversionConfig,
) -> ConversionCaseResult {
    let left = case.left_context.as_deref();
    let start = Instant::now();
    let mut candidates = engine.convert(&case.input, left);
    let elapsed = start.elapsed();
    let latency_ns = u64::try_from(elapsed.as_nanos()).unwrap_or(u64::MAX);
    let returned_candidates = candidates.len();
    candidates.truncate(config.max_rank);
    let rank = first_correct_rank(&candidates, &case.expected);
    let top1 = candidates.first().map(String::as_str).unwrap_or("");
    let cer = min_cer(top1, &case.expected);
    let ksr = config
        .keystroke_model
        .map(|model| keystrokes_for_case(case, rank, engine, config.max_rank, model));
    ConversionCaseResult {
        id: case.id.clone(),
        category: case.category,
        project: case.project.clone(),
        split: case.split,
        annotation: case.annotation.clone(),
        input: case.input.clone(),
        left_context: case.left_context.clone(),
        expected: case.expected.clone(),
        candidates,
        returned_candidates,
        rank,
        cer,
        latency_ns,
        ksr,
    }
}

/// Cheapest way to commit an accepted output: for every prefix of the input, convert it and
/// select the first accepted candidate (see the [`crate::keystroke`] module docs). The full
/// input reuses `full_rank`. Prefixes whose lower bound `typing(prefix) + 2` cannot beat the
/// best cost found so far are skipped (exact pruning, the result is unchanged).
fn keystrokes_for_case(
    case: &ConversionCase,
    full_rank: Option<usize>,
    engine: &mut dyn ConversionEngine,
    max_rank: usize,
    model: TypingModel,
) -> KsrCaseResult {
    let chars: Vec<char> = case.input.chars().collect();
    let mut best: Option<(usize, usize, usize)> =
        full_rank.map(|r| (selection_keystrokes(&case.input, r, model), chars.len(), r));
    for p in 1..chars.len() {
        let prefix: String = chars[..p].iter().collect();
        let lower_bound = typing_keystrokes(&prefix, model) + 2;
        if matches!(best, Some((cost, _, _)) if lower_bound >= cost) {
            continue;
        }
        let mut cands = engine.convert(&prefix, case.left_context.as_deref());
        cands.truncate(max_rank);
        if let Some(r) = first_correct_rank(&cands, &case.expected) {
            let cost = selection_keystrokes(&prefix, r, model);
            if best.is_none_or(|(b, _, _)| cost < b) {
                best = Some((cost, p, r));
            }
        }
    }
    KsrCaseResult {
        baseline_keys: baseline_keystrokes(&case.input, model),
        engine_keys: best.map(|b| b.0),
        typed_chars: best.map(|b| b.1),
        selected_rank: best.map(|b| b.2),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eval::test_support::{engine_a, four_cases};

    #[test]
    fn merged_report_equals_single_run_over_all_cases() {
        let cases = four_cases();
        let cfg = ConversionConfig {
            bootstrap: None,
            ..ConversionConfig::default()
        };
        let whole = evaluate_conversion_with(&cases, &mut engine_a(), &cfg).unwrap();
        let a = evaluate_conversion_with(&cases[..2], &mut engine_a(), &cfg).unwrap();
        let b = evaluate_conversion_with(&cases[2..], &mut engine_a(), &cfg).unwrap();
        let merged = merge_conversion_reports("A", vec![a.clone(), b.clone()]).unwrap();
        // Same partition merged again (e.g. for another engine) → same hash; different → not.
        let again = merge_conversion_reports("B", vec![a.clone(), b]).unwrap();
        assert_eq!(merged.case_set_hash, again.case_set_hash);
        let other = merge_conversion_reports("A", vec![a]).unwrap();
        assert_ne!(merged.case_set_hash, other.case_set_hash);
        assert_eq!(merged.overall.top_k, whole.overall.top_k);
        assert!(approx(merged.overall.mrr, whole.overall.mrr));
        assert_eq!(
            merged.by_category.keys().collect::<Vec<_>>(),
            whole.by_category.keys().collect::<Vec<_>>()
        );
        assert_eq!(merged.cases.len(), 4);
    }

    #[test]
    fn merge_rejects_mismatched_configs_and_empty_input() {
        let cases = four_cases();
        let c1 = ConversionConfig {
            bootstrap: None,
            ..ConversionConfig::default()
        };
        let c2 = ConversionConfig {
            bootstrap: None,
            max_rank: 5,
            ..ConversionConfig::default()
        };
        let a = evaluate_conversion_with(&cases[..2], &mut engine_a(), &c1).unwrap();
        let b = evaluate_conversion_with(&cases[2..], &mut engine_a(), &c2).unwrap();
        assert!(merge_conversion_reports("A", vec![a, b]).is_err());
        assert!(merge_conversion_reports("A", vec![]).is_err());
    }

    fn approx(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    fn kana_config() -> ConversionConfig {
        ConversionConfig {
            keystroke_model: Some(TypingModel::Kana),
            ..ConversionConfig::default()
        }
    }

    #[test]
    fn hand_computed_overall_metrics() {
        let cases = four_cases();
        let mut e = engine_a();
        let r = evaluate_conversion_with(&cases, &mut e, &kana_config()).unwrap();
        assert_eq!(r.engine, "A");
        let o = &r.overall;
        assert_eq!(o.cases, 4);
        // ranks: c1=1, c2=2, c3=none, c4=none
        assert!(approx(o.top_k[&1], 0.25));
        assert!(approx(o.top_k[&3], 0.5));
        assert!(approx(o.top_k[&5], 0.5));
        assert!(approx(o.mrr, 1.5 / 4.0));
        // CER of top-1: 今日/今日 0/2, 句襟/クエリ 3/3, テラフォーム/Terraform 9/9, ""/コツブ 3/3
        assert!(approx(o.cer_micro.unwrap(), 15.0 / 17.0));
        assert!(approx(o.cer_macro.unwrap(), 0.75));
        assert_eq!(o.cer_cases, 4);
        // c2 and c3 have a wrong top-1; c4 has no candidate
        assert!(approx(o.misconversion_rate, 0.5));
        assert!(approx(o.no_candidate_rate, 0.25));
        assert_eq!(o.latency.as_ref().unwrap().count, 4);
        let ci = o.acc1_ci.as_ref().unwrap();
        assert!(ci.lower <= 0.25 && 0.25 <= ci.upper);
    }

    #[test]
    fn hand_computed_ksr_with_kana_model() {
        let cases = four_cases();
        let mut e = engine_a();
        let r = evaluate_conversion_with(&cases, &mut e, &kana_config()).unwrap();
        // c1 きょう: baseline 3+2=5; prefix き → 今日 at rank 2: 1+2+1 = 4
        let c1 = r.cases[0].ksr.as_ref().unwrap();
        assert_eq!(c1.baseline_keys, 5);
        assert_eq!(c1.engine_keys, Some(4));
        assert_eq!(c1.typed_chars, Some(1));
        assert_eq!(c1.selected_rank, Some(2));
        // c2 くえり: baseline 5; prefix く → クエリ at rank 1: 1+1+1 = 3
        assert_eq!(r.cases[1].ksr.as_ref().unwrap().engine_keys, Some(3));
        // c3 / c4 unreachable
        assert_eq!(r.cases[2].ksr.as_ref().unwrap().engine_keys, None);
        let k = r.overall.ksr.as_ref().unwrap();
        assert_eq!(k.reachable_cases, 2);
        assert_eq!(k.unreachable_cases, 2);
        assert_eq!(k.baseline_keys, 10);
        assert_eq!(k.engine_keys, 7);
        assert!(approx(k.ksr.unwrap(), 0.3));
        assert!(approx(k.mean_engine_keys.unwrap(), 3.5));
    }

    #[test]
    fn per_category_and_per_case_results() {
        let cases = four_cases();
        let mut e = engine_a();
        let r = evaluate_conversion_with(&cases, &mut e, &kana_config()).unwrap();
        let keys: Vec<&str> = r.by_category.keys().map(String::as_str).collect();
        assert_eq!(keys, vec!["engineer", "general", "project_terms"]);
        let eng = &r.by_category["engineer"];
        assert_eq!(eng.cases, 2);
        assert!(approx(eng.top_k[&1], 0.0));
        assert!(approx(eng.top_k[&3], 0.5));
        assert_eq!(r.cases.len(), 4);
        assert_eq!(r.cases[1].rank, Some(2));
        assert_eq!(r.cases[1].candidates, vec!["句襟", "クエリ"]);
        assert_eq!(r.cases[3].returned_candidates, 0);
    }

    #[test]
    fn groups_by_annotation_to_separate_synthetic_cases() {
        let mut cases = four_cases();
        cases[1].annotation = "synthetic-template".into();
        cases[2].annotation = "synthetic-template".into();
        let mut e = engine_a();
        let r = evaluate_conversion_with(&cases, &mut e, &kana_config()).unwrap();
        let keys: Vec<&str> = r.by_annotation.keys().map(String::as_str).collect();
        assert_eq!(keys, vec!["derived", "synthetic-template"]);
        assert_eq!(r.by_annotation["synthetic-template"].cases, 2);
        assert!(approx(r.by_annotation["derived"].top_k[&1], 0.5));
        assert_eq!(r.cases[1].annotation, "synthetic-template");
    }

    #[test]
    fn groups_by_project_with_placeholder_for_general_cases() {
        let mut e = engine_a();
        let r = evaluate_conversion_with(&four_cases(), &mut e, &kana_config()).unwrap();
        let keys: Vec<&str> = r.by_project.keys().map(String::as_str).collect();
        assert_eq!(keys, vec![NO_PROJECT, "p"]);
        assert_eq!(r.by_project[NO_PROJECT].cases, 3);
        assert_eq!(r.by_project["p"].cases, 1);
    }

    #[test]
    fn candidates_beyond_max_rank_are_ignored() {
        let cases = four_cases();
        let mut e = engine_a();
        let cfg = ConversionConfig {
            k_values: vec![1],
            max_rank: 1,
            keystroke_model: None,
            bootstrap: None,
        };
        let r = evaluate_conversion_with(&cases, &mut e, &cfg).unwrap();
        assert_eq!(r.cases[1].rank, None);
        assert_eq!(r.cases[1].candidates, vec!["句襟"]);
        assert_eq!(r.cases[1].returned_candidates, 2);
        assert!(r.overall.ksr.is_none());
        assert!(r.overall.acc1_ci.is_none());
        // without KSR only full inputs are converted
        assert_eq!(e.calls.len(), 4);
    }

    #[test]
    fn rejects_empty_cases_and_bad_config() {
        let mut e = engine_a();
        assert!(evaluate_conversion(&[], &mut e).is_err());
        let bad = ConversionConfig {
            k_values: vec![20],
            ..ConversionConfig::default()
        };
        assert!(evaluate_conversion_with(&four_cases(), &mut e, &bad).is_err());
        let zero = ConversionConfig {
            k_values: vec![0],
            ..ConversionConfig::default()
        };
        assert!(zero.validate().is_err());
    }

    #[test]
    fn case_set_hash_is_order_and_content_sensitive() {
        let a = four_cases();
        let h = case_set_hash(&a).unwrap();
        assert_eq!(h.len(), 64);
        assert_eq!(h, case_set_hash(&four_cases()).unwrap());
        let mut b = four_cases();
        b.swap(0, 1);
        assert_ne!(h, case_set_hash(&b).unwrap());
        let mut c = four_cases();
        c[0].expected.push("京".into());
        assert_ne!(h, case_set_hash(&c).unwrap());
    }

    #[test]
    fn config_fingerprint_changes_with_settings() {
        let a = ConversionConfig::default();
        let b = ConversionConfig {
            max_rank: 5,
            ..ConversionConfig::default()
        };
        assert_eq!(a.fingerprint().unwrap(), a.fingerprint().unwrap());
        assert_ne!(a.fingerprint().unwrap(), b.fingerprint().unwrap());
    }

    #[test]
    fn report_roundtrips_through_json() {
        let mut e = engine_a();
        let r = evaluate_conversion_with(&four_cases(), &mut e, &kana_config()).unwrap();
        let json = serde_json::to_string(&r).unwrap();
        let back: ConversionReport = serde_json::from_str(&json).unwrap();
        assert_eq!(back, r);
    }
}
