//! Ranking parameters.

use kotoscope_core::{LayerKind, Role, TermKind};
use std::collections::HashMap;

/// Tunable ranking parameters. See the crate `README.md` for the full formula.
#[derive(Debug, Clone, PartialEq)]
pub struct RankingConfig {
    /// Priority per layer kind (0..=255, higher wins). Missing kinds fall back to
    /// [`LayerKind::default_priority`].
    pub layer_priority: HashMap<LayerKind, u8>,
    /// Score added per priority point divided by 100 (`layer_scale * priority / 100`).
    pub layer_scale: f32,
    /// Multiplier for `DictEntry::weight` (in `[0, 1]`).
    pub entry_weight_scale: f32,
    /// Multiplier for `Reading::confidence` (in `[0, 1]`).
    pub confidence_scale: f32,
    /// Subtracted per position of the matched reading in `DictEntry::readings` (0 = best).
    pub reading_rank_penalty: f32,
    /// Subtracted from candidates whose reading only starts with the query.
    pub prefix_penalty: f32,
    /// Additionally subtracted per reading char beyond the query for prefix matches.
    pub prefix_length_penalty: f32,
    /// Multiplier for `ln(1 + selection_count)`.
    pub learning_weight: f32,
    /// Added when the term kind suits the active role (see [`role_kind_affinity`]).
    pub role_kind_boost: f32,
}

impl Default for RankingConfig {
    fn default() -> Self {
        Self {
            layer_priority: HashMap::new(),
            layer_scale: 1.0,
            entry_weight_scale: 0.5,
            confidence_scale: 0.3,
            reading_rank_penalty: 0.05,
            prefix_penalty: 2.0,
            prefix_length_penalty: 0.02,
            learning_weight: 0.15,
            role_kind_boost: 0.1,
        }
    }
}

impl RankingConfig {
    /// Effective priority of a layer kind (override or [`LayerKind::default_priority`]).
    pub fn priority(&self, kind: LayerKind) -> u8 {
        self.layer_priority
            .get(&kind)
            .copied()
            .unwrap_or_else(|| kind.default_priority())
    }
}

/// `true` when terms of `kind` are especially relevant for `role`:
///
/// * Engineer: Library, Type, Function, Command
/// * Marketing: Brand, Product, BusinessTerm
/// * BizDev: Organization, Person, BusinessTerm
pub fn role_kind_affinity(role: Role, kind: TermKind) -> bool {
    use TermKind as K;
    match role {
        Role::Engineer => matches!(kind, K::Library | K::Type | K::Function | K::Command),
        Role::Marketing => matches!(kind, K::Brand | K::Product | K::BusinessTerm),
        Role::BizDev => matches!(kind, K::Organization | K::Person | K::BusinessTerm),
    }
}
