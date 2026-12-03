mod common;

use common::*;
use kotoscope_core::{ErrorCode, Layer};
use kotoscope_dictionary::{Store, SCHEMA_VERSION};

#[test]
fn open_creates_database_in_wal_mode_with_latest_schema() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("nested").join("dict.sqlite");
    let store = Store::open(&path).unwrap();
    assert!(path.exists());
    drop(store);

    let raw = rusqlite::Connection::open(&path).unwrap();
    let mode: String = raw
        .query_row("PRAGMA journal_mode", [], |r| r.get(0))
        .unwrap();
    assert_eq!(mode.to_lowercase(), "wal");
    let v: i64 = raw
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap();
    assert_eq!(v, i64::from(SCHEMA_VERSION));
}

#[test]
fn reopen_keeps_data_and_does_not_rerun_migrations() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("dict.sqlite");
    {
        let s = Store::open(&path).unwrap();
        s.apply_generation(
            &Layer::global(),
            &[entry("Rust", &["らすと"], Layer::global())],
            "t",
        )
        .unwrap();
    }
    let s = Store::open(&path).unwrap();
    assert_eq!(surfaces(&s.entries(&Layer::global()).unwrap()), ["Rust"]);
    assert_eq!(s.layer_version(&Layer::global()).unwrap(), 1);
}

#[test]
fn open_rejects_database_from_newer_version() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("dict.sqlite");
    drop(Store::open(&path).unwrap());
    let raw = rusqlite::Connection::open(&path).unwrap();
    raw.execute_batch("PRAGMA user_version = 9999").unwrap();
    drop(raw);
    let err = Store::open(&path).err().unwrap();
    assert_eq!(err.code, ErrorCode::Unsupported);
}

#[test]
fn open_rejects_non_database_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("garbage.sqlite");
    std::fs::write(&path, vec![0x42u8; 8192]).unwrap();
    let err = Store::open(&path).err().unwrap();
    assert_eq!(err.code, ErrorCode::Storage);
    assert!(std::error::Error::source(&err).is_some());
}

#[cfg(unix)]
#[test]
fn database_files_are_private_to_the_user() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("dict.sqlite");
    let s = Store::open(&path).unwrap();
    s.apply_generation(
        &Layer::global(),
        &[entry("Rust", &["らすと"], Layer::global())],
        "t",
    )
    .unwrap();
    let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600);
    let wal = dir.path().join("dict.sqlite-wal");
    if wal.exists() {
        let mode = std::fs::metadata(&wal).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode & 0o077, 0, "wal must not be group/world accessible");
    }
}

#[cfg(unix)]
#[test]
fn open_tightens_permissions_of_existing_database() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("dict.sqlite");
    drop(Store::open(&path).unwrap());
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
    drop(Store::open(&path).unwrap());
    let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600);
}

#[test]
fn in_memory_store_is_usable() {
    let s = mem();
    assert!(s.list_layers().unwrap().is_empty());
    assert!(s.list_projects().unwrap().is_empty());
}

#[test]
fn debug_output_does_not_dump_contents() {
    let s = mem();
    assert!(format!("{s:?}").starts_with("Store"));
}
