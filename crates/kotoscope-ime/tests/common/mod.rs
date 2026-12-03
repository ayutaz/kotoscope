#![allow(dead_code)]

use kotoscope_ime::{Composer, ComposerConfig, DictionaryEngine, MemorySource};
use kotoscope_protocol::{CompositionState, Key, KeyEvent, Modifiers};

pub type TestComposer = Composer<DictionaryEngine<MemorySource>>;

/// Small dictionary used by the integration tests (a test implementation of
/// `CandidateSource`; not KotoScope's real dictionary).
pub fn dict() -> MemorySource {
    let mut s = MemorySource::new();
    s.insert("せってい", "設定")
        .insert("せっけい", "設計")
        .insert("かいしゃ", "会社")
        .insert("かい", "会")
        .insert("てすと", "テスト")
        .insert("へんかん", "変換")
        .insert("にほんご", "日本語")
        .insert("にほん", "日本")
        .insert_ascii("kubernetes", "Kubernetes")
        .insert_ascii("github", "GitHub")
        .insert_ascii("git", "Git")
        .insert_ascii("make", "Make");
    s
}

pub fn composer() -> TestComposer {
    Composer::new(DictionaryEngine::new(dict()))
}

pub fn composer_with(config: ComposerConfig) -> TestComposer {
    Composer::with_config(DictionaryEngine::new(dict()), config)
}

pub fn key(k: Key) -> KeyEvent {
    KeyEvent {
        key: k,
        modifiers: Modifiers::default(),
    }
}

pub fn shift(k: Key) -> KeyEvent {
    KeyEvent {
        key: k,
        modifiers: Modifiers {
            shift: true,
            ..Modifiers::default()
        },
    }
}

pub fn ctrl(k: Key) -> KeyEvent {
    KeyEvent {
        key: k,
        modifiers: Modifiers {
            ctrl: true,
            ..Modifiers::default()
        },
    }
}

pub fn meta(k: Key) -> KeyEvent {
    KeyEvent {
        key: k,
        modifiers: Modifiers {
            meta: true,
            ..Modifiers::default()
        },
    }
}

/// A printable character, with Shift set for uppercase letters (as a front-end would).
pub fn ch(c: char) -> KeyEvent {
    if c.is_ascii_uppercase() {
        shift(Key::Char(c))
    } else {
        key(Key::Char(c))
    }
}

pub fn typ(c: &mut TestComposer, s: &str) -> CompositionState {
    let mut last = c.state();
    for x in s.chars() {
        last = c.handle(&ch(x));
        assert!(last.consumed, "char {x:?} was not consumed");
    }
    last
}

pub fn texts(st: &CompositionState) -> Vec<String> {
    st.segments.iter().map(|s| s.text.clone()).collect()
}

pub fn readings(st: &CompositionState) -> Vec<String> {
    st.segments.iter().map(|s| s.reading.clone()).collect()
}

pub fn surfaces(st: &CompositionState) -> Vec<String> {
    st.candidates
        .as_ref()
        .map(|w| w.items.iter().map(|c| c.surface.clone()).collect())
        .unwrap_or_default()
}

pub fn focused(st: &CompositionState) -> Vec<bool> {
    st.segments.iter().map(|s| s.focused).collect()
}
