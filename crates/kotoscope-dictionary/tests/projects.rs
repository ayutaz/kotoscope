mod common;

use common::*;
use kotoscope_core::{ErrorCode, Layer, Role};
use kotoscope_dictionary::FingerprintRecord;
use std::collections::BTreeMap;

#[test]
fn upsert_get_list_roundtrip() {
    let s = mem();
    let mut a = project("alpha", "/work/alpha");
    a.role = Some(Role::Engineer);
    s.upsert_project(&a).unwrap();
    s.upsert_project(&project("beta", "/work/beta")).unwrap();
    assert_eq!(s.get_project(&pid("alpha")).unwrap(), Some(a.clone()));
    assert_eq!(s.get_project(&pid("gamma")).unwrap(), None);
    let ids: Vec<_> = s
        .list_projects()
        .unwrap()
        .into_iter()
        .map(|p| p.id.to_string())
        .collect();
    assert_eq!(ids, ["alpha", "beta"]);
}

#[test]
fn upsert_updates_fields_but_keeps_created_at() {
    let s = mem();
    s.upsert_project(&project("alpha", "/work/alpha")).unwrap();
    let mut changed = project("alpha", "/elsewhere/alpha");
    changed.name = "Renamed".into();
    changed.role = Some(Role::Marketing);
    changed.created_at = 5_000;
    changed.updated_at = 6_000;
    s.upsert_project(&changed).unwrap();
    let got = s.get_project(&pid("alpha")).unwrap().unwrap();
    assert_eq!(got.name, "Renamed");
    assert_eq!(got.root, "/elsewhere/alpha");
    assert_eq!(got.role, Some(Role::Marketing));
    assert_eq!(got.created_at, 1_000);
    assert_eq!(got.updated_at, 6_000);
}

#[test]
fn upsert_rejects_empty_name_or_root() {
    let s = mem();
    let mut p = project("alpha", "  ");
    assert_eq!(
        s.upsert_project(&p).unwrap_err().code,
        ErrorCode::InvalidInput
    );
    p.root = "/a".into();
    p.name = "".into();
    assert_eq!(
        s.upsert_project(&p).unwrap_err().code,
        ErrorCode::InvalidInput
    );
}

#[test]
fn find_project_uses_longest_prefix_on_path_boundaries() {
    let s = mem();
    s.upsert_project(&project("outer", "/a")).unwrap();
    s.upsert_project(&project("inner", "/a/b/")).unwrap();
    s.upsert_project(&project("other", "/x/y")).unwrap();
    let find = |p: &str| {
        s.find_project_for_path(p)
            .unwrap()
            .map(|r| r.id.to_string())
    };
    assert_eq!(find("/a/b/c.rs").as_deref(), Some("inner"));
    assert_eq!(find("/a/b").as_deref(), Some("inner"));
    assert_eq!(find("/a/b/").as_deref(), Some("inner"));
    assert_eq!(find("/a/bc/d.rs").as_deref(), Some("outer"));
    assert_eq!(find("/a").as_deref(), Some("outer"));
    assert_eq!(find("/ab").as_deref(), None);
    assert_eq!(find("/x/yz").as_deref(), None);
    assert_eq!(find("/z").as_deref(), None);
}

#[test]
fn find_project_handles_windows_separators_and_filesystem_root() {
    let s = mem();
    s.upsert_project(&project("win", r"C:\work\proj")).unwrap();
    let find = |p: &str| {
        s.find_project_for_path(p)
            .unwrap()
            .map(|r| r.id.to_string())
    };
    assert_eq!(find(r"C:\work\proj\src\main.rs").as_deref(), Some("win"));
    assert_eq!(find(r"C:\work\project\x").as_deref(), None);
    s.upsert_project(&project("root", "/")).unwrap();
    assert_eq!(find("/anything/here").as_deref(), Some("root"));
}

#[test]
fn remove_project_deletes_its_layer_learning_and_fingerprints_only() {
    let s = mem();
    s.upsert_project(&project("alpha", "/a")).unwrap();
    s.upsert_project(&project("beta", "/b")).unwrap();
    for id in ["alpha", "beta"] {
        s.apply_generation(
            &Layer::project(id),
            &[entry("Kotoscope", &["ことすこーぷ"], Layer::project(id))],
            "t",
        )
        .unwrap();
        s.record_selection(&ctx(Some(id)), "ことすこーぷ", "Kotoscope")
            .unwrap();
        let mut fps = BTreeMap::new();
        fps.insert(
            "src/lib.rs".to_string(),
            FingerprintRecord {
                size: 10,
                modified_unix_ms: 20,
                sha256: "ab".repeat(32),
            },
        );
        s.save_fingerprints(&pid(id), &fps).unwrap();
    }

    s.remove_project(&pid("alpha")).unwrap();

    assert_eq!(s.get_project(&pid("alpha")).unwrap(), None);
    assert!(s.entries(&Layer::project("alpha")).unwrap().is_empty());
    assert!(s.load_fingerprints(&pid("alpha")).unwrap().is_empty());
    assert!(s
        .selection_counts(&ctx(Some("alpha")), "ことすこーぷ")
        .unwrap()
        .is_empty());
    assert!(s
        .list_layers()
        .unwrap()
        .iter()
        .all(|l| l.layer != Layer::project("alpha")));

    assert_eq!(s.entries(&Layer::project("beta")).unwrap().len(), 1);
    assert_eq!(s.load_fingerprints(&pid("beta")).unwrap().len(), 1);
    assert_eq!(
        s.selection_counts(&ctx(Some("beta")), "ことすこーぷ")
            .unwrap(),
        vec![("Kotoscope".to_string(), 1)]
    );
}

#[test]
fn remove_unknown_project_is_not_found() {
    let s = mem();
    assert_eq!(
        s.remove_project(&pid("nope")).unwrap_err().code,
        ErrorCode::NotFound
    );
}
