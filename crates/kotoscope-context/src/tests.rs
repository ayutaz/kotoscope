//! Tests of the public extraction API (aggregation, variants, filtering, ordering).

use super::*;
use kotoscope_core::{DocKind, TermKind};
use proptest::prelude::*;

fn doc(kind: DocKind, path: &str, text: &str) -> Document {
    Document {
        source_id: "proj".into(),
        rel_path: path.into(),
        kind,
        language: None,
        text: text.into(),
    }
}

fn md(path: &str, text: &str) -> Document {
    doc(DocKind::Markdown, path, text)
}

fn run(docs: &[Document]) -> Vec<Term> {
    extract_terms(
        docs,
        &ExtractOptions {
            min_score: 0.0,
            ..Default::default()
        },
    )
    .terms
}

fn term<'a>(terms: &'a [Term], surface: &str) -> Option<&'a Term> {
    terms.iter().find(|t| t.surface == surface)
}

fn sample() -> Vec<Document> {
    vec![
        md("README.md", "# Tsubame\n\nTsubame は PostgreSQL と Kubernetes で動く受注管理ツール。\n与信チェックは HanamiPay と連携する。\n"),
        md("docs/setup.md", "PostgreSQL の設定。postgresql は 16 以上。Kubernetes の manifest も。\n"),
        md("docs/ops.md", "kubernetes のクラスタで受注管理を運用。\n"),
        doc(DocKind::Code, "src/ledger.rs", "pub struct OrderLedger;\nfn tmp() { let value = 1; }\n"),
        doc(
            DocKind::Manifest,
            "Cargo.toml",
            "[package]\nname = \"tsubame\"\n\n[dependencies]\nserde = \"1\"\n",
        ),
    ]
}

#[test]
fn variants_are_merged_into_the_most_frequent_form() {
    let terms = run(&sample());
    let pg = term(&terms, "PostgreSQL").expect("PostgreSQL");
    assert_eq!(pg.variants, vec!["postgresql".to_string()]);
    assert!(term(&terms, "postgresql").is_none());
    assert_eq!(pg.frequency, 3);
    assert_eq!(pg.doc_frequency, 2);
    // Kubernetes (2x) wins over kubernetes (1x).
    let k = term(&terms, "Kubernetes").expect("Kubernetes");
    assert_eq!(k.variants, vec!["kubernetes".to_string()]);
}

#[test]
fn tie_prefers_the_more_formal_casing() {
    let terms = run(&[
        md("a.md", "hanamipay で決済。"),
        md("b.md", "HanamiPay で決済。"),
    ]);
    let t = term(&terms, "HanamiPay").expect("HanamiPay");
    assert_eq!(t.variants, vec!["hanamipay".to_string()]);
}

fn manifest(path: &str, deps: &[&str]) -> Document {
    let deps: Vec<String> = deps
        .iter()
        .map(|d| format!("\"{d}\": \"^1.0.0\""))
        .collect();
    doc(
        DocKind::Manifest,
        path,
        &format!(
            "{{\"name\": \"{}\", \"dependencies\": {{{}}}}}",
            path.replace(['/', '.'], "-"),
            deps.join(", ")
        ),
    )
}

#[test]
fn prose_spelling_is_preferred_over_package_spelling() {
    // The package name `svelte` is declared more often than "Svelte" is written in prose,
    // but people type the name the way they write it in sentences.
    let mut docs: Vec<Document> = (0..4)
        .map(|i| manifest(&format!("pkg{i}/package.json"), &["svelte"]))
        .collect();
    docs.push(md("a.md", "Svelte でコンポーネントを書く。\n"));
    docs.push(md("b.md", "Svelte の設定。\n"));
    let terms = run(&docs);
    let t = term(&terms, "Svelte").expect("Svelte is the main spelling");
    assert_eq!(
        t.kind,
        TermKind::Library,
        "kind still comes from the manifest"
    );
}

#[test]
fn frequent_second_spelling_becomes_its_own_term() {
    let mut docs: Vec<Document> = (0..4)
        .map(|i| manifest(&format!("pkg{i}/package.json"), &["svelte"]))
        .collect();
    for i in 0..3 {
        docs.push(md(
            &format!("doc{i}.md"),
            "Svelte でコンポーネントを書く。\n",
        ));
    }
    let terms = run(&docs);
    let main = term(&terms, "Svelte").expect("Svelte");
    let second = term(&terms, "svelte").expect("svelte is kept as a second spelling");
    assert!(main.score > second.score, "the main spelling ranks first");
    assert!(!main.variants.contains(&"svelte".to_string()));
    assert_eq!(second.kind, TermKind::Library);
    // Both spellings stay one term for counting purposes.
    assert_eq!(second.frequency, main.frequency);
}

