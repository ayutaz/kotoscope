mod common;

use common::*;
use kotoscope_core::{ErrorCode, Layer};
use kotoscope_dictionary::Store;

fn seeded() -> Store {
    let s = mem();
    let g = Layer::global();
    let p = Layer::project("alpha");
    s.apply_generation(
        &g,
        &[
            entry("Kubernetes", &["くばねてす", "くーべねてぃす"], g.clone()),
            entry("Kubectl", &["くぶこんとろーる"], g.clone()),
            entry("Rust", &["らすと"], g.clone()),
        ],
        "g",
    )
    .unwrap();
    s.apply_generation(
        &p,
        &[
            entry("Kotoscope", &["ことすこーぷ"], p.clone()),
            entry("Kubeflow", &["くーべふろー"], p.clone()),
        ],
        "g",
    )
    .unwrap();
    s
}

#[test]
fn entries_are_sorted_by_surface() {
    let s = seeded();
    assert_eq!(
        surfaces(&s.entries(&Layer::global()).unwrap()),
        ["Kubectl", "Kubernetes", "Rust"]
    );
    assert!(s.entries(&Layer::user()).unwrap().is_empty());
}

#[test]
fn entries_for_layers_combines_requested_layers_only() {
    let s = seeded();
    let all = s
        .entries_for_layers(&[Layer::global(), Layer::project("alpha")])
        .unwrap();
    assert_eq!(all.len(), 5);
    let only = s.entries_for_layers(&[Layer::project("alpha")]).unwrap();
    assert_eq!(surfaces(&only), ["Kotoscope", "Kubeflow"]);
    assert!(s.entries_for_layers(&[]).unwrap().is_empty());
}

#[test]
fn lookup_exact_and_prefix() {
    let s = seeded();
    let layers = [Layer::global(), Layer::project("alpha")];
    let exact = s.lookup_reading("らすと", &layers, false, 10).unwrap();
    assert_eq!(surfaces(&exact), ["Rust"]);
    assert!(s
        .lookup_reading("らす", &layers, false, 10)
        .unwrap()
        .is_empty());

    let pre = s.lookup_reading("くー", &layers, true, 10).unwrap();
    let mut got = surfaces(&pre);
    got.sort();
    assert_eq!(got, ["Kubeflow", "Kubernetes"]);
}

#[test]
fn lookup_accepts_katakana_and_halfwidth_input() {
    let s = seeded();
    let layers = [Layer::global()];
    assert_eq!(
        surfaces(&s.lookup_reading("ラスト", &layers, false, 10).unwrap()),
        ["Rust"]
    );
    assert_eq!(
        surfaces(&s.lookup_reading("ﾗｽﾄ", &layers, false, 10).unwrap()),
        ["Rust"]
    );
}

#[test]
fn lookup_returns_each_entry_once_even_if_several_readings_match() {
    let s = mem();
    let g = Layer::global();
    s.apply_generation(&g, &[entry("Kube", &["くーべ", "くーぶ"], g.clone())], "g")
        .unwrap();
    let r = s.lookup_reading("くー", &[g], true, 10).unwrap();
    assert_eq!(surfaces(&r), ["Kube"]);
}

#[test]
fn lookup_respects_layers_limit_and_enabled() {
    let s = seeded();
    let g = [Layer::global()];
    assert!(s
        .lookup_reading("ことすこーぷ", &g, false, 10)
        .unwrap()
        .is_empty());
    assert!(s
        .lookup_reading("らすと", &[], false, 10)
        .unwrap()
        .is_empty());
    assert_eq!(s.lookup_reading("く", &g, true, 1).unwrap().len(), 1);
    assert!(s.lookup_reading("く", &g, true, 0).unwrap().is_empty());

    s.set_entry_enabled(&Layer::global(), "Rust", "らすと", false)
        .unwrap();
    assert!(s
        .lookup_reading("らすと", &g, false, 10)
        .unwrap()
        .is_empty());
}

#[test]
fn lookup_prefix_orders_shorter_readings_first() {
    let s = mem();
    let g = Layer::global();
    s.apply_generation(
        &g,
        &[
            entry("Kubernetes", &["くばねてす"], g.clone()),
            entry("Kuba", &["くば"], g.clone()),
        ],
        "g",
    )
    .unwrap();
    let r = s.lookup_reading("くば", &[g], true, 10).unwrap();
    assert_eq!(surfaces(&r), ["Kuba", "Kubernetes"]);
}

#[test]
fn lookup_rejects_invalid_reading() {
    let s = seeded();
    let err = s
        .lookup_reading("abc", &[Layer::global()], true, 10)
        .unwrap_err();
    assert_eq!(err.code, ErrorCode::InvalidInput);
}

#[test]
fn search_matches_surface_substring_case_insensitively() {
    let s = seeded();
    let r = s.search("kube", None, 10).unwrap();
    let mut got = surfaces(&r);
    got.sort();
    assert_eq!(got, ["Kubectl", "Kubeflow", "Kubernetes"]);
}

#[test]
fn search_matches_reading_given_in_katakana() {
    let s = seeded();
    let r = s.search("スコー", None, 10).unwrap();
    assert_eq!(surfaces(&r), ["Kotoscope"]);
    let r = s.search("ばねて", None, 10).unwrap();
    assert_eq!(surfaces(&r), ["Kubernetes"]);
}

#[test]
fn search_filters_layers_and_limits() {
    let s = seeded();
    let r = s.search("kube", Some(&[Layer::global()]), 10).unwrap();
    assert_eq!(r.len(), 2);
    assert_eq!(s.search("kube", None, 1).unwrap().len(), 1);
    assert!(s.search("kube", Some(&[]), 10).unwrap().is_empty());
    assert!(s.search("   ", None, 10).unwrap().is_empty());
    assert!(s.search("zzz", None, 10).unwrap().is_empty());
}

#[test]
fn search_includes_disabled_entries() {
    let s = seeded();
    s.set_entry_enabled(&Layer::global(), "Rust", "らすと", false)
        .unwrap();
    let r = s.search("rust", None, 10).unwrap();
    assert_eq!(r.len(), 1);
    assert!(!r[0].enabled);
}

#[test]
fn search_treats_like_wildcards_literally() {
    let s = seeded();
    assert!(s.search("%", None, 10).unwrap().is_empty());
    assert!(s.search("_", None, 10).unwrap().is_empty());
}

#[test]
fn search_with_zero_limit_is_empty() {
    let s = seeded();
    assert!(s.search("kube", None, 0).unwrap().is_empty());
}
