//! Report output: JSON (machine-readable, versioned), CSV (per case) and Markdown (tables).
//!
//! Every number in these outputs is read from the evaluation results passed in; nothing is
//! computed from constants. Markdown output warns loudly when the leak check is missing or
//! failed, because such results must not be published (see `docs/benchmarks/protocol.md`).

use crate::dataset::Manifest;
use crate::eval::{ComparisonReport, ConversionReport, ExtractionReport, ReadingReport};
use crate::leak::{DictionaryProvenance, LeakReport};
use kotoscope_core::{KotoError, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Append one formatted line to a `String` (infallible, unlike `writeln!`).
macro_rules! line {
    ($md:expr, $($arg:tt)*) => {{
        $md.push_str(&format!($($arg)*));
        $md.push('\n');
    }};
}

/// Version of the JSON report schema. Bump on any incompatible change.
pub const SCHEMA_VERSION: &str = "kotoscope-bench.report.v1";

/// Where and how the evaluation ran.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Environment {
    /// `std::env::consts::OS` (e.g. `macos`).
    pub os: String,
    /// `std::env::consts::ARCH` (e.g. `aarch64`).
    pub arch: String,
    /// Logical CPUs reported by `std::thread::available_parallelism`.
    pub logical_cpus: Option<usize>,
    /// CPU model; not detected automatically (no portable std API), supplied by the caller.
    pub cpu_model: Option<String>,
    /// `rustc -V` captured at build time (`None` if it could not be run).
    pub rustc_version: Option<String>,
    /// Version of this crate.
    pub bench_version: String,
    /// `"debug"` or `"release"` (latency is only meaningful in release builds).
    pub build_profile: String,
}

impl Environment {
    /// Detect what can be detected portably. `cpu_model` is left `None`.
    pub fn detect() -> Self {
        Self {
            os: std::env::consts::OS.to_string(),
            arch: std::env::consts::ARCH.to_string(),
            logical_cpus: std::thread::available_parallelism().ok().map(usize::from),
            cpu_model: None,
            rustc_version: option_env!("KOTOSCOPE_BENCH_RUSTC_VERSION").map(str::to_string),
            bench_version: env!("CARGO_PKG_VERSION").to_string(),
            build_profile: if cfg!(debug_assertions) {
                "debug"
            } else {
                "release"
            }
            .to_string(),
        }
    }
}

/// Dataset identity recorded in the report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DatasetRef {
    /// Dataset name.
    pub name: String,
    /// Dataset version.
    pub version: String,
    /// File digests from the manifest.
    pub sha256: BTreeMap<String, String>,
}

impl From<&Manifest> for DatasetRef {
    fn from(m: &Manifest) -> Self {
        Self {
            name: m.name.clone(),
            version: m.version.clone(),
            sha256: m.sha256.clone(),
        }
    }
}

/// Caller-supplied run information.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunInfo {
    /// Free-form label (e.g. `nightly`, `paper-table-1`).
    pub label: Option<String>,
    /// Git commit of KotoScope that produced the results (supplied by the caller).
    pub git_commit: Option<String>,
    /// Dataset identity.
    pub dataset: Option<DatasetRef>,
}

/// Top-level report.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BenchReport {
    /// [`SCHEMA_VERSION`].
    pub schema_version: String,
    /// Environment.
    pub environment: Environment,
    /// Run information.
    pub run: RunInfo,
    /// Split leak check result (`None` = not run → not publishable).
    pub leak_check: Option<LeakReport>,
    /// Dictionary provenance records and their check results.
    pub provenance: Vec<(DictionaryProvenance, LeakReport)>,
    /// Conversion reports.
    pub conversion: Vec<ConversionReport>,
    /// Engine comparison.
    pub comparison: Option<ComparisonReport>,
    /// Reading reports.
    pub reading: Vec<ReadingReport>,
    /// Extraction reports.
    pub extraction: Vec<ExtractionReport>,
}

impl BenchReport {
    /// Empty report with the current schema version.
    pub fn new(environment: Environment, run: RunInfo) -> Self {
        Self {
            schema_version: SCHEMA_VERSION.to_string(),
            environment,
            run,
            leak_check: None,
            provenance: Vec::new(),
            conversion: Vec::new(),
            comparison: None,
            reading: Vec::new(),
            extraction: Vec::new(),
        }
    }

