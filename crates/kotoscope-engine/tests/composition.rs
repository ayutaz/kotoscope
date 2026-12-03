//! Engine-side composition (Windows front-end): Key / Reset / SetMode / SelectCandidate /
//! SetConfig / CommitComposition, driven by `kotoscope-ime` with the KotoScope dictionaries.

mod common;

use common::*;
use kotoscope_core::{ErrorCode, InputSensitivity};
use kotoscope_protocol::{InputMode, Key, KeyEvent, Modifiers, Request, Response};

fn alpha_engine(fx: &Fixture) -> kotoscope_engine::Engine {
    fx.activate("alpha");
    let mut e = fx.engine();
    normal(&mut e);
    e
}

#[test]
fn project_terms_convert_and_commit_learns() {
    let fx = Fixture::new();
    let mut e = alpha_engine(&fx);
    let s = type_str(&mut e, "kotosuko-pu");
    assert!(s.consumed);
    assert_eq!(s.preedit(), "ことすこーぷ");
    let s = key(&mut e, ev(Key::Space));
    assert_eq!(s.preedit(), "KotoScope");
    let s = key(&mut e, ev(Key::Enter));
    assert_eq!(s.commit.as_deref(), Some("KotoScope"));
    assert!(s.segments.is_empty());
    assert_eq!(
        fx.selections(Some("alpha"), "ことすこーぷ"),
        [("KotoScope".to_string(), 1)]
    );
}

#[test]
fn modeless_english_uses_the_ascii_spelling_of_dictionary_terms() {
    let fx = Fixture::new();
    let mut e = alpha_engine(&fx);
    type_str(&mut e, "kubernetes");
    let s = key(&mut e, ev(Key::Space));
    assert_eq!(s.preedit(), "Kubernetes");
    let s = key(&mut e, ev(Key::Enter));
    assert_eq!(s.commit.as_deref(), Some("Kubernetes"));
    // The typed ASCII keys are not a kana reading: nothing is learned or stored.
    assert!(fx.selections(Some("alpha"), "くばねてす").is_empty());
}

#[test]
fn general_text_is_not_converted_to_kanji_nor_stored() {
    let fx = Fixture::new();
    let mut e = alpha_engine(&fx);
    type_str(&mut e, "kyouhaiitenki");
    let s = key(&mut e, ev(Key::Space));
    // ADR-0007: dictionary-only conversion. Unknown words stay kana.
    assert_eq!(s.preedit(), "きょうはいいてんき");
    let s = key(&mut e, ev(Key::Enter));
    assert_eq!(s.commit.as_deref(), Some("きょうはいいてんき"));
    assert!(fx
        .selections(Some("alpha"), "きょうはいいてんき")
        .is_empty());
}

#[test]
fn unconsumed_keys_change_neither_commit_nor_preedit() {
    let fx = Fixture::new();
    let mut e = alpha_engine(&fx);
    let before = type_str(&mut e, "ko");
    let ctrl_c = KeyEvent {
        key: Key::Char('c'),
        modifiers: Modifiers {
            ctrl: true,
            ..Modifiers::default()
        },
    };
    let s = key(&mut e, ctrl_c);
    assert!(!s.consumed);
    assert_eq!(s.commit, None);
    assert_eq!(s.segments, before.segments);
    // With nothing composed, Enter goes to the application.
    let mut e2 = alpha_engine(&fx);
    let s = key(&mut e2, ev(Key::Enter));
    assert!(!s.consumed);
    assert_eq!(s.commit, None);
    assert!(s.segments.is_empty());
}

#[test]
fn eisu_switches_to_direct_and_kana_to_hiragana() {
    let fx = Fixture::new();
    let mut e = alpha_engine(&fx);
    type_str(&mut e, "ko");
    let s = key(&mut e, ev(Key::Eisu));
    assert!(s.consumed);
    assert_eq!(s.mode, InputMode::Direct);
    assert_eq!(s.commit.as_deref(), Some("こ"));
    let s = key(&mut e, ev(Key::Char('a')));
    assert!(!s.consumed);
    let s = key(&mut e, ev(Key::Kana));
    assert!(s.consumed);
    assert_eq!(s.mode, InputMode::Hiragana);
    assert_eq!(type_str(&mut e, "a").preedit(), "あ");
}

#[test]
fn sensitive_fields_pass_every_key_through_and_drop_the_preedit() {
    let fx = Fixture::new();
    let mut e = alpha_engine(&fx);
    type_str(&mut e, "ko");
    e.handle(set_context(None, InputSensitivity::Sensitive, None));
    let s = key(&mut e, ev(Key::Char('a')));
    assert!(!s.consumed);
    assert!(s.segments.is_empty());
    assert_eq!(s.commit, None);
    assert_eq!(s.mode, InputMode::Direct);
}

#[test]
fn unknown_fields_compose_but_never_learn() {
    let fx = Fixture::new();
    fx.activate("alpha");
    let mut e = fx.engine();
    e.handle(set_context(
        Some("notepad.exe"),
        InputSensitivity::Unknown,
        None,
    ));
    type_str(&mut e, "kotosuko-pu");
    key(&mut e, ev(Key::Space));
    let s = key(&mut e, ev(Key::Enter));
    assert_eq!(s.commit.as_deref(), Some("KotoScope"));
    assert!(fx.selections(Some("alpha"), "ことすこーぷ").is_empty());
}

