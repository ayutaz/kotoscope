//! Scenario ("snapshot-like") tests of the composer.

mod common;

use std::sync::{Arc, Mutex};

use common::*;
use kotoscope_core::InputSensitivity;
use kotoscope_ime::{CandidateSource, ComposerConfig, Phase};
use kotoscope_protocol::{InputMode, Key};

fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| x.to_string()).collect()
}

#[test]
fn kubernetes_no_settei_is_split_into_english_particle_and_dictionary_word() {
    let mut c = composer();
    let st = typ(&mut c, "kubernetesnosettei");
    assert_eq!(st.preedit(), "くべrねてsのせってい");
    assert_eq!(st.cursor, 11);

    let st = c.handle(&key(Key::Space));
    assert!(st.consumed);
    assert_eq!(texts(&st), s(&["Kubernetes", "の", "設定"]));
    assert_eq!(readings(&st), s(&["kubernetes", "の", "せってい"]));
    assert_eq!(focused(&st), [true, false, false]);
    assert!(st.segments.iter().all(|x| x.converted));
    assert!(st.candidates.is_none());
    assert_eq!(st.cursor, "Kubernetes".chars().count() as u32);

    let st = c.handle(&key(Key::Space));
    assert_eq!(
        surfaces(&st),
        s(&[
            "Kubernetes",
            "kubernetes",
            "ｋｕｂｅｒｎｅｔｅｓ",
            "くべrねてs"
        ])
    );
    assert_eq!(st.candidates.as_ref().map(|w| w.selected), Some(1));
    assert_eq!(texts(&st)[0], "kubernetes");

    let st = c.handle(&key(Key::Enter));
    assert_eq!(st.commit.as_deref(), Some("kubernetesの設定"));
    assert_eq!(c.phase(), Phase::Empty);
}

#[test]
fn unknown_english_word_is_offered_as_typed_first() {
    let mut c = composer();
    let st = typ(&mut c, "kubernet");
    assert_eq!(st.preedit(), "くべrねt");
    let st = c.handle(&key(Key::Space));
    assert_eq!(texts(&st), s(&["kubernet"]));
    let st = c.handle(&key(Key::Space));
    let cands = surfaces(&st);
    assert_eq!(cands[0], "kubernet");
    assert!(cands.contains(&"Kubernetes".to_string()), "{cands:?}");
    assert!(cands.contains(&"くべrねt".to_string()), "{cands:?}");
}

#[test]
fn english_word_found_inside_japanese_text() {
    let mut c = composer();
    typ(&mut c, "githubnosettei");
    let st = c.handle(&key(Key::Space));
    assert_eq!(texts(&st), s(&["GitHub", "の", "設定"]));
}

#[test]
fn two_english_words_are_separate_segments() {
    let mut c = composer();
    typ(&mut c, "kubernetesgithub");
    let st = c.handle(&key(Key::Space));
    assert_eq!(texts(&st), s(&["Kubernetes", "GitHub"]));
}

#[test]
fn valid_romaji_is_not_mistaken_for_english() {
    // "make" is valid romaji (まけ): kana first, the English word only as a later candidate.
    let mut c = composer();
    typ(&mut c, "make");
    let st = c.handle(&key(Key::Space));
    assert_eq!(texts(&st), s(&["まけ"]));
    let st = c.handle(&key(Key::Space));
    let cands = surfaces(&st);
    assert_eq!(cands[0], "まけ");
    let make = cands
        .iter()
        .position(|x| x == "Make")
        .expect("Make offered");
    let kata = cands
        .iter()
        .position(|x| x == "マケ")
        .expect("katakana offered");
    assert!(kata < make, "{cands:?}");

    // A prefix-only ASCII match never turns valid romaji into English.
    let mut c = composer();
    typ(&mut c, "kubesettei");
    let st = c.handle(&key(Key::Space));
    assert_eq!(texts(&st), s(&["くべ", "設定"]));
    let st = c.handle(&key(Key::Space));
    assert!(!surfaces(&st).contains(&"Kubernetes".to_string()));

    // Words in the dictionary still convert normally.
    let mut c = composer();
    typ(&mut c, "kaisha");
    let st = c.handle(&key(Key::Space));
    assert_eq!(texts(&st), s(&["会社"]));
}

