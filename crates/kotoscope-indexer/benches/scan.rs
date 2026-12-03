//! Benchmark: full scan of a generated source tree.

use std::fs;
use std::path::Path;

use criterion::{criterion_group, criterion_main, Criterion};
use kotoscope_indexer::{scan, GitOptions, SourceSpec};

const DIRS: usize = 100;
const FILES_PER_DIR: usize = 100;

fn generate_tree(root: &Path) -> std::io::Result<()> {
    for d in 0..DIRS {
        let dir = root.join(format!("module_{d:03}"));
        fs::create_dir_all(&dir)?;
        for f in 0..FILES_PER_DIR {
            let body = format!(
                "// UserProfileService{d}_{f}\npub fn handle_request_{f}() -> &'static str {{ \"KotoScope\" }}\n"
            );
            fs::write(dir.join(format!("file_{f:03}.rs")), body)?;
        }
    }
    Ok(())
}

fn bench_scan(c: &mut Criterion) {
    let dir = match tempfile::tempdir() {
        Ok(d) => d,
        Err(e) => panic!("tempdir: {e}"),
    };
    if let Err(e) = generate_tree(dir.path()) {
        panic!("generate tree: {e}");
    }
    let mut spec = SourceSpec::new("bench", dir.path());
    spec.git = GitOptions {
        include_history: false,
        max_commits: 0,
        include_working_diff: false,
    };
    let mut group = c.benchmark_group("scan");
    group.sample_size(10);
    group.bench_function("generated_10k_files", |b| {
        b.iter(|| match scan(&spec) {
            Ok(report) => report.stats.files_indexed,
            Err(e) => panic!("scan failed: {e}"),
        })
    });
    group.finish();
}

criterion_group!(benches, bench_scan);
criterion_main!(benches);
