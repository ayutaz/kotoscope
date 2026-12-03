//! Lock-free publication of index snapshots.

use crate::CandidateIndex;
use std::sync::Arc;

/// Holds the current [`CandidateIndex`] snapshot and replaces it atomically.
///
/// Readers never block: [`SharedIndex::load`] is a lock-free pointer load, and a
/// reader keeps using its snapshot even after [`SharedIndex::swap`] published a new one.
#[derive(Debug)]
pub struct SharedIndex {
    current: arc_swap::ArcSwap<CandidateIndex>,
}

impl SharedIndex {
    /// Publishes `idx` as the initial snapshot.
    pub fn new(idx: CandidateIndex) -> Self {
        Self {
            current: arc_swap::ArcSwap::from_pointee(idx),
        }
    }

    /// Returns the current snapshot.
    pub fn load(&self) -> Arc<CandidateIndex> {
        self.current.load_full()
    }

    /// Atomically replaces the snapshot; in-flight readers keep the old one.
    pub fn swap(&self, idx: CandidateIndex) {
        self.current.store(Arc::new(idx));
    }
}
