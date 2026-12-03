//! End-to-end tests of `kotoscope benchmark run` on a tiny synthetic dataset.
//!
//! The fixture has two projects: `alpha` (dev) and `beta` (test). Each project's *code*
//! checkout defines a project-specific identifier; the gold terms come from elsewhere (here:
//! written inline), mirroring KotoScope-Bench where gold comes from a separate docs repo.

use assert_cmd::Command;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::Path;

fn sha256_hex(bytes: &[u8]) -> String {
    let d = Sha256::digest(bytes);
    d.iter().map(|b| format!("{b:02x}")).collect()
}

fn term(id: &str, project: &str, split: &str, surface: &str, reading: &str) -> Value {
    json!({
        "id": id, "project": project, "split": split, "surface": surface,
        "readings": [reading], "kind": "product", "evidence": [], "annotation": "derived"
    })
}

fn write_dataset(dir: &Path) {
    let terms = [
        term("t-a1", "alpha", "dev", "Hoshizora", "ほしぞら"),
        term(
            "t-a2",
            "alpha",
            "dev",
            "PostgreSQL",
            "ぽすとぐれすきゅーえる",
        ),
        term("t-a3", "alpha", "dev", "ホシゾラ", "ほしぞら"),
        term("t-b1", "beta", "test", "Tsukimiso", "つきみそう"),
    ];
    let conv = [json!({
        "id": "c-a1", "category": "project_terms", "project": "alpha", "split": "dev",
        "input": "ほしぞら", "left_context": null, "expected": ["Hoshizora"],
        "annotation": "derived", "source": "test"
    })];
    let terms_text: String = terms.iter().map(|t| format!("{t}\n")).collect();
    let conv_text: String = conv.iter().map(|c| format!("{c}\n")).collect();
    fs::write(dir.join("terms.jsonl"), &terms_text).unwrap();
    fs::write(dir.join("conversion.jsonl"), &conv_text).unwrap();
    let manifest = json!({
        "name": "mini-bench", "version": "0.0.1", "created": "2026-12-03",
        "sources": [
            {"project": "alpha", "repo_url": "https://example.invalid/alpha", "commit": "0", "license": "MIT", "split": "dev"},
            {"project": "beta", "repo_url": "https://example.invalid/beta", "commit": "0", "license": "MIT", "split": "test"}
        ],
        "files": {},
        "sha256": {
            "terms.jsonl": sha256_hex(terms_text.as_bytes()),
            "conversion.jsonl": sha256_hex(conv_text.as_bytes())
        }
    });
    fs::write(dir.join("manifest.json"), manifest.to_string()).unwrap();
}

fn write_sources(dir: &Path) {
    let alpha = dir.join("alpha/src");
    fs::create_dir_all(&alpha).unwrap();
    fs::write(
        dir.join("alpha/README.md"),
        "# Hoshizora\n\nHoshizora は PostgreSQL を使う家計簿です。Hoshizora の設定。\n",
    )
    .unwrap();
    fs::write(
        alpha.join("lib.rs"),
        "pub struct Hoshizora;\nimpl Hoshizora { pub fn open() {} }\n// Hoshizora uses PostgreSQL\n",
    )
    .unwrap();
    let beta = dir.join("beta");
    fs::create_dir_all(&beta).unwrap();
    fs::write(
        beta.join("README.md"),
        "# Tsukimiso\n\nTsukimiso Tsukimiso\n",
    )
    .unwrap();
}

fn run(args: &[&str], home: &Path) -> std::process::Output {
    Command::cargo_bin("kotoscope")
        .unwrap()
        .env("KOTOSCOPE_HOME", home)
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn dev_run_writes_report_and_uses_only_dev_terms() {
    let tmp = tempfile::tempdir().unwrap();
    let (ds, src, out, home) = (
        tmp.path().join("ds"),
        tmp.path().join("src"),
        tmp.path().join("out"),
        tmp.path().join("home"),
    );
    fs::create_dir_all(&ds).unwrap();
    write_dataset(&ds);
    write_sources(&src);
    let o = run(
        &[
            "--json",
            "benchmark",
            "run",
            "--dataset",
            ds.to_str().unwrap(),
            "--split",
            "dev",
            "--sources",
            src.to_str().unwrap(),
            "--output",
            out.to_str().unwrap(),
        ],
        &home,
    );
    assert!(
        o.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&o.stderr)
    );
    let out_json: Value = serde_json::from_slice(&o.stdout).unwrap();
    let summary = &out_json["data"];
    assert_eq!(summary["publishable"], true);
    assert_eq!(summary["projects_evaluated"], json!(["alpha"]));

    let report: Value =
        serde_json::from_str(&fs::read_to_string(out.join("report.json")).unwrap()).unwrap();
    assert!(out.join("report.md").exists());
    assert!(out.join("dictionaries/alpha.jsonl").exists());
    assert!(
        !out.join("dictionaries/beta.jsonl").exists(),
        "test project must not be built"
    );
    // Only dev terms are evaluated.
    let ids: Vec<&str> = report["reading"][0]["cases"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, vec!["t-a1", "t-a2", "t-a3"]);

    // The project dictionary (built from code) finds the project term; the role dictionary
    // alone cannot.
    let engines = report["conversion"].as_array().unwrap();
    let top1 = |name: &str| {
        engines.iter().find(|e| e["engine"] == name).unwrap()["overall"]["top_k"]["1"]
            .as_f64()
            .unwrap()
    };
    assert!(top1("kotoscope-project") > top1("role-only"));

    // Headline metrics are split by surface script (ASCII vs. katakana vs. other).
    let h = &summary["headline"];
    assert!(h["terms_top1_ascii[kotoscope-project]"].is_number(), "{h}");
    assert!(
        h["terms_top1_katakana[kotoscope-project]"].is_number(),
        "{h}"
    );
}

