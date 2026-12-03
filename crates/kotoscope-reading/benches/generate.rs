//! Benchmarks: initialization and one `generate` call.

use criterion::{black_box, criterion_group, criterion_main, Criterion};
use kotoscope_reading::ReadingGenerator;

const SAMPLES: &[&str] = &[
    "PostgreSQL",
    "llama.cpp",
    "GitHub Actions",
    "XMLHttpRequest",
    "GPT-4o",
    "throttle",
    "omotenashi",
    "useStateHook",
    "ES2024",
    "クバネテス",
];

fn bench(c: &mut Criterion) {
    c.bench_function("new", |b| b.iter(|| black_box(ReadingGenerator::new())));
    let g = ReadingGenerator::new();
    // Warm up the lazily decompressed pronunciation dictionary.
    let _ = g.generate("warmup");
    c.bench_function("generate/mixed", |b| {
        let mut i = 0;
        b.iter(|| {
            i = (i + 1) % SAMPLES.len();
            black_box(g.generate(black_box(SAMPLES[i])))
        })
    });
}

criterion_group!(benches, bench);
criterion_main!(benches);