    /// `true` when a leak check ran and every check (split and provenance) is clean.
    pub fn is_publishable(&self) -> bool {
        self.leak_check.as_ref().is_some_and(LeakReport::is_clean)
            && self.provenance.iter().all(|(_, check)| check.is_clean())
    }

    /// Pretty-printed JSON.
    pub fn to_json(&self) -> Result<String> {
        serde_json::to_string_pretty(self)
            .map_err(|e| KotoError::internal(format!("cannot serialize report: {e}")))
    }

    /// Parse a JSON report, rejecting other schema versions.
    pub fn from_json(text: &str) -> Result<Self> {
        let value: serde_json::Value = serde_json::from_str(text).map_err(|e| {
            KotoError::parse(format!("report is not valid JSON: {e}")).with_source(e)
        })?;
        let version = value.get("schema_version").and_then(|v| v.as_str());
        if version != Some(SCHEMA_VERSION) {
            return Err(KotoError::unsupported(format!(
                "unsupported report schema version {version:?}; expected {SCHEMA_VERSION:?}"
            )));
        }
        serde_json::from_value(value)
            .map_err(|e| KotoError::parse(format!("invalid report: {e}")).with_source(e))
    }

    /// Markdown summary tables.
    pub fn to_markdown(&self) -> String {
        let mut md = String::new();
        self.write_header(&mut md);
        if !self.conversion.is_empty() {
            self.write_conversion(&mut md);
        }
        if let Some(cmp) = &self.comparison {
            write_comparison(&mut md, cmp);
        }
        if !self.reading.is_empty() {
            write_reading(&mut md, &self.reading);
        }
        if !self.extraction.is_empty() {
            write_extraction(&mut md, &self.extraction);
        }
        md
    }
}

/// Per-case CSV of a conversion report (one row per case, header included).
pub fn conversion_cases_csv(report: &ConversionReport) -> Result<String> {
    let mut w = csv::Writer::from_writer(Vec::new());
    w.write_record([
        "engine",
        "id",
        "category",
        "project",
        "split",
        "annotation",
        "input",
        "left_context",
        "expected",
        "top1",
        "rank",
        "correct_at_1",
        "returned_candidates",
        "cer_edits",
        "cer_reference_chars",
        "cer",
        "latency_ns",
        "ksr_baseline_keys",
        "ksr_engine_keys",
        "ksr_typed_chars",
        "ksr_selected_rank",
    ])
    .map_err(csv_err)?;
    for c in &report.cases {
        let opt = |v: Option<usize>| v.map(|x| x.to_string()).unwrap_or_default();
        let ksr = c.ksr.as_ref();
        w.write_record([
            report.engine.clone(),
            c.id.clone(),
            c.category.as_str().to_string(),
            c.project.clone().unwrap_or_default(),
            c.split.as_str().to_string(),
            c.annotation.clone(),
            c.input.clone(),
            c.left_context.clone().unwrap_or_default(),
            c.expected.join(" | "),
            c.candidates.first().cloned().unwrap_or_default(),
            opt(c.rank),
            (c.rank == Some(1)).to_string(),
            c.returned_candidates.to_string(),
            opt(c.cer.map(|p| p.edits)),
            opt(c.cer.map(|p| p.reference_chars)),
            c.cer.map(|p| format!("{:.6}", p.cer())).unwrap_or_default(),
            c.latency_ns.to_string(),
            opt(ksr.map(|k| k.baseline_keys)),
            opt(ksr.and_then(|k| k.engine_keys)),
            opt(ksr.and_then(|k| k.typed_chars)),
            opt(ksr.and_then(|k| k.selected_rank)),
        ])
        .map_err(csv_err)?;
    }
    finish_csv(w)
}