#[test]
fn missing_checkouts_are_reported_not_fatal() {
    let tmp = tempfile::tempdir().unwrap();
    let (ds, src, out) = (
        tmp.path().join("ds"),
        tmp.path().join("empty"),
        tmp.path().join("out"),
    );
    fs::create_dir_all(&ds).unwrap();
    fs::create_dir_all(&src).unwrap();
    write_dataset(&ds);
    let o = run(
        &[
            "--json",
            "benchmark",
            "run",
            "--dataset",
            ds.to_str().unwrap(),
            "--split",
            "dev",
            "--sources",
            src.to_str().unwrap(),
            "--output",
            out.to_str().unwrap(),
        ],
        tmp.path(),
    );
    assert!(
        o.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&o.stderr)
    );
    let out_json: Value = serde_json::from_slice(&o.stdout).unwrap();
    let summary = &out_json["data"];
    assert_eq!(summary["projects_missing_sources"], json!(["alpha"]));
}

#[test]
fn invalid_split_and_suite_are_usage_errors() {
    let tmp = tempfile::tempdir().unwrap();
    let ds = tmp.path().join("ds");
    fs::create_dir_all(&ds).unwrap();
    write_dataset(&ds);
    for extra in [["--split", "train"], ["--suite", "nope"]] {
        let mut args = vec!["benchmark", "run", "--dataset", ds.to_str().unwrap()];
        args.extend(extra);
        let o = run(&args, tmp.path());
        assert_eq!(o.status.code(), Some(2), "{extra:?}");
    }
}

#[test]
fn tampered_dataset_is_rejected() {
    let tmp = tempfile::tempdir().unwrap();
    let ds = tmp.path().join("ds");
    fs::create_dir_all(&ds).unwrap();
    write_dataset(&ds);
    fs::write(ds.join("terms.jsonl"), "{}\n").unwrap();
    let o = run(
        &[
            "benchmark",
            "run",
            "--dataset",
            ds.to_str().unwrap(),
            "--suite",
            "reading",
        ],
        tmp.path(),
    );
    assert!(!o.status.success());
    assert_ne!(o.status.code(), Some(0));
}

fn write_candidates(path: &Path, condition: &str, results: &[(&str, &[&str])]) {
    let results: Vec<Value> = results
        .iter()
        .map(|(id, c)| json!({"id": id, "candidates": c}))
        .collect();
    let v = json!({"engine": "anco@6da8174", "condition": condition, "results": results});
    fs::write(path, v.to_string()).unwrap();
}

#[test]
fn score_external_candidates_with_shared_metrics() {
    let tmp = tempfile::tempdir().unwrap();
    let (ds, out) = (tmp.path().join("ds"), tmp.path().join("out"));
    fs::create_dir_all(&ds).unwrap();
    write_dataset(&ds);
    let (a, b) = (
        tmp.path().join("baseline.json"),
        tmp.path().join("kotoscope.json"),
    );
    write_candidates(&a, "baseline", &[("c-a1", &["星空", "ほしぞら"])]);
    write_candidates(&b, "kotoscope", &[("c-a1", &["Hoshizora", "星空"])]);
    let o = run(
        &[
            "--json",
            "benchmark",
            "score",
            "--dataset",
            ds.to_str().unwrap(),
            "--split",
            "dev",
            "--candidates",
            a.to_str().unwrap(),
            "--candidates",
            b.to_str().unwrap(),
            "--baseline",
            "anco@6da8174/baseline",
            "--output",
            out.to_str().unwrap(),
        ],
        tmp.path(),
    );
    assert!(
        o.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&o.stderr)
    );
    let report: Value =
        serde_json::from_str(&fs::read_to_string(out.join("report.json")).unwrap()).unwrap();
    let engines = report["conversion"].as_array().unwrap();
    assert_eq!(engines.len(), 2);
    let top1 = |name: &str| {
        engines.iter().find(|e| e["engine"] == name).unwrap()["overall"]["top_k"]["1"]
            .as_f64()
            .unwrap()
    };
    assert_eq!(top1("anco@6da8174/baseline"), 0.0);
    assert_eq!(top1("anco@6da8174/kotoscope"), 1.0);
    assert!(report["comparison"].is_object());
    assert_eq!(
        report["leak_check"]["issues"],
        json!([]),
        "{}",
        report["leak_check"]
    );
}

#[test]
fn score_rejects_unknown_ids_wrong_split_and_mismatched_sets() {
    let tmp = tempfile::tempdir().unwrap();
    let ds = tmp.path().join("ds");
    fs::create_dir_all(&ds).unwrap();
    write_dataset(&ds);
    let score = |files: &[&Path]| {
        let mut args: Vec<String> = [
            "benchmark",
            "score",
            "--dataset",
            ds.to_str().unwrap(),
            "--split",
            "dev",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        for f in files {
            args.push("--candidates".into());
            args.push(f.to_str().unwrap().into());
        }
        let refs: Vec<&str> = args.iter().map(String::as_str).collect();
        run(&refs, tmp.path()).status.code()
    };
    let unknown = tmp.path().join("unknown.json");
    write_candidates(&unknown, "baseline", &[("nope", &["x"])]);
    assert_eq!(score(&[&unknown]), Some(2));
    let empty = tmp.path().join("empty.json");
    write_candidates(&empty, "kotoscope", &[]);
    let one = tmp.path().join("one.json");
    write_candidates(&one, "baseline", &[("c-a1", &["x"])]);
    assert_eq!(score(&[&one, &empty]), Some(2), "different case sets");
}
