mod common;

use common::*;
use kotoscope_core::{
    DictEntry, ErrorCode, Layer, LayerKind, Provenance, Reading, ReadingSource, TermKind,
};
use kotoscope_dictionary::Origin;

fn layer() -> Layer {
    Layer::project("alpha")
}

#[test]
fn first_generation_adds_everything_and_records_history() {
    let s = mem();
    let r = s
        .apply_generation(
            &layer(),
            &[
                entry("Kotoscope", &["ことすこーぷ"], layer()),
                entry("Rust", &["らすと"], layer()),
            ],
            "extractor-v1",
        )
        .unwrap();
    assert_eq!(
        (r.added, r.updated, r.removed, r.unchanged, r.preserved),
        (2, 0, 0, 0, 0)
    );
    assert!(r.rejected.is_empty());
    assert_eq!(r.version, 1);
    assert_eq!(s.layer_version(&layer()).unwrap(), 1);
    assert_eq!(
        s.entry_origin(&layer(), "Rust").unwrap(),
        Some(Origin::Generated)
    );

    let h = s.generation_history(&layer()).unwrap();
    assert_eq!(h.len(), 1);
    assert_eq!(h[0].version, 1);
    assert_eq!(h[0].generator, "extractor-v1");
    assert_eq!(h[0].added, 2);
}

#[test]
fn stored_entries_roundtrip_all_fields() {
    let s = mem();
    let mut e = entry("Kotoscope", &["ことすこーぷ", "ことすこぷ"], layer());
    e.kind = TermKind::Project;
    e.weight = 0.25;
    e.comment = Some("the project".into());
    e.readings[1].source = ReadingSource::Rule;
    e.readings[1].confidence = 0.125;
    e.provenance.push(Provenance {
        source_id: "alpha".into(),
        path: None,
        line: None,
        extractor: "cargo_toml".into(),
    });
    s.apply_generation(&layer(), std::slice::from_ref(&e), "g")
        .unwrap();
    let got = s.entries(&layer()).unwrap();
    assert_eq!(got.len(), 1);
    let mut expected = e.clone();
    expected
        .provenance
        .sort_by(|a, b| a.source_id.cmp(&b.source_id));
    let mut got0 = got[0].clone();
    got0.provenance
        .sort_by(|a, b| a.source_id.cmp(&b.source_id));
    assert_eq!(got0, expected);
}

#[test]
fn regeneration_reports_added_updated_removed_unchanged() {
    let s = mem();
    s.apply_generation(
        &layer(),
        &[
            entry("Keep", &["きーぷ"], layer()),
            entry("Change", &["ちぇんじ"], layer()),
            entry("Drop", &["どろっぷ"], layer()),
        ],
        "g",
    )
    .unwrap();
    let r = s
        .apply_generation(
            &layer(),
            &[
                entry("Keep", &["きーぷ"], layer()),
                entry("Change", &["ちぇんじ", "かえる"], layer()),
                entry("New", &["にゅー"], layer()),
            ],
            "g",
        )
        .unwrap();
    assert_eq!((r.added, r.updated, r.removed, r.unchanged), (1, 1, 1, 1));
    assert_eq!(r.version, 2);
    assert_eq!(
        surfaces(&s.entries(&layer()).unwrap()),
        ["Change", "Keep", "New"]
    );
    let change = s
        .entries(&layer())
        .unwrap()
        .into_iter()
        .find(|e| e.surface == "Change")
        .unwrap();
    let kana: Vec<_> = change.readings.iter().map(|r| r.kana.as_str()).collect();
    assert_eq!(kana, ["ちぇんじ", "かえる"]);
    assert_eq!(s.generation_history(&layer()).unwrap().len(), 2);
}

