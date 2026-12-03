//! Comparison of several conversion engines under identical conditions.

use super::conversion::{
    evaluate_conversion_with, ConversionConfig, ConversionEngine, ConversionReport,
};
use crate::dataset::ConversionCase;
use crate::metrics::{bootstrap_mean_ci, mcnemar_exact_p, ConfidenceInterval};
use kotoscope_core::{KotoError, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// One engine's row in a comparison, relative to the baseline.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EngineComparison {
    /// Engine name.
    pub engine: String,
    /// Acc@1.
    pub acc1: f64,
    /// MRR@max_rank.
    pub mrr: f64,
    /// Micro MinCER.
    pub cer_micro: Option<f64>,
    /// KSR over reachable cases.
    pub ksr: Option<f64>,
    /// Cases correct at rank 1 for the baseline but not for this engine (誤爆).
    pub regressions: usize,
    /// Cases correct at rank 1 for this engine but not for the baseline.
    pub improvements: usize,
    /// 誤爆率: `regressions / cases`.
    pub regression_rate: f64,
    /// Exact McNemar p-value for the Acc@1 difference (1.0 for the baseline itself).
    pub mcnemar_p: f64,
    /// Paired bootstrap CI of `Acc@1(engine) − Acc@1(baseline)`.
    pub acc1_diff_ci: Option<ConfidenceInterval>,
}

/// Comparison of several engines on the same cases and config.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ComparisonReport {
    /// Baseline engine name.
    pub baseline: String,
    /// Shared case set hash.
    pub case_set_hash: String,
    /// Shared config fingerprint.
    pub config_fingerprint: String,
    /// Number of cases.
    pub cases: usize,
    /// One row per engine (the baseline included), in input order.
    pub engines: Vec<EngineComparison>,
}

/// Compare reports produced by [`evaluate_conversion_with`]. Fails unless all reports share
/// the same case set hash, config fingerprint and case ids, engine names are unique, and
/// `baseline` is one of them.
pub fn compare_conversion_reports(
    reports: &[ConversionReport],
    baseline: &str,
) -> Result<ComparisonReport> {
    let first = reports
        .first()
        .ok_or_else(|| KotoError::invalid_input("no reports to compare"))?;
    let mut names = BTreeSet::new();
    let first_ids: Vec<&str> = first.cases.iter().map(|c| c.id.as_str()).collect();
    for r in reports {
        if !names.insert(r.engine.as_str()) {
            return Err(KotoError::invalid_input(format!(
                "engine name {:?} appears more than once",
                r.engine
            )));
        }
        if r.case_set_hash != first.case_set_hash {
            return Err(KotoError::invalid_input(format!(
                "case set hash differs: {} has {}, {} has {}; engines must be evaluated on the same cases",
                first.engine, first.case_set_hash, r.engine, r.case_set_hash
            )));
        }
        if r.config_fingerprint != first.config_fingerprint || r.config != first.config {
            return Err(KotoError::invalid_input(format!(
                "config differs between {} and {}; engines must be evaluated with the same settings",
                first.engine, r.engine
            )));
        }
        let ids: Vec<&str> = r.cases.iter().map(|c| c.id.as_str()).collect();
        if ids != first_ids {
            return Err(KotoError::invalid_input(format!(
                "per-case results of {} do not match {} (same hash, different case ids/order)",
                r.engine, first.engine
            )));
        }
    }
    let base = reports
        .iter()
        .find(|r| r.engine == baseline)
        .ok_or_else(|| {
            KotoError::invalid_input(format!("baseline {baseline:?} is not among the reports"))
        })?;
    let n = base.cases.len();
    let correct =
        |r: &ConversionReport| -> Vec<bool> { r.cases.iter().map(|c| c.rank == Some(1)).collect() };
    let base_correct = correct(base);
    let engines = reports
        .iter()
        .map(|r| {
            let mine = correct(r);
            let regressions = base_correct
                .iter()
                .zip(&mine)
                .filter(|(b, m)| **b && !**m)
                .count();
            let improvements = base_correct
                .iter()
                .zip(&mine)
                .filter(|(b, m)| !**b && **m)
                .count();
            let diffs: Vec<f64> = base_correct
                .iter()
                .zip(&mine)
                .map(|(b, m)| f64::from(u8::from(*m)) - f64::from(u8::from(*b)))
                .collect();
            let acc1_diff_ci = r
                .config
                .bootstrap
                .as_ref()
                .and_then(|b| bootstrap_mean_ci(&diffs, b.resamples, b.confidence, b.seed));
            EngineComparison {
                engine: r.engine.clone(),
                acc1: r.overall.top_k.get(&1).copied().unwrap_or_else(|| {
                    mine.iter().filter(|m| **m).count() as f64 / n.max(1) as f64
                }),
                mrr: r.overall.mrr,
                cer_micro: r.overall.cer_micro,
                ksr: r.overall.ksr.as_ref().and_then(|k| k.ksr),
                regressions,
                improvements,
                regression_rate: if n == 0 {
                    0.0
                } else {
                    regressions as f64 / n as f64
                },
                mcnemar_p: mcnemar_exact_p(regressions, improvements),
                acc1_diff_ci,
            }
        })
        .collect();
    Ok(ComparisonReport {
        baseline: baseline.to_string(),
        case_set_hash: first.case_set_hash.clone(),
        config_fingerprint: first.config_fingerprint.clone(),
        cases: n,
        engines,
    })
}

