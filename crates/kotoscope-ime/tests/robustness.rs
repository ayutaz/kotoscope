//! Property tests: the composer never panics and keeps its invariants.

mod common;

use common::*;
use kotoscope_core::InputSensitivity;
use kotoscope_ime::{romaji, ComposerConfig, MAX_PREEDIT_CHARS};
use kotoscope_protocol::{CompositionState, Key, KeyEvent, Modifiers};
use proptest::prelude::*;

fn check(st: &CompositionState) -> Result<(), TestCaseError> {
    let len = st.preedit().chars().count() as u32;
    prop_assert!(st.cursor <= len, "cursor {} > len {}", st.cursor, len);
    if let Some(w) = &st.candidates {
        prop_assert!((w.selected as usize) < w.items.len());
        prop_assert!(st.segments.iter().filter(|s| s.focused).count() == 1);
    }
    if !st.consumed {
        prop_assert!(st.commit.is_none());
    }
    Ok(())
}

fn any_key() -> impl Strategy<Value = Key> {
    prop_oneof![
        8 => proptest::char::range(' ', '~').prop_map(Key::Char),
        1 => proptest::char::range('ぁ', 'ん').prop_map(Key::Char),
        1 => Just(Key::Backspace),
        1 => Just(Key::Delete),
        1 => Just(Key::Enter),
        2 => Just(Key::Space),
        1 => Just(Key::Escape),
        1 => Just(Key::Tab),
        1 => Just(Key::Left),
        1 => Just(Key::Right),
        1 => Just(Key::Up),
        1 => Just(Key::Down),
        1 => Just(Key::Home),
        1 => Just(Key::End),
        1 => Just(Key::PageUp),
        1 => Just(Key::PageDown),
        1 => Just(Key::F6),
        1 => Just(Key::F7),
        1 => Just(Key::F8),
        1 => Just(Key::F9),
        1 => Just(Key::F10),
        1 => Just(Key::ToggleInputMode),
        1 => Just(Key::Eisu),
        1 => Just(Key::Kana),
    ]
}

fn any_event() -> impl Strategy<Value = KeyEvent> {
    (any_key(), any::<[bool; 4]>(), 0u8..8).prop_map(|(key, m, r)| KeyEvent {
        key,
        modifiers: Modifiers {
            shift: m[0],
            // Keep most events unmodified so that compositions actually build up.
            ctrl: m[1] && r == 0,
            alt: m[2],
            meta: m[3] && r == 1,
        },
    })
}

proptest! {
    #[test]
    fn romaji_never_panics_and_never_grows_more_than_input(s in "[ -~]{0,64}") {
        let out = romaji::romaji_to_kana(&s);
        prop_assert!(out.chars().count() <= s.chars().count());
    }

    #[test]
    fn typing_any_ascii_keeps_the_preedit_bounded(s in "[ -~]{0,400}") {
        let mut c = composer();
        for x in s.chars() {
            let st = c.handle(&ch(x));
            check(&st)?;
            prop_assert!(st.preedit().chars().count() <= MAX_PREEDIT_CHARS);
        }
    }

    #[test]
    fn any_key_sequence_keeps_invariants(evs in proptest::collection::vec(any_event(), 0..120)) {
        let mut c = composer();
        for ev in &evs {
            let st = c.handle(ev);
            check(&st)?;
            check(&c.state())?;
        }
        let st = c.commit_all();
        check(&st)?;
        prop_assert!(c.state().segments.is_empty());
    }

    #[test]
    fn live_conversion_keeps_invariants(evs in proptest::collection::vec(any_event(), 0..80)) {
        let mut c = composer_with(ComposerConfig { live_conversion: true, ..ComposerConfig::default() });
        for ev in &evs {
            check(&c.handle(ev))?;
        }
    }

    #[test]
    fn sensitive_mode_consumes_nothing(evs in proptest::collection::vec(any_event(), 0..40)) {
        let mut c = composer();
        c.set_sensitivity(InputSensitivity::Sensitive);
        for ev in &evs {
            let st = c.handle(ev);
            prop_assert!(!st.consumed);
            prop_assert!(st.segments.is_empty());
        }
    }
}
