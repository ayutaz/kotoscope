//! Pure metric functions. No I/O, no randomness except the explicitly seeded bootstrap.
//!
//! Every ratio-valued metric returns `Option<f64>` and yields `None` when its denominator
//! is zero (e.g. no cases), so that "no data" is never silently reported as `0.0`.
//!
//! Sources for each definition are given on the function and in the crate README.

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// 1-based rank of the first candidate that equals one of the accepted answers.
///
/// Matching is exact string equality (no normalization), following the Acc@1 definition of
/// 三輪・高橋 NLP2025 P1-19 ("複数の正解が存在することがあるため，そのうちの一つに一致すれば正解とみなす").
/// Returns `None` if no candidate matches.
pub fn first_correct_rank<S: AsRef<str>, T: AsRef<str>>(
    candidates: &[S],
    expected: &[T],
) -> Option<usize> {
    candidates
        .iter()
        .position(|c| expected.iter().any(|e| e.as_ref() == c.as_ref()))
        .map(|i| i + 1)
}

/// Top-k accuracy: share of items whose first correct rank is `<= k`.
///
/// For `k = 1` this is Acc@1 (NLP2025 P1-19). For `k > 1` no primary source defines it;
/// KotoScope uses "an accepted answer appears within the top k" (natural extension of Acc@1).
/// `ranks[i]` is the 1-based first correct rank of item `i` (`None` = not found).
/// Returns `None` when `ranks` is empty.
pub fn top_k_accuracy(ranks: &[Option<usize>], k: usize) -> Option<f64> {
    if ranks.is_empty() {
        return None;
    }
    let hits = ranks
        .iter()
        .filter(|r| matches!(r, Some(x) if *x <= k))
        .count();
    Some(hits as f64 / ranks.len() as f64)
}

/// Mean Reciprocal Rank, optionally truncated at `cutoff` (ranks below it score 0).
///
/// Voorhees, "The TREC-8 Question Answering Track Report" (NIST SP 500-246): each question
/// scores the reciprocal of the rank of the first correct response, or 0; the submission
/// score is the mean. Returns `None` when `ranks` is empty.
pub fn mrr(ranks: &[Option<usize>], cutoff: Option<usize>) -> Option<f64> {
    if ranks.is_empty() {
        return None;
    }
    let sum: f64 = ranks
        .iter()
        .map(|r| match r {
            Some(x) if *x >= 1 && cutoff.is_none_or(|c| *x <= c) => 1.0 / *x as f64,
            _ => 0.0,
        })
        .sum();
    Some(sum / ranks.len() as f64)
}