/// Evaluate every engine with the same `cases` and `config`, then compare them.
pub fn run_conversion_comparison(
    cases: &[ConversionCase],
    engines: &mut [&mut dyn ConversionEngine],
    config: &ConversionConfig,
    baseline: &str,
) -> Result<(Vec<ConversionReport>, ComparisonReport)> {
    let mut reports = Vec::with_capacity(engines.len());
    for engine in engines.iter_mut() {
        reports.push(evaluate_conversion_with(cases, &mut **engine, config)?);
    }
    let comparison = compare_conversion_reports(&reports, baseline)?;
    Ok((reports, comparison))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eval::test_support::{engine_a, four_cases, TableEngine};

    fn engine_b() -> TableEngine {
        // c1 wrong at rank 1 (regression vs A), c2 right, c3 right (improvement vs A)
        TableEngine::new(
            "B",
            &[
                ("きょう", &["京", "今日"]),
                ("くえり", &["クエリ"]),
                ("てらふぉーむ", &["Terraform"]),
            ],
        )
    }

    fn cfg() -> ConversionConfig {
        ConversionConfig {
            keystroke_model: None,
            ..ConversionConfig::default()
        }
    }

    #[test]
    fn counts_regressions_and_improvements_against_baseline() {
        let cases = four_cases();
        let (mut a, mut b) = (engine_a(), engine_b());
        let (reports, cmp) =
            run_conversion_comparison(&cases, &mut [&mut a, &mut b], &cfg(), "A").unwrap();
        assert_eq!(reports.len(), 2);
        assert_eq!(cmp.baseline, "A");
        assert_eq!(cmp.cases, 4);
        assert_eq!(cmp.case_set_hash, reports[0].case_set_hash);
        let row_a = &cmp.engines[0];
        assert_eq!((row_a.regressions, row_a.improvements), (0, 0));
        assert_eq!(row_a.mcnemar_p, 1.0);
        let row_b = &cmp.engines[1];
        assert_eq!(row_b.engine, "B");
        assert!((row_b.acc1 - 0.5).abs() < 1e-12);
        // A correct@1: c1. B correct@1: c2, c3.
        assert_eq!(row_b.regressions, 1);
        assert_eq!(row_b.improvements, 2);
        assert!((row_b.regression_rate - 0.25).abs() < 1e-12);
        // b=1, c=2 → 2 * (1 + 3) / 8 = 1.0
        assert!((row_b.mcnemar_p - 1.0).abs() < 1e-12);
        let ci = row_b.acc1_diff_ci.as_ref().unwrap();
        assert!((ci.point - 0.25).abs() < 1e-12);
    }

    #[test]
    fn rejects_mismatched_conditions() {
        let cases = four_cases();
        let ra = evaluate_conversion_with(&cases, &mut engine_a(), &cfg()).unwrap();
        let rb = evaluate_conversion_with(&cases, &mut engine_b(), &cfg()).unwrap();

        // different case set
        let rb_other = evaluate_conversion_with(&cases[..3], &mut engine_b(), &cfg()).unwrap();
        let err = compare_conversion_reports(&[ra.clone(), rb_other], "A").unwrap_err();
        assert!(err.message.contains("case set"), "{}", err.message);

        // different config
        let other_cfg = ConversionConfig {
            max_rank: 5,
            ..cfg()
        };
        let rb_cfg = evaluate_conversion_with(&cases, &mut engine_b(), &other_cfg).unwrap();
        let err = compare_conversion_reports(&[ra.clone(), rb_cfg], "A").unwrap_err();
        assert!(err.message.contains("config"), "{}", err.message);

        // duplicate engine names
        assert!(compare_conversion_reports(&[ra.clone(), ra.clone()], "A").is_err());
        // unknown baseline
        assert!(compare_conversion_reports(&[ra.clone(), rb.clone()], "Z").is_err());
        // tampered case list with an intact hash
        let mut tampered = rb.clone();
        tampered.cases.swap(0, 1);
        assert!(compare_conversion_reports(&[ra.clone(), tampered], "A").is_err());
        // empty
        assert!(compare_conversion_reports(&[], "A").is_err());
        assert!(compare_conversion_reports(&[ra, rb], "A").is_ok());
    }
}
