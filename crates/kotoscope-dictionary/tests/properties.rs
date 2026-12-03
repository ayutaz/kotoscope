mod common;

use common::*;
use kotoscope_core::{DictEntry, Layer, Provenance, Reading, ReadingSource, TermKind};
use proptest::prelude::*;
use std::io::Cursor;

fn layer() -> Layer {
    Layer::project("prop")
}

fn arb_source() -> impl Strategy<Value = ReadingSource> {
    prop_oneof![
        Just(ReadingSource::Lexicon),
        Just(ReadingSource::Rule),
        Just(ReadingSource::Spelling),
        Just(ReadingSource::Romaji),
        Just(ReadingSource::Phoneme),
        Just(ReadingSource::Morphology),
        Just(ReadingSource::User),
        Just(ReadingSource::Imported),
        Just(ReadingSource::OfflineModel),
    ]
}

fn arb_entry() -> impl Strategy<Value = DictEntry> {
    (
        "[A-Za-z][A-Za-z0-9]{0,6}",
        prop::collection::vec(("[ぁ-ゖ]{1,6}", arb_source(), 0.0f32..=1.0), 1..3),
        prop::sample::select(TermKind::ALL.to_vec()),
        0.0f32..=1.0,
        prop::collection::vec(
            (
                "[a-z]{1,4}",
                prop::option::of("[a-z/]{1,8}"),
                prop::option::of(0u32..500),
            ),
            0..3,
        ),
        prop::option::of("[a-z ]{1,10}"),
    )
        .prop_map(
            |(surface, readings, kind, weight, prov, comment)| DictEntry {
                surface,
                readings: readings
                    .into_iter()
                    .map(|(k, s, c)| Reading::new(&k, s, c).unwrap())
                    .collect(),
                kind,
                layer: layer(),
                weight,
                provenance: prov
                    .into_iter()
                    .map(|(sid, path, line)| Provenance {
                        source_id: sid,
                        path,
                        line,
                        extractor: "prop".into(),
                    })
                    .collect(),
                enabled: true,
                comment,
            },
        )
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    #[test]
    fn applying_the_same_generation_twice_is_all_unchanged(
        entries in prop::collection::vec(arb_entry(), 0..25)
    ) {
        let s = mem();
        let first = s.apply_generation(&layer(), &entries, "p").unwrap();
        let second = s.apply_generation(&layer(), &entries, "p").unwrap();
        prop_assert_eq!(second.unchanged, first.added);
        prop_assert_eq!((second.added, second.updated, second.removed), (0, 0, 0));
        prop_assert_eq!(second.version, first.version + 1);
    }

    #[test]
    fn generation_result_is_independent_of_input_order(
        entries in prop::collection::vec(arb_entry(), 0..25),
        seed in any::<u64>(),
    ) {
        let mut shuffled = entries.clone();
        // Deterministic Fisher-Yates driven by the seed.
        let mut x = seed | 1;
        for i in (1..shuffled.len()).rev() {
            x ^= x << 13; x ^= x >> 7; x ^= x << 17;
            let j = (x % (i as u64 + 1)) as usize;
            shuffled.swap(i, j);
        }
        let a = mem();
        let b = mem();
        let ra = a.apply_generation(&layer(), &entries, "p").unwrap();
        let rb = b.apply_generation(&layer(), &shuffled, "p").unwrap();
        prop_assert_eq!(ra.added, rb.added);
        prop_assert_eq!(a.entries(&layer()).unwrap(), b.entries(&layer()).unwrap());
    }

    #[test]
    fn export_then_import_roundtrips(
        entries in prop::collection::vec(arb_entry(), 0..25)
    ) {
        let s = mem();
        s.apply_generation(&layer(), &entries, "p").unwrap();
        let mut out = Vec::new();
        let n = s.export_jsonl(&[layer()], &mut out).unwrap();
        let t = mem();
        let r = t.import_jsonl(&mut Cursor::new(out), None, false).unwrap();
        prop_assert!(r.rejected.is_empty());
        prop_assert_eq!(r.added, n);
        prop_assert_eq!(t.entries(&layer()).unwrap(), s.entries(&layer()).unwrap());
    }
}
