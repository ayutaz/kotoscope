//! Property tests: never panic, always valid readings, deterministic.

use kotoscope_core::kana::is_valid_reading;
use kotoscope_reading::ReadingGenerator;
use proptest::prelude::*;
use std::sync::OnceLock;

fn gen() -> &'static ReadingGenerator {
    static G: OnceLock<ReadingGenerator> = OnceLock::new();
    G.get_or_init(ReadingGenerator::new)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn arbitrary_strings_never_panic(s in ".{0,160}") {
        for r in gen().generate(&s) {
            prop_assert!(is_valid_reading(&r.kana), "{:?}", r);
            prop_assert!((0.0..=1.0).contains(&r.confidence));
        }
    }

    #[test]
    fn identifier_like_strings_are_valid_and_deterministic(s in "[A-Za-z0-9._+#@& -]{1,40}") {
        let a = gen().generate(&s);
        let b = gen().generate(&s);
        prop_assert_eq!(&a, &b);
        prop_assert!(a.len() <= ReadingGenerator::DEFAULT_MAX_CANDIDATES);
        for r in &a {
            prop_assert!(is_valid_reading(&r.kana), "{:?}", r);
        }
    }

    #[test]
    fn ascii_words_always_get_a_reading(s in "[A-Za-z]{1,12}") {
        prop_assert!(!gen().generate(&s).is_empty());
    }
}