#[test]
fn english_detection_stops_at_punctuation() {
    let mut c = composer();
    typ(&mut c, "a,kubernet");
    let st = c.handle(&key(Key::Space));
    assert_eq!(st.preedit(), "あ、kubernet");
    assert_eq!(texts(&st).last().map(String::as_str), Some("kubernet"));
}

#[test]
fn shift_letter_starts_direct_ascii_input() {
    let mut c = composer();
    let st = typ(&mut c, "Hello");
    assert_eq!(st.preedit(), "Hello");
    c.handle(&key(Key::Space));
    let st = typ(&mut c, "world");
    assert_eq!(st.preedit(), "Hello world");
    let st = c.handle(&key(Key::Enter));
    assert_eq!(st.commit.as_deref(), Some("Hello world"));
    // Next composition is back to romaji.
    let st = typ(&mut c, "ka");
    assert_eq!(st.preedit(), "か");
}

#[test]
fn uppercase_in_the_middle_switches_the_rest_to_ascii() {
    let mut c = composer();
    let st = typ(&mut c, "kaIn");
    assert_eq!(st.preedit(), "かIn");
}

#[test]
fn backspace_deletes_kana_and_pending_keys() {
    let mut c = composer();
    let st = typ(&mut c, "kyak");
    assert_eq!(st.preedit(), "きゃk");
    let st = c.handle(&key(Key::Backspace));
    assert_eq!(st.preedit(), "きゃ");
    let st = c.handle(&key(Key::Backspace));
    assert_eq!(st.preedit(), "き");
    let st = c.handle(&key(Key::Backspace));
    assert!(st.consumed);
    assert!(st.segments.is_empty());
    assert_eq!(c.phase(), Phase::Empty);
}

#[test]
fn backspace_on_part_of_a_syllable_keeps_alphanumeric_forms_right() {
    let mut c = composer();
    typ(&mut c, "kya");
    c.handle(&key(Key::Backspace));
    let st = c.handle(&key(Key::F10));
    assert_eq!(texts(&st), s(&["ki"]));
}

#[test]
fn cursor_movement_and_insertion() {
    let mut c = composer();
    typ(&mut c, "aiu");
    c.handle(&key(Key::Left));
    let st = c.handle(&key(Key::Left));
    assert_eq!(st.cursor, 1);
    let st = typ(&mut c, "ka");
    assert_eq!(st.preedit(), "あかいう");
    assert_eq!(st.cursor, 2);
    let st = typ(&mut c, "k");
    assert_eq!(st.preedit(), "あかkいう");
    assert_eq!(st.cursor, 3);
    // Moving flushes the pending consonant.
    let st = c.handle(&key(Key::Right));
    assert_eq!(st.preedit(), "あかkいう");
    assert_eq!(st.cursor, 4);
    let st = c.handle(&key(Key::Home));
    assert_eq!(st.cursor, 0);
    let st = c.handle(&key(Key::Delete));
    assert_eq!(st.preedit(), "かkいう");
    let st = c.handle(&key(Key::End));
    assert_eq!(st.cursor, 4);
    let st = c.handle(&key(Key::Right));
    assert_eq!(st.cursor, 4);
    c.handle(&key(Key::Home));
    let st = c.handle(&key(Key::Backspace));
    assert!(st.consumed);
    assert_eq!(st.preedit(), "かkいう");
}

#[test]
fn trailing_n_is_flushed_on_conversion() {
    let mut c = composer();
    typ(&mut c, "henkan");
    let st = c.handle(&key(Key::Space));
    assert_eq!(texts(&st), s(&["変換"]));
}

