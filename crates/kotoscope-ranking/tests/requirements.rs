//! Requirement tests for kotoscope-ranking.
//!
//! R1  layer_visible: global/user/temporary always; project/app/role/document only when the
//!     scope matches the context; team never (no team in context).
//! R2  information separation: with ctx.project = A, entries of project B never appear.
//! R3  fallback: unknown app / no project -> only global/user/role(matching)/temporary.
//! R4  build drops disabled entries.
//! R5  same (surface, reading) in several layers is kept and merged at lookup into the
//!     highest-scoring visible one; the same surface appears at most once per result.
//! R6  scoring signals: layer priority (configurable), weight, confidence, reading rank,
//!     learning count (log scale), exact > prefix, role/kind affinity.
//! R7  deterministic: ties broken by surface ascending; input order irrelevant.
//! R8  limit respected; empty query / limit 0 -> empty.
//! R9  InMemoryHistory records, and record_if_allowed refuses non-Normal sensitivity.
//! R10 SharedIndex swap never blocks / panics concurrent readers.

mod common;

use common::*;
use kotoscope_core::{ActiveContext, InputSensitivity, Layer, LayerKind, Role, TermKind};
use kotoscope_ranking::*;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

fn lookup(idx: &CandidateIndex, q: &str, mode: MatchMode, ctx: &ActiveContext) -> Vec<Candidate> {
    idx.lookup(q, mode, ctx, &NoHistory, &RankingConfig::default(), 50)
}

// ---------- R1 ----------

#[test]
fn r1_unscoped_layers_always_visible() {
    let empty = ActiveContext::default();
    for l in [Layer::global(), Layer::user(), Layer::temporary()] {
        assert!(layer_visible(&l, &empty), "{l}");
        assert!(layer_visible(&l, &ctx_project("a")), "{l}");
    }
}

#[test]
fn r1_scoped_layers_visible_only_on_match() {
    let ctx = ctx_full(
        Some("alpha"),
        Some("com.microsoft.VSCode"),
        Some(Role::Engineer),
    );
    assert!(layer_visible(&Layer::project("alpha"), &ctx));
    assert!(!layer_visible(&Layer::project("beta"), &ctx));
    assert!(layer_visible(&Layer::app("com.microsoft.VSCode"), &ctx));
    assert!(!layer_visible(&Layer::app("com.apple.Safari"), &ctx));
    assert!(layer_visible(&Layer::role("engineer"), &ctx));
    assert!(layer_visible(&Layer::role("Engineer"), &ctx));
    assert!(!layer_visible(&Layer::role("marketing"), &ctx));
    assert!(!layer_visible(&Layer::role("unknown"), &ctx));
    assert!(!layer_visible(&Layer::team("t"), &ctx));
    assert!(!layer_visible(&Layer::document("d"), &ctx));

    let empty = ActiveContext::default();
    assert!(!layer_visible(&Layer::project("alpha"), &empty));
    assert!(!layer_visible(&Layer::app("com.microsoft.VSCode"), &empty));
    assert!(!layer_visible(&Layer::role("engineer"), &empty));
}

#[test]
fn r1_document_layer_matches_document_id() {
    let ctx = ActiveContext {
        document: Some("doc-1".into()),
        ..Default::default()
    };
    assert!(layer_visible(&Layer::document("doc-1"), &ctx));
    assert!(!layer_visible(&Layer::document("doc-2"), &ctx));
}

#[test]
fn r1_scoped_layer_without_scope_is_invisible() {
    let ctx = ctx_project("alpha");
    let malformed = Layer {
        kind: LayerKind::Project,
        scope: None,
    };
    assert!(!layer_visible(&malformed, &ctx));
}

// ---------- R2 ----------

