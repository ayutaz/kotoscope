//! Generic evaluators. Systems under test are passed in as closures or as a
//! [`ConversionEngine`] trait object; this crate never depends on a concrete engine.
//!
//! - [`evaluate_conversion`] / [`evaluate_conversion_with`]: kana-kanji conversion
//!   (Top-k, MRR, MinCER, KSR, misconversion rate, latency, per-category and per-case).
//! - [`compare_conversion_reports`] / [`run_conversion_comparison`]: several engines on the
//!   same case set and config (enforced by hashes), with regression (誤爆) counts and
//!   McNemar tests against a baseline.
//! - [`evaluate_reading`] / [`evaluate_reading_with`] / [`evaluate_reading_methods`]:
//!   reading generation accuracy, per kind and in-/out-of-lexicon.
//! - [`evaluate_extraction`]: term extraction P/R/F1 and P@k.

mod compare;
mod conversion;
mod extraction;
mod reading;

pub use compare::{
    compare_conversion_reports, run_conversion_comparison, ComparisonReport, EngineComparison,
};
pub use conversion::{
    case_set_hash, evaluate_conversion, evaluate_conversion_with, merge_conversion_reports,
    BootstrapConfig, ConversionCaseResult, ConversionConfig, ConversionEngine, ConversionReport,
    ConversionSummary, KsrCaseResult, KsrSummary, NO_PROJECT,
};
pub use extraction::{evaluate_extraction, ExtractionReport, KindRecall};
pub use reading::{
    evaluate_reading, evaluate_reading_methods, evaluate_reading_with, ReadingCaseResult,
    ReadingConfig, ReadingGenerator, ReadingReport, ReadingSummary,
};

#[cfg(test)]
pub(crate) mod test_support {
    use super::ConversionEngine;
    use crate::dataset::{Category, ConversionCase, Split};
    use std::collections::HashMap;

    /// Test double: a lookup table from input to candidates. It exists only to exercise
    /// the evaluator; it is not an engine implementation.
    pub struct TableEngine {
        pub name: String,
        pub table: HashMap<String, Vec<String>>,
        pub calls: Vec<String>,
    }

    impl TableEngine {
        pub fn new(name: &str, rows: &[(&str, &[&str])]) -> Self {
            Self {
                name: name.into(),
                table: rows
                    .iter()
                    .map(|(k, v)| (k.to_string(), v.iter().map(|s| s.to_string()).collect()))
                    .collect(),
                calls: Vec::new(),
            }
        }
    }

    impl ConversionEngine for TableEngine {
        fn name(&self) -> &str {
            &self.name
        }
        fn convert(&mut self, input: &str, _left_context: Option<&str>) -> Vec<String> {
            self.calls.push(input.to_string());
            self.table.get(input).cloned().unwrap_or_default()
        }
    }

    pub fn case(
        id: &str,
        category: Category,
        project: Option<&str>,
        input: &str,
        expected: &[&str],
    ) -> ConversionCase {
        ConversionCase {
            id: id.into(),
            category,
            project: project.map(Into::into),
            split: Split::Test,
            input: input.into(),
            left_context: None,
            expected: expected.iter().map(|s| s.to_string()).collect(),
            annotation: "derived".into(),
            source: "test".into(),
        }
    }

    /// Four hand-computable cases (see conversion tests for the expected numbers).
    pub fn four_cases() -> Vec<ConversionCase> {
        vec![
            case("c1", Category::General, None, "きょう", &["今日"]),
            case("c2", Category::Engineer, None, "くえり", &["クエリ"]),
            case(
                "c3",
                Category::Engineer,
                None,
                "てらふぉーむ",
                &["Terraform"],
            ),
            case(
                "c4",
                Category::ProjectTerms,
                Some("p"),
                "こつぶ",
                &["コツブ"],
            ),
        ]
    }

    pub fn engine_a() -> TableEngine {
        TableEngine::new(
            "A",
            &[
                ("きょう", &["今日", "京"]),
                ("き", &["木", "今日"]),
                ("くえり", &["句襟", "クエリ"]),
                ("く", &["クエリ"]),
                ("てらふぉーむ", &["テラフォーム"]),
            ],
        )
    }
}