#[test]
fn escape_returns_from_conversion_to_composition() {
    let mut c = composer();
    typ(&mut c, "kaisha");
    c.handle(&key(Key::Space));
    let st = c.handle(&key(Key::Escape));
    assert_eq!(c.phase(), Phase::Composing);
    assert_eq!(st.preedit(), "かいしゃ");
    assert!(st.candidates.is_none());
    let st = c.handle(&key(Key::Escape));
    assert!(st.segments.is_empty());
    assert_eq!(c.phase(), Phase::Empty);
}

#[test]
fn segment_focus_and_resizing() {
    let mut c = composer();
    typ(&mut c, "kaishanotesuto");
    let st = c.handle(&key(Key::Space));
    assert_eq!(texts(&st), s(&["会社", "の", "テスト"]));

    let st = c.handle(&shift(Key::Left));
    assert_eq!(texts(&st), s(&["かいし", "ゃの", "テスト"]));
    assert_eq!(focused(&st), [true, false, false]);
    let st = c.handle(&shift(Key::Left));
    assert_eq!(texts(&st), s(&["会", "しゃの", "テスト"]));
    let st = c.handle(&shift(Key::Right));
    let st2 = c.handle(&shift(Key::Right));
    assert_eq!(texts(&st), s(&["かいし", "ゃの", "テスト"]));
    assert_eq!(texts(&st2), s(&["会社", "の", "テスト"]));

    let st = c.handle(&key(Key::Right));
    assert_eq!(focused(&st), [false, true, false]);
    let st = c.handle(&key(Key::Right));
    let st2 = c.handle(&key(Key::Right));
    assert_eq!(focused(&st), [false, false, true]);
    assert_eq!(st2, st, "focus stays on the last segment");
    assert_eq!(st.cursor, "会社のテスト".chars().count() as u32);
    // Growing the last segment is a no-op.
    let st3 = c.handle(&shift(Key::Right));
    assert_eq!(texts(&st3), texts(&st));
    let st = c.handle(&key(Key::Home));
    assert_eq!(focused(&st), [true, false, false]);
    let st = c.handle(&key(Key::End));
    assert_eq!(focused(&st), [false, false, true]);
    let st = c.handle(&key(Key::Left));
    assert_eq!(focused(&st), [false, true, false]);
    // Shrinking a one-character segment is a no-op.
    let st2 = c.handle(&shift(Key::Left));
    assert_eq!(texts(&st2), texts(&st));
    let st = c.handle(&key(Key::Enter));
    assert_eq!(st.commit.as_deref(), Some("会社のテスト"));
}

#[test]
fn candidate_navigation() {
    let mut c = composer();
    typ(&mut c, "settei");
    c.handle(&key(Key::Space));
    let st = c.handle(&key(Key::Down));
    assert_eq!(
        surfaces(&st),
        s(&["設定", "せってい", "セッテイ", "ｓｅｔｔｅｉ", "settei"])
    );
    assert_eq!(st.candidates.as_ref().map(|w| w.selected), Some(1));
    let st = c.handle(&key(Key::Up));
    assert_eq!(st.candidates.as_ref().map(|w| w.selected), Some(0));
    let st = c.handle(&key(Key::Up));
    assert_eq!(st.candidates.as_ref().map(|w| w.selected), Some(4), "wraps");
    let st = c.handle(&key(Key::Space));
    assert_eq!(st.candidates.as_ref().map(|w| w.selected), Some(0), "wraps");
    let st = c.handle(&shift(Key::Space));
    assert_eq!(texts(&st), s(&["settei"]));
    let st = c.handle(&key(Key::Tab));
    assert_eq!(texts(&st), s(&["設定"]));
    let st = c.handle(&key(Key::PageDown));
    assert_eq!(st.candidates.as_ref().map(|w| w.selected), Some(4));
    let st = c.handle(&key(Key::PageUp));
    assert_eq!(st.candidates.as_ref().map(|w| w.selected), Some(0));
    // Moving focus closes the window.
    let st = c.handle(&key(Key::Right));
    assert!(st.candidates.is_none());
}