#[test]
fn r2_other_project_never_leaks() {
    let idx = CandidateIndex::build([
        entry(
            "AlphaSecret",
            "ひみつ",
            TermKind::Project,
            Layer::project("alpha"),
        ),
        entry(
            "BetaSecret",
            "ひみつ",
            TermKind::Project,
            Layer::project("beta"),
        ),
        entry(
            "BetaOnly",
            "べーた",
            TermKind::Project,
            Layer::project("beta"),
        ),
        entry("秘密", "ひみつ", TermKind::Other, Layer::global()),
    ]);
    let ctx = ctx_project("alpha");
    for mode in [MatchMode::Exact, MatchMode::Prefix] {
        for q in ["ひ", "ひみつ", "べ", "べーた"] {
            let got = lookup(&idx, q, mode, &ctx);
            assert!(
                got.iter().all(|c| c.layer != Layer::project("beta")),
                "{q} {mode:?} leaked: {got:?}"
            );
        }
    }
    let got = lookup(&idx, "ひみつ", MatchMode::Exact, &ctx);
    assert_eq!(surfaces(&got), vec!["AlphaSecret", "秘密"]);
}

// ---------- R3 ----------

#[test]
fn r3_fallback_without_project_or_known_app() {
    let idx = CandidateIndex::build([
        entry("G", "てすと", TermKind::Other, Layer::global()),
        entry("U", "てすと", TermKind::Other, Layer::user()),
        entry("R", "てすと", TermKind::Other, Layer::role("engineer")),
        entry("P", "てすと", TermKind::Other, Layer::project("alpha")),
        entry(
            "A",
            "てすと",
            TermKind::Other,
            Layer::app("com.example.known"),
        ),
    ]);
    let ctx = ctx_full(None, Some("com.example.unknown"), Some(Role::Engineer));
    let got = lookup(&idx, "てすと", MatchMode::Exact, &ctx);
    let mut s = surfaces(&got);
    s.sort();
    assert_eq!(s, vec!["G", "R", "U"]);

    let none = lookup(&idx, "てすと", MatchMode::Exact, &ActiveContext::default());
    let mut s = surfaces(&none);
    s.sort();
    assert_eq!(s, vec!["G", "U"]);
}

// ---------- R4 ----------

#[test]
fn r4_disabled_entries_are_excluded() {
    let mut off = entry("無効", "むこう", TermKind::Other, Layer::global());
    off.enabled = false;
    let idx = CandidateIndex::build([
        off,
        entry("向こう", "むこう", TermKind::Other, Layer::global()),
    ]);
    assert_eq!(idx.len(), 1);
    let got = lookup(&idx, "むこう", MatchMode::Exact, &ActiveContext::default());
    assert_eq!(surfaces(&got), vec!["向こう"]);
}

// ---------- R5 ----------

#[test]
fn r5_same_pair_in_multiple_layers_is_kept_and_merged() {
    let idx = CandidateIndex::build([
        entry("Rust", "らすと", TermKind::Other, Layer::global()),
        entry("Rust", "らすと", TermKind::Library, Layer::project("alpha")),
    ]);
    assert_eq!(idx.len(), 2, "both layer records are kept");
    let mut layers = idx.layers();
    layers.sort_by_key(|l| l.to_string());
    assert_eq!(layers, vec![Layer::global(), Layer::project("alpha")]);

    let in_alpha = lookup(&idx, "らすと", MatchMode::Exact, &ctx_project("alpha"));
    assert_eq!(in_alpha.len(), 1);
    assert_eq!(in_alpha[0].layer, Layer::project("alpha"));
    assert_eq!(in_alpha[0].kind, TermKind::Library);

    let elsewhere = lookup(&idx, "らすと", MatchMode::Exact, &ctx_project("beta"));
    assert_eq!(elsewhere.len(), 1);
    assert_eq!(elsewhere[0].layer, Layer::global());
}

#[test]
fn r5_duplicate_record_in_same_layer_keeps_best() {
    let idx = CandidateIndex::build([
        entry_full(
            "X",
            &["えっくす"],
            TermKind::Other,
            Layer::global(),
            0.1,
            1.0,
        ),
        entry_full(
            "X",
            &["えっくす"],
            TermKind::Other,
            Layer::global(),
            0.9,
            1.0,
        ),
    ]);
    assert_eq!(idx.len(), 1);
    let best = CandidateIndex::build([entry_full(
        "X",
        &["えっくす"],
        TermKind::Other,
        Layer::global(),
        0.9,
        1.0,
    )]);
    let ctx = ActiveContext::default();
    let a = lookup(&idx, "えっくす", MatchMode::Exact, &ctx);
    let b = lookup(&best, "えっくす", MatchMode::Exact, &ctx);
    assert_eq!(a, b);
}