#[test]
fn invalid_entries_are_rejected_with_reasons_and_others_applied() {
    let s = mem();
    let mut bad_reading = entry("Bad", &["ばっど"], layer());
    bad_reading.readings[0].kana = "bad".into();
    let mut no_reading = entry("Empty", &["えんぷてぃ"], layer());
    no_reading.readings.clear();
    let mut blank = entry("Blank", &["ぶらんく"], layer());
    blank.surface = "   ".into();
    let wrong_layer = entry("Other", &["あざー"], Layer::project("beta"));
    let good = entry("Good", &["ぐっど"], layer());

    let r = s
        .apply_generation(
            &layer(),
            &[bad_reading, no_reading, blank, wrong_layer, good],
            "g",
        )
        .unwrap();
    assert_eq!(r.added, 1);
    let idx: Vec<_> = r.rejected.iter().map(|x| x.index).collect();
    assert_eq!(idx, [0, 1, 2, 3]);
    assert!(r.rejected.iter().all(|x| !x.reason.is_empty()));
    assert!(r.rejected[3].reason.contains("layer"));
    assert_eq!(r.rejected[0].surface, "Bad");
    assert_eq!(surfaces(&s.entries(&layer()).unwrap()), ["Good"]);
    assert_eq!(s.generation_history(&layer()).unwrap()[0].rejected, 4);
}

#[test]
fn malformed_layer_is_an_error() {
    let s = mem();
    let bad = Layer {
        kind: LayerKind::Project,
        scope: None,
    };
    let err = s.apply_generation(&bad, &[], "g").unwrap_err();
    assert_eq!(err.code, ErrorCode::InvalidInput);
}

#[test]
fn duplicates_are_merged_and_surfaces_readings_normalized() {
    let s = mem();
    let mut a = entry(" ONNX ", &["おにっくす"], layer());
    a.weight = 0.3;
    a.surface = " ONNX ".into();
    let mut b = entry("ONNX", &["オニックス", "おんえぬえぬえっくす"], layer());
    b.weight = 0.9;
    b.readings[0].kana = "オニックス".into();
    let r = s.apply_generation(&layer(), &[a, b], "g").unwrap();
    assert_eq!(r.added, 1);
    let got = s.entries(&layer()).unwrap();
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].surface, "ONNX");
    let mut kana: Vec<_> = got[0].readings.iter().map(|r| r.kana.clone()).collect();
    kana.sort();
    assert_eq!(kana, ["おにっくす", "おんえぬえぬえっくす"]);
    assert_eq!(got[0].weight, 0.9);
    assert_eq!(got[0].provenance.len(), 1, "identical provenance deduped");
}

#[test]
fn out_of_range_weight_and_confidence_are_clamped() {
    let s = mem();
    let mut e = entry("Clamp", &["くらんぷ"], layer());
    e.weight = f32::NAN;
    e.readings[0].confidence = 7.0;
    s.apply_generation(&layer(), &[e], "g").unwrap();
    let got = &s.entries(&layer()).unwrap()[0];
    assert_eq!(got.weight, 0.0);
    assert_eq!(got.readings[0].confidence, 1.0);
}

#[test]
fn user_disabled_entry_survives_regeneration() {
    let s = mem();
    s.apply_generation(&layer(), &[entry("Noise", &["のいず"], layer())], "g")
        .unwrap();
    s.set_entry_enabled(&layer(), "Noise", "のいず", false)
        .unwrap();

    let r = s
        .apply_generation(&layer(), &[entry("Noise", &["のいず"], layer())], "g")
        .unwrap();
    assert_eq!(r.preserved, 1);
    assert!(!s.entries(&layer()).unwrap()[0].enabled);

    // Even when the generator stops emitting it, the rejection is remembered.
    let r = s.apply_generation(&layer(), &[], "g").unwrap();
    assert_eq!(r.removed, 0);
    let got = s.entries(&layer()).unwrap();
    assert_eq!(got.len(), 1);
    assert!(!got[0].enabled);
}

