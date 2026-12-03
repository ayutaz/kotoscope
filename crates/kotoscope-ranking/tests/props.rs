//! Property tests: no panics, limit, descending scores, strict project isolation.

mod common;

use common::*;
use kotoscope_core::{ActiveContext, DictEntry, Layer, Role, TermKind};
use kotoscope_ranking::*;
use proptest::prelude::*;

const KANA: &[char] = &['あ', 'い', 'か', 'き', 'ー', 'ん'];

fn reading() -> impl Strategy<Value = String> {
    proptest::collection::vec(proptest::sample::select(KANA), 1..5)
        .prop_map(|v| v.into_iter().collect::<String>())
        .prop_filter("valid reading", |s| !s.starts_with('ー'))
}

fn layer() -> impl Strategy<Value = Layer> {
    prop_oneof![
        Just(Layer::global()),
        Just(Layer::user()),
        Just(Layer::temporary()),
        Just(Layer::project("alpha")),
        Just(Layer::project("beta")),
        Just(Layer::app("app.a")),
        Just(Layer::app("app.b")),
        Just(Layer::role("engineer")),
        Just(Layer::role("marketing")),
        Just(Layer::document("doc")),
        Just(Layer::team("t")),
    ]
}

fn dict_entry() -> impl Strategy<Value = DictEntry> {
    (
        "[a-c]{1,3}",
        proptest::collection::vec(reading(), 1..3),
        proptest::sample::select(TermKind::ALL.to_vec()),
        layer(),
        prop_oneof![Just(f32::NAN), -1.0f32..2.0],
        0.0f32..=1.0,
        any::<bool>(),
    )
        .prop_map(|(s, rs, kind, layer, w, conf, enabled)| {
            let rs: Vec<&str> = rs.iter().map(String::as_str).collect();
            let mut e = entry_full(&s, &rs, kind, layer, w, conf);
            e.enabled = enabled;
            e
        })
}

fn context() -> impl Strategy<Value = ActiveContext> {
    (
        proptest::option::of(prop_oneof![Just("alpha"), Just("beta"), Just("gamma")]),
        proptest::option::of(prop_oneof![Just("app.a"), Just("app.b")]),
        proptest::option::of(proptest::sample::select(vec![
            Role::Engineer,
            Role::Marketing,
            Role::BizDev,
        ])),
    )
        .prop_map(|(p, a, r)| ctx_full(p, a, r))
}

fn query() -> impl Strategy<Value = String> {
    prop_oneof![reading(), Just(String::new()), "\\PC{0,4}"]
}

fn mode() -> impl Strategy<Value = MatchMode> {
    prop_oneof![Just(MatchMode::Exact), Just(MatchMode::Prefix)]
}

proptest! {
    #[test]
    fn lookup_invariants(
        entries in proptest::collection::vec(dict_entry(), 0..40),
        ctx in context(),
        q in query(),
        mode in mode(),
        limit in 0usize..12,
        learned in proptest::collection::vec((reading(), "[a-c]{1,3}"), 0..10),
    ) {
        let idx = CandidateIndex::build(entries.clone());
        let mut h = InMemoryHistory::new();
        for (r, s) in &learned {
            h.record(r, s);
        }
        let got = idx.lookup(&q, mode, &ctx, &h, &RankingConfig::default(), limit);

        prop_assert!(got.len() <= limit);
        for w in got.windows(2) {
            prop_assert!(
                w[0].score > w[1].score
                    || (w[0].score == w[1].score && w[0].surface < w[1].surface),
                "not sorted: {:?}", w
            );
        }
        let mut seen = std::collections::HashSet::new();
        for c in &got {
            prop_assert!(seen.insert(c.surface.clone()), "duplicate surface {}", c.surface);
            prop_assert!(layer_visible(&c.layer, &ctx), "invisible layer {}", c.layer);
            prop_assert!(c.score.is_finite());
            match mode {
                MatchMode::Exact => prop_assert!(c.reading == q && c.exact),
                MatchMode::Prefix => {
                    prop_assert!(c.reading.starts_with(q.as_str()));
                    prop_assert_eq!(c.exact, c.reading == q);
                }
            }
            prop_assert!(entries.iter().any(|e| e.enabled
                && e.surface == c.surface
                && e.layer == c.layer
                && e.readings.iter().any(|r| r.kana == c.reading)));
        }
    }

    #[test]
    fn project_isolation(
        entries in proptest::collection::vec(dict_entry(), 0..40),
        q in reading(),
        mode in mode(),
        app in proptest::option::of(prop_oneof![Just("app.a"), Just("app.b")]),
    ) {
        let idx = CandidateIndex::build(entries);
        let ctx = ctx_full(Some("alpha"), app, Some(Role::Engineer));
        let got = idx.lookup(&q, mode, &ctx, &NoHistory, &RankingConfig::default(), 1000);
        for c in &got {
            prop_assert_ne!(&c.layer, &Layer::project("beta"));
        }
    }

    #[test]
    fn build_is_order_independent(
        entries in proptest::collection::vec(dict_entry(), 0..30),
        ctx in context(),
        q in reading(),
    ) {
        let mut rev = entries.clone();
        rev.reverse();
        let a = CandidateIndex::build(entries);
        let b = CandidateIndex::build(rev);
        let cfg = RankingConfig::default();
        let ra = a.lookup(&q, MatchMode::Prefix, &ctx, &NoHistory, &cfg, 20);
        let rb = b.lookup(&q, MatchMode::Prefix, &ctx, &NoHistory, &cfg, 20);
        prop_assert_eq!(a.len(), b.len());
        // NaN scores are mapped to a finite floor, so PartialEq on f32 is fine here.
        prop_assert_eq!(ra, rb);
    }
}

#[test]
fn proptest_entry_sanity() {
    // Guard: helper produces disabled-capable entries with well-formed layers.
    let e = entry("x", "あ", TermKind::Other, Layer::global());
    assert!(e.enabled && e.layer.is_well_formed());
}
