//! Property tests: whatever the input, our own output passes our own validator,
//! and the output does not depend on the input order.

mod common;

use kotoscope_core::{DictEntry, Layer, Provenance, Reading, ReadingSource, TermKind};
use kotoscope_export::{export, inspect, ExportFormat, ExportOptions};
use proptest::prelude::*;

fn any_text() -> impl Strategy<Value = String> {
    prop_oneof![
        "[a-zA-Z0-9 ._+#&<>\",-]{0,20}",
        "[ぁ-ゖァ-ヶー漢字社々・「」]{0,20}",
        ".{0,12}",
        "[字]{55,110}",
        "[\"]{0,70}",
        Just("tab\tword".to_string()),
        Just("line\nbreak".to_string()),
        Just("#hash".to_string()),
        Just("!bang".to_string()),
        Just("bad\u{FFFE}".to_string()),
    ]
}

fn any_kana() -> impl Strategy<Value = String> {
    prop_oneof![
        4 => "[ぁ-ゖ][ぁ-ゖー]{0,40}",
        1 => "[ぁ-ゖーゝゞァ-ヶa-z#! 漢\t]{0,12}",
        1 => "[あ]{95,110}",
        1 => Just(String::new()),
    ]
}

fn any_f32() -> impl Strategy<Value = f32> {
    prop_oneof![8 => 0.0f32..=1.0, 1 => -1.0f32..2.0, 1 => Just(f32::NAN)]
}

fn any_layer() -> impl Strategy<Value = Layer> {
    prop_oneof![
        Just(Layer::global()),
        Just(Layer::user()),
        "[a-z]{1,8}".prop_map(Layer::project),
        "[a-z\t ]{1,8}".prop_map(Layer::app),
    ]
}

fn any_entry() -> impl Strategy<Value = DictEntry> {
    (
        any_text(),
        prop::collection::vec((any_kana(), any_f32()), 0..4),
        prop::sample::select(TermKind::ALL.to_vec()),
        any_layer(),
        any_f32(),
        any::<bool>(),
        prop::option::of(any_text()),
        prop::collection::vec(
            (
                "[a-z]{1,6}",
                prop::option::of("[a-z/.]{1,10}"),
                prop::option::of(1u32..500),
            ),
            0..3,
        ),
    )
        .prop_map(
            |(surface, readings, kind, layer, weight, disabled, comment, prov)| DictEntry {
                surface,
                readings: readings
                    .into_iter()
                    .map(|(kana, confidence)| Reading {
                        kana,
                        source: ReadingSource::Rule,
                        confidence,
                    })
                    .collect(),
                kind,
                layer,
                weight,
                provenance: prov
                    .into_iter()
                    .map(|(source_id, path, line)| Provenance {
                        source_id,
                        path,
                        line,
                        extractor: "prop".into(),
                    })
                    .collect(),
                enabled: !disabled || weight > 0.9,
                comment,
            },
        )
}

fn any_options() -> impl Strategy<Value = ExportOptions> {
    (any::<bool>(), any::<bool>(), 0.0f32..0.8).prop_map(
        |(include_comment, all_readings, min_confidence)| ExportOptions {
            include_comment,
            all_readings,
            min_confidence,
        },
    )
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(96))]

    #[test]
    fn own_output_always_validates(entries in prop::collection::vec(any_entry(), 0..25), opts in any_options()) {
        for format in ExportFormat::all() {
            let mut out = Vec::new();
            let report = export(&entries, *format, &opts, &mut out).unwrap();
            let v = inspect(*format, &out);
            prop_assert!(v.is_valid(), "{}: {:?}\n{}", format, v.issues, String::from_utf8_lossy(&out));
            prop_assert_eq!(v.entries, report.written, "{}", format);
            prop_assert!(v.issues.is_empty(), "{}: unexpected warnings {:?}", format, v.issues);
            let disabled = entries.iter().filter(|e| !e.enabled).count();
            prop_assert_eq!(report.disabled, disabled);
        }
    }

    #[test]
    fn output_is_independent_of_input_order(entries in prop::collection::vec(any_entry(), 0..15), opts in any_options()) {
        let mut reversed = entries.clone();
        reversed.reverse();
        for format in ExportFormat::all() {
            let mut a = Vec::new();
            let mut b = Vec::new();
            let ra = export(&entries, *format, &opts, &mut a).unwrap();
            let rb = export(&reversed, *format, &opts, &mut b).unwrap();
            prop_assert_eq!(&a, &b, "{}", format);
            prop_assert_eq!(ra.written, rb.written);
            prop_assert_eq!(ra.skipped.len(), rb.skipped.len());
        }
    }

    #[test]
    fn inspect_never_panics(bytes in prop::collection::vec(any::<u8>(), 0..300)) {
        for format in ExportFormat::all() {
            let _report = inspect(*format, &bytes);
        }
    }
}