#[test]
fn up_opens_the_window_on_the_previous_candidate() {
    let mut c = composer();
    typ(&mut c, "settei");
    c.handle(&key(Key::Space));
    let st = c.handle(&key(Key::Up));
    assert_eq!(st.candidates.as_ref().map(|w| w.selected), Some(4));
}

#[test]
fn function_keys_convert_the_whole_composition() {
    let mut c = composer();
    typ(&mut c, "kaisha");
    assert_eq!(texts(&c.handle(&key(Key::F7))), s(&["カイシャ"]));
    assert_eq!(texts(&c.handle(&key(Key::F8))), s(&["ｶｲｼｬ"]));
    assert_eq!(texts(&c.handle(&key(Key::F6))), s(&["かいしゃ"]));
    assert_eq!(texts(&c.handle(&key(Key::F9))), s(&["ｋａｉｓｈａ"]));
    assert_eq!(texts(&c.handle(&key(Key::F9))), s(&["ＫＡＩＳＨＡ"]));
    assert_eq!(texts(&c.handle(&key(Key::F10))), s(&["kaisha"]));
    assert_eq!(texts(&c.handle(&key(Key::F10))), s(&["KAISHA"]));
    assert_eq!(texts(&c.handle(&key(Key::F10))), s(&["Kaisha"]));
    assert_eq!(texts(&c.handle(&key(Key::F10))), s(&["kaisha"]));
    assert_eq!(c.phase(), Phase::Converting);
    let st = c.handle(&key(Key::Enter));
    assert_eq!(st.commit.as_deref(), Some("kaisha"));
}

#[test]
fn function_keys_use_the_typed_keys() {
    let mut c = composer();
    typ(&mut c, "kaisya");
    assert_eq!(texts(&c.handle(&key(Key::F10))), s(&["kaisya"]));
    let mut c = composer();
    typ(&mut c, "matcha");
    assert_eq!(texts(&c.handle(&key(Key::F10))), s(&["matcha"]));
}

#[test]
fn function_keys_apply_to_the_focused_segment_only() {
    let mut c = composer();
    typ(&mut c, "kaishanotesuto");
    c.handle(&key(Key::Space));
    c.handle(&key(Key::Right));
    c.handle(&key(Key::Right));
    let st = c.handle(&key(Key::F6));
    assert_eq!(texts(&st), s(&["会社", "の", "てすと"]));
    let st = c.handle(&key(Key::F10));
    assert_eq!(texts(&st), s(&["会社", "の", "tesuto"]));
}

#[test]
fn tab_shows_predictions() {
    let mut c = composer();
    let st = typ(&mut c, "sek");
    assert_eq!(st.preedit(), "せk");
    let st = c.handle(&key(Key::Tab));
    assert_eq!(surfaces(&st), s(&["設計", "設定"]));
    assert_eq!(texts(&st), s(&["設計"]));
    let st = c.handle(&key(Key::Tab));
    assert_eq!(texts(&st), s(&["設定"]));
    let st = c.handle(&key(Key::Escape));
    assert_eq!(c.phase(), Phase::Composing);
    assert_eq!(st.preedit(), "せk");
}

#[test]
fn tab_predicts_english_words_from_typed_keys() {
    let log = Arc::new(Mutex::new(Vec::new()));
    let l2 = Arc::clone(&log);
    let mut c = composer();
    c.set_commit_observer(move |r: &str, s: &str| {
        l2.lock().unwrap().push((r.to_string(), s.to_string()));
    });
    typ(&mut c, "kube");
    let st = c.handle(&key(Key::Tab));
    assert_eq!(surfaces(&st), s(&["Kubernetes"]));
    let st = c.handle(&key(Key::Enter));
    assert_eq!(st.commit.as_deref(), Some("Kubernetes"));
    assert_eq!(
        *log.lock().unwrap(),
        vec![("kubernetes".to_string(), "Kubernetes".to_string())]
    );
}