/// Character-level Levenshtein distance (insert / delete / substitute, unit cost),
/// computed over Unicode scalar values.
pub fn levenshtein(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    let mut cur = vec![0usize; b.len() + 1];
    for (i, ca) in a.iter().enumerate() {
        cur[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let sub = prev[j] + usize::from(ca != cb);
            cur[j + 1] = sub.min(prev[j + 1] + 1).min(cur[j] + 1);
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    prev[b.len()]
}

/// Numerator and denominator of a character error rate for one item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CerParts {
    /// Levenshtein distance between hypothesis and the chosen reference.
    pub edits: usize,
    /// Length of the chosen reference in characters (always `> 0`).
    pub reference_chars: usize,
}

impl CerParts {
    /// `edits / reference_chars`.
    pub fn cer(&self) -> f64 {
        self.edits as f64 / self.reference_chars as f64
    }
}

/// MinCER for one item: the CER against each accepted reference, keeping the smallest.
///
/// CER = EditDistance(hypothesis, reference) / Length(reference) (AJIMEE-Bench `utils.py`
/// `calculate_CER` / `calculate_MinCER`; NLP2025 P1-19 "複数の正解が存在する場合は，最小の値を代表値とする").
/// Empty references are skipped (CER is undefined for them). Returns `None` if there is no
/// non-empty reference. Ties are broken by the first reference in order.
pub fn min_cer<T: AsRef<str>>(hypothesis: &str, references: &[T]) -> Option<CerParts> {
    let mut best: Option<CerParts> = None;
    for r in references {
        let reference = r.as_ref();
        let len = reference.chars().count();
        if len == 0 {
            continue;
        }
        let parts = CerParts {
            edits: levenshtein(hypothesis, reference),
            reference_chars: len,
        };
        // a/b < c/d  <=>  a*d < c*b (exact, no floating point)
        let better = match best {
            None => true,
            Some(b) => parts.edits * b.reference_chars < b.edits * parts.reference_chars,
        };
        if better {
            best = Some(parts);
        }
    }
    best
}

/// Micro-averaged CER: `Σ edits / Σ reference_chars` (NLP2025 P1-19 formula).
/// Returns `None` when `parts` is empty.
pub fn micro_cer(parts: &[CerParts]) -> Option<f64> {
    if parts.is_empty() {
        return None;
    }
    let edits: usize = parts.iter().map(|p| p.edits).sum();
    let chars: usize = parts.iter().map(|p| p.reference_chars).sum();
    Some(edits as f64 / chars as f64)
}

/// Macro-averaged CER: mean of per-item CERs (AJIMEE-Bench computes per-item values and
/// leaves averaging to the user). Returns `None` when `parts` is empty.
pub fn macro_cer(parts: &[CerParts]) -> Option<f64> {
    if parts.is_empty() {
        return None;
    }
    Some(parts.iter().map(CerParts::cer).sum::<f64>() / parts.len() as f64)
}

/// Normalization key used to match terms by surface form: NFKC, lowercase, and
/// removal of spaces, `-`, `_`, `.`, `・` (same as [`kotoscope_core::kana::variant_key`]).
pub fn term_key(surface: &str) -> String {
    kotoscope_core::kana::variant_key(surface)
}

/// Set-based precision / recall / F1 counts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SetPrf {
    /// Predicted keys that are in the gold set.
    pub true_positives: usize,
    /// Predicted keys that are not in the gold set.
    pub false_positives: usize,
    /// Gold keys that were not predicted.
    pub false_negatives: usize,
    /// `tp / (tp + fp)`; `None` if nothing was predicted.
    pub precision: Option<f64>,
    /// `tp / (tp + fn)`; `None` if the gold set is empty.
    pub recall: Option<f64>,
    /// Harmonic mean of precision and recall; `None` if either is `None`, `0.0` if both are 0.
    pub f1: Option<f64>,
}

/// Precision, recall and F1 between two sets of surfaces, after mapping each surface to
/// [`term_key`] and de-duplicating (Manning, Raghavan & Schütze, *Introduction to Information
/// Retrieval*, 2008, §8.3, unranked retrieval sets).
pub fn set_prf<G: AsRef<str>, P: AsRef<str>>(gold: &[G], predicted: &[P]) -> SetPrf {
    let gold: BTreeSet<String> = gold.iter().map(|g| term_key(g.as_ref())).collect();
    let pred: BTreeSet<String> = predicted.iter().map(|p| term_key(p.as_ref())).collect();
    let tp = pred.intersection(&gold).count();
    let fp = pred.len() - tp;
    let fn_ = gold.len() - tp;
    let precision = ratio(tp, tp + fp);
    let recall = ratio(tp, tp + fn_);
    let f1 = match (precision, recall) {
        (Some(p), Some(r)) if p + r > 0.0 => Some(2.0 * p * r / (p + r)),
        (Some(_), Some(_)) => Some(0.0),
        _ => None,
    };
    SetPrf {
        true_positives: tp,
        false_positives: fp,
        false_negatives: fn_,
        precision,
        recall,
        f1,
    }
}

/// Precision at k over a ranked prediction list: `|{top-k predicted keys} ∩ gold| / k`
/// (Manning et al. 2008, §8.4). Predictions are de-duplicated by [`term_key`] keeping the
/// first occurrence. The denominator is `k` even if fewer than `k` items were predicted.
/// Returns `None` for `k = 0`.
pub fn precision_at_k<G: AsRef<str>, P: AsRef<str>>(
    gold: &[G],
    predicted_ranked: &[P],
    k: usize,
) -> Option<f64> {
    if k == 0 {
        return None;
    }
    let gold: BTreeSet<String> = gold.iter().map(|g| term_key(g.as_ref())).collect();
    let hits = dedup_keys(predicted_ranked)
        .into_iter()
        .take(k)
        .filter(|key| gold.contains(key))
        .count();
    Some(hits as f64 / k as f64)
}

