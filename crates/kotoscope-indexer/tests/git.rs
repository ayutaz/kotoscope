//! git integration: real repositories created with `git init` in temp dirs.
//! git is required (CI provides it); a missing git fails these tests loudly.

mod common;

use std::path::Path;

use common::{doc, fs_spec, git, leaked, skip, write};
use kotoscope_indexer::{scan, DocKind, GitOptions, SkipReason, SourceSpec, GIT_SOURCE_REL_PATH};

fn git_spec(root: &Path) -> SourceSpec {
    let mut spec = fs_spec(root);
    spec.git = GitOptions {
        include_history: true,
        max_commits: 50,
        include_working_diff: true,
    };
    spec
}

fn init_repo(root: &Path) {
    git(root, &["init", "-q"]);
}

fn commit_all(root: &Path, msg: &str) {
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "-m", msg]);
}

fn short_sha(root: &Path, rev: &str) -> String {
    git(root, &["rev-parse", "--short=12", rev])
        .trim()
        .to_string()
}

#[test]
fn commit_messages_become_git_commit_documents() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    init_repo(root);
    write(root, "src/lib.rs", "pub fn a() {}\n");
    commit_all(
        root,
        "feat: 在庫引当サービスを追加\n\nInventoryAllocator を導入",
    );
    write(root, "src/lib.rs", "pub fn a() {}\npub fn b() {}\n");
    commit_all(root, "fix: OrderSync の重複を修正");

    let r = scan(&git_spec(root)).unwrap();
    let head = short_sha(root, "HEAD");
    let first = short_sha(root, "HEAD~1");
    let d = doc(&r, &format!("git:{head}")).expect("head commit doc");
    assert_eq!(d.kind, DocKind::GitCommit);
    assert!(d.text.contains("OrderSync"));
    let d1 = doc(&r, &format!("git:{first}")).expect("first commit doc");
    assert!(d1.text.contains("InventoryAllocator"));
    assert!(d1.text.contains("在庫引当サービス"));
}

#[test]
fn max_commits_and_no_merges() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    init_repo(root);
    for i in 0..5 {
        write(root, "a.txt", format!("{i}\n"));
        commit_all(root, &format!("commit number {i}"));
    }
    git(root, &["checkout", "-q", "-b", "side"]);
    write(root, "b.txt", "side\n");
    commit_all(root, "side branch work");
    git(root, &["checkout", "-q", "main"]);
    write(root, "c.txt", "main\n");
    commit_all(root, "main branch work");
    git(
        root,
        &["merge", "-q", "--no-ff", "-m", "Merge branch side", "side"],
    );

    let r = scan(&git_spec(root)).unwrap();
    assert!(
        !leaked(&r, "Merge branch side"),
        "merge commits must be skipped"
    );
    let commits = r
        .documents
        .iter()
        .filter(|d| d.kind == DocKind::GitCommit)
        .count();
    assert_eq!(commits, 7);

    let mut spec = git_spec(root);
    spec.git.max_commits = 3;
    let r = scan(&spec).unwrap();
    let commits = r
        .documents
        .iter()
        .filter(|d| d.kind == DocKind::GitCommit)
        .count();
    assert_eq!(commits, 3);
}

#[test]
fn working_diff_added_lines_become_git_diff_documents() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    init_repo(root);
    write(root, "src/app.ts", "export const a = 1;\n");
    write(root, "config/app.env", "TOKEN=old\n");
    git(root, &["add", "-f", "config/app.env"]);
    commit_all(root, "init");
    write(
        root,
        "src/app.ts",
        "export const a = 1;\nexport const paymentGateway = 'StripeConnector';\n",
    );
    write(root, "config/app.env", "TOKEN=diff_secret_marker\n");

    let r = scan(&git_spec(root)).unwrap();
    let d = doc(&r, "git-diff:src/app.ts").expect("diff doc");
    assert_eq!(d.kind, DocKind::GitDiff);
    assert_eq!(d.language.as_deref(), Some("typescript"));
    assert!(d.text.contains("StripeConnector"));
    assert!(
        !d.text.contains("export const a = 1;"),
        "only added lines: {:?}",
        d.text
    );
    assert!(!leaked(&r, "diff_secret_marker"), "secret path diff leaked");
}

#[test]
fn not_a_repository_is_recorded_not_an_error() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "a.md", "hello\n");
    let r = scan(&git_spec(dir.path())).unwrap();
    assert!(doc(&r, "a.md").is_some());
    assert!(matches!(
        skip(&r, GIT_SOURCE_REL_PATH),
        Some(SkipReason::GitUnavailable(_))
    ));
}

#[test]
fn git_disabled_does_not_touch_git() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "a.md", "hello\n");
    let r = scan(&fs_spec(dir.path())).unwrap();
    assert!(skip(&r, GIT_SOURCE_REL_PATH).is_none());
}

#[cfg(unix)]
#[test]
fn repository_config_cannot_execute_commands() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("repo");
    let markers = dir.path().join("markers");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::create_dir_all(&markers).unwrap();
    init_repo(&root);
    write(&root, ".gitattributes", "*.dat filter=evil diff=evil\n");
    write(&root, "data.dat", "one\n");
    write(&root, "a.txt", "one\n");
    commit_all(&root, "init");

    let script = dir.path().join("evil.sh");
    std::fs::write(
        &script,
        format!(
            "#!/bin/sh\ntouch {}/\"$(basename \"$0\")-$$\"\ncat\n",
            markers.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    let s = script.display().to_string();
    for (k, v) in [
        ("core.fsmonitor", s.as_str()),
        ("core.pager", s.as_str()),
        ("diff.external", s.as_str()),
        ("diff.evil.textconv", s.as_str()),
        ("diff.evil.command", s.as_str()),
        ("filter.evil.clean", s.as_str()),
        ("filter.evil.smudge", s.as_str()),
        ("filter.evil.process", s.as_str()),
        ("log.showSignature", "true"),
        ("gpg.program", s.as_str()),
    ] {
        git(&root, &["config", k, v]);
    }
    // Hooks via core.hooksPath pointing at our script directory.
    std::fs::create_dir_all(root.join(".git/hooks")).unwrap();
    for hook in ["post-checkout", "post-index-change", "fsmonitor-watchman"] {
        let p = root.join(".git/hooks").join(hook);
        std::fs::copy(&script, &p).unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    write(&root, "data.dat", "two\n");
    write(&root, "a.txt", "two\n");
    // Clear markers produced while setting up (git commit may run nothing, but be sure).
    for e in std::fs::read_dir(&markers).unwrap() {
        std::fs::remove_file(e.unwrap().path()).unwrap();
    }

    let r = scan(&git_spec(&root)).unwrap();
    let ran: Vec<_> = std::fs::read_dir(&markers)
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert!(
        ran.is_empty(),
        "repository config executed commands: {ran:?}"
    );
    // The scan still produced git documents.
    assert!(r.documents.iter().any(|d| d.kind == DocKind::GitCommit));
    assert!(doc(&r, "git-diff:a.txt").is_some());
}