#[test]
fn r5_surface_appears_once_in_prefix_results() {
    let idx = CandidateIndex::build([entry_full(
        "Kubernetes",
        &["くばねてす", "くーばねてぃす"],
        TermKind::Library,
        Layer::global(),
        0.5,
        1.0,
    )]);
    let got = lookup(&idx, "く", MatchMode::Prefix, &ActiveContext::default());
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].reading, "くばねてす", "primary reading wins");
}

// ---------- R6 ----------

#[test]
fn r6_exact_and_prefix_modes() {
    let idx = CandidateIndex::build([
        entry("か", "か", TermKind::Other, Layer::global()),
        entry("会社", "かいしゃ", TermKind::Other, Layer::global()),
        entry("回避", "かいひ", TermKind::Other, Layer::global()),
        entry("木", "き", TermKind::Other, Layer::global()),
    ]);
    let ctx = ActiveContext::default();
    let exact = lookup(&idx, "かい", MatchMode::Exact, &ctx);
    assert!(exact.is_empty());
    let exact = lookup(&idx, "か", MatchMode::Exact, &ctx);
    assert_eq!(surfaces(&exact), vec!["か"]);
    assert!(exact[0].exact);

    let pre = lookup(&idx, "か", MatchMode::Prefix, &ctx);
    // exact first; then the shorter completion (かいひ: 3 chars) before かいしゃ (4 chars).
    assert_eq!(surfaces(&pre), vec!["か", "回避", "会社"]);
    assert!(pre[0].exact);
    assert!(!pre[1].exact && !pre[2].exact);
    assert!(pre.iter().all(|c| c.reading.starts_with('か')));
}

#[test]
fn r6_exact_beats_prefix_even_from_lower_layer() {
    let idx = CandidateIndex::build([
        entry_full("短", &["たん"], TermKind::Other, Layer::global(), 0.0, 0.0),
        entry_full(
            "単語",
            &["たんご"],
            TermKind::Library,
            Layer::temporary(),
            1.0,
            1.0,
        ),
    ]);
    let ctx = ctx_full(None, None, Some(Role::Engineer));
    let got = lookup(&idx, "たん", MatchMode::Prefix, &ctx);
    assert_eq!(surfaces(&got), vec!["短", "単語"]);
}

#[test]
fn r6_shorter_completion_ranks_first() {
    let idx = CandidateIndex::build([
        entry(
            "長い候補",
            "かきくけこさし",
            TermKind::Other,
            Layer::global(),
        ),
        entry("短候補", "かきく", TermKind::Other, Layer::global()),
    ]);
    let got = lookup(&idx, "か", MatchMode::Prefix, &ActiveContext::default());
    assert_eq!(surfaces(&got), vec!["短候補", "長い候補"]);
}

#[test]
fn r6_layer_priority_default_and_override() {
    let idx = CandidateIndex::build([
        entry("G", "あ", TermKind::Other, Layer::global()),
        entry("P", "あ", TermKind::Other, Layer::project("alpha")),
        entry("U", "あ", TermKind::Other, Layer::user()),
    ]);
    let ctx = ctx_project("alpha");
    let got = lookup(&idx, "あ", MatchMode::Exact, &ctx);
    assert_eq!(surfaces(&got), vec!["U", "P", "G"]);

    let mut cfg = RankingConfig::default();
    cfg.layer_priority.insert(LayerKind::Global, 99);
    assert_eq!(cfg.priority(LayerKind::Global), 99);
    assert_eq!(
        cfg.priority(LayerKind::User),
        LayerKind::User.default_priority()
    );
    let got = idx.lookup("あ", MatchMode::Exact, &ctx, &NoHistory, &cfg, 10);
    assert_eq!(surfaces(&got), vec!["G", "U", "P"]);
}

