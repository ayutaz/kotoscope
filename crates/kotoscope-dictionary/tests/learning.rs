mod common;

use common::*;
use kotoscope_core::{ErrorCode, InputSensitivity};
use kotoscope_dictionary::ResetScope;

#[test]
fn learning_is_refused_outside_normal_fields() {
    let s = mem();
    for sens in [InputSensitivity::Sensitive, InputSensitivity::Unknown] {
        let mut c = ctx(Some("alpha"));
        c.sensitivity = sens;
        assert!(!s.record_selection(&c, "ぱすわーど", "Password").unwrap());
    }
    assert!(s
        .selection_counts(&ctx(Some("alpha")), "ぱすわーど")
        .unwrap()
        .is_empty());
    assert_eq!(s.reset_learning(ResetScope::All).unwrap(), 0);
}

#[test]
fn selections_are_counted_and_sorted() {
    let s = mem();
    let c = ctx(None);
    assert!(s.record_selection(&c, "きかい", "機械").unwrap());
    assert!(s.record_selection(&c, "キカイ", "機会").unwrap());
    assert!(s.record_selection(&c, "きかい", "機会").unwrap());
    assert!(s.record_selection(&c, "きかい", "奇怪").unwrap());
    assert_eq!(
        s.selection_counts(&c, "きかい").unwrap(),
        vec![
            ("機会".to_string(), 2),
            ("奇怪".to_string(), 1),
            ("機械".to_string(), 1)
        ]
    );
}

#[test]
fn learning_is_isolated_per_project() {
    let s = mem();
    s.record_selection(&ctx(Some("alpha")), "きかい", "機械")
        .unwrap();
    assert!(s
        .selection_counts(&ctx(Some("beta")), "きかい")
        .unwrap()
        .is_empty());
    assert!(s.selection_counts(&ctx(None), "きかい").unwrap().is_empty());
    s.record_selection(&ctx(None), "きかい", "機会").unwrap();
    assert_eq!(
        s.selection_counts(&ctx(Some("alpha")), "きかい").unwrap(),
        vec![("機械".to_string(), 1)]
    );
}

#[test]
fn reset_learning_by_scope() {
    let s = mem();
    s.record_selection(&ctx(Some("alpha")), "あ", "亜").unwrap();
    s.record_selection(&ctx(Some("alpha")), "い", "伊").unwrap();
    s.record_selection(&ctx(Some("beta")), "あ", "阿").unwrap();
    s.record_selection(&ctx(None), "あ", "吾").unwrap();
    assert_eq!(
        s.reset_learning(ResetScope::Project(pid("alpha"))).unwrap(),
        2
    );
    assert_eq!(s.reset_learning(ResetScope::Global).unwrap(), 1);
    assert_eq!(
        s.selection_counts(&ctx(Some("beta")), "あ").unwrap().len(),
        1
    );
    assert_eq!(s.reset_learning(ResetScope::All).unwrap(), 1);
}

#[test]
fn record_selection_validates_input() {
    let s = mem();
    assert_eq!(
        s.record_selection(&ctx(None), "abc", "x").unwrap_err().code,
        ErrorCode::InvalidInput
    );
    assert_eq!(
        s.record_selection(&ctx(None), "あ", " ").unwrap_err().code,
        ErrorCode::InvalidInput
    );
}
