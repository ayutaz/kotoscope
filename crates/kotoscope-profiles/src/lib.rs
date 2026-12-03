//! Role (job) profiles, built-in role dictionaries and app profiles for KotoScope.
//!
//! - [`role_dictionary`]: built-in engineer / marketing / bizdev dictionaries
//!   (embedded with `include_str!`, no I/O).
//! - [`classify_app`] / [`classify_hint`]: map the focused app to an [`AppProfile`].
//! - [`active_layers`], [`effective_role`], [`capture_allowed`], [`learning_allowed`]:
//!   decide which dictionary layers apply and whether context may be captured.

#![warn(missing_docs)]

pub mod app;
pub mod context;
pub mod role_dict;

pub use app::{classify_app, classify_hint, AppCategory, AppProfile, ContextHint};
pub use context::{active_layers, capture_allowed, effective_role, learning_allowed};
pub use role_dict::{
    parse_role_tsv, role_dictionary, role_dictionary_source, role_label_ja, LineError,
    ParsedRoleDictionary, ROLES,
};
