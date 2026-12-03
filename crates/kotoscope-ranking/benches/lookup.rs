//! Criterion benchmarks for the IME hot path on a synthetic 100k-entry dictionary.

#[path = "support/synth.rs"]
mod synth;

use criterion::{black_box, criterion_group, criterion_main, Criterion};
use kotoscope_ranking::{CandidateIndex, MatchMode, RankingConfig};

fn bench(c: &mut Criterion) {
    let entries = synth::entries(100_000, 42);
    let history = synth::history(&entries, 5_000, 7);
    let ctx = synth::context();
    let cfg = RankingConfig::default();
    let idx = CandidateIndex::build(entries.clone());
    let workload = synth::keystrokes(&entries, 200, 99);
    let first = entries[0].readings[0].kana.clone();
    let one_char: String = first.chars().take(1).collect();

    c.bench_function("lookup/keystroke_workload", |b| {
        let mut i = 0;
        b.iter(|| {
            let (q, m) = &workload[i % workload.len()];
            i += 1;
            black_box(idx.lookup(q, *m, &ctx, &history, &cfg, 10))
        })
    });
    c.bench_function("lookup/prefix_1char", |b| {
        b.iter(|| black_box(idx.lookup(&one_char, MatchMode::Prefix, &ctx, &history, &cfg, 10)))
    });
    c.bench_function("lookup/exact", |b| {
        b.iter(|| black_box(idx.lookup(&first, MatchMode::Exact, &ctx, &history, &cfg, 10)))
    });
    let mut g = c.benchmark_group("build");
    g.sample_size(10);
    g.bench_function("build/100k", |b| {
        b.iter(|| black_box(CandidateIndex::build(entries.clone())))
    });
    g.finish();
}

criterion_group!(benches, bench);
criterion_main!(benches);
