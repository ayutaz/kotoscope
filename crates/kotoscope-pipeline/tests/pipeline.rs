//! End-to-end tests of the generation pipeline on a small, realistic project tree.

use kotoscope_core::{Layer, ProjectId};
use kotoscope_dictionary::{ProjectRecord, Store};
use kotoscope_pipeline::{build_project_entries, sync_project, PipelineOptions};
use kotoscope_reading::ReadingGenerator;
use std::fs;
use std::path::Path;

const SECRET: &str = "sk-proj-Zx8q2LmP4vN7rT1yW9kB3cD6fG0hJ5sAqq";

fn write(root: &Path, rel: &str, body: &str) {
    let p = root.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, body).unwrap();
}

fn fixture(root: &Path) {
    write(
        root,
        "README.md",
        "# Hoshizora\n\nHoshizora は PostgreSQL と Kubernetes の上で動く在庫管理サービスです。\n\
         ONNX Runtime で需要予測を行い、GitHub Actions でデプロイします。\n\n\
         ```sh\ncargo run --bin hoshizora-server\n```\n\n\
         Hoshizora の StockLedger は在庫の履歴を保持します。\n",
    );
    write(
        root,
        "Cargo.toml",
        "[package]\nname = \"hoshizora\"\nversion = \"0.1.0\"\n\n[dependencies]\ntokio = \"1\"\nsqlx = \"0.8\"\n",
    );
    write(
        root,
        "src/ledger.rs",
        "/// StockLedger keeps stock history.\npub struct StockLedger { items: Vec<u32> }\n\
         impl StockLedger {\n    pub fn reconcile_inventory(&self) -> usize { self.items.len() }\n}\n",
    );
    write(root, ".env", &format!("OPENAI_API_KEY={SECRET}\n"));
    write(
        root,
        "docs/notes.md",
        &format!("テスト用のキー {SECRET} は使わないこと。StockLedger を参照。\n"),
    );
}

#[test]
fn builds_useful_entries_with_readings_and_no_secrets() {
    let dir = tempfile::tempdir().unwrap();
    fixture(dir.path());
    let gen = ReadingGenerator::new();
    let pid = ProjectId::new("hoshizora").unwrap();
    let out = build_project_entries(&pid, dir.path(), &PipelineOptions::default(), &gen).unwrap();

    let surfaces: Vec<&str> = out.entries.iter().map(|e| e.surface.as_str()).collect();
    for expected in ["PostgreSQL", "Kubernetes", "StockLedger"] {
        assert!(
            surfaces.contains(&expected),
            "{expected} missing from {surfaces:?}"
        );
    }
    assert!(
        !out.entries.iter().any(|e| e.surface.contains("sk-proj")),
        "secret token leaked into dictionary"
    );
    assert!(
        !out.entries.iter().any(|e| e.surface.contains("REDACTED")),
        "redaction placeholder became a dictionary term"
    );
    for e in &out.entries {
        assert_eq!(e.layer, Layer::project("hoshizora"));
        assert!(!e.readings.is_empty());
        assert!(e
            .provenance
            .iter()
            .all(|p| !p.path.as_deref().unwrap_or("").starts_with('/')));
    }
    let pg = out
        .entries
        .iter()
        .find(|e| e.surface == "PostgreSQL")
        .unwrap();
    assert!(
        pg.readings.iter().any(|r| r.kana.starts_with("ぽすとぐれ")),
        "{:?}",
        pg.readings
    );
}

#[test]
fn incremental_sync_skips_unchanged_and_diffs_changes() {
    let dir = tempfile::tempdir().unwrap();
    fixture(dir.path());
    let store = Store::open_in_memory().unwrap();
    let pid = ProjectId::new("hoshizora").unwrap();
    store
        .upsert_project(&ProjectRecord {
            id: pid.clone(),
            name: "Hoshizora".into(),
            root: dir.path().display().to_string(),
            role: None,
            created_at: 0,
            updated_at: 0,
        })
        .unwrap();
    let gen = ReadingGenerator::new();
    let opts = PipelineOptions::default();

    let first = sync_project(&store, &pid, dir.path(), &opts, &gen, true).unwrap();
    assert!(first.regenerated);
    let g = first.generation.as_ref().unwrap();
    assert!(g.added > 0);
    let n = store.entries(&Layer::project("hoshizora")).unwrap().len();
    assert_eq!(n, g.added);

    let second = sync_project(&store, &pid, dir.path(), &opts, &gen, true).unwrap();
    assert!(!second.regenerated, "nothing changed, must not regenerate");

    write(
        dir.path(),
        "docs/new.md",
        "新しい機能 MeteorShower を Hoshizora に追加した。MeteorShower は通知を送る。\n",
    );
    let third = sync_project(&store, &pid, dir.path(), &opts, &gen, true).unwrap();
    assert!(third.regenerated);
    assert!(third.changed_files >= 1);
    let entries = store.entries(&Layer::project("hoshizora")).unwrap();
    assert!(
        entries.iter().any(|e| e.surface == "MeteorShower"),
        "new term not added"
    );
}

#[test]
fn generic_words_shadowing_katakana_loanwords_are_left_to_the_base_ime() {
    let dir = tempfile::tempdir().unwrap();
    fixture(dir.path());
    write(
        dir.path(),
        "src/fallback.rs",
        "/// Use the fallback. The fallback is rendered later.\npub fn fallback() {}\n\
         // fallback fallback fallback\n",
    );
    let gen = ReadingGenerator::new();
    let pid = ProjectId::new("hoshizora").unwrap();
    let out = build_project_entries(&pid, dir.path(), &PipelineOptions::default(), &gen).unwrap();
    let surfaces: Vec<&str> = out.entries.iter().map(|e| e.surface.as_str()).collect();
    assert!(
        out.terms.iter().any(|t| t.surface == "fallback"),
        "fixture should extract fallback"
    );
    assert!(!surfaces.contains(&"fallback"), "{surfaces:?}");
    assert!(
        out.shadowed.iter().any(|s| s == "fallback"),
        "{:?}",
        out.shadowed
    );
    assert!(surfaces.contains(&"StockLedger"));

    // The filter can be turned off.
    let opts = PipelineOptions {
        suppress_loanwords: false,
        ..PipelineOptions::default()
    };
    let out = build_project_entries(&pid, dir.path(), &opts, &gen).unwrap();
    assert!(out.entries.iter().any(|e| e.surface == "fallback"));
    assert!(out.shadowed.is_empty());
}