#[test]
fn r6_weight_confidence_and_reading_rank() {
    let ctx = ActiveContext::default();
    let w = CandidateIndex::build([
        entry_full("Low", &["あ"], TermKind::Other, Layer::global(), 0.1, 1.0),
        entry_full("High", &["あ"], TermKind::Other, Layer::global(), 0.9, 1.0),
    ]);
    assert_eq!(
        surfaces(&lookup(&w, "あ", MatchMode::Exact, &ctx)),
        vec!["High", "Low"]
    );

    let c = CandidateIndex::build([
        entry_full("Low", &["あ"], TermKind::Other, Layer::global(), 0.5, 0.2),
        entry_full("High", &["あ"], TermKind::Other, Layer::global(), 0.5, 0.9),
    ]);
    assert_eq!(
        surfaces(&lookup(&c, "あ", MatchMode::Exact, &ctx)),
        vec!["High", "Low"]
    );

    let r = CandidateIndex::build([
        entry_full(
            "Second",
            &["い", "あ"],
            TermKind::Other,
            Layer::global(),
            0.5,
            1.0,
        ),
        entry_full("First", &["あ"], TermKind::Other, Layer::global(), 0.5, 1.0),
    ]);
    assert_eq!(
        surfaces(&lookup(&r, "あ", MatchMode::Exact, &ctx)),
        vec!["First", "Second"]
    );
}

#[test]
fn r6_score_matches_documented_formula() {
    let cfg = RankingConfig::default();
    let idx = CandidateIndex::build([entry_full(
        "式",
        &["ほか", "しき"],
        TermKind::Library,
        Layer::user(),
        0.8,
        0.6,
    )]);
    let ctx = ctx_full(None, None, Some(Role::Engineer));
    let mut h = InMemoryHistory::new();
    for _ in 0..3 {
        h.record("しき", "式");
    }
    let got = idx.lookup("し", MatchMode::Prefix, &ctx, &h, &cfg, 5);
    let expected =
        cfg.layer_scale * 70.0 / 100.0 + cfg.entry_weight_scale * 0.8 + cfg.confidence_scale * 0.6
            - cfg.reading_rank_penalty * 1.0
            + cfg.learning_weight * (4.0f32).ln()
            + cfg.role_kind_boost
            - cfg.prefix_penalty
            - cfg.prefix_length_penalty * 1.0;
    assert_eq!(got.len(), 1);
    assert!(
        (got[0].score - expected).abs() < 1e-5,
        "{} vs {expected}",
        got[0].score
    );
}

#[test]
fn r6_learning_is_log_scaled_and_reorders() {
    let idx = CandidateIndex::build([
        entry_full(
            "期間",
            &["きかん"],
            TermKind::Other,
            Layer::global(),
            0.6,
            1.0,
        ),
        entry_full(
            "機関",
            &["きかん"],
            TermKind::Other,
            Layer::global(),
            0.5,
            1.0,
        ),
    ]);
    let ctx = ActiveContext::default();
    let cfg = RankingConfig::default();
    let mut h = InMemoryHistory::new();
    let score_of = |h: &InMemoryHistory| {
        idx.lookup("きかん", MatchMode::Exact, &ctx, h, &cfg, 10)
            .into_iter()
            .find(|c| c.surface == "機関")
            .unwrap()
            .score
    };
    let s0 = score_of(&h);
    h.record("きかん", "機関");
    let s1 = score_of(&h);
    for _ in 0..9 {
        h.record("きかん", "機関");
    }
    let s10 = score_of(&h);
    assert!((s1 - s0 - cfg.learning_weight * 2f32.ln()).abs() < 1e-5);
    assert!((s10 - s0 - cfg.learning_weight * 11f32.ln()).abs() < 1e-5);
    let top = idx.lookup("きかん", MatchMode::Exact, &ctx, &h, &cfg, 10);
    assert_eq!(top[0].surface, "機関");
}

#[test]
fn r6_role_affinity_table() {
    use TermKind::*;
    let table = [
        (Role::Engineer, vec![Library, Type, Function, Command]),
        (Role::Marketing, vec![Brand, Product, BusinessTerm]),
        (Role::BizDev, vec![Organization, Person, BusinessTerm]),
    ];
    for (role, boosted) in table {
        for k in TermKind::ALL {
            assert_eq!(
                role_kind_affinity(role, k),
                boosted.contains(&k),
                "{role:?} {k:?}"
            );
        }
    }
}

