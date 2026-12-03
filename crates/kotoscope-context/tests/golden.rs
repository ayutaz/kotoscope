//! Golden test on a small fictional project (`tests/fixtures/hanamaru-ledger`): the top
//! terms must contain the project's proper nouns, libraries, main types, business terms and
//! commands, and no noise (generic words, hashes, UUIDs, URLs, e-mails, secrets, people).

use kotoscope_context::{extract_terms, ExtractOptions};
use kotoscope_core::{DocKind, Document, Term, TermKind};
use std::path::{Path, PathBuf};

const TOP_N: usize = 40;

fn fixture_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/hanamaru-ledger")
}

fn collect(root: &Path, dir: &Path, out: &mut Vec<(String, PathBuf)>) {
    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .expect("fixture dir")
        .map(|e| e.expect("dir entry").path())
        .collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            collect(root, &p, out);
        } else {
            let rel = p
                .strip_prefix(root)
                .expect("under root")
                .to_string_lossy()
                .replace('\\', "/");
            out.push((rel, p));
        }
    }
}

fn load() -> Vec<Document> {
    let root = fixture_root();
    let mut files = Vec::new();
    collect(&root, &root, &mut files);
    let mut docs: Vec<Document> = files
        .iter()
        .map(|(rel, path)| {
            let file = rel.rsplit('/').next().unwrap_or(rel);
            let (kind, language) = match file {
                "Cargo.toml" => (DocKind::Manifest, Some("cargo")),
                "package.json" => (DocKind::Manifest, Some("npm")),
                f if f.ends_with(".md") => (DocKind::Markdown, None),
                f if f.ends_with(".rs") || f.ends_with(".py") => (DocKind::Code, None),
                _ => (DocKind::Text, None),
            };
            Document {
                source_id: "hanamaru".into(),
                rel_path: rel.clone(),
                kind,
                language: language.map(str::to_string),
                text: std::fs::read_to_string(path).expect("utf-8 fixture"),
            }
        })
        .collect();
    docs.push(Document {
        source_id: "hanamaru".into(),
        rel_path: "<paths>".into(),
        kind: DocKind::PathList,
        language: None,
        text: files
            .iter()
            .map(|(r, _)| r.as_str())
            .collect::<Vec<_>>()
            .join("\n"),
    });
    docs
}

fn matches(t: &Term, surface: &str) -> bool {
    t.surface == surface || t.variants.iter().any(|v| v == surface)
}

#[test]
fn top_terms_contain_expected_vocabulary() {
    let r = extract_terms(&load(), &ExtractOptions::default());
    let top = &r.terms[..TOP_N.min(r.terms.len())];
    let listing: Vec<String> = top
        .iter()
        .map(|t| format!("{} ({}, {:.3})", t.surface, t.kind.as_str(), t.score))
        .collect();
    for expected in [
        "hanamaru-ledger",
        "HanamiPay",
        "PostgreSQL",
        "Kubernetes",
        "ONNX",
        "CoreML",
        "llama.cpp",
        "RAG",
        "Zero-Shot",
        "piper-plus",
        "GitHub Actions",
        "Claude Code",
        "受注管理",
        "与信枠",
        "需要予測",
        "OrderLedger",
        "CreditGate",
        "DemandForecaster",
        "tokio",
        "sqlx",
        "react",
        "cargo test",
        "npm run build",
        "uv run pytest",
    ] {
        assert!(
            top.iter().any(|t| matches(t, expected)),
            "{expected} not in top {TOP_N}: {listing:#?}"
        );
    }
}

#[test]
fn kinds_of_key_terms() {
    let r = extract_terms(&load(), &ExtractOptions::default());
    let kind = |s: &str| r.terms.iter().find(|t| matches(t, s)).map(|t| t.kind);
    assert_eq!(kind("hanamaru-ledger"), Some(TermKind::Project));
    assert_eq!(kind("tokio"), Some(TermKind::Library));
    assert_eq!(kind("OrderLedger"), Some(TermKind::Type));
    assert_eq!(kind("CreditGate"), Some(TermKind::Type));
    assert_eq!(kind("ONNX"), Some(TermKind::Abbreviation));
    assert_eq!(kind("受注管理"), Some(TermKind::BusinessTerm));
    assert_eq!(kind("cargo test"), Some(TermKind::Command));
    assert_eq!(
        kind("Hanako Sato"),
        Some(TermKind::Person),
        "explicit package.json author"
    );
}

#[test]
fn no_noise_anywhere() {
    let r = extract_terms(
        &load(),
        &ExtractOptions {
            min_score: 0.0,
            ..Default::default()
        },
    );
    let all: Vec<&str> = r
        .terms
        .iter()
        .flat_map(|t| {
            std::iter::once(t.surface.as_str()).chain(t.variants.iter().map(String::as_str))
        })
        .collect();
    for noise in [
        "tmp",
        "value",
        "data",
        "foo",
        "i",
        "self",
        "new",
        "Self",
        "types",
        "rejects_large_orders",
        "test_forecaster_smoke",
    ] {
        assert!(!all.contains(&noise), "noise term {noise}");
    }
    for fragment in [
        "123e4567",
        "d41d8cd9",
        "example.com",
        "sk-proj",
        "山田",
        "@",
        "https",
    ] {
        assert!(
            !all.iter().any(|s| s.contains(fragment)),
            "a term contains {fragment}"
        );
    }
    for t in &r.terms {
        for p in &t.provenance {
            assert!(p.path.as_deref().is_some_and(|p| !p.starts_with('/')));
        }
    }
}

#[test]
fn deterministic_across_runs_and_order() {
    let docs = load();
    let a = extract_terms(&docs, &ExtractOptions::default());
    let mut rev = docs.clone();
    rev.reverse();
    let b = extract_terms(&rev, &ExtractOptions::default());
    assert_eq!(a.terms, b.terms);
}