/// Per-term CSV of a reading report (one row per term, header included).
pub fn reading_cases_csv(report: &ReadingReport) -> Result<String> {
    let mut w = csv::Writer::from_writer(Vec::new());
    w.write_record([
        "method",
        "id",
        "project",
        "surface",
        "kind",
        "gold",
        "top1",
        "rank",
        "in_lexicon",
        "invalid_candidates",
    ])
    .map_err(csv_err)?;
    for c in &report.cases {
        w.write_record([
            report.method.clone(),
            c.id.clone(),
            c.project.clone(),
            c.surface.clone(),
            c.kind.clone().unwrap_or_default(),
            c.gold.join(" | "),
            c.candidates.first().cloned().unwrap_or_default(),
            c.rank.map(|r| r.to_string()).unwrap_or_default(),
            c.in_lexicon.map(|b| b.to_string()).unwrap_or_default(),
            c.invalid_candidates.to_string(),
        ])
        .map_err(csv_err)?;
    }
    finish_csv(w)
}

fn csv_err(e: csv::Error) -> KotoError {
    KotoError::internal(format!("cannot write CSV: {e}")).with_source(e)
}

fn finish_csv(w: csv::Writer<Vec<u8>>) -> Result<String> {
    let bytes = w
        .into_inner()
        .map_err(|e| KotoError::internal(format!("cannot flush CSV: {e}")))?;
    String::from_utf8(bytes)
        .map_err(|e| KotoError::internal(format!("CSV is not UTF-8: {e}")).with_source(e))
}

const NONE: &str = "—";

fn pct(v: Option<f64>) -> String {
    v.map_or_else(|| NONE.to_string(), |x| format!("{:.1}%", x * 100.0))
}

fn num(v: Option<f64>) -> String {
    v.map_or_else(|| NONE.to_string(), |x| format!("{x:.3}"))
}

fn micros(ns: Option<u64>) -> String {
    ns.map_or_else(|| NONE.to_string(), |x| format!("{:.1}", x as f64 / 1000.0))
}

fn ci_pct(ci: Option<&crate::metrics::ConfidenceInterval>) -> String {
    ci.map_or_else(
        || NONE.to_string(),
        |c| format!("[{:.1}%, {:.1}%]", c.lower * 100.0, c.upper * 100.0),
    )
}

/// Escape text for a Markdown table cell.
fn cell(s: &str) -> String {
    s.replace('|', "\\|").replace('\n', " ")
}

fn row(md: &mut String, cells: &[String]) {
    line!(md, "| {} |", cells.join(" | "));
}

fn header(md: &mut String, cells: &[String]) {
    row(md, cells);
    let sep: Vec<String> = cells.iter().map(|_| "---".to_string()).collect();
    row(md, &sep);
}

fn k_union<'a>(tops: impl Iterator<Item = &'a BTreeMap<usize, f64>>) -> Vec<usize> {
    let mut ks: Vec<usize> = tops.flat_map(|m| m.keys().copied()).collect();
    ks.sort_unstable();
    ks.dedup();
    ks
}

fn topk_cells(top: &BTreeMap<usize, f64>, ks: &[usize]) -> Vec<String> {
    ks.iter().map(|k| pct(top.get(k).copied())).collect()
}