#[test]
fn r6_role_boost_reorders_ties() {
    let idx = CandidateIndex::build([
        entry("Aaa", "あ", TermKind::Other, Layer::global()),
        entry("Zlib", "あ", TermKind::Library, Layer::global()),
        entry("Zbrand", "あ", TermKind::Brand, Layer::global()),
        entry("Zperson", "あ", TermKind::Person, Layer::global()),
    ]);
    let top = |role| {
        lookup(&idx, "あ", MatchMode::Exact, &ctx_full(None, None, role))[0]
            .surface
            .clone()
    };
    assert_eq!(top(None), "Aaa");
    assert_eq!(top(Some(Role::Engineer)), "Zlib");
    assert_eq!(top(Some(Role::Marketing)), "Zbrand");
    assert_eq!(top(Some(Role::BizDev)), "Zperson");
}

// ---------- R7 ----------

#[test]
fn r7_ties_break_by_surface_and_order_is_input_independent() {
    let mk = || {
        vec![
            entry("c", "あ", TermKind::Other, Layer::global()),
            entry("a", "あ", TermKind::Other, Layer::global()),
            entry("b", "あい", TermKind::Other, Layer::global()),
            entry("d", "あ", TermKind::Other, Layer::project("alpha")),
        ]
    };
    let mut rev = mk();
    rev.reverse();
    let ctx = ctx_project("alpha");
    let a = lookup(&CandidateIndex::build(mk()), "あ", MatchMode::Prefix, &ctx);
    let b = lookup(&CandidateIndex::build(rev), "あ", MatchMode::Prefix, &ctx);
    assert_eq!(a, b);
    assert_eq!(surfaces(&a), vec!["d", "a", "c", "b"]);
}

#[test]
fn r7_nan_weight_does_not_break_ordering() {
    let idx = CandidateIndex::build([
        entry_full(
            "n",
            &["あ"],
            TermKind::Other,
            Layer::global(),
            f32::NAN,
            1.0,
        ),
        entry_full("m", &["あ"], TermKind::Other, Layer::global(), 0.5, 1.0),
    ]);
    let got = lookup(&idx, "あ", MatchMode::Exact, &ActiveContext::default());
    assert_eq!(surfaces(&got), vec!["m", "n"]);
    assert!(got.iter().all(|c| c.score.is_finite()));
}

// ---------- R8 ----------

#[test]
fn r8_limit_and_empty_inputs() {
    let idx = CandidateIndex::build(
        (0..20).map(|i| entry(&format!("s{i:02}"), "あ", TermKind::Other, Layer::global())),
    );
    let ctx = ActiveContext::default();
    let cfg = RankingConfig::default();
    assert_eq!(
        idx.lookup("あ", MatchMode::Prefix, &ctx, &NoHistory, &cfg, 5)
            .len(),
        5
    );
    assert!(idx
        .lookup("あ", MatchMode::Prefix, &ctx, &NoHistory, &cfg, 0)
        .is_empty());
    assert!(idx
        .lookup("", MatchMode::Prefix, &ctx, &NoHistory, &cfg, 5)
        .is_empty());
    assert!(idx
        .lookup("ん", MatchMode::Prefix, &ctx, &NoHistory, &cfg, 5)
        .is_empty());
    let top5 = idx.lookup("あ", MatchMode::Prefix, &ctx, &NoHistory, &cfg, 5);
    assert_eq!(surfaces(&top5), vec!["s00", "s01", "s02", "s03", "s04"]);

    let empty = CandidateIndex::build(Vec::new());
    assert!(empty.is_empty());
    assert!(empty.layers().is_empty());
    assert!(empty
        .lookup("あ", MatchMode::Prefix, &ctx, &NoHistory, &cfg, 5)
        .is_empty());
}

// ---------- R9 ----------

