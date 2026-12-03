//! KotoScope core: shared domain types, structured errors and text normalization.
//!
//! Every other crate depends on this one. Keep it free of I/O and heavy dependencies so
//! that it can be linked into the native IME front-ends (TSF / InputMethodKit) as well.

pub mod context;
pub mod document;
pub mod error;
pub mod kana;
pub mod layer;
pub mod term;

pub use context::{ActiveContext, AppId, InputSensitivity, ProjectId, Role};
pub use document::{DocKind, Document};
pub use error::{ErrorCode, KotoError, Result};
pub use layer::{Layer, LayerKind};
pub use term::{DictEntry, Provenance, Reading, ReadingSource, Term, TermKind};
