//! Which layers may contribute candidates in a given context.

use kotoscope_core::{ActiveContext, Layer, LayerKind, Role};

/// `true` when entries of `layer` may be suggested in `ctx`.
///
/// * Global / User / Temporary: always visible.
/// * Project: only when the scope equals `ctx.project`.
/// * App: only when the scope equals `ctx.app`.
/// * Role: only when the scope parses ([`kotoscope_core::Role::parse`]) to `ctx.role`.
/// * Document: only when the scope equals `ctx.document`.
/// * Team: never (the context carries no team yet).
///
/// A scoped layer without a scope is never visible.
pub fn layer_visible(layer: &Layer, ctx: &ActiveContext) -> bool {
    let scope = layer.scope.as_deref().filter(|s| !s.is_empty());
    match layer.kind {
        LayerKind::Global | LayerKind::User | LayerKind::Temporary => true,
        LayerKind::Project => {
            matches!((scope, &ctx.project), (Some(s), Some(p)) if s == p.as_str())
        }
        LayerKind::App => matches!((scope, &ctx.app), (Some(s), Some(a)) if s == a.0),
        LayerKind::Role => matches!(
            (scope.and_then(Role::parse), ctx.role),
            (Some(r), Some(active)) if r == active
        ),
        LayerKind::Document => {
            matches!((scope, &ctx.document), (Some(s), Some(d)) if s == d)
        }
        LayerKind::Team => false,
    }
}
