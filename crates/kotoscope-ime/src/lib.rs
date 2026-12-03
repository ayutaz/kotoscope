//! KotoScope IME input state machine, shared by the native front-ends
//! (Windows TSF via `kotoscope-server`, possibly macOS InputMethodKit).
//!
//! - [`romaji`]: romaji → kana conversion with KotoScope's own table.
//! - [`Composer`]: the state machine (`Empty → Composing → Converting → commit`).
//!   `handle(&KeyEvent) -> CompositionState` uses the `kotoscope-protocol` types.
//! - [`ConversionEngine`] / [`CandidateSource`]: where candidates come from.
//!   [`DictionaryEngine`] converts only words the KotoScope dictionary knows
//!   (no general kana-kanji conversion, see ADR-0007).
//!
//! The crate performs no I/O and stores nothing; learning is left to the caller through
//! [`CommitObserver`].
//!
//! ```
//! use kotoscope_ime::{Composer, DictionaryEngine, MemorySource};
//! use kotoscope_protocol::{Key, KeyEvent, Modifiers};
//!
//! let mut dict = MemorySource::new();
//! dict.insert("せってい", "設定").insert_ascii("kubernetes", "Kubernetes");
//! let mut ime = Composer::new(DictionaryEngine::new(dict));
//! let press = |k| KeyEvent { key: k, modifiers: Modifiers::default() };
//!
//! for c in "kubernetesnosettei".chars() {
//!     ime.handle(&press(Key::Char(c)));
//! }
//! assert_eq!(ime.state().preedit(), "くべrねてsのせってい");
//! assert_eq!(ime.handle(&press(Key::Space)).preedit(), "Kubernetesの設定");
//! assert_eq!(ime.handle(&press(Key::Enter)).commit.as_deref(), Some("Kubernetesの設定"));
//! ```

pub mod composer;
pub mod engine;
mod plan;
pub mod romaji;
pub mod width;

pub use composer::{CommitObserver, Composer, ComposerConfig, Phase, MAX_PREEDIT_CHARS};
pub use engine::{
    CandidateSource, ConversionEngine, DictionaryEngine, MemorySource, SegmentCandidates,
};
