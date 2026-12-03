//! Store benchmarks: 100k-entry generation and prefix lookups.
//!
//! Run with `cargo bench -p kotoscope-dictionary`.

use criterion::{criterion_group, criterion_main, BatchSize, Criterion};
use kotoscope_core::{DictEntry, Layer, Reading, ReadingSource, TermKind};
use kotoscope_dictionary::Store;
use std::time::Duration;

const N: usize = 100_000;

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

fn entries(layer: &Layer) -> Vec<DictEntry> {
    (0..N)
        .map(|i| {
            let r = Reading::new(&reading(i), ReadingSource::Rule, 0.7).expect("valid reading");
            DictEntry::new(
                &format!("Term{i}"),
                vec![r],
                TermKind::TechTerm,
                layer.clone(),
            )
            .expect("valid entry")
        })
        .collect()
}

fn bench(c: &mut Criterion) {
    let layer = Layer::global();
    let input = entries(&layer);

    let mut g = c.benchmark_group("apply_generation_100k");
    g.sample_size(10).measurement_time(Duration::from_secs(20));
    g.bench_function("fresh", |b| {
        b.iter_batched(
            || {
                let dir = tempfile::tempdir().expect("tempdir");
                let store = Store::open(&dir.path().join("d.sqlite")).expect("open");
                (dir, store)
            },
            |(_dir, store)| {
                store
                    .apply_generation(&layer, &input, "bench")
                    .expect("apply")
            },
            BatchSize::PerIteration,
        )
    });
    let dir = tempfile::tempdir().expect("tempdir");
    let store = Store::open(&dir.path().join("d.sqlite")).expect("open");
    store
        .apply_generation(&layer, &input, "bench")
        .expect("apply");
    g.bench_function("unchanged", |b| {
        b.iter(|| {
            store
                .apply_generation(&layer, &input, "bench")
                .expect("apply")
        })
    });
    g.finish();

    let layers = [Layer::global(), Layer::user(), Layer::project("bench")];
    let probes: Vec<String> = (0..256)
        .map(|i| reading(i * 31).chars().take(2).collect())
        .collect();
    let mut i = 0;
    c.bench_function("lookup_reading_prefix_100k", |b| {
        b.iter(|| {
            i = (i + 1) % probes.len();
            store
                .lookup_reading(&probes[i], &layers, true, 20)
                .expect("lookup")
        })
    });
    c.bench_function("lookup_reading_exact_100k", |b| {
        b.iter(|| {
            i = (i + 1) % probes.len();
            store
                .lookup_reading(&reading(i * 31), &layers, false, 20)
                .expect("lookup")
        })
    });
}

criterion_group!(benches, bench);
criterion_main!(benches);