impl BenchReport {
    fn write_header(&self, md: &mut String) {
        let e = &self.environment;
        line!(md, "# KotoScope-Bench レポート\n");
        line!(md, "- スキーマ: `{}`", self.schema_version);
        if let Some(label) = &self.run.label {
            line!(md, "- ラベル: {}", cell(label));
        }
        line!(
            md,
            "- git commit: `{}`",
            self.run.git_commit.as_deref().unwrap_or("不明")
        );
        if let Some(d) = &self.run.dataset {
            line!(md, "- データセット: {} {}", cell(&d.name), cell(&d.version));
            for (path, digest) in &d.sha256 {
                line!(md, "  - `{path}` sha256 `{digest}`");
            }
        }
        line!(
            md,
            "- 環境: {} / {}、論理 CPU {}、CPU {}、{}、ビルド {}（kotoscope-bench {}）",
            e.os,
            e.arch,
            e.logical_cpus
                .map_or_else(|| "不明".to_string(), |n| n.to_string()),
            e.cpu_model.as_deref().unwrap_or("不明"),
            e.rustc_version.as_deref().unwrap_or("rustc 不明"),
            e.build_profile,
            e.bench_version
        );
        if e.build_profile != "release" {
            line!(
                md,
                "- 注意: release ビルドではないため、レイテンシは参考にならない"
            );
        }
        match &self.leak_check {
            None => {
                line!(md, "- **リーク検査: 未実施（掲載不可）**");
            }
            Some(l) if l.is_clean() => {
                line!(md, "- リーク検査: 問題なし");
            }
            Some(l) => {
                line!(
                    md,
                    "- **リーク検査: {} 件の問題（掲載不可）**",
                    l.issues.len()
                );
            }
        }
        for (p, check) in &self.provenance {
            let join = |s: &std::collections::BTreeSet<String>| {
                s.iter().map(|x| cell(x)).collect::<Vec<_>>().join(", ")
            };
            let status = if check.is_clean() {
                "問題なし".to_string()
            } else {
                format!("**{} 件の問題（掲載不可）**", check.issues.len())
            };
            line!(
                md,
                "- 辞書の由来（{:?}）: {}。辞書のプロジェクト [{}]、評価のプロジェクト [{}]、{}",
                p.setting,
                cell(&p.dictionary_label),
                join(&p.dictionary_projects),
                join(&p.evaluated_projects),
                status
            );
        }
        md.push('\n');
    }

    fn write_conversion(&self, md: &mut String) {
        line!(md, "## かな漢字変換\n");
        for r in &self.conversion {
            line!(
                md,
                "- {}: ケース集合 `{}`、設定 `{}`（max_rank {}、打鍵モデル {}）",
                cell(&r.engine),
                r.case_set_hash,
                r.config_fingerprint,
                r.config.max_rank,
                r.config
                    .keystroke_model
                    .map_or_else(|| "なし".to_string(), |m| format!("{m:?}"))
            );
        }
        md.push('\n');
        let ks = k_union(self.conversion.iter().map(|r| &r.overall.top_k));
        let mut cols = vec!["エンジン".to_string(), "件数".to_string()];
        cols.extend(ks.iter().map(|k| format!("Top-{k}")));
        cols.extend(
            [
                "Acc@1 95% CI",
                "MRR",
                "MinCER (micro)",
                "誤変換率",
                "候補なし",
                "KSR",
                "到達不能",
                "p50 µs",
                "p95 µs",
                "p99 µs",
            ]
            .map(String::from),
        );
        header(md, &cols);
        for r in &self.conversion {
            let o = &r.overall;
            let mut cells = vec![cell(&r.engine), o.cases.to_string()];
            cells.extend(topk_cells(&o.top_k, &ks));
            cells.extend([
                ci_pct(o.acc1_ci.as_ref()),
                num(Some(o.mrr)),
                pct(o.cer_micro),
                pct(Some(o.misconversion_rate)),
                pct(Some(o.no_candidate_rate)),
                pct(o.ksr.as_ref().and_then(|k| k.ksr)),
                o.ksr
                    .as_ref()
                    .map_or_else(|| NONE.to_string(), |k| k.unreachable_cases.to_string()),
                micros(o.latency.as_ref().map(|l| l.p50_ns)),
                micros(o.latency.as_ref().map(|l| l.p95_ns)),
                micros(o.latency.as_ref().map(|l| l.p99_ns)),
            ]);
            row(md, &cells);
        }
        md.push('\n');
        for (title, pick) in [
            ("カテゴリ別", 0usize),
            ("プロジェクト別", 1),
            ("annotation 別（合成データは主要結果と分けて読む）", 2),
        ] {
            line!(md, "### {title}\n");
            let mut cols = vec![
                "エンジン".to_string(),
                "グループ".to_string(),
                "件数".to_string(),
            ];
            cols.extend(ks.iter().map(|k| format!("Top-{k}")));
            cols.extend(["MRR", "MinCER (micro)", "誤変換率"].map(String::from));
            header(md, &cols);
            for r in &self.conversion {
                let groups = match pick {
                    0 => &r.by_category,
                    1 => &r.by_project,
                    _ => &r.by_annotation,
                };
                for (name, s) in groups {
                    let mut cells = vec![cell(&r.engine), cell(name), s.cases.to_string()];
                    cells.extend(topk_cells(&s.top_k, &ks));
                    cells.extend([
                        num(Some(s.mrr)),
                        pct(s.cer_micro),
                        pct(Some(s.misconversion_rate)),
                    ]);
                    row(md, &cells);
                }
            }
            md.push('\n');
        }
    }
}