fn ratio(num: usize, den: usize) -> Option<f64> {
    (den > 0).then(|| num as f64 / den as f64)
}

/// Map surfaces to [`term_key`]s, keeping the first occurrence of each key in order.
fn dedup_keys<P: AsRef<str>>(items: &[P]) -> Vec<String> {
    let mut seen = BTreeSet::new();
    items
        .iter()
        .map(|p| term_key(p.as_ref()))
        .filter(|k| seen.insert(k.clone()))
        .collect()
}

/// Latency distribution summary in nanoseconds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LatencySummary {
    /// Number of samples.
    pub count: usize,
    /// Minimum.
    pub min_ns: u64,
    /// 50th percentile (nearest-rank).
    pub p50_ns: u64,
    /// 95th percentile (nearest-rank).
    pub p95_ns: u64,
    /// 99th percentile (nearest-rank).
    pub p99_ns: u64,
    /// Maximum.
    pub max_ns: u64,
    /// Arithmetic mean.
    pub mean_ns: f64,
}

/// Nearest-rank percentile of an **ascending sorted** slice: the value at 1-based rank
/// `ceil(p / 100 × n)` (Hyndman & Fan 1996, definition 1: inverse of the empirical CDF).
/// `p` must be in `(0, 100]`. Returns `None` for an empty slice or an out-of-range `p`.
pub fn percentile_nearest_rank(sorted: &[u64], p: f64) -> Option<u64> {
    if sorted.is_empty() || !(p > 0.0 && p <= 100.0) {
        return None;
    }
    let n = sorted.len();
    let rank = ((p / 100.0) * n as f64).ceil() as usize;
    Some(sorted[rank.clamp(1, n) - 1])
}

/// Summarize latency samples (nanoseconds). Returns `None` when `samples_ns` is empty.
pub fn latency_summary(samples_ns: &[u64]) -> Option<LatencySummary> {
    if samples_ns.is_empty() {
        return None;
    }
    let mut v = samples_ns.to_vec();
    v.sort_unstable();
    let sum: u128 = v.iter().map(|x| u128::from(*x)).sum();
    Some(LatencySummary {
        count: v.len(),
        min_ns: v[0],
        p50_ns: percentile_nearest_rank(&v, 50.0)?,
        p95_ns: percentile_nearest_rank(&v, 95.0)?,
        p99_ns: percentile_nearest_rank(&v, 99.0)?,
        max_ns: v[v.len() - 1],
        mean_ns: sum as f64 / v.len() as f64,
    })
}

/// A bootstrap confidence interval for a mean.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConfidenceInterval {
    /// Mean of the original sample.
    pub point: f64,
    /// Lower bound.
    pub lower: f64,
    /// Upper bound.
    pub upper: f64,
    /// Confidence level, e.g. `0.95`.
    pub confidence: f64,
    /// Number of bootstrap resamples.
    pub resamples: usize,
    /// RNG seed (SplitMix64) used for resampling.
    pub seed: u64,
}

