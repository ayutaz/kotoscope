//! Dictionary updates must not block input: readers keep working during writes (WAL).
mod common;

use common::*;
use kotoscope_core::Layer;
use kotoscope_dictionary::Store;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

fn many(layer: &Layer, n: usize, tag: &str) -> Vec<kotoscope_core::DictEntry> {
    (0..n)
        .map(|i| entry(&format!("{tag}{i}"), &["たぐ"], layer.clone()))
        .collect()
}

#[test]
fn reader_is_not_blocked_by_an_open_write_transaction() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("dict.sqlite");
    let writer = Store::open(&path).unwrap();
    let g = Layer::global();
    writer
        .apply_generation(&g, &[entry("Rust", &["らすと"], g.clone())], "g")
        .unwrap();
    let reader = Store::open(&path).unwrap();

    // Hold the write lock from a third connection.
    let raw = rusqlite::Connection::open(&path).unwrap();
    raw.execute_batch("BEGIN IMMEDIATE; DELETE FROM readings;")
        .unwrap();

    let t = Instant::now();
    let got = reader
        .lookup_reading("らすと", std::slice::from_ref(&g), false, 10)
        .unwrap();
    assert!(
        t.elapsed() < Duration::from_millis(500),
        "reader waited on writer"
    );
    assert_eq!(
        surfaces(&got),
        ["Rust"],
        "reader sees the last committed state"
    );
    raw.execute_batch("ROLLBACK").unwrap();
}

#[test]
fn lookups_proceed_while_apply_generation_runs_on_another_store() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("dict.sqlite");
    let writer = Arc::new(Store::open(&path).unwrap());
    let reader = Store::open(&path).unwrap();
    let g = Layer::global();
    writer
        .apply_generation(&g, &[entry("Rust", &["らすと"], g.clone())], "g")
        .unwrap();

    let running = Arc::new(AtomicBool::new(true));
    let handle = {
        let writer = Arc::clone(&writer);
        let running = Arc::clone(&running);
        let g = g.clone();
        std::thread::spawn(move || {
            let mut big = many(&g, 30_000, "Gen");
            big.push(entry("Rust", &["らすと"], g.clone()));
            let r = writer.apply_generation(&g, &big, "g");
            running.store(false, Ordering::SeqCst);
            r
        })
    };

    let mut during = 0usize;
    let mut worst = Duration::ZERO;
    while running.load(Ordering::SeqCst) {
        let t = Instant::now();
        let got = reader
            .lookup_reading("らすと", std::slice::from_ref(&g), false, 10)
            .unwrap();
        worst = worst.max(t.elapsed());
        assert_eq!(surfaces(&got), ["Rust"]);
        during += 1;
    }
    let report = handle.join().unwrap().unwrap();
    assert_eq!(report.added, 30_000);
    assert!(during > 0, "no lookup ran during the generation");
    assert!(worst < Duration::from_millis(500), "worst lookup {worst:?}");
    assert_eq!(
        reader.lookup_reading("たぐ", &[g], false, 5).unwrap().len(),
        5
    );
}

#[test]
fn store_is_shareable_across_threads() {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<Store>();
}
