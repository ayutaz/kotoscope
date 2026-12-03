mod common;

use common::*;
use kotoscope_core::{ErrorCode, Layer, LayerKind, ReadingSource};
use kotoscope_dictionary::{Origin, ResetScope};

#[test]
fn add_user_entry_is_stored_with_user_origin_and_bumps_version() {
    let s = mem();
    s.add_user_entry(&entry("ふぉーくす", &["ふぉーくす"], Layer::user()))
        .unwrap();
    assert_eq!(
        s.entry_origin(&Layer::user(), "ふぉーくす").unwrap(),
        Some(Origin::User)
    );
    assert_eq!(s.layer_version(&Layer::user()).unwrap(), 1);
    let r = s
        .lookup_reading("ふぉーくす", &[Layer::user()], false, 5)
        .unwrap();
    assert_eq!(r.len(), 1);
}

#[test]
fn add_user_entry_overrides_generated_entry() {
    let s = mem();
    let p = Layer::project("alpha");
    s.apply_generation(&p, &[entry("Kotoscope", &["ことすこーぷ"], p.clone())], "g")
        .unwrap();
    s.add_user_entry(&entry("Kotoscope", &["こと"], p.clone()))
        .unwrap();
    let got = s.entries(&p).unwrap();
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].readings[0].kana, "こと");
    assert_eq!(s.entry_origin(&p, "Kotoscope").unwrap(), Some(Origin::User));
    assert_eq!(s.entry_origin(&p, "Missing").unwrap(), None);
}

#[test]
fn add_user_entry_validates_input() {
    let s = mem();
    let mut bad = entry("X", &["えっくす"], Layer::user());
    bad.readings[0].kana = "x".into();
    assert_eq!(
        s.add_user_entry(&bad).unwrap_err().code,
        ErrorCode::InvalidInput
    );
    let mut bad = entry("X", &["えっくす"], Layer::user());
    bad.layer = Layer {
        kind: LayerKind::App,
        scope: None,
    };
    assert_eq!(
        s.add_user_entry(&bad).unwrap_err().code,
        ErrorCode::InvalidInput
    );
    let mut bad = entry("X", &["えっくす"], Layer::user());
    bad.readings.clear();
    assert_eq!(
        s.add_user_entry(&bad).unwrap_err().code,
        ErrorCode::InvalidInput
    );
}

#[test]
fn set_entry_enabled_toggles_and_reports_missing() {
    let s = mem();
    let g = Layer::global();
    s.apply_generation(&g, &[entry("Rust", &["らすと"], g.clone())], "g")
        .unwrap();
    let v = s.layer_version(&g).unwrap();
    s.set_entry_enabled(&g, "Rust", "ラスト", false).unwrap();
    assert!(!s.entries(&g).unwrap()[0].enabled);
    assert!(s.layer_version(&g).unwrap() > v);
    s.set_entry_enabled(&g, "Rust", "らすと", true).unwrap();
    assert!(s.entries(&g).unwrap()[0].enabled);

    let err = s.set_entry_enabled(&g, "Rust", "さび", false).unwrap_err();
    assert_eq!(err.code, ErrorCode::NotFound);
    let err = s.set_entry_enabled(&g, "Go", "ごー", false).unwrap_err();
    assert_eq!(err.code, ErrorCode::NotFound);
    let err = s.set_entry_enabled(&g, "Rust", "rust", false).unwrap_err();
    assert_eq!(err.code, ErrorCode::InvalidInput);
}