#[test]
fn reset_discards_the_composition() {
    let fx = Fixture::new();
    let mut e = alpha_engine(&fx);
    type_str(&mut e, "ko");
    assert_eq!(e.handle(Request::Reset), Response::Ok);
    let s = key(&mut e, ev(Key::Char('a')));
    assert_eq!(s.preedit(), "あ");
}

#[test]
fn set_mode_switches_directly() {
    let fx = Fixture::new();
    let mut e = alpha_engine(&fx);
    let s = composition(e.handle(Request::SetMode {
        mode: InputMode::Katakana,
    }));
    assert!(s.consumed);
    assert_eq!(s.mode, InputMode::Katakana);
    assert_eq!(type_str(&mut e, "ko").preedit(), "コ");
    let s = composition(e.handle(Request::SetMode {
        mode: InputMode::Direct,
    }));
    assert_eq!(s.mode, InputMode::Direct);
    assert_eq!(s.commit.as_deref(), Some("コ"));
}

#[test]
fn select_candidate_picks_from_the_shown_window() {
    let fx = Fixture::new();
    let mut e = alpha_engine(&fx);
    // No candidate window: nothing to select.
    let s = composition(e.handle(Request::SelectCandidate { index: 0 }));
    assert!(!s.consumed);
    type_str(&mut e, "kubanetesu");
    key(&mut e, ev(Key::Space));
    let s = key(&mut e, ev(Key::Space)); // opens the window
    let window = s.candidates.expect("candidate window");
    let n = window.items.len() as u32;
    assert!(n >= 3, "{window:?}");
    for target in [n - 1, 0, 2] {
        let s = composition(e.handle(Request::SelectCandidate { index: target }));
        assert!(s.consumed);
        let w = s.candidates.unwrap();
        assert_eq!(w.selected, target);
        assert_eq!(s.segments[0].text, w.items[target as usize].surface);
    }
    let r = e.handle(Request::SelectCandidate { index: n });
    assert!(
        matches!(
            r,
            Response::Error {
                code: ErrorCode::InvalidInput,
                ..
            }
        ),
        "{r:?}"
    );
    // The error changed nothing.
    let s = key(&mut e, ev(Key::Enter));
    assert_eq!(s.commit.as_deref(), Some(window.items[2].surface.as_str()));
}

#[test]
fn set_config_toggles_live_conversion() {
    let fx = Fixture::new();
    let mut e = alpha_engine(&fx);
    assert_eq!(type_str(&mut e, "kotosuko-pu").preedit(), "ことすこーぷ");
    e.handle(Request::Reset);
    assert_eq!(
        e.handle(Request::SetConfig {
            live_conversion: Some(true)
        }),
        Response::Ok
    );
    assert_eq!(type_str(&mut e, "kotosuko-pu").preedit(), "KotoScope");
    e.handle(Request::Reset);
    // Omitted settings stay as they are.
    assert_eq!(
        e.handle(Request::SetConfig {
            live_conversion: None
        }),
        Response::Ok
    );
    assert_eq!(type_str(&mut e, "kotosuko-pu").preedit(), "KotoScope");
}

#[test]
fn commit_composition_commits_what_is_shown() {
    let fx = Fixture::new();
    let mut e = alpha_engine(&fx);
    type_str(&mut e, "kotosuko-pu");
    key(&mut e, ev(Key::Space));
    let s = composition(e.handle(Request::CommitComposition));
    assert_eq!(s.commit.as_deref(), Some("KotoScope"));
    assert!(s.segments.is_empty());
    assert_eq!(
        fx.selections(Some("alpha"), "ことすこーぷ"),
        [("KotoScope".to_string(), 1)]
    );
}

#[test]
fn composition_follows_the_session_project() {
    let fx = Fixture::new();
    let mut e = alpha_engine(&fx);
    e.handle(set_context(None, InputSensitivity::Normal, Some(&fx.beta)));
    type_str(&mut e, "kotosuko-pu");
    let s = key(&mut e, ev(Key::Space));
    assert_eq!(s.preedit(), "ことすこーぷ");
    e.handle(Request::Reset);
    type_str(&mut e, "be-tahimitsu");
    let s = key(&mut e, ev(Key::Space));
    assert_eq!(s.preedit(), "BetaSecret");
}

#[test]
fn learning_failures_never_block_the_commit_and_are_reported() {
    // The database path is unusable (a directory), so storing the selection fails.
    let fx = Fixture::empty();
    fx.write_config("version = 1\n[user]\nrole = \"engineer\"\n");
    std::fs::create_dir_all(fx.db_path()).unwrap();
    let mut e = fx.engine();
    normal(&mut e);
    type_str(&mut e, "kotorin");
    let s = key(&mut e, ev(Key::Space));
    assert_eq!(s.preedit(), "Kotlin");
    let s = key(&mut e, ev(Key::Enter));
    assert_eq!(s.commit.as_deref(), Some("Kotlin"));
    let errors = e.take_learning_errors();
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(e.take_learning_errors().is_empty());
    // An explicit Commit reports the failure in its response.
    let r = e.handle(Request::Commit {
        reading: "ことりん".into(),
        surface: "Kotlin".into(),
    });
    assert!(matches!(r, Response::Error { .. }), "{r:?}");
}
