//! Shared helpers for integration tests. Fixtures are generated inside temp dirs.
#![allow(dead_code)]

use std::fs;
use std::path::Path;
use std::process::Command;

use kotoscope_core::Document;
use kotoscope_indexer::{GitOptions, ScanReport, SkipReason, SourceSpec};

/// A spec with git disabled (for pure file-system tests).
pub fn fs_spec(root: &Path) -> SourceSpec {
    let mut spec = SourceSpec::new("proj", root);
    spec.git = GitOptions {
        include_history: false,
        max_commits: 0,
        include_working_diff: false,
    };
    spec
}

pub fn write(root: &Path, rel: &str, contents: impl AsRef<[u8]>) {
    let p = root.join(rel);
    if let Some(parent) = p.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(p, contents).unwrap();
}

pub fn doc<'a>(r: &'a ScanReport, rel: &str) -> Option<&'a Document> {
    r.documents.iter().find(|d| d.rel_path == rel)
}

pub fn skip<'a>(r: &'a ScanReport, rel: &str) -> Option<&'a SkipReason> {
    r.skipped
        .iter()
        .find(|s| s.rel_path == rel)
        .map(|s| &s.reason)
}

/// `true` if `needle` appears in any document text or rel_path.
pub fn leaked(r: &ScanReport, needle: &str) -> bool {
    r.documents
        .iter()
        .any(|d| d.text.contains(needle) || d.rel_path.contains(needle))
}

/// Run git in `dir` with a throwaway identity; panics on failure.
pub fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args([
            "-c",
            "user.name=KotoScope Test",
            "-c",
            "user.email=test@example.invalid",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "init.defaultBranch=main",
        ])
        .args(args)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .expect("git must be installed to run these tests");
    assert!(
        out.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}