#[test]
fn package_name_spelling_is_kept_even_when_rare() {
    // "React" is written in prose far more often than the package name `react` is declared,
    // but `react` is typed as is (imports, `npm install react`).
    let mut docs: Vec<Document> = (0..20)
        .map(|i| {
            md(
                &format!("doc{i}.md"),
                "React でコンポーネントを書く。React を使う。\n",
            )
        })
        .collect();
    docs.push(manifest("a/package.json", &["react"]));
    docs.push(manifest("b/package.json", &["react"]));
    let terms = run(&docs);
    assert!(term(&terms, "React").is_some());
    assert!(term(&terms, "react").is_some(), "package name spelling");
}

#[test]
fn max_terms_counts_a_term_once_with_its_second_spelling() {
    let mut docs: Vec<Document> = (0..4)
        .map(|i| manifest(&format!("pkg{i}/package.json"), &["svelte"]))
        .collect();
    for i in 0..3 {
        docs.push(md(
            &format!("doc{i}.md"),
            "Svelte で書く。Hanami を使う。\n",
        ));
    }
    let r = extract_terms(
        &docs,
        &ExtractOptions {
            max_terms: 1,
            min_score: 0.0,
            role: None,
        },
    );
    let surfaces: Vec<&str> = r.terms.iter().map(|t| t.surface.as_str()).collect();
    assert_eq!(surfaces, vec!["Svelte", "svelte"]);
}

#[test]
fn separator_variants_can_be_second_spellings() {
    let mut docs: Vec<Document> = (0..3)
        .map(|i| manifest(&format!("pkg{i}/package.json"), &["react-dom"]))
        .collect();
    for i in 0..3 {
        docs.push(md(&format!("doc{i}.md"), "React DOM で描画する。\n"));
    }
    let terms = run(&docs);
    assert!(term(&terms, "React DOM").is_some());
    assert!(term(&terms, "react-dom").is_some());
}

#[test]
fn documented_api_names_made_of_general_words_are_kept() {
    let terms = run(&[
        md("a.md", "`useState` で状態を持つ。\n"),
        md("b.md", "Call `useState()` at the top level.\n"),
        md("c.md", "`client:load` を付ける。\n"),
        md("d.md", "Use the `client:load` directive.\n"),
        md("e.md", "Read `import.meta.env` here.\n"),
        md("f.md", "`import.meta.env` で読む。\n"),
        doc(
            DocKind::Code,
            "src/a.ts",
            "export function getValue() {}\nexport function useState() {}\n",
        ),
        md("g.md", "`getValue` を呼ぶ。\n"),
    ]);
    for name in ["useState", "client:load", "import.meta.env"] {
        assert!(term(&terms, name).is_some(), "{name}");
    }
    // Defined, but written about in one document only: still a general identifier.
    assert!(term(&terms, "getValue").is_none());
}

#[test]
fn inline_commands_need_a_known_tool() {
    let terms = run(&[
        doc(DocKind::Manifest, "package.json", "{\"name\": \"astro\"}"),
        md("a.md", "`astro add react` で追加する。\n"),
        md("b.md", "`chmod plus` と `hello world` を書く。\n"),
        // An internal module is not a command-line tool.
        doc(
            DocKind::Manifest,
            "Cargo.toml",
            "[package]\nname = \"x-app\"\n[dependencies]\ninline = { path = \"../inline\" }\n",
        ),
        md("c.md", "`inline code` を書く。\n"),
    ]);
    let t = term(&terms, "astro add").expect("astro is a known tool of the corpus");
    assert_eq!(t.kind, TermKind::Command);
    assert!(term(&terms, "chmod plus").is_none());
    assert!(term(&terms, "hello world").is_none());
    assert!(term(&terms, "inline code").is_none());
}

#[test]
fn call_notation_is_a_spelling_of_the_function_name() {
    let mut docs: Vec<Document> = (0..3)
        .map(|i| {
            md(
                &format!("call{i}.md"),
                "`getCollection('blog')` で取得する。\n",
            )
        })
        .collect();
    for i in 0..2 {
        docs.push(md(
            &format!("prose{i}.md"),
            "You can use getCollection to query.\n",
        ));
    }
    docs.push(doc(
        DocKind::Code,
        "src/a.ts",
        "export function getCollection() {}\n",
    ));
    let terms = run(&docs);
    let name = term(&terms, "getCollection").expect("getCollection");
    let call = term(&terms, "getCollection()").expect("the call notation is kept");
    assert_eq!(name.frequency, call.frequency, "one term, two spellings");
    assert!(name.score > call.score);
}

#[test]
fn abbreviation_kind_requires_an_all_caps_surface() {
    let terms = run(&[
        md("a.md", "Hanami を使う。Hanami の設定。"),
        md("b.md", "HANAMI を使う。"),
    ]);
    let t = term(&terms, "Hanami").expect("Hanami");
    assert_eq!(t.kind, TermKind::TechTerm);
}