/// Percentile bootstrap confidence interval of the mean (Efron & Tibshirani, *An
/// Introduction to the Bootstrap*, 1993, ch. 13). Resampling uses SplitMix64 seeded with
/// `seed`, so results are reproducible. Bounds are nearest-rank percentiles of the
/// resampled means at `(1 - confidence) / 2` and `(1 + confidence) / 2`.
///
/// Returns `None` if `values` is empty, `resamples == 0`, `confidence` is not in `(0, 1)`,
/// or any value is not finite.
pub fn bootstrap_mean_ci(
    values: &[f64],
    resamples: usize,
    confidence: f64,
    seed: u64,
) -> Option<ConfidenceInterval> {
    if values.is_empty()
        || resamples == 0
        || !(confidence > 0.0 && confidence < 1.0)
        || values.iter().any(|v| !v.is_finite())
    {
        return None;
    }
    let n = values.len();
    let point = values.iter().sum::<f64>() / n as f64;
    let mut rng = SplitMix64::new(seed);
    let mut means: Vec<f64> = (0..resamples)
        .map(|_| (0..n).map(|_| values[rng.below(n)]).sum::<f64>() / n as f64)
        .collect();
    means.sort_by(f64::total_cmp);
    let pick = |q: f64| {
        let rank = (q * resamples as f64).ceil() as usize;
        means[rank.clamp(1, resamples) - 1]
    };
    let alpha = (1.0 - confidence) / 2.0;
    Some(ConfidenceInterval {
        point,
        lower: pick(alpha),
        upper: pick(1.0 - alpha),
        confidence,
        resamples,
        seed,
    })
}

/// Exact two-sided McNemar test p-value for paired binary outcomes (McNemar 1947).
///
/// `b` = items correct only under system 1, `c` = items correct only under system 2.
/// Under H0 the discordant pairs follow Binomial(b + c, 0.5); the p-value is
/// `min(1, 2 × P[X ≤ min(b, c)])`. Returns `1.0` when `b + c = 0`.
pub fn mcnemar_exact_p(b: usize, c: usize) -> f64 {
    let n = b + c;
    if n == 0 {
        return 1.0;
    }
    let m = b.min(c);
    // P[X <= m] for X ~ Binomial(n, 1/2), summed in log space so large n stays finite.
    let ln_2n = n as f64 * std::f64::consts::LN_2;
    let mut ln_choose = 0.0f64; // ln C(n, 0)
    let mut cdf = 0.0f64;
    for i in 0..=m {
        if i > 0 {
            ln_choose += ((n - i + 1) as f64).ln() - (i as f64).ln();
        }
        cdf += (ln_choose - ln_2n).exp();
    }
    (2.0 * cdf).min(1.0)
}

