//! State-transition table: every phase × every key.

mod common;

use common::*;
use kotoscope_ime::Phase;
use kotoscope_protocol::{Key, KeyEvent};

#[derive(Debug, Clone, Copy)]
enum Setup {
    Empty,
    /// "kaki" → かき
    Composing,
    /// "Ab" (started with Shift: direct ASCII composition)
    AsciiComposing,
    /// "kaisha" + Space → 会社 (window closed)
    Converting,
    /// "kaisha" + Space + Space (window open)
    ConvertingWindow,
}

fn setup(s: Setup) -> TestComposer {
    let mut c = composer();
    match s {
        Setup::Empty => {}
        Setup::Composing => {
            typ(&mut c, "kaki");
        }
        Setup::AsciiComposing => {
            typ(&mut c, "Ab");
        }
        Setup::Converting => {
            typ(&mut c, "kaisha");
            c.handle(&key(Key::Space));
        }
        Setup::ConvertingWindow => {
            typ(&mut c, "kaisha");
            c.handle(&key(Key::Space));
            c.handle(&key(Key::Space));
        }
    }
    c
}

fn keys() -> Vec<(&'static str, KeyEvent)> {
    vec![
        ("char", key(Key::Char('a'))),
        ("backspace", key(Key::Backspace)),
        ("delete", key(Key::Delete)),
        ("enter", key(Key::Enter)),
        ("space", key(Key::Space)),
        ("shift+space", shift(Key::Space)),
        ("escape", key(Key::Escape)),
        ("tab", key(Key::Tab)),
        ("left", key(Key::Left)),
        ("right", key(Key::Right)),
        ("shift+left", shift(Key::Left)),
        ("shift+right", shift(Key::Right)),
        ("up", key(Key::Up)),
        ("down", key(Key::Down)),
        ("home", key(Key::Home)),
        ("end", key(Key::End)),
        ("pageup", key(Key::PageUp)),
        ("pagedown", key(Key::PageDown)),
        ("f6", key(Key::F6)),
        ("f7", key(Key::F7)),
        ("f8", key(Key::F8)),
        ("f9", key(Key::F9)),
        ("f10", key(Key::F10)),
        ("ctrl+c", ctrl(Key::Char('c'))),
        ("meta+v", meta(Key::Char('v'))),
        ("ctrl+enter", ctrl(Key::Enter)),
    ]
}

use Phase::{Composing as C, Converting as V, Empty as E};

/// (consumed, phase after) for each key in `keys()` order.
fn expected(s: Setup) -> Vec<(bool, Phase)> {
    match s {
        Setup::Empty => {
            let mut v = vec![(true, C)];
            v.extend(std::iter::repeat_n((false, E), 25));
            v
        }
        Setup::Composing => vec![
            (true, C), // char
            (true, C), // backspace (かき → か)
            (true, C), // delete at end
            (true, E), // enter commits
            (true, V), // space converts
            (true, V), // shift+space converts
            (true, E), // escape clears
            (true, C), // tab: no prediction for かき
            (true, C),
            (true, C),
            (true, C),
            (true, C),
            (true, C),
            (true, C),
            (true, C),
            (true, C),
            (true, C),
            (true, C),
            (true, V), // f6..f10
            (true, V),
            (true, V),
            (true, V),
            (true, V),
            (false, C), // ctrl / meta pass through
            (false, C),
            (false, C),
        ],
        Setup::AsciiComposing => vec![
            (true, C), // char
            (true, C), // backspace
            (true, C), // delete
            (true, E), // enter
            (true, C), // space inserts a space
            (true, C), // shift+space inserts a space
            (true, E), // escape
            (true, C), // tab: no prediction for "Ab"
            (true, C),
            (true, C),
            (true, C),
            (true, C),
            (true, C),
            (true, C),
            (true, C),
            (true, C),
            (true, C),
            (true, C),
            (true, V),
            (true, V),
            (true, V),
            (true, V),
            (true, V),
            (false, C),
            (false, C),
            (false, C),
        ],
        Setup::Converting | Setup::ConvertingWindow => vec![
            (true, C), // char commits and starts a new composition
            (true, C), // backspace cancels the conversion
            (true, V), // delete: no-op
            (true, E), // enter commits
            (true, V),
            (true, V),
            (true, C), // escape back to composing
            (true, V),
            (true, V),
            (true, V),
            (true, V),
            (true, V),
            (true, V),
            (true, V),
            (true, V),
            (true, V),
            (true, V),
            (true, V),
            (true, V),
            (true, V),
            (true, V),
            (true, V),
            (true, V),
            (false, V),
            (false, V),
            (false, V),
        ],
    }
}

#[test]
fn every_phase_times_every_key() {
    for s in [
        Setup::Empty,
        Setup::Composing,
        Setup::AsciiComposing,
        Setup::Converting,
        Setup::ConvertingWindow,
    ] {
        let exp = expected(s);
        let ks = keys();
        assert_eq!(exp.len(), ks.len(), "table size for {s:?}");
        for ((name, ev), (consumed, phase)) in ks.into_iter().zip(exp) {
            let mut c = setup(s);
            let before = c.state();
            let st = c.handle(&ev);
            assert_eq!(st.consumed, consumed, "{s:?} + {name}: consumed");
            assert_eq!(c.phase(), phase, "{s:?} + {name}: phase");
            if !consumed {
                assert_eq!(
                    st.segments, before.segments,
                    "{s:?} + {name}: passthrough changed state"
                );
                assert_eq!(st.commit, None, "{s:?} + {name}: passthrough committed");
            }
        }
    }
}

#[test]
fn setups_are_in_the_expected_phase() {
    assert_eq!(setup(Setup::Empty).phase(), E);
    assert_eq!(setup(Setup::Composing).phase(), C);
    assert_eq!(setup(Setup::AsciiComposing).phase(), C);
    assert_eq!(setup(Setup::Converting).phase(), V);
    assert!(setup(Setup::Converting).state().candidates.is_none());
    assert!(setup(Setup::ConvertingWindow).state().candidates.is_some());
}

#[test]
fn enter_commits_the_visible_text() {
    let mut c = setup(Setup::Composing);
    assert_eq!(c.handle(&key(Key::Enter)).commit.as_deref(), Some("かき"));
    let mut c = setup(Setup::Converting);
    let st = c.handle(&key(Key::Enter));
    assert_eq!(st.commit.as_deref(), Some("会社"));
    assert!(st.segments.is_empty());
    let mut c = setup(Setup::AsciiComposing);
    assert_eq!(c.handle(&key(Key::Enter)).commit.as_deref(), Some("Ab"));
}