#[test]
fn kind_follows_the_chosen_spelling() {
    let terms = run(&[
        md("a.md", "Mozc の辞書形式。Mozc と比較。Python で書く。"),
        doc(DocKind::Code, "src/a.rs", "pub fn mozc() {}\n"),
        md("b.md", "```bash\npython -m venv .venv\n```\n"),
    ]);
    assert_eq!(
        term(&terms, "Mozc").map(|t| t.kind),
        Some(TermKind::TechTerm)
    );
    assert_eq!(
        term(&terms, "Python").map(|t| t.kind),
        Some(TermKind::TechTerm)
    );
}

#[test]
fn explicit_manifest_kinds_win_regardless_of_spelling() {
    let terms = run(&[
        md("a.md", "Serde でシリアライズ。Serde を使う。"),
        doc(
            DocKind::Manifest,
            "Cargo.toml",
            "[package]\nname = \"x-app\"\n[dependencies]\nserde = \"1\"\n",
        ),
    ]);
    assert_eq!(
        term(&terms, "Serde").map(|t| t.kind),
        Some(TermKind::Library)
    );
}

#[test]
fn test_files_do_not_leak_fixture_vocabulary() {
    let terms = run(&[doc(
        DocKind::Code,
        "tests/golden.rs",
        "fn golden_helper() { let s = \"HanamiPay と Tsubame\"; }\n",
    )]);
    assert!(term(&terms, "golden_helper").is_none());
    assert!(term(&terms, "HanamiPay").is_none());
}

#[test]
fn project_name_and_kinds() {
    let terms = run(&sample());
    // The README spelling wins over the manifest spelling; the kind comes from the manifest.
    let p = term(&terms, "Tsubame").expect("Tsubame");
    assert_eq!(p.kind, TermKind::Project);
    assert!(p.variants.contains(&"tsubame".to_string()));
    assert_eq!(
        term(&terms, "serde").map(|t| t.kind),
        Some(TermKind::Library)
    );
    assert_eq!(
        term(&terms, "OrderLedger").map(|t| t.kind),
        Some(TermKind::Type)
    );
    assert_eq!(
        term(&terms, "受注管理").map(|t| t.kind),
        Some(TermKind::BusinessTerm)
    );
    assert!(
        term(&terms, "tsubame").is_none(),
        "merged into the project term"
    );
}

#[test]
fn noise_is_excluded() {
    let terms = run(&sample());
    for noise in ["tmp", "value", "16", "manifest"] {
        assert!(term(&terms, noise).is_none(), "{noise}");
    }
}

#[test]
fn secrets_emails_urls_and_people_are_excluded() {
    let docs = vec![
        md(
            "README.md",
            "API キーは sk-proj-abcdefghijklmnopqrstuvwxyz0123 と AKIAIOSFODNN7EXAMPLE です。\n連絡は hanako@example.com、詳細は https://example.com/TsubameWiki を参照。\n山田さんが PostgreSQL を設定した。\n",
        ),
        doc(DocKind::Code, "src/a.py", "TOKEN = \"ghp_0123456789abcdefghijABCDEFGHIJklmnop\"\n"),
        doc(
            DocKind::Manifest,
            "package.json",
            r#"{"name":"tsubame-web","author":"Hanako Sato <hanako@example.com>"}"#,
        ),
    ];
    let terms = run(&docs);
    for t in &terms {
        for bad in ["sk-proj", "AKIA", "ghp_", "@", "example", "Wiki", "山田"] {
            assert!(!t.surface.contains(bad), "{} contains {bad}", t.surface);
        }
    }
    assert!(term(&terms, "PostgreSQL").is_some());
    assert_eq!(
        term(&terms, "Hanako Sato").map(|t| t.kind),
        Some(TermKind::Person)
    );
}

#[test]
fn reference_only_types_are_dropped() {
    let terms = run(&[doc(
        DocKind::Code,
        "src/a.rs",
        "fn run() { let x = ShipmentPlanner::default(); }\npub struct CourierRoute;\n",
    )]);
    assert!(term(&terms, "ShipmentPlanner").is_none());
    assert!(term(&terms, "CourierRoute").is_some());
}

#[test]
fn reference_does_not_override_prose_kind() {
    let terms = run(&[
        md("a.md", "GitHub で管理する。"),
        doc(DocKind::Code, "src/a.ts", "const c = new GitHub();\n"),
    ]);
    assert_eq!(
        term(&terms, "GitHub").map(|t| t.kind),
        Some(TermKind::TechTerm)
    );
}