#[test]
fn tab_without_predictions_does_nothing() {
    let mut c = composer();
    typ(&mut c, "aiu");
    let st = c.handle(&key(Key::Tab));
    assert!(st.consumed);
    assert_eq!(c.phase(), Phase::Composing);
    assert_eq!(st.preedit(), "あいう");
}

#[test]
fn live_conversion_shows_the_first_candidate_while_typing() {
    let mut c = composer_with(ComposerConfig {
        live_conversion: true,
        ..ComposerConfig::default()
    });
    let st = typ(&mut c, "kaishanotesuto");
    assert_eq!(st.preedit(), "会社のテスト");
    assert!(st.segments.iter().all(|x| !x.converted));
    let st = typ(&mut c, "k");
    assert_eq!(st.preedit(), "会社のテストk");
    c.handle(&key(Key::Backspace));
    let st = c.handle(&key(Key::Enter));
    assert_eq!(st.commit.as_deref(), Some("会社のテスト"));
}

#[test]
fn live_conversion_is_off_by_default_and_can_be_toggled() {
    let mut c = composer();
    assert!(!c.config().live_conversion);
    let st = typ(&mut c, "kaisha");
    assert_eq!(st.preedit(), "かいしゃ");
    c.set_live_conversion(true);
    let st = typ(&mut c, "no");
    assert_eq!(st.preedit(), "会社の");
    // Not live while the caret is inside the composition.
    let st = c.handle(&key(Key::Left));
    assert_eq!(st.preedit(), "かいしゃの");
}

#[test]
fn commit_observer_receives_each_segment() {
    let log = Arc::new(Mutex::new(Vec::new()));
    let l2 = Arc::clone(&log);
    let mut c = composer();
    c.set_commit_observer(move |r: &str, s: &str| {
        l2.lock().unwrap().push((r.to_string(), s.to_string()));
    });
    typ(&mut c, "kubernetesnosettei");
    c.handle(&key(Key::Space));
    c.handle(&key(Key::Enter));
    typ(&mut c, "aiu");
    c.handle(&key(Key::Enter));
    assert_eq!(
        *log.lock().unwrap(),
        vec![
            ("kubernetes".to_string(), "Kubernetes".to_string()),
            ("の".to_string(), "の".to_string()),
            ("せってい".to_string(), "設定".to_string()),
            ("あいう".to_string(), "あいう".to_string()),
        ]
    );
}

#[test]
fn sensitive_fields_bypass_the_ime() {
    let log = Arc::new(Mutex::new(Vec::new()));
    let l2 = Arc::clone(&log);
    let mut c = composer();
    c.set_commit_observer(move |r: &str, s: &str| {
        l2.lock().unwrap().push((r.to_string(), s.to_string()));
    });
    typ(&mut c, "himitsu");
    c.set_sensitivity(InputSensitivity::Sensitive);
    assert_eq!(c.sensitivity(), InputSensitivity::Sensitive);
    assert_eq!(c.phase(), Phase::Empty, "composition is discarded");
    for ev in [
        ch('a'),
        key(Key::Space),
        key(Key::Enter),
        key(Key::Kana),
        key(Key::ToggleInputMode),
        key(Key::F7),
    ] {
        let st = c.handle(&ev);
        assert!(!st.consumed, "{ev:?}");
        assert!(st.segments.is_empty());
        assert_eq!(st.mode, InputMode::Direct);
    }
    assert!(log.lock().unwrap().is_empty());
    assert_eq!(c.mode(), InputMode::Hiragana, "the user's mode is kept");

    c.set_sensitivity(InputSensitivity::Normal);
    let st = typ(&mut c, "ka");
    assert_eq!(st.preedit(), "か");
    assert_eq!(st.mode, InputMode::Hiragana);
}

