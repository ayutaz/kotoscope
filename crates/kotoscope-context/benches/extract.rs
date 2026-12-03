//! Throughput of `extract_terms` on a synthetic 10,000-document project
//! (Markdown in Japanese, Rust / Python / TypeScript code, commit messages, manifests).

use criterion::{criterion_group, criterion_main, Criterion};
use kotoscope_context::{extract_terms, ExtractOptions};
use kotoscope_core::{DocKind, Document};
use std::hint::black_box;

const N_DOCS: usize = 10_000;

/// Small deterministic generator (no external RNG dependency).
struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 33) as usize
    }
    fn pick<'a>(&mut self, xs: &[&'a str]) -> &'a str {
        xs[self.next() % xs.len()]
    }
}

const TECH: &[&str] = &[
    "PostgreSQL",
    "Kubernetes",
    "ONNX",
    "llama.cpp",
    "piper-plus",
    "GitHub Actions",
    "RAG",
    "Zero-Shot",
    "CoreML",
    "Redis",
    "Terraform",
    "HanamiPay",
    "Tsubame",
    "gRPC",
    "WebGPU",
];
const JA: &[&str] = &[
    "受注管理",
    "与信枠",
    "需要予測",
    "在庫引当",
    "出荷指示",
    "請求書発行",
    "コンテキストエンジン",
    "ダッシュボード",
    "テナント分離",
    "監査ログ",
];
const TYPES: &[&str] = &[
    "Order", "Ledger", "Credit", "Invoice", "Shipment", "Forecast", "Tenant", "Audit", "Route",
];

fn synth_docs() -> Vec<Document> {
    let mut r = Lcg(42);
    let mut docs = Vec::with_capacity(N_DOCS);
    for i in 0..N_DOCS {
        let (kind, path, text) = match i % 5 {
            0 => {
                let mut t = format!("# {} の設計\n\n", r.pick(JA));
                for _ in 0..20 {
                    t.push_str(&format!(
                        "{} と {} を使って{}を改善する。詳細は `{}{}` を参照。\n",
                        r.pick(TECH),
                        r.pick(TECH),
                        r.pick(JA),
                        r.pick(TYPES),
                        r.pick(TYPES)
                    ));
                }
                t.push_str("```bash\ncargo test\nnpm run build\n```\n");
                (DocKind::Markdown, format!("docs/{i}.md"), t)
            }
            1 => {
                let mut t = String::from("//! 受注管理モジュール。\n");
                for k in 0..30 {
                    let ty = format!("{}{}", r.pick(TYPES), r.pick(TYPES));
                    t.push_str(&format!(
                        "/// {} のための型。{} に保存する。\npub struct {ty}{k} {{ value: u64 }}\nimpl {ty}{k} {{\n    pub fn handle_{}(&self) {{ let tmp = 0; }}\n}}\n",
                        r.pick(JA),
                        r.pick(TECH),
                        r.pick(TYPES).to_lowercase()
                    ));
                }
                (DocKind::Code, format!("src/m{i}.rs"), t)
            }
            2 => {
                let mut t = String::new();
                for _ in 0..30 {
                    t.push_str(&format!(
                        "class {}{}:\n    \"\"\"{}を行う。\"\"\"\n    def run(self):\n        return \"{} 経由\"\n",
                        r.pick(TYPES),
                        r.pick(TYPES),
                        r.pick(JA),
                        r.pick(TECH)
                    ));
                }
                (DocKind::Code, format!("py/m{i}.py"), t)
            }
            3 => (
                DocKind::GitCommit,
                format!("git:{i:07x}"),
                format!(
                    "feat: {} の {} 連携を追加\n\n{} を更新。\n",
                    r.pick(JA),
                    r.pick(TECH),
                    r.pick(TECH)
                ),
            ),
            _ => {
                let mut t = String::new();
                for _ in 0..20 {
                    t.push_str(&format!(
                        "export function use{}{}() {{}}\nexport interface {}Props {{}}\n// {} を呼ぶ\n",
                        r.pick(TYPES),
                        r.pick(TYPES),
                        r.pick(TYPES),
                        r.pick(TECH)
                    ));
                }
                (DocKind::Code, format!("web/c{i}.ts"), t)
            }
        };
        docs.push(Document {
            source_id: "bench".into(),
            rel_path: path,
            kind,
            language: None,
            text,
        });
    }
    docs.push(Document {
        source_id: "bench".into(),
        rel_path: "Cargo.toml".into(),
        kind: DocKind::Manifest,
        language: Some("cargo".into()),
        text: "[package]\nname = \"tsubame\"\n[dependencies]\ntokio = \"1\"\nserde = \"1\"\n"
            .into(),
    });
    docs
}

fn bench_extract(c: &mut Criterion) {
    let docs = synth_docs();
    let opts = ExtractOptions::default();
    let mut g = c.benchmark_group("extract_terms");
    g.sample_size(10);
    g.bench_function("synthetic_10k_docs", |b| {
        b.iter(|| extract_terms(black_box(&docs), black_box(&opts)))
    });
    g.finish();
}

criterion_group!(benches, bench_extract);
criterion_main!(benches);
