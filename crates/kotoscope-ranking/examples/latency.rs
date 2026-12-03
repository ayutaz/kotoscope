//! Measures `CandidateIndex::lookup` latency on a synthetic 100k-entry dictionary and
//! prints p50 / p95 / p99 (overall and per typed-prefix length), plus build time.
//!
//! Run with: `cargo run --release -p kotoscope-ranking --example latency [entries]`

#[path = "../benches/support/synth.rs"]
mod synth;

use kotoscope_ranking::{CandidateIndex, MatchMode, RankingConfig};
use std::time::{Duration, Instant};

fn pct(sorted: &[Duration], p: f64) -> Duration {
    if sorted.is_empty() {
        return Duration::ZERO;
    }
    let i = ((sorted.len() as f64 - 1.0) * p).round() as usize;
    sorted[i]
}

fn report(label: &str, mut v: Vec<Duration>) {
    v.sort_unstable();
    println!(
        "{label:<14} n={:>6}  p50={:>8.1?}  p95={:>8.1?}  p99={:>8.1?}  max={:>8.1?}",
        v.len(),
        pct(&v, 0.50),
        pct(&v, 0.95),
        pct(&v, 0.99),
        v.last().copied().unwrap_or_default()
    );
}

fn main() {
    let n: usize = std::env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(100_000);
    let entries = synth::entries(n, 42);
    let history = synth::history(&entries, 5_000, 7);
    let workload = synth::keystrokes(&entries, 3_000, 99);

    let t = Instant::now();
    let idx = CandidateIndex::build(entries.clone());
    let build = t.elapsed();
    println!("entries={n} records={} build={build:.1?}", idx.len());

    let ctx = synth::context();
    let cfg = RankingConfig::default();
    // warm-up
    for (q, m) in workload.iter().take(500) {
        std::hint::black_box(idx.lookup(q, *m, &ctx, &history, &cfg, 10));
    }

    let mut all = Vec::with_capacity(workload.len());
    let mut by_len: Vec<Vec<Duration>> = vec![Vec::new(); 4];
    let mut exact = Vec::new();
    for (q, m) in &workload {
        let t = Instant::now();
        let got = idx.lookup(q, *m, &ctx, &history, &cfg, 10);
        let d = t.elapsed();
        std::hint::black_box(got);
        all.push(d);
        match m {
            MatchMode::Exact => exact.push(d),
            MatchMode::Prefix => by_len[q.chars().count().min(4) - 1].push(d),
        }
    }
    report("all", all);
    for (i, v) in by_len.into_iter().enumerate() {
        let label = if i == 3 {
            "prefix len>=4".to_string()
        } else {
            format!("prefix len={}", i + 1)
        };
        report(&label, v);
    }
    report("exact", exact);
}
