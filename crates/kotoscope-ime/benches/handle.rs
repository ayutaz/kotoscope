//! `Composer::handle` latency. Target: p95 < 1 ms per key.
//!
//! Besides the criterion groups, `p95_report` measures every single `handle` call of
//! realistic sessions and prints the p95 / max (criterion reports means only).

use std::hint::black_box;
use std::time::{Duration, Instant};

use criterion::{criterion_group, criterion_main, Criterion};
use kotoscope_ime::{Composer, ComposerConfig, DictionaryEngine, MemorySource};
use kotoscope_protocol::{Key, KeyEvent, Modifiers};

fn dict() -> MemorySource {
    let mut s = MemorySource::new();
    // A few thousand entries so lookups are not trivially cheap.
    for i in 0..3000u32 {
        let reading: String = format!("{i:05}")
            .chars()
            .map(|d| {
                ['か', 'き', 'く', 'け', 'こ', 'さ', 'し', 'す', 'せ', 'そ']
                    [d as usize - '0' as usize]
            })
            .collect();
        s.insert(&reading, &format!("語{i}"));
        s.insert_ascii(&format!("word{i}"), &format!("Word{i}"));
    }
    s.insert("せってい", "設定")
        .insert("かいしゃ", "会社")
        .insert("てすと", "テスト")
        .insert_ascii("kubernetes", "Kubernetes")
        .insert_ascii("github", "GitHub");
    s
}

type C = Composer<DictionaryEngine<MemorySource>>;

fn key(k: Key) -> KeyEvent {
    KeyEvent {
        key: k,
        modifiers: Modifiers::default(),
    }
}

fn session(c: &mut C, text: &str, mut each: impl FnMut(&mut C, &KeyEvent)) {
    for ch in text.chars() {
        each(c, &key(Key::Char(ch)));
    }
    for k in [Key::Space, Key::Space, Key::Down, Key::Right, Key::Enter] {
        each(c, &key(k));
    }
}

const TEXTS: &[&str] = &[
    "kubernetesnosetteiwokaishanotesutodekakuninnsuru",
    "githubnoissuewotesutosuru",
    "kakikukekosashisuseso",
];

fn p95_report(live: bool) {
    let mut c = Composer::with_config(
        DictionaryEngine::new(dict()),
        ComposerConfig {
            live_conversion: live,
            ..ComposerConfig::default()
        },
    );
    let mut samples: Vec<Duration> = Vec::new();
    for _ in 0..200 {
        for t in TEXTS {
            session(&mut c, t, |c, ev| {
                let t0 = Instant::now();
                black_box(c.handle(ev));
                samples.push(t0.elapsed());
            });
        }
    }
    samples.sort_unstable();
    let p = |q: f64| samples[((samples.len() as f64 * q) as usize).min(samples.len() - 1)];
    eprintln!(
        "handle (live_conversion={live}): n={} p50={:?} p95={:?} p99={:?} max={:?}",
        samples.len(),
        p(0.50),
        p(0.95),
        p(0.99),
        samples[samples.len() - 1]
    );
}

/// Worst case: every key of a maximum-length (256 chars) composition with live conversion.
fn worst_case_report() {
    let mut c = Composer::with_config(
        DictionaryEngine::new(dict()),
        ComposerConfig {
            live_conversion: true,
            ..ComposerConfig::default()
        },
    );
    let mut samples: Vec<Duration> = Vec::new();
    for ch in "kakikukekosashisuseso".chars().cycle().take(600) {
        let t0 = Instant::now();
        black_box(c.handle(&key(Key::Char(ch))));
        samples.push(t0.elapsed());
    }
    let t0 = Instant::now();
    black_box(c.handle(&key(Key::Space)));
    let space = t0.elapsed();
    samples.sort_unstable();
    eprintln!(
        "handle worst case (256-char preedit, live): p95={:?} max={:?}, Space={:?}",
        samples[samples.len() * 95 / 100],
        samples[samples.len() - 1],
        space
    );
}

fn bench(cr: &mut Criterion) {
    p95_report(false);
    p95_report(true);
    worst_case_report();

    let mut g = cr.benchmark_group("handle");
    g.bench_function("type_char", |b| {
        let mut c = Composer::new(DictionaryEngine::new(dict()));
        b.iter(|| {
            c.handle(&key(Key::Char('k')));
            c.handle(&key(Key::Char('a')));
            if c.state().preedit().chars().count() > 40 {
                c.reset();
            }
        })
    });
    g.bench_function("convert_kubernetesnosettei", |b| {
        let mut c = Composer::new(DictionaryEngine::new(dict()));
        b.iter(|| {
            for ch in "kubernetesnosettei".chars() {
                c.handle(&key(Key::Char(ch)));
            }
            black_box(c.handle(&key(Key::Space)));
            c.reset();
        })
    });
    g.bench_function("session_live", |b| {
        let mut c = Composer::with_config(
            DictionaryEngine::new(dict()),
            ComposerConfig {
                live_conversion: true,
                ..ComposerConfig::default()
            },
        );
        b.iter(|| {
            session(&mut c, TEXTS[0], |c, ev| {
                black_box(c.handle(ev));
            })
        })
    });
    g.finish();
}

criterion_group!(benches, bench);
criterion_main!(benches);