#[test]
fn ordering_is_by_score_then_surface() {
    let terms = run(&sample());
    assert!(!terms.is_empty());
    for w in terms.windows(2) {
        let ok =
            w[0].score > w[1].score || (w[0].score == w[1].score && w[0].surface < w[1].surface);
        assert!(
            ok,
            "{} {} / {} {}",
            w[0].surface, w[0].score, w[1].surface, w[1].score
        );
    }
    for t in &terms {
        assert!((0.0..=1.0).contains(&t.score));
    }
}

#[test]
fn japanese_context_terms_rank_high() {
    let terms = run(&sample());
    let rank = |s: &str| terms.iter().position(|t| t.surface == s).expect(s);
    assert!(rank("PostgreSQL") < rank("OrderLedger"));
    assert!(rank("Kubernetes") < rank("OrderLedger"));
}

#[test]
fn provenance_is_bounded_and_relative() {
    let docs: Vec<Document> = (0..12)
        .map(|i| md(&format!("docs/{i:02}.md"), "HanamiPay と連携。\n"))
        .collect();
    let terms = run(&docs);
    let t = term(&terms, "HanamiPay").expect("HanamiPay");
    assert_eq!(t.doc_frequency, 12);
    assert!(!t.provenance.is_empty() && t.provenance.len() <= 5);
    let p = &t.provenance[0];
    assert_eq!(p.source_id, "proj");
    assert_eq!(p.path.as_deref(), Some("docs/00.md"));
    assert_eq!(p.line, Some(1));
    assert_eq!(p.extractor, "markdown");
}

#[test]
fn options_limit_output() {
    let all = run(&sample());
    assert!(all.len() > 3);
    let top = extract_terms(
        &sample(),
        &ExtractOptions {
            max_terms: 3,
            min_score: 0.0,
            role: None,
        },
    );
    assert_eq!(top.terms.len(), 3);
    assert_eq!(top.terms[..], all[..3]);
    let cut = all[2].score;
    let high = extract_terms(
        &sample(),
        &ExtractOptions {
            min_score: cut,
            ..Default::default()
        },
    );
    assert!(high.terms.iter().all(|t| t.score >= cut));
    assert!(high.terms.len() >= 3);
}

#[test]
fn role_changes_ranking() {
    let docs = vec![
        doc(DocKind::Csv, "products.csv", "商品名\nShipNavi\n"),
        doc(DocKind::Code, "src/a.rs", "pub struct ShipLedger;\n"),
    ];
    let s = |role, surface: &str| {
        let r = extract_terms(
            &docs,
            &ExtractOptions {
                min_score: 0.0,
                role,
                ..Default::default()
            },
        );
        term(&r.terms, surface).expect(surface).score
    };
    let gap_m = s(Some(Role::Marketing), "ShipNavi") - s(Some(Role::Marketing), "ShipLedger");
    let gap_e = s(Some(Role::Engineer), "ShipNavi") - s(Some(Role::Engineer), "ShipLedger");
    assert!(gap_m > gap_e);
}

#[test]
fn stats_and_warnings() {
    let mut docs = sample();
    docs.push(doc(DocKind::Manifest, "web/package.json", "{ broken"));
    let r = extract_terms(&docs, &ExtractOptions::default());
    assert_eq!(r.stats.documents, 6);
    assert!(r.stats.raw_candidates >= r.stats.after_filter);
    assert!(r.stats.after_filter >= r.terms.len());
    assert_eq!(r.stats.warnings.len(), 1);
    assert!(r.stats.warnings[0].contains("web/package.json"));
}

#[test]
fn empty_input() {
    let r = extract_terms(&[], &ExtractOptions::default());
    assert!(r.terms.is_empty());
    assert_eq!(r.stats.documents, 0);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]
    #[test]
    fn shuffling_documents_does_not_change_the_result(
        perm in Just((0..5usize).collect::<Vec<_>>()).prop_shuffle()
    ) {
        let docs = sample();
        let shuffled: Vec<Document> = perm.iter().map(|&i| docs[i].clone()).collect();
        prop_assert_eq!(run(&shuffled), run(&docs));
    }
}

#[test]
fn parallel_extraction_equals_sequential() {
    let mut docs = Vec::new();
    for i in 0..64 {
        docs.extend(sample().into_iter().map(|mut d| {
            d.rel_path = format!("{i}/{}", d.rel_path);
            d
        }));
    }
    docs.push(doc(DocKind::Manifest, "bad/package.json", "{"));
    docs.push(doc(DocKind::Manifest, "bad2/package.json", "["));
    let opts = ExtractOptions {
        min_score: 0.0,
        ..Default::default()
    };
    let one = extract_with_threads(&docs, &opts, 1);
    let four = extract_with_threads(&docs, &opts, 4);
    assert_eq!(one.terms, four.terms);
    assert_eq!(one.stats.warnings, four.stats.warnings);
    assert_eq!(one.stats.raw_candidates, four.stats.raw_candidates);
    assert_eq!(one.stats.after_filter, four.stats.after_filter);
}