#[test]
fn user_corrected_reading_survives_regeneration() {
    let s = mem();
    s.apply_generation(&layer(), &[entry("Nginx", &["ねぎんくす"], layer())], "g")
        .unwrap();
    s.correct_reading(&layer(), "Nginx", "ねぎんくす", "えんじんえっくす")
        .unwrap();
    s.apply_generation(&layer(), &[entry("Nginx", &["ねぎんくす"], layer())], "g")
        .unwrap();
    let got = &s.entries(&layer()).unwrap()[0];
    assert_eq!(got.readings[0].kana, "えんじんえっくす");
    assert_eq!(got.readings[0].source, ReadingSource::User);
}

#[test]
fn user_added_entry_in_generated_layer_is_not_overwritten() {
    let s = mem();
    s.add_user_entry(&entry("Kotoscope", &["ことすこーぷ"], layer()))
        .unwrap();
    let r = s
        .apply_generation(
            &layer(),
            &[entry("Kotoscope", &["こともすこーぷ"], layer())],
            "g",
        )
        .unwrap();
    assert_eq!(r.preserved, 1);
    assert_eq!(r.added, 0);
    let got = &s.entries(&layer()).unwrap()[0];
    assert_eq!(got.readings[0].kana, "ことすこーぷ");
    assert_eq!(
        s.entry_origin(&layer(), "Kotoscope").unwrap(),
        Some(Origin::User)
    );
    let r = s.apply_generation(&layer(), &[], "g").unwrap();
    assert_eq!(r.removed, 0);
    assert_eq!(s.entries(&layer()).unwrap().len(), 1);
}

#[test]
fn generation_only_touches_its_own_layer() {
    let s = mem();
    s.apply_generation(
        &Layer::project("beta"),
        &[entry("Beta", &["べーた"], Layer::project("beta"))],
        "g",
    )
    .unwrap();
    s.apply_generation(&layer(), &[entry("Alpha", &["あるふぁ"], layer())], "g")
        .unwrap();
    s.apply_generation(&layer(), &[], "g").unwrap();
    assert_eq!(s.entries(&Layer::project("beta")).unwrap().len(), 1);
    assert_eq!(s.layer_version(&Layer::project("beta")).unwrap(), 1);
}

#[test]
fn layer_version_and_summaries() {
    let s = mem();
    assert_eq!(s.layer_version(&layer()).unwrap(), 0);
    s.apply_generation(
        &layer(),
        &[
            entry("A", &["えー"], layer()),
            entry("B", &["びー"], layer()),
        ],
        "g",
    )
    .unwrap();
    s.set_entry_enabled(&layer(), "B", "びー", false).unwrap();
    s.apply_generation(
        &Layer::global(),
        &[entry("C", &["しー"], Layer::global())],
        "g",
    )
    .unwrap();
    let sums = s.list_layers().unwrap();
    assert_eq!(sums.len(), 2);
    let p = sums.iter().find(|l| l.layer == layer()).unwrap();
    assert_eq!((p.entries, p.enabled_entries), (2, 1));
    assert!(p.version >= 1);
    assert!(p.updated_at.is_some());
    let g = sums.iter().find(|l| l.layer == Layer::global()).unwrap();
    assert_eq!((g.entries, g.enabled_entries, g.version), (1, 1, 1));
}

#[test]
fn entry_with_duplicate_kana_keeps_first_occurrence() {
    let s = mem();
    let e = DictEntry {
        surface: "Dup".into(),
        readings: vec![
            Reading::new("だぶ", ReadingSource::Lexicon, 0.9).unwrap(),
            Reading::new("ダブ", ReadingSource::Rule, 0.1).unwrap(),
        ],
        kind: TermKind::Other,
        layer: layer(),
        weight: 0.5,
        provenance: vec![],
        enabled: true,
        comment: None,
    };
    s.apply_generation(&layer(), &[e], "g").unwrap();
    let got = &s.entries(&layer()).unwrap()[0];
    assert_eq!(got.readings.len(), 1);
    assert_eq!(got.readings[0].source, ReadingSource::Lexicon);
}
