//! Selection history (learning) used as a ranking signal.

use kotoscope_core::ActiveContext;
use std::collections::HashMap;

/// Source of "how often did the user pick `surface` for `reading`".
///
/// Implementations are called once per visible candidate on every lookup, so
/// `count` must be cheap and must not allocate.
pub trait SelectionHistory {
    /// Number of times `surface` was committed for `reading`.
    fn count(&self, reading: &str, surface: &str) -> u32;
}

/// A history that never learned anything.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoHistory;

impl SelectionHistory for NoHistory {
    fn count(&self, _reading: &str, _surface: &str) -> u32 {
        0
    }
}

/// In-memory history keyed by reading, then surface (lookups do not allocate).
#[derive(Debug, Clone, Default)]
pub struct InMemoryHistory {
    map: HashMap<String, HashMap<String, u32>>,
}

impl InMemoryHistory {
    /// Creates an empty history.
    pub fn new() -> Self {
        Self::default()
    }

    /// Records one selection of `surface` for `reading` (saturating).
    pub fn record(&mut self, reading: &str, surface: &str) {
        let Some(per_reading) = self.map.get_mut(reading) else {
            let first = HashMap::from([(surface.to_owned(), 1)]);
            self.map.insert(reading.to_owned(), first);
            return;
        };
        match per_reading.get_mut(surface) {
            Some(n) => *n = n.saturating_add(1),
            None => {
                per_reading.insert(surface.to_owned(), 1);
            }
        }
    }

    /// Records the selection only if `ctx.sensitivity` allows learning.
    /// Returns `true` when it was recorded.
    pub fn record_if_allowed(&mut self, ctx: &ActiveContext, reading: &str, surface: &str) -> bool {
        if !ctx.sensitivity.allows_learning() {
            return false;
        }
        self.record(reading, surface);
        true
    }

    /// Number of distinct `(reading, surface)` pairs recorded.
    pub fn len(&self) -> usize {
        self.map.values().map(HashMap::len).sum()
    }

    /// `true` when nothing has been recorded.
    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    /// Forgets everything.
    pub fn clear(&mut self) {
        self.map.clear();
    }
}

impl SelectionHistory for InMemoryHistory {
    fn count(&self, reading: &str, surface: &str) -> u32 {
        self.map
            .get(reading)
            .and_then(|m| m.get(surface))
            .copied()
            .unwrap_or(0)
    }
}
