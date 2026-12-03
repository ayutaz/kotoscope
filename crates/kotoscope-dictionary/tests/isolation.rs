//! Project isolation: what is stored for project A must never surface for project B.
mod common;

use common::*;
use kotoscope_core::Layer;
use kotoscope_dictionary::FingerprintRecord;
use std::collections::BTreeMap;

#[test]
fn project_a_data_is_invisible_from_project_b() {
    let s = mem();
    s.upsert_project(&project("alpha", "/work/alpha")).unwrap();
    s.upsert_project(&project("beta", "/work/beta")).unwrap();
    let a = Layer::project("alpha");
    let b = Layer::project("beta");
    s.apply_generation(
        &a,
        &[entry(
            "ProjectXSecret",
            &["ぷろじぇくとえっくす"],
            a.clone(),
        )],
        "g",
    )
    .unwrap();
    s.apply_generation(&b, &[entry("BetaThing", &["べーたしんぐ"], b.clone())], "g")
        .unwrap();
    s.record_selection(
        &ctx(Some("alpha")),
        "ぷろじぇくとえっくす",
        "ProjectXSecret",
    )
    .unwrap();
    let mut fps = BTreeMap::new();
    fps.insert(
        "secret/plan.md".to_string(),
        FingerprintRecord {
            size: 1,
            modified_unix_ms: 2,
            sha256: "00".repeat(32),
        },
    );
    s.save_fingerprints(&pid("alpha"), &fps).unwrap();

    // The layers project B would use while typing.
    let b_layers = [Layer::global(), Layer::user(), b.clone()];

    // lookup (exact and prefix)
    assert!(s
        .lookup_reading("ぷろじぇくとえっくす", &b_layers, false, 10)
        .unwrap()
        .is_empty());
    assert!(s
        .lookup_reading("ぷろ", &b_layers, true, 10)
        .unwrap()
        .is_empty());
    // search
    assert!(s
        .search("ProjectX", Some(&b_layers), 10)
        .unwrap()
        .is_empty());
    assert!(s
        .search("ぷろじぇ", Some(&b_layers), 10)
        .unwrap()
        .is_empty());
    // bulk load
    assert!(s
        .entries_for_layers(&b_layers)
        .unwrap()
        .iter()
        .all(|e| e.surface != "ProjectXSecret"));
    // learning
    assert!(s
        .selection_counts(&ctx(Some("beta")), "ぷろじぇくとえっくす")
        .unwrap()
        .is_empty());
    // fingerprints
    assert!(s.load_fingerprints(&pid("beta")).unwrap().is_empty());
    // export
    let mut out = Vec::new();
    s.export_jsonl(&b_layers, &mut out).unwrap();
    let text = String::from_utf8(out).unwrap();
    assert!(text.contains("BetaThing"));
    assert!(!text.contains("ProjectXSecret"));
    assert!(!text.contains("alpha"));

    // Sanity: A does see its own data.
    assert_eq!(s.lookup_reading("ぷろ", &[a], true, 10).unwrap().len(), 1);
}
