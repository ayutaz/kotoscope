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
