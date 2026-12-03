//! Context-aware candidate ranking for KotoScope.
//!
//! This crate is the IME hot path: on every key stroke the front-end calls
//! [`CandidateIndex::lookup`] with the current reading and the [`ActiveContext`]
//! (project / app / role). The crate performs no I/O; callers build an immutable
//! [`CandidateIndex`] snapshot from [`DictEntry`] values and publish it through a
//! [`SharedIndex`], which can be swapped atomically while readers keep running.
//!
//! Information separation is enforced here: a layer that is not visible in the
//! current context (see [`layer_visible`]) never contributes a candidate.
//!
//! See `README.md` for the scoring formula.
//!
//! [`ActiveContext`]: kotoscope_core::ActiveContext
//! [`DictEntry`]: kotoscope_core::DictEntry

mod candidate;
mod config;
mod history;
mod index;
mod shared;
mod visibility;

pub use candidate::{Candidate, MatchMode};
pub use config::{role_kind_affinity, RankingConfig};
pub use history::{InMemoryHistory, NoHistory, SelectionHistory};
pub use index::CandidateIndex;
pub use shared::SharedIndex;
pub use visibility::layer_visible;
