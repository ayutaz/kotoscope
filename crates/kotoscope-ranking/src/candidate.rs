//! Lookup results.

use kotoscope_core::{Layer, TermKind};

/// How the query reading is matched against indexed readings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MatchMode {
    /// Only readings equal to the query.
    Exact,
    /// Readings starting with the query (includes exact matches, which rank higher).
    Prefix,
}

/// A ranked conversion candidate.
#[derive(Debug, Clone, PartialEq)]
pub struct Candidate {
    /// Text inserted when the candidate is committed.
    pub surface: String,
    /// The indexed reading that matched the query.
    pub reading: String,
    /// Kind of the term (used for role affinity and UI hints).
    pub kind: TermKind,
    /// Layer the winning entry came from.
    pub layer: Layer,
    /// Final score; results are ordered by descending score.
    pub score: f32,
    /// `true` when `reading` equals the query exactly.
    pub exact: bool,
}
