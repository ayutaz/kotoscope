mod common;

use common::*;
use kotoscope_core::ErrorCode;
use kotoscope_dictionary::FingerprintRecord;
use std::collections::BTreeMap;

fn fp(size: u64, ms: i64, c: char) -> FingerprintRecord {
    FingerprintRecord {
        size,
        modified_unix_ms: ms,
        sha256: c.to_string().repeat(64),
    }
}

#[test]
fn save_and_load_roundtrip() {
    let s = mem();
    let mut fps = BTreeMap::new();
    fps.insert("a.rs".to_string(), fp(1, 10, 'a'));
    fps.insert("dir/b.md".to_string(), fp(u64::from(u32::MAX) + 7, -5, 'b'));
    s.save_fingerprints(&pid("alpha"), &fps).unwrap();
    assert_eq!(s.load_fingerprints(&pid("alpha")).unwrap(), fps);
}

#[test]
fn save_replaces_previous_snapshot() {
    let s = mem();
    let mut fps = BTreeMap::new();
    fps.insert("a.rs".to_string(), fp(1, 10, 'a'));
    fps.insert("gone.rs".to_string(), fp(2, 20, 'c'));
    s.save_fingerprints(&pid("alpha"), &fps).unwrap();
    let mut next = BTreeMap::new();
    next.insert("a.rs".to_string(), fp(3, 30, 'd'));
    s.save_fingerprints(&pid("alpha"), &next).unwrap();
    assert_eq!(s.load_fingerprints(&pid("alpha")).unwrap(), next);
}

#[test]
fn fingerprints_are_per_project() {
    let s = mem();
    let mut fps = BTreeMap::new();
    fps.insert("a.rs".to_string(), fp(1, 10, 'a'));
    s.save_fingerprints(&pid("alpha"), &fps).unwrap();
    assert!(s.load_fingerprints(&pid("beta")).unwrap().is_empty());
}

#[test]
fn oversized_file_size_is_rejected() {
    let s = mem();
    let mut fps = BTreeMap::new();
    fps.insert("a.rs".to_string(), fp(u64::MAX, 10, 'a'));
    let err = s.save_fingerprints(&pid("alpha"), &fps).unwrap_err();
    assert_eq!(err.code, ErrorCode::InvalidInput);
    assert!(s.load_fingerprints(&pid("alpha")).unwrap().is_empty());
}