fn write_comparison(md: &mut String, cmp: &ComparisonReport) {
    line!(
        md,
        "## 比較（基準: {}、{} 件、ケース集合 `{}`）\n",
        cell(&cmp.baseline),
        cmp.cases,
        cmp.case_set_hash
    );
    header(
        md,
        &[
            "エンジン",
            "Acc@1",
            "MRR",
            "MinCER (micro)",
            "KSR",
            "誤爆（件）",
            "改善（件）",
            "誤爆率",
            "McNemar p",
            "ΔAcc@1 95% CI",
        ]
        .map(String::from),
    );
    for e in &cmp.engines {
        row(
            md,
            &[
                cell(&e.engine),
                pct(Some(e.acc1)),
                num(Some(e.mrr)),
                pct(e.cer_micro),
                pct(e.ksr),
                e.regressions.to_string(),
                e.improvements.to_string(),
                pct(Some(e.regression_rate)),
                format!("{:.4}", e.mcnemar_p),
                ci_pct(e.acc1_diff_ci.as_ref()),
            ],
        );
    }
    md.push('\n');
}

fn write_reading(md: &mut String, reports: &[ReadingReport]) {
    line!(md, "## 読み生成\n");
    let ks = k_union(reports.iter().map(|r| &r.overall.top_k));
    let mut cols = vec![
        "方式".to_string(),
        "グループ".to_string(),
        "件数".to_string(),
    ];
    cols.extend(ks.iter().map(|k| format!("Top-{k}")));
    cols.extend(["MRR", "空出力", "不正な候補"].map(String::from));
    header(md, &cols);
    for r in reports {
        let groups = std::iter::once(("全体".to_string(), &r.overall))
            .chain(r.by_lexicon.iter().map(|(k, v)| (k.clone(), v)))
            .chain(r.by_kind.iter().map(|(k, v)| (format!("kind={k}"), v)));
        for (name, s) in groups {
            let mut cells = vec![cell(&r.method), cell(&name), s.cases.to_string()];
            cells.extend(topk_cells(&s.top_k, &ks));
            cells.extend([
                num(Some(s.mrr)),
                s.empty_output_cases.to_string(),
                s.invalid_candidates.to_string(),
            ]);
            row(md, &cells);
        }
    }
    md.push('\n');
}