#[test]
fn mode_keys() {
    let mut c = composer();
    typ(&mut c, "kaisha");
    let st = c.handle(&key(Key::Eisu));
    assert!(st.consumed);
    assert_eq!(
        st.commit.as_deref(),
        Some("かいしゃ"),
        "switching off commits"
    );
    assert_eq!(st.mode, InputMode::Direct);
    assert!(!c.handle(&ch('a')).consumed);
    assert!(c.handle(&key(Key::Eisu)).consumed);
    let st = c.handle(&key(Key::Kana));
    assert_eq!(st.mode, InputMode::Hiragana);
    assert!(st.consumed);
    let st = c.handle(&ctrl(Key::ToggleInputMode));
    assert_eq!(st.mode, InputMode::Direct);
    let st = c.handle(&key(Key::ToggleInputMode));
    assert_eq!(st.mode, InputMode::Hiragana);
}

#[test]
fn katakana_mode() {
    let mut c = composer();
    let st = c.set_mode(InputMode::Katakana);
    assert_eq!(st.mode, InputMode::Katakana);
    let st = typ(&mut c, "ra-men");
    assert_eq!(st.preedit(), "ラーメn");
    assert_eq!(st.segments[0].reading, "らーめn");
    let st = c.handle(&key(Key::Enter));
    assert_eq!(st.commit.as_deref(), Some("ラーメン"));
    // Kana key returns to hiragana, keeping the composition.
    typ(&mut c, "ka");
    let st = c.handle(&key(Key::Kana));
    assert_eq!(st.preedit(), "か");
    assert_eq!(c.mode(), InputMode::Hiragana);
    let st = c.set_mode(InputMode::Direct);
    assert_eq!(st.commit.as_deref(), Some("か"));
}

#[test]
fn typing_while_converting_commits_first() {
    let mut c = composer();
    typ(&mut c, "kaisha");
    c.handle(&key(Key::Space));
    let st = c.handle(&ch('n'));
    assert_eq!(st.commit.as_deref(), Some("会社"));
    assert_eq!(st.preedit(), "n");
    assert_eq!(c.phase(), Phase::Composing);
}

#[test]
fn ctrl_and_meta_shortcuts_pass_through_without_touching_the_composition() {
    let mut c = composer();
    typ(&mut c, "ka");
    let st = c.handle(&ctrl(Key::Char('s')));
    assert!(!st.consumed);
    assert_eq!(st.preedit(), "か");
    let st = c.handle(&meta(Key::Char('z')));
    assert!(!st.consumed);
    assert_eq!(c.phase(), Phase::Composing);
}

#[test]
fn preedit_is_capped() {
    let mut c = composer();
    let st = typ(&mut c, &"a".repeat(300));
    assert_eq!(
        st.preedit().chars().count(),
        kotoscope_ime::MAX_PREEDIT_CHARS
    );
    let st = typ(&mut c, "kakikukeko");
    assert_eq!(
        st.preedit().chars().count(),
        kotoscope_ime::MAX_PREEDIT_CHARS
    );

    let mut c = composer_with(ComposerConfig {
        max_preedit_chars: 3,
        ..ComposerConfig::default()
    });
    let st = typ(&mut c, "Abcdef");
    assert_eq!(st.preedit(), "Abc");
}

#[test]
fn commit_all_and_reset() {
    let mut c = composer();
    assert_eq!(c.commit_all().commit, None);
    typ(&mut c, "kaishan");
    let st = c.commit_all();
    assert_eq!(st.commit.as_deref(), Some("かいしゃん"));
    assert_eq!(c.phase(), Phase::Empty);
    typ(&mut c, "kaisha");
    c.handle(&key(Key::Space));
    let st = c.commit_all();
    assert_eq!(st.commit.as_deref(), Some("会社"));
    typ(&mut c, "kaisha");
    let st = c.reset();
    assert!(st.segments.is_empty());
    assert_eq!(st.commit, None);
    assert_eq!(c.phase(), Phase::Empty);
}

#[test]
fn digits_and_symbols_are_composed() {
    let mut c = composer();
    let st = typ(&mut c, "v1.2");
    assert_eq!(st.preedit(), "v1。2");
}

#[test]
fn engine_accessor() {
    let c = composer();
    assert_eq!(c.engine().source().lookup_ascii("git", 1)[0].surface, "Git");
}
