//! End-to-end tests of the `kotoscope` binary.

use assert_cmd::Command;
use predicates::prelude::*;
use serde_json::Value;
use std::fs;
use std::path::Path;

fn ks(home: &Path) -> Command {
    let mut c = Command::cargo_bin("kotoscope").unwrap();
    c.env("KOTOSCOPE_HOME", home).env_remove("RUST_LOG");
    c
}

fn json(home: &Path, args: &[&str]) -> Value {
    let out = ks(home).arg("--json").args(args).output().unwrap();
    let s = String::from_utf8(out.stdout).unwrap();
    assert_eq!(
        s.lines().count(),
        1,
        "JSON output must be exactly one line: {s}"
    );
    serde_json::from_str(&s).unwrap_or_else(|e| panic!("bad json {s}: {e}"))
}

fn project(root: &Path) {
    let w = |rel: &str, body: &str| {
        let p = root.join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, body).unwrap();
    };
    w("README.md", "# Hoshizora\n\nHoshizora は PostgreSQL と Kubernetes の上で動く在庫管理サービスです。\nONNX Runtime で需要予測を行います。StockLedger が在庫の履歴を持ちます。\n");
    w(
        "Cargo.toml",
        "[package]\nname = \"hoshizora\"\nversion = \"0.1.0\"\n[dependencies]\ntokio = \"1\"\n",
    );
    w(
        "src/ledger.rs",
        "pub struct StockLedger;\nimpl StockLedger { pub fn reconcile(&self) {} }\n",
    );
    w(
        ".env",
        "API_KEY=sk-proj-Zx8q2LmP4vN7rT1yW9kB3cD6fG0hJ5sAqq\n",
    );
}

#[test]
fn version_and_help() {
    let d = tempfile::tempdir().unwrap();
    ks(d.path())
        .arg("--version")
        .assert()
        .success()
        .stdout(predicate::str::contains("kotoscope"));
    ks(d.path())
        .arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("scan"));
    ks(d.path()).arg("no-such-command").assert().code(2);
}

#[test]
fn commands_before_init_fail_with_not_found() {
    let d = tempfile::tempdir().unwrap();
    let v = json(d.path(), &["context", "list"]);
    assert_eq!(v["ok"], false);
    assert_eq!(v["error"]["code"], "not_found");
    ks(d.path()).args(["context", "list"]).assert().code(3);
}

#[test]
fn full_workflow() {
    let home = tempfile::tempdir().unwrap();
    let proj = tempfile::tempdir().unwrap();
    project(proj.path());
    let h = home.path();

    assert_eq!(json(h, &["init", "--role", "engineer"])["ok"], true);

    // dry run writes nothing
    let dry = json(
        h,
        &[
            "scan",
            proj.path().to_str().unwrap(),
            "--id",
            "hoshizora",
            "--dry-run",
        ],
    );
    assert_eq!(dry["data"]["dry_run"], true);
    assert_eq!(
        json(h, &["context", "list"])["data"]
            .as_array()
            .unwrap()
            .len(),
        0
    );

    let scan = json(
        h,
        &[
            "scan",
            proj.path().to_str().unwrap(),
            "--id",
            "hoshizora",
            "--activate",
        ],
    );
    assert_eq!(scan["ok"], true, "{scan}");
    assert!(scan["data"]["entries"].as_u64().unwrap() > 0);
    let tops: Vec<String> = scan["data"]["top"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["surface"].as_str().unwrap().to_string())
        .collect();
    assert!(
        tops.iter()
            .any(|s| s == "Hoshizora" || s == "StockLedger" || s == "PostgreSQL"),
        "{tops:?}"
    );
    assert!(!scan.to_string().contains("sk-proj"), "secret leaked");

    // second scan: incremental, nothing changed
    let again = json(h, &["scan", proj.path().to_str().unwrap()]);
    assert_eq!(again["data"]["regenerated"], false);

    // lookup in the active project
    let lk = json(h, &["lookup", "ぽすとぐれ", "--prefix"]);
    let c = lk["data"]["candidates"].as_array().unwrap();
    assert!(c.iter().any(|x| x["surface"] == "PostgreSQL"), "{lk}");

    // export to Mozc and validate the file
    let out = home.path().join("mozc.txt");
    let ex = json(
        h,
        &[
            "dictionary",
            "export",
            "--format",
            "mozc",
            "-o",
            out.to_str().unwrap(),
        ],
    );
    assert_eq!(ex["ok"], true, "{ex}");
    assert!(fs::read_to_string(&out).unwrap().contains("PostgreSQL"));
    let va = json(
        h,
        &[
            "dictionary",
            "validate",
            "--format",
            "mozc",
            out.to_str().unwrap(),
        ],
    );
    assert_eq!(va["ok"], true, "{va}");

    // context hint from a subdirectory activates; from elsewhere deactivates
    fs::create_dir_all(proj.path().join("src/deep")).unwrap();
    let hint = json(
        h,
        &[
            "context",
            "hint",
            "--path",
            proj.path().join("src/deep").to_str().unwrap(),
            "--app",
            "vscode",
        ],
    );
    assert_eq!(hint["data"]["project"], "hoshizora");
    let away = json(
        h,
        &["context", "hint", "--path", home.path().to_str().unwrap()],
    );
    assert_eq!(away["data"]["project"], Value::Null);
    let gone = json(h, &["context", "hint", "--path", "/definitely/not/here"]);
    assert_eq!(gone["ok"], true);
    ks(h)
        .args([
            "context",
            "hint",
            "--path",
            home.path().to_str().unwrap(),
            "--quiet",
        ])
        .assert()
        .success()
        .stdout("");

    // user edits: disable an entry, regeneration keeps it disabled
    let pg = json(
        h,
        &[
            "dictionary",
            "search",
            "PostgreSQL",
            "--layer",
            "project:hoshizora",
        ],
    );
    let reading = pg["data"][0]["readings"][0].as_str().unwrap().to_string();
    assert_eq!(
        json(
            h,
            &[
                "dictionary",
                "disable",
                "PostgreSQL",
                &reading,
                "--layer",
                "project:hoshizora"
            ]
        )["ok"],
        true
    );
    json(h, &["scan", proj.path().to_str().unwrap(), "--full"]);
    let pg2 = json(
        h,
        &[
            "dictionary",
            "search",
            "PostgreSQL",
            "--layer",
            "project:hoshizora",
        ],
    );
    assert_eq!(pg2["data"][0]["enabled"], false);

    // user dictionary
    assert_eq!(
        json(
            h,
            &[
                "dictionary",
                "add",
                "KotoScope",
                "ことすこーぷ",
                "--kind",
                "product"
            ]
        )["ok"],
        true
    );
    let bad = json(h, &["dictionary", "add", "X", "abc"]);
    assert_eq!(bad["error"]["code"], "invalid_input");

    // purge requires --yes
    ks(h).args(["purge"]).assert().code(2);
    assert_eq!(json(h, &["purge", "--yes"])["ok"], true);
    assert!(!home.path().join("kotoscope.db").exists());
}

#[test]
fn reading_command_works_without_init() {
    let d = tempfile::tempdir().unwrap();
    let v = json(d.path(), &["dictionary", "reading", "Kubernetes"]);
    assert_eq!(v["ok"], true);
    assert!(
        v["data"]["readings"]
            .as_array()
            .is_some_and(|a| !a.is_empty()),
        "{v}"
    );
}