/// SplitMix64 PRNG (Steele, Lea & Flood, "Fast Splittable Pseudorandom Number
/// Generators", OOPSLA 2014). Deterministic for a given seed; not cryptographic.
#[derive(Debug, Clone)]
pub struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    /// Create a generator from a seed.
    pub fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    /// Next 64-bit output.
    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform integer in `0..n` (`n > 0`) using Lemire's multiply-shift reduction.
    pub fn below(&mut self, n: usize) -> usize {
        assert!(n > 0, "SplitMix64::below requires n > 0");
        ((u128::from(self.next_u64()) * n as u128) >> 64) as usize
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn approx(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn first_correct_rank_finds_any_accepted_answer() {
        let cands = ["小粒", "コツブ", "Kotsubu"];
        assert_eq!(first_correct_rank(&cands, &["コツブ"]), Some(2));
        assert_eq!(first_correct_rank(&cands, &["Kotsubu", "小粒"]), Some(1));
        assert_eq!(first_correct_rank(&cands, &["こつぶ"]), None);
        let empty: [&str; 0] = [];
        assert_eq!(first_correct_rank(&empty, &["x"]), None);
    }

    #[test]
    fn top_k_and_mrr_hand_computed() {
        // ranks: 1, 3, none, 2
        let ranks = [Some(1), Some(3), None, Some(2)];
        assert!(approx(top_k_accuracy(&ranks, 1).unwrap(), 0.25));
        assert!(approx(top_k_accuracy(&ranks, 2).unwrap(), 0.5));
        assert!(approx(top_k_accuracy(&ranks, 3).unwrap(), 0.75));
        assert!(approx(top_k_accuracy(&ranks, 5).unwrap(), 0.75));
        // (1 + 1/3 + 0 + 1/2) / 4 = 11/24
        assert!(approx(mrr(&ranks, None).unwrap(), 11.0 / 24.0));
        // cutoff 2 drops rank 3: (1 + 0 + 0 + 1/2) / 4
        assert!(approx(mrr(&ranks, Some(2)).unwrap(), 1.5 / 4.0));
        assert_eq!(top_k_accuracy(&[], 1), None);
        assert_eq!(mrr(&[], None), None);
    }

    #[test]
    fn levenshtein_hand_computed() {
        assert_eq!(levenshtein("", ""), 0);
        assert_eq!(levenshtein("abc", ""), 3);
        assert_eq!(levenshtein("kitten", "sitting"), 3);
        // multi-byte characters count as one edit each:
        // 小→コ, 粒→ツ, +ブ, ら→ラ (hiragana ら ≠ katakana ラ)
        assert_eq!(levenshtein("小粒らでクエリ", "コツブラでクエリ"), 4);
        assert_eq!(levenshtein("冪等性", "べき等性"), 2);
    }

    #[test]
    fn min_cer_picks_smallest_reference() {
        // hyp "冪等性を担保" vs refs: "べき等性を担保" (2 edits / 7), "冪等性を担保" (0 / 6)
        let p = min_cer("冪等性を担保", &["べき等性を担保", "冪等性を担保"]).unwrap();
        assert_eq!(
            p,
            CerParts {
                edits: 0,
                reference_chars: 6
            }
        );
        let p = min_cer("abc", &["abd", "xyz"]).unwrap();
        assert_eq!(p.edits, 1);
        assert_eq!(p.reference_chars, 3);
        assert!(min_cer("abc", &[""]).is_none());
        let none: [&str; 0] = [];
        assert!(min_cer("abc", &none).is_none());
        // empty hypothesis against a reference: every reference char is an edit → CER 1
        assert!(approx(min_cer("", &["abcd"]).unwrap().cer(), 1.0));
    }

    #[test]
    fn micro_and_macro_cer_differ() {
        let parts = [
            CerParts {
                edits: 1,
                reference_chars: 2,
            },
            CerParts {
                edits: 0,
                reference_chars: 8,
            },
        ];
        assert!(approx(micro_cer(&parts).unwrap(), 0.1));
        assert!(approx(macro_cer(&parts).unwrap(), 0.25));
        assert_eq!(micro_cer(&[]), None);
        assert_eq!(macro_cer(&[]), None);
    }

    #[test]
    fn set_prf_hand_computed_with_normalized_keys() {
        let gold = ["PostgreSQL", "Kubernetes", "useEffect"];
        // "postgresql" matches PostgreSQL; "use_effect" matches useEffect; "Redis" is FP;
        // duplicate "Postgre SQL" collapses into the same key.
        let pred = ["postgresql", "Postgre SQL", "use_effect", "Redis"];
        let s = set_prf(&gold, &pred);
        assert_eq!(s.true_positives, 2);
        assert_eq!(s.false_positives, 1);
        assert_eq!(s.false_negatives, 1);
        assert!(approx(s.precision.unwrap(), 2.0 / 3.0));
        assert!(approx(s.recall.unwrap(), 2.0 / 3.0));
        assert!(approx(s.f1.unwrap(), 2.0 / 3.0));
    }

    #[test]
    fn set_prf_edge_cases() {
        let none: [&str; 0] = [];
        let s = set_prf(&["a"], &none);
        assert_eq!(s.precision, None);
        assert_eq!(s.recall, Some(0.0));
        assert_eq!(s.f1, None);
        let s = set_prf(&none, &["a"]);
        assert_eq!(s.recall, None);
        assert_eq!(s.precision, Some(0.0));
        let s = set_prf(&["a"], &["b"]);
        assert_eq!(s.f1, Some(0.0));
    }

    #[test]
    fn precision_at_k_hand_computed() {
        let gold = ["React", "Vite", "Vue"];
        let pred = ["react", "Webpack", "REACT", "vue", "Vite"];
        // dedup → react, webpack, vue, vite
        assert!(approx(precision_at_k(&gold, &pred, 1).unwrap(), 1.0));
        assert!(approx(precision_at_k(&gold, &pred, 2).unwrap(), 0.5));
        assert!(approx(precision_at_k(&gold, &pred, 3).unwrap(), 2.0 / 3.0));
        assert!(approx(precision_at_k(&gold, &pred, 4).unwrap(), 0.75));
        // fewer than k predictions: denominator stays k
        assert!(approx(precision_at_k(&gold, &pred, 8).unwrap(), 3.0 / 8.0));
        assert_eq!(precision_at_k(&gold, &pred, 0), None);
    }

    #[test]
    fn term_key_matches_core_variant_key() {
        assert_eq!(term_key("Zero-Shot"), term_key("zero shot"));
        assert_eq!(term_key("ＡＷＳ"), "aws");
    }

    #[test]
    fn nearest_rank_percentiles_hand_computed() {
        let v: Vec<u64> = (1..=100).collect();
        assert_eq!(percentile_nearest_rank(&v, 50.0), Some(50));
        assert_eq!(percentile_nearest_rank(&v, 95.0), Some(95));
        assert_eq!(percentile_nearest_rank(&v, 99.0), Some(99));
        assert_eq!(percentile_nearest_rank(&v, 100.0), Some(100));
        let v = [10, 20, 30, 40, 50];
        // ceil(0.5 * 5) = 3 → 30; ceil(0.95 * 5) = 5 → 50
        assert_eq!(percentile_nearest_rank(&v, 50.0), Some(30));
        assert_eq!(percentile_nearest_rank(&v, 95.0), Some(50));
        assert_eq!(percentile_nearest_rank(&v, 0.0), None);
        assert_eq!(percentile_nearest_rank(&v, 101.0), None);
        assert_eq!(percentile_nearest_rank(&[], 50.0), None);
    }

    #[test]
    fn latency_summary_sorts_input() {
        let s = latency_summary(&[50, 10, 40, 20, 30]).unwrap();
        assert_eq!(s.count, 5);
        assert_eq!(s.min_ns, 10);
        assert_eq!(s.p50_ns, 30);
        assert_eq!(s.p95_ns, 50);
        assert_eq!(s.p99_ns, 50);
        assert_eq!(s.max_ns, 50);
        assert!(approx(s.mean_ns, 30.0));
        assert!(latency_summary(&[]).is_none());
    }

    #[test]
    fn bootstrap_is_deterministic_and_brackets_mean() {
        let v: Vec<f64> = (0..50)
            .map(|i| if i % 3 == 0 { 1.0 } else { 0.0 })
            .collect();
        let a = bootstrap_mean_ci(&v, 500, 0.95, 42).unwrap();
        let b = bootstrap_mean_ci(&v, 500, 0.95, 42).unwrap();
        assert_eq!(a, b);
        assert!(a.lower <= a.point && a.point <= a.upper);
        assert!(a.lower < a.upper);
        assert!(approx(a.point, 17.0 / 50.0));
        let c = bootstrap_mean_ci(&v, 500, 0.95, 7).unwrap();
        assert_ne!(a, c, "a different seed should change the resamples");
        // constant data → degenerate interval
        let d = bootstrap_mean_ci(&[1.0, 1.0, 1.0], 100, 0.95, 1).unwrap();
        assert_eq!((d.lower, d.upper), (1.0, 1.0));
        assert!(bootstrap_mean_ci(&[], 100, 0.95, 1).is_none());
        assert!(bootstrap_mean_ci(&v, 0, 0.95, 1).is_none());
        assert!(bootstrap_mean_ci(&v, 100, 1.0, 1).is_none());
        assert!(bootstrap_mean_ci(&[f64::NAN], 100, 0.95, 1).is_none());
    }

    #[test]
    fn splitmix64_reference_values() {
        // Reference outputs of SplitMix64 with seed 0 (Vigna's splitmix64.c).
        let mut r = SplitMix64::new(0);
        assert_eq!(r.next_u64(), 0xE220_A839_7B1D_CDAF);
        assert_eq!(r.next_u64(), 0x6E78_9E6A_A1B9_65F4);
        let mut r = SplitMix64::new(3);
        for _ in 0..1000 {
            assert!(r.below(7) < 7);
        }
    }

    #[test]
    fn mcnemar_hand_computed() {
        assert!(approx(mcnemar_exact_p(0, 0), 1.0));
        // b=0, c=5: 2 * (1/32) = 0.0625
        assert!(approx(mcnemar_exact_p(0, 5), 0.0625));
        // b=1, c=4: 2 * (1 + 5)/32 = 0.375
        assert!(approx(mcnemar_exact_p(1, 4), 0.375));
        assert!(approx(mcnemar_exact_p(3, 3), 1.0));
        assert!(approx(mcnemar_exact_p(4, 1), mcnemar_exact_p(1, 4)));
        // large n stays finite and in range
        let p = mcnemar_exact_p(400, 600);
        assert!(p > 0.0 && p < 1e-6);
    }

    proptest! {
        #[test]
        fn top_k_is_monotonic_and_bounded(ranks in prop::collection::vec(prop::option::of(1usize..20), 1..50)) {
            let mut prev = 0.0;
            for k in 1..25 {
                let v = top_k_accuracy(&ranks, k).unwrap();
                prop_assert!((0.0..=1.0).contains(&v));
                prop_assert!(v >= prev);
                prev = v;
            }
            let m = mrr(&ranks, None).unwrap();
            prop_assert!((0.0..=1.0).contains(&m));
            // MRR never exceeds Top-∞ accuracy and is at least Acc@1
            prop_assert!(m <= top_k_accuracy(&ranks, usize::MAX).unwrap() + 1e-12);
            prop_assert!(m + 1e-12 >= top_k_accuracy(&ranks, 1).unwrap());
        }

        #[test]
        fn cer_is_zero_for_identity(s in "\\PC{1,30}") {
            let p = min_cer(&s, std::slice::from_ref(&s)).unwrap();
            prop_assert_eq!(p.edits, 0);
            prop_assert_eq!(p.cer(), 0.0);
        }

        #[test]
        fn levenshtein_is_symmetric_and_bounded(a in "\\PC{0,20}", b in "\\PC{0,20}") {
            let d = levenshtein(&a, &b);
            prop_assert_eq!(d, levenshtein(&b, &a));
            let (la, lb) = (a.chars().count(), b.chars().count());
            prop_assert!(d <= la.max(lb));
            prop_assert!(d >= la.abs_diff(lb));
        }

        #[test]
        fn prf_values_are_bounded(
            gold in prop::collection::vec("[a-e]{1,2}", 0..10),
            pred in prop::collection::vec("[a-e]{1,2}", 0..10),
        ) {
            let s = set_prf(&gold, &pred);
            for v in [s.precision, s.recall, s.f1].into_iter().flatten() {
                prop_assert!((0.0..=1.0).contains(&v));
            }
            for k in 1..12 {
                let v = precision_at_k(&gold, &pred, k).unwrap();
                prop_assert!((0.0..=1.0).contains(&v));
            }
        }

        #[test]
        fn percentiles_are_ordered(v in prop::collection::vec(0u64..1_000_000, 1..200)) {
            let s = latency_summary(&v).unwrap();
            prop_assert!(s.min_ns <= s.p50_ns);
            prop_assert!(s.p50_ns <= s.p95_ns);
            prop_assert!(s.p95_ns <= s.p99_ns);
            prop_assert!(s.p99_ns <= s.max_ns);
        }

        #[test]
        fn bootstrap_bounds_are_within_data_range(v in prop::collection::vec(0.0f64..1.0, 1..40), seed in any::<u64>()) {
            let ci = bootstrap_mean_ci(&v, 200, 0.95, seed).unwrap();
            let lo = v.iter().cloned().fold(f64::INFINITY, f64::min);
            let hi = v.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
            prop_assert!(ci.lower >= lo - 1e-12 && ci.upper <= hi + 1e-12);
            prop_assert!(ci.lower <= ci.upper);
        }

        #[test]
        fn mcnemar_p_in_unit_interval(b in 0usize..300, c in 0usize..300) {
            let p = mcnemar_exact_p(b, c);
            prop_assert!((0.0..=1.0).contains(&p));
        }
    }
}
