//! End-to-end: dataset files on disk → validation → leak checks → evaluation → reports.

use kotoscope_bench::dataset::{
    load_dataset, sha256_hex, CONVERSION_FILE, MANIFEST_FILE, TERMS_FILE,
};
use kotoscope_bench::eval::{
    evaluate_extraction, evaluate_reading, run_conversion_comparison, ConversionConfig,
    ConversionEngine,
};
use kotoscope_bench::leak::{
    check_dictionary_provenance, check_split_leaks, DictionaryProvenance, EvalSetting, LeakIssue,
};
use kotoscope_bench::report::{
    conversion_cases_csv, BenchReport, DatasetRef, Environment, RunInfo,
};
use std::collections::HashMap;
use std::path::Path;

const TERMS: &str = r#"{"id":"t1","project":"devproj","split":"dev","surface":"Vite","readings":["ゔぃーと","びーと"],"kind":"library","evidence":["docs/a.md"],"annotation":"derived"}
{"id":"t2","project":"testproj","split":"test","surface":"Kubernetes","readings":["くばねてぃす"],"kind":"product","evidence":["docs/b.md"],"annotation":"cross-checked"}
{"id":"t3","project":"testproj","split":"test","surface":"kubectl","readings":["きゅーぶこんとろーる","くぶこんとろーる"],"kind":"command","evidence":["docs/b.md"],"annotation":"cross-checked"}
"#;

const CASES: &str = r#"{"id":"c1","category":"general","project":null,"split":"test","input":"きょうはいいてんき","left_context":null,"expected":["今日はいい天気"],"annotation":"derived","source":"regression"}
{"id":"c2","category":"project_terms","project":"testproj","split":"test","input":"くばねてぃすのせってい","left_context":null,"expected":["Kubernetesの設定"],"annotation":"derived","source":"docs/b.md"}
{"id":"c3","category":"project_terms","project":"testproj","split":"test","input":"くばねてぃすをつかう","left_context":"まず","expected":["Kubernetesを使う"],"annotation":"synthetic-template","source":"template"}
"#;

fn write_dataset(dir: &Path, terms: &str, cases: &str) {
    std::fs::write(dir.join(TERMS_FILE), terms).unwrap();
    std::fs::write(dir.join(CONVERSION_FILE), cases).unwrap();
    let manifest = format!(
        r#"{{"name":"kotoscope-bench-fixture","version":"0.0.1","created":"2026-12-03",
        "sources":[
          {{"project":"devproj","repo_url":"https://example.invalid/dev","commit":"aaa","license":"MIT","split":"dev"}},
          {{"project":"testproj","repo_url":"https://example.invalid/test","commit":"bbb","license":"CC-BY-4.0","split":"test"}}],
        "files":{{"terms":"{TERMS_FILE}","conversion":"{CONVERSION_FILE}"}},
        "sha256":{{"{TERMS_FILE}":"{}","{CONVERSION_FILE}":"{}"}}}}"#,
        sha256_hex(terms.as_bytes()),
        sha256_hex(cases.as_bytes())
    );
    std::fs::write(dir.join(MANIFEST_FILE), manifest).unwrap();
}

/// Test double standing in for a real engine: a lookup table, optionally with a user
/// dictionary that rewrites a reading prefix.
struct Table {
    name: String,
    rows: HashMap<String, Vec<String>>,
}

impl ConversionEngine for Table {
    fn name(&self) -> &str {
        &self.name
    }
    fn convert(&mut self, input: &str, _left: Option<&str>) -> Vec<String> {
        self.rows.get(input).cloned().unwrap_or_default()
    }
}

fn table(name: &str, rows: &[(&str, &[&str])]) -> Table {
    Table {
        name: name.into(),
        rows: rows
            .iter()
            .map(|(k, v)| (k.to_string(), v.iter().map(|s| s.to_string()).collect()))
            .collect(),
    }
}