#[test]
fn correct_reading_replaces_reading() {
    let s = mem();
    let g = Layer::global();
    s.apply_generation(
        &g,
        &[entry("Nginx", &["ねぎんくす", "えぬじんくす"], g.clone())],
        "g",
    )
    .unwrap();
    s.correct_reading(&g, "Nginx", "ネギンクス", "エンジンエックス")
        .unwrap();
    let e = &s.entries(&g).unwrap()[0];
    let kana: Vec<_> = e.readings.iter().map(|r| r.kana.as_str()).collect();
    assert_eq!(kana, ["えんじんえっくす", "えぬじんくす"]);
    assert_eq!(e.readings[0].source, ReadingSource::User);
    assert_eq!(e.readings[0].confidence, 1.0);
    assert!(s
        .lookup_reading("ねぎんくす", std::slice::from_ref(&g), false, 5)
        .unwrap()
        .is_empty());
    assert_eq!(
        s.lookup_reading("えんじんえっくす", &[g], false, 5)
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn correct_reading_to_existing_reading_merges() {
    let s = mem();
    let g = Layer::global();
    s.apply_generation(
        &g,
        &[entry(
            "Nginx",
            &["ねぎんくす", "えんじんえっくす"],
            g.clone(),
        )],
        "g",
    )
    .unwrap();
    s.correct_reading(&g, "Nginx", "ねぎんくす", "えんじんえっくす")
        .unwrap();
    let e = &s.entries(&g).unwrap()[0];
    let kana: Vec<_> = e.readings.iter().map(|r| r.kana.as_str()).collect();
    assert_eq!(kana, ["えんじんえっくす"]);
    assert_eq!(e.readings[0].source, ReadingSource::User);
}

#[test]
fn correct_reading_errors() {
    let s = mem();
    let g = Layer::global();
    s.apply_generation(&g, &[entry("Nginx", &["ねぎんくす"], g.clone())], "g")
        .unwrap();
    assert_eq!(
        s.correct_reading(&g, "Nginx", "なし", "あり")
            .unwrap_err()
            .code,
        ErrorCode::NotFound
    );
    assert_eq!(
        s.correct_reading(&g, "Nope", "ねぎんくす", "あり")
            .unwrap_err()
            .code,
        ErrorCode::NotFound
    );
    assert_eq!(
        s.correct_reading(&g, "Nginx", "ねぎんくす", "nginx")
            .unwrap_err()
            .code,
        ErrorCode::InvalidInput
    );
}

#[test]
fn delete_layer_removes_entries_and_bumps_version() {
    let s = mem();
    let p = Layer::project("alpha");
    s.apply_generation(
        &p,
        &[
            entry("A", &["えー"], p.clone()),
            entry("B", &["びー"], p.clone()),
        ],
        "g",
    )
    .unwrap();
    let v = s.layer_version(&p).unwrap();
    assert_eq!(s.delete_layer(&p).unwrap(), 2);
    assert!(s.entries(&p).unwrap().is_empty());
    assert!(s.layer_version(&p).unwrap() > v);
    assert!(s.generation_history(&p).unwrap().is_empty());
    assert_eq!(s.delete_layer(&Layer::project("none")).unwrap(), 0);
}

#[test]
fn purge_all_removes_everything() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("dict.sqlite");
    let s = kotoscope_dictionary::Store::open(&path).unwrap();
    s.upsert_project(&project("alpha", "/a")).unwrap();
    s.apply_generation(
        &Layer::global(),
        &[entry("Secretish", &["しーくれっと"], Layer::global())],
        "g",
    )
    .unwrap();
    s.record_selection(&ctx(None), "しーくれっと", "Secretish")
        .unwrap();
    s.purge_all().unwrap();
    assert!(s.list_projects().unwrap().is_empty());
    assert!(s.list_layers().unwrap().is_empty());
    assert!(s.search("Secret", None, 10).unwrap().is_empty());
    assert!(s
        .selection_counts(&ctx(None), "しーくれっと")
        .unwrap()
        .is_empty());
    assert_eq!(s.reset_learning(ResetScope::All).unwrap(), 0);
    drop(s);
    let bytes = std::fs::read(&path).unwrap();
    let needle = "Secretish".as_bytes();
    assert!(
        !bytes.windows(needle.len()).any(|w| w == needle),
        "purged text must not remain in the database file"
    );
}
