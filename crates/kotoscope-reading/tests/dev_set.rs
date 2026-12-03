//! The development set must not leak into the lexicon, and the evaluation must run.

use kotoscope_core::kana::{is_valid_reading, variant_key};
use kotoscope_reading::eval::{evaluate, parse_gold};
use kotoscope_reading::{Methods, ReadingGenerator};
use std::collections::HashSet;

const DEV: &str = include_str!("fixtures/dev_unseen.tsv");
const LEXICON: &str = include_str!("../data/lexicon.tsv");

#[test]
fn dev_set_is_well_formed() {
    let items = parse_gold(DEV);
    assert!((50..=100).contains(&items.len()), "{}", items.len());
    for it in &items {
        assert!(!it.readings.is_empty(), "{}", it.surface);
        assert!(
            it.readings.iter().all(|r| is_valid_reading(r)),
            "{}",
            it.surface
        );
    }
}

#[test]
fn dev_set_does_not_overlap_lexicon() {
    let lex: HashSet<String> = LEXICON
        .lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        .filter_map(|l| l.split('\t').next())
        .map(variant_key)
        .collect();
    assert!(lex.len() >= 1500, "lexicon too small: {}", lex.len());
    for it in parse_gold(DEV) {
        assert!(
            !lex.contains(&variant_key(&it.surface)),
            "leak: {}",
            it.surface
        );
    }
}

#[test]
fn evaluation_runs_with_and_without_lexicon() {
    let items = parse_gold(DEV);
    let with = evaluate(&ReadingGenerator::new(), &items);
    let without = evaluate(
        &ReadingGenerator::new().with_methods(Methods {
            lexicon: false,
            ..Methods::ALL
        }),
        &items,
    );
    assert_eq!(with.total, items.len());
    // Since no dev surface is in the lexicon, disabling it must not change whole-word results
    // much; it may only differ through sub-word lexicon hits.
    assert!(without.top3 > 0);
    assert!(with.top3 + 5 >= without.top3);
}