#[test]
fn r9_history_records_and_respects_sensitivity() {
    let mut h = InMemoryHistory::new();
    assert!(h.is_empty());
    h.record("あ", "亜");
    h.record("あ", "亜");
    h.record("あ", "阿");
    assert_eq!(h.count("あ", "亜"), 2);
    assert_eq!(h.count("あ", "阿"), 1);
    assert_eq!(h.count("あ", "x"), 0);
    assert_eq!(h.count("い", "亜"), 0);
    assert_eq!(h.len(), 2);

    for s in [InputSensitivity::Sensitive, InputSensitivity::Unknown] {
        let ctx = ActiveContext {
            sensitivity: s,
            ..Default::default()
        };
        assert!(!h.record_if_allowed(&ctx, "あ", "亜"));
    }
    assert_eq!(h.count("あ", "亜"), 2);
    let normal = ActiveContext {
        sensitivity: InputSensitivity::Normal,
        ..Default::default()
    };
    assert!(h.record_if_allowed(&normal, "あ", "亜"));
    assert_eq!(h.count("あ", "亜"), 3);

    h.clear();
    assert!(h.is_empty());
    assert_eq!(h.count("あ", "亜"), 0);
    assert_eq!(NoHistory.count("あ", "亜"), 0);
}

// ---------- R10 ----------

#[test]
fn r10_swap_while_reading_never_blocks_or_panics() {
    let build = |tag: &str| {
        CandidateIndex::build((0..2000).map(|i| {
            entry(
                &format!("{tag}{i}"),
                if i % 2 == 0 { "かな" } else { "かんじ" },
                TermKind::Other,
                Layer::global(),
            )
        }))
    };
    let shared = Arc::new(SharedIndex::new(build("a")));
    let stop = Arc::new(AtomicBool::new(false));
    let readers: Vec<_> = (0..4)
        .map(|_| {
            let shared = Arc::clone(&shared);
            let stop = Arc::clone(&stop);
            std::thread::spawn(move || {
                let ctx = ActiveContext::default();
                let cfg = RankingConfig::default();
                let mut n = 0u64;
                while !stop.load(Ordering::Relaxed) {
                    let snap = shared.load();
                    let got = snap.lookup("か", MatchMode::Prefix, &ctx, &NoHistory, &cfg, 10);
                    assert_eq!(got.len(), 10);
                    let tag = &got[0].surface[..1];
                    assert!(
                        got.iter().all(|c| c.surface.starts_with(tag)),
                        "torn snapshot"
                    );
                    n += 1;
                }
                n
            })
        })
        .collect();
    for i in 0..20 {
        shared.swap(build(if i % 2 == 0 { "b" } else { "a" }));
    }
    stop.store(true, Ordering::Relaxed);
    for r in readers {
        assert!(r.join().expect("reader panicked") > 0);
    }
    assert_eq!(shared.load().len(), 2000);
}

// ---------- robustness ----------

#[test]
fn robust_empty_reading_default_and_debug() {
    let mut e = entry("空", "から", TermKind::Other, Layer::global());
    e.readings.insert(
        0,
        kotoscope_core::Reading {
            kana: String::new(),
            source: kotoscope_core::ReadingSource::Imported,
            confidence: 1.0,
        },
    );
    let idx = CandidateIndex::build([e]);
    assert_eq!(idx.len(), 1, "empty reading is skipped");
    let got = lookup(&idx, "から", MatchMode::Exact, &ActiveContext::default());
    assert_eq!(surfaces(&got), vec!["空"]);

    let d = CandidateIndex::default();
    assert!(d.is_empty());
    let dbg = format!("{idx:?}");
    assert!(dbg.contains("records: 1"), "{dbg}");
    let shared = SharedIndex::new(d);
    assert!(format!("{shared:?}").contains("SharedIndex"));
}

#[test]
fn robust_nan_config_keeps_scores_finite_and_sorted() {
    let idx = CandidateIndex::build([
        entry("a", "あ", TermKind::Other, Layer::global()),
        entry("b", "あい", TermKind::Other, Layer::global()),
    ]);
    let cfg = RankingConfig {
        prefix_penalty: f32::NAN,
        learning_weight: f32::INFINITY,
        ..RankingConfig::default()
    };
    let got = idx.lookup(
        "あ",
        MatchMode::Prefix,
        &ActiveContext::default(),
        &NoHistory,
        &cfg,
        10,
    );
    assert_eq!(surfaces(&got), vec!["a", "b"]);
    assert!(got.iter().all(|c| c.score.is_finite()));
}