#[test]
fn full_pipeline_produces_consistent_reports() {
    let dir = tempfile::tempdir().unwrap();
    write_dataset(dir.path(), TERMS, CASES);
    let ds = load_dataset(dir.path()).unwrap();
    assert_eq!((ds.terms.len(), ds.conversion.len()), (3, 3));

    let leak = check_split_leaks(&ds.terms, &ds.conversion, Some(&ds.manifest));
    assert!(leak.is_clean(), "{leak:?}");
    let test_cases: Vec<_> = ds
        .conversion
        .iter()
        .filter(|c| c.split == kotoscope_bench::dataset::Split::Test)
        .cloned()
        .collect();
    let prov = DictionaryProvenance::new(
        EvalSetting::UnseenProject,
        "fixture dictionary from devproj",
        &["devproj".to_string()],
        &test_cases,
    );
    let prov_check = check_dictionary_provenance(&prov, &ds.manifest.project_splits());
    assert!(prov_check.is_clean());

    let mut baseline = table(
        "baseline",
        &[
            ("きょうはいいてんき", &["今日はいい天気"]),
            ("くばねてぃすのせってい", &["くばねてぃすの設定"]),
        ],
    );
    let mut with_dict = table(
        "with-dict",
        &[
            ("きょうはいいてんき", &["今日はいい天気"]),
            ("くばねてぃすのせってい", &["Kubernetesの設定"]),
            ("くばねてぃすをつかう", &["Kubernetesを使う"]),
        ],
    );
    let cfg = ConversionConfig::default();
    let (reports, cmp) = run_conversion_comparison(
        &test_cases,
        &mut [&mut baseline, &mut with_dict],
        &cfg,
        "baseline",
    )
    .unwrap();
    // Numbers below are derived from the tables above, not from stored results.
    assert!((reports[0].overall.top_k[&1] - 1.0 / 3.0).abs() < 1e-12);
    assert!((reports[1].overall.top_k[&1] - 1.0).abs() < 1e-12);
    assert_eq!(cmp.engines[1].improvements, 2);
    assert_eq!(cmp.engines[1].regressions, 0);
    assert_eq!(reports[1].by_annotation["synthetic-template"].cases, 1);

    let gold_test: Vec<_> = ds
        .terms
        .iter()
        .filter(|t| t.project == "testproj")
        .cloned()
        .collect();
    let reading = evaluate_reading(&gold_test, |s| match s {
        "Kubernetes" => vec!["クバネティス".to_string()],
        _ => vec![],
    })
    .unwrap();
    assert!((reading.overall.top_k[&1] - 0.5).abs() < 1e-12);
    let extraction = evaluate_extraction(
        &gold_test,
        &["kubernetes".to_string(), "Helm".to_string()],
        &[1, 2],
    )
    .unwrap();
    assert_eq!(extraction.prf.true_positives, 1);

    let mut report = BenchReport::new(
        Environment::detect(),
        RunInfo {
            label: Some("e2e".into()),
            git_commit: Some("0123abc".into()),
            dataset: Some(DatasetRef::from(&ds.manifest)),
        },
    );
    report.leak_check = Some(leak);
    report.provenance.push((prov, prov_check));
    report.conversion = reports;
    report.comparison = Some(cmp);
    report.reading.push(reading);
    report.extraction.push(extraction);
    assert!(report.is_publishable());

    let json = report.to_json().unwrap();
    let back = BenchReport::from_json(&json).unwrap();
    assert_eq!(back.conversion.len(), 2);
    assert_eq!(back.run.dataset, report.run.dataset);

    let csv_text = conversion_cases_csv(&report.conversion[1]).unwrap();
    assert_eq!(csv_text.lines().count(), 1 + test_cases.len());

    let md = report.to_markdown();
    assert!(md.contains("リーク検査: 問題なし"), "{md}");
    assert!(md.contains("with-dict"));
    assert!(md.contains(&sha256_hex(TERMS.as_bytes())));
}

#[test]
fn leaky_dataset_is_detected_after_loading() {
    let dir = tempfile::tempdir().unwrap();
    // c9 (dev) copies the content of c2 (test); testproj appears in dev as well.
    let leaky_cases = format!(
        "{CASES}{}\n",
        r#"{"id":"c9","category":"project_terms","project":"testproj","split":"dev","input":"くばねてぃすのせってい","left_context":null,"expected":["Kubernetesの設定"],"annotation":"derived","source":"docs/b.md"}"#
    );
    write_dataset(dir.path(), TERMS, &leaky_cases);
    let ds = load_dataset(dir.path()).unwrap();
    let leak = check_split_leaks(&ds.terms, &ds.conversion, Some(&ds.manifest));
    assert!(leak.issues.contains(&LeakIssue::ProjectInBothSplits {
        project: "testproj".into()
    }));
    assert!(leak.issues.contains(&LeakIssue::TestCaseDuplicatesDev {
        test_id: "c2".into(),
        dev_id: "c9".into()
    }));
    assert!(leak.issues.iter().any(|i| matches!(
        i,
        LeakIssue::SplitMismatch { id, .. } if id == "c9"
    )));
    assert!(leak.into_result().is_err());
}

#[test]
fn tampered_file_is_rejected() {
    let dir = tempfile::tempdir().unwrap();
    write_dataset(dir.path(), TERMS, CASES);
    std::fs::write(
        dir.path().join(CONVERSION_FILE),
        CASES.replace("天気", "電気"),
    )
    .unwrap();
    let err = load_dataset(dir.path()).unwrap_err();
    assert!(err.message.contains("sha256 mismatch"), "{}", err.message);
}
