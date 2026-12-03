//! Coarse performance guards. Precise numbers come from `cargo bench -p kotoscope-dictionary`.
mod common;

use common::*;
use kotoscope_core::Layer;
use std::time::{Duration, Instant};

/// Deterministic pseudo-random hiragana reading of 3..=8 chars.
fn reading(i: usize) -> String {
    const KANA: &[char] = &[
        'あ', 'い', 'う', 'え', 'お', 'か', 'き', 'く', 'け', 'こ', 'さ', 'し', 'す', 'せ', 'そ',
        'た', 'ち', 'つ', 'て', 'と', 'な', 'に', 'ぬ', 'ね', 'の', 'ら', 'り', 'る', 'れ', 'ろ',
    ];
    let mut x = (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    let len = 3 + (x % 6) as usize;
    (0..len)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            KANA[(x % KANA.len() as u64) as usize]
        })
        .collect()
}

#[test]
fn hundred_thousand_entries_generation_and_lookup() {
    let n = 100_000;
    let g = Layer::global();
    let entries: Vec<_> = (0..n)
        .map(|i| entry(&format!("Term{i}"), &[&reading(i)], g.clone()))
        .collect();
    let dir = tempfile::tempdir().unwrap();
    let s = kotoscope_dictionary::Store::open(&dir.path().join("d.sqlite")).unwrap();

    let t = Instant::now();
    let r = s.apply_generation(&g, &entries, "perf").unwrap();
    let gen = t.elapsed();
    assert_eq!(r.added, n);

    let t = Instant::now();
    let r = s.apply_generation(&g, &entries, "perf").unwrap();
    let regen = t.elapsed();
    assert_eq!(r.unchanged, n);

    let layers = [g];
    let probes: Vec<String> = (0..200)
        .map(|i| reading(i * 7).chars().take(2).collect())
        .collect();
    let t = Instant::now();
    for p in &probes {
        let hits = s.lookup_reading(p, &layers, true, 10).unwrap();
        assert!(!hits.is_empty());
    }
    let per_lookup = t.elapsed() / probes.len() as u32;

    // Debug builds are ~10x slower than release; the release targets
    // (gen within a few seconds, ~1ms lookups) are verified by the criterion bench.
    let (gen_limit, lookup_limit) = if cfg!(debug_assertions) {
        (Duration::from_secs(60), Duration::from_millis(20))
    } else {
        (Duration::from_secs(5), Duration::from_millis(3))
    };
    eprintln!("gen={gen:?} regen={regen:?} lookup={per_lookup:?}");
    assert!(gen < gen_limit, "generation took {gen:?}");
    assert!(regen < gen_limit, "regeneration took {regen:?}");
    assert!(per_lookup < lookup_limit, "lookup took {per_lookup:?}");
}
