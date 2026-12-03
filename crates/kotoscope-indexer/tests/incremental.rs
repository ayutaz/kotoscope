//! Incremental scans: fingerprint-based change and removal detection.

mod common;

use std::fs;
use std::time::{Duration, SystemTime};

use common::{fs_spec, write};
use kotoscope_indexer::{scan, scan_incremental, PATH_LIST_REL_PATH};
use sha2::{Digest, Sha256};

fn names(docs: &[kotoscope_core::Document]) -> Vec<&str> {
    let mut v: Vec<&str> = docs.iter().map(|d| d.rel_path.as_str()).collect();
    v.sort_unstable();
    v
}

#[test]
fn fingerprints_hash_the_raw_bytes() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "a.md", "hello\n");
    let r = scan(&fs_spec(dir.path())).unwrap();
    let fp = &r.fingerprints["a.md"];
    assert_eq!(fp.size, 6);
    assert_eq!(fp.sha256, format!("{:x}", Sha256::digest(b"hello\n")));
    assert!(fp.modified_unix_ms > 0);
}

#[test]
fn detects_added_modified_and_removed_files() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write(root, "keep.md", "keep\n");
    write(root, "edit.md", "before\n");
    write(root, "gone.md", "gone\n");
    let spec = fs_spec(root);
    let first = scan(&spec).unwrap();

    write(root, "edit.md", "after, longer\n");
    write(root, "new.md", "new\n");
    fs::remove_file(root.join("gone.md")).unwrap();

    let inc = scan_incremental(&spec, &first.fingerprints).unwrap();
    assert_eq!(
        names(&inc.changed),
        vec![PATH_LIST_REL_PATH, "edit.md", "new.md"]
    );
    assert_eq!(inc.removed, vec!["gone.md".to_string()]);
    // Unchanged files keep their fingerprint without being re-read.
    assert_eq!(
        inc.report.fingerprints["keep.md"],
        first.fingerprints["keep.md"]
    );
    assert!(!inc.report.documents.iter().any(|d| d.rel_path == "keep.md"));
    assert_eq!(inc.report.stats.files_indexed, 3);
    assert_eq!(
        inc.report.stats.bytes_read,
        ("after, longer\n".len() + "new\n".len()) as u64
    );
}

#[test]
fn touch_without_content_change_is_not_a_change() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write(root, "a.md", "same\n");
    let spec = fs_spec(root);
    let first = scan(&spec).unwrap();
    let f = fs::File::options()
        .write(true)
        .open(root.join("a.md"))
        .unwrap();
    f.set_modified(SystemTime::now() + Duration::from_secs(120))
        .unwrap();
    drop(f);

    let inc = scan_incremental(&spec, &first.fingerprints).unwrap();
    assert!(inc.changed.is_empty(), "{:?}", names(&inc.changed));
    assert!(inc.removed.is_empty());
    assert_ne!(
        inc.report.fingerprints["a.md"].modified_unix_ms,
        first.fingerprints["a.md"].modified_unix_ms
    );
}

#[test]
fn file_that_becomes_too_large_is_removed() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write(root, "a.txt", "small\n");
    let mut spec = fs_spec(root);
    spec.policy.max_file_bytes = 1024;
    let first = scan(&spec).unwrap();
    write(root, "a.txt", vec![b'x'; 2048]);
    let inc = scan_incremental(&spec, &first.fingerprints).unwrap();
    assert!(inc.removed.contains(&"a.txt".to_string()));
}

#[test]
fn incremental_with_empty_previous_equals_full_scan() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "a.md", "a\n");
    write(dir.path(), "b/c.rs", "fn c() {}\n");
    let spec = fs_spec(dir.path());
    let full = scan(&spec).unwrap();
    let inc = scan_incremental(&spec, &Default::default()).unwrap();
    assert_eq!(inc.changed, full.documents);
    assert_eq!(inc.report.fingerprints, full.fingerprints);
}