fn write_extraction(md: &mut String, reports: &[ExtractionReport]) {
    line!(md, "## 用語抽出\n");
    let ks = k_union(reports.iter().map(|r| &r.precision_at_k));
    let mut cols = [
        "システム",
        "プロジェクト",
        "正解語数",
        "予測語数",
        "Precision",
        "Recall",
        "F1",
    ]
    .map(String::from)
    .to_vec();
    cols.extend(ks.iter().map(|k| format!("P@{k}")));
    header(md, &cols);
    for r in reports {
        let mut cells = vec![
            cell(&r.system),
            cell(&r.projects.join(", ")),
            r.gold_terms.to_string(),
            r.predicted_terms.to_string(),
            pct(r.prf.precision),
            pct(r.prf.recall),
            pct(r.prf.f1),
        ];
        cells.extend(ks.iter().map(|k| pct(r.precision_at_k.get(k).copied())));
        row(md, &cells);
    }
    md.push('\n');
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eval::test_support::{engine_a, four_cases};
    use crate::eval::{evaluate_conversion_with, run_conversion_comparison, ConversionConfig};
    use crate::keystroke::TypingModel;
    use crate::leak::LeakIssue;

    fn sample() -> BenchReport {
        let cfg = ConversionConfig {
            keystroke_model: Some(TypingModel::Kana),
            ..ConversionConfig::default()
        };
        let conv = evaluate_conversion_with(&four_cases(), &mut engine_a(), &cfg).unwrap();
        let mut r = BenchReport::new(
            Environment::detect(),
            RunInfo {
                label: Some("unit".into()),
                git_commit: Some("deadbeef".into()),
                dataset: None,
            },
        );
        r.conversion.push(conv);
        r
    }

    #[test]
    fn environment_is_detected_from_build_and_runtime() {
        let e = Environment::detect();
        assert_eq!(e.os, std::env::consts::OS);
        assert_eq!(e.arch, std::env::consts::ARCH);
        assert_eq!(e.bench_version, env!("CARGO_PKG_VERSION"));
        assert!(e
            .rustc_version
            .as_deref()
            .unwrap_or("")
            .starts_with("rustc "));
        assert!(e.cpu_model.is_none());
    }

    #[test]
    fn json_roundtrip_and_schema_check() {
        let r = sample();
        let json = r.to_json().unwrap();
        assert!(json.contains(SCHEMA_VERSION));
        let back = BenchReport::from_json(&json).unwrap();
        assert_eq!(back.run, r.run);
        assert_eq!(back.conversion[0].cases, r.conversion[0].cases);
        let other = json.replace(SCHEMA_VERSION, "kotoscope-bench.report.v0");
        let err = BenchReport::from_json(&other).unwrap_err();
        assert!(err.message.contains("schema"), "{}", err.message);
        assert!(BenchReport::from_json("{").is_err());
    }

    #[test]
    fn publishable_only_with_clean_checks() {
        let mut r = sample();
        assert!(!r.is_publishable(), "no leak check → not publishable");
        r.leak_check = Some(LeakReport::default());
        assert!(r.is_publishable());
        r.leak_check = Some(LeakReport {
            issues: vec![LeakIssue::ProjectInBothSplits {
                project: "a".into(),
            }],
        });
        assert!(!r.is_publishable());
    }

    #[test]
    fn csv_has_one_row_per_case_with_values_from_results() {
        let r = sample();
        let csv_text = conversion_cases_csv(&r.conversion[0]).unwrap();
        let mut rdr = csv::Reader::from_reader(csv_text.as_bytes());
        let headers = rdr.headers().unwrap().clone();
        let col = |name: &str| headers.iter().position(|h| h == name).unwrap();
        let rows: Vec<csv::StringRecord> = rdr.records().map(|x| x.unwrap()).collect();
        assert_eq!(rows.len(), 4);
        assert_eq!(&rows[1][col("id")], "c2");
        assert_eq!(&rows[1][col("rank")], "2");
        assert_eq!(&rows[1][col("top1")], "句襟");
        assert_eq!(&rows[2][col("rank")], "");
        assert_eq!(&rows[0][col("ksr_engine_keys")], "4");
        assert_eq!(&rows[0][col("engine")], "A");
    }

    #[test]
    fn markdown_reflects_report_values_and_warns_without_leak_check() {
        let mut r = sample();
        let acc1 = r.conversion[0].overall.top_k[&1];
        let md = r.to_markdown();
        assert!(md.contains(&format!("{:.1}%", acc1 * 100.0)), "{md}");
        assert!(md.contains(&r.conversion[0].case_set_hash));
        assert!(md.contains("deadbeef"));
        assert!(md.contains("### プロジェクト別"), "{md}");
        assert!(md.contains("リーク検査"), "{md}");
        assert!(md.contains("掲載不可"), "{md}");
        r.leak_check = Some(LeakReport::default());
        assert!(!r.to_markdown().contains("掲載不可"));
    }

    #[test]
    fn markdown_escapes_pipes_and_includes_comparison() {
        let cfg = ConversionConfig {
            keystroke_model: None,
            ..ConversionConfig::default()
        };
        let mut a = engine_a();
        a.name = "A|dict".into();
        let mut b = engine_a();
        b.name = "B".into();
        let (reports, cmp) =
            run_conversion_comparison(&four_cases(), &mut [&mut a, &mut b], &cfg, "A|dict")
                .unwrap();
        let mut r = sample();
        r.conversion = reports;
        r.comparison = Some(cmp);
        let md = r.to_markdown();
        assert!(md.contains("A\\|dict"), "{md}");
        assert!(md.contains("McNemar"), "{md}");
    }
}
