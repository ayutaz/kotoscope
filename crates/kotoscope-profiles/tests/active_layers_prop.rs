//! Property tests for `active_layers`.

use kotoscope_core::{ActiveContext, AppId, InputSensitivity, LayerKind, ProjectId, Role};
use kotoscope_profiles::active_layers;
use proptest::prelude::*;
use std::collections::HashSet;

fn arb_role() -> impl Strategy<Value = Option<Role>> {
    prop_oneof![
        Just(None),
        Just(Some(Role::Engineer)),
        Just(Some(Role::Marketing)),
        Just(Some(Role::BizDev)),
    ]
}

fn arb_sensitivity() -> impl Strategy<Value = InputSensitivity> {
    prop_oneof![
        Just(InputSensitivity::Normal),
        Just(InputSensitivity::Sensitive),
        Just(InputSensitivity::Unknown),
    ]
}

fn arb_ctx() -> impl Strategy<Value = ActiveContext> {
    (
        proptest::option::of("[a-z0-9][a-z0-9._-]{0,20}"),
        proptest::option::of("[A-Za-z0-9._ -]{0,20}"),
        arb_role(),
        proptest::option::of("[a-z0-9/._-]{0,20}"),
        arb_sensitivity(),
    )
        .prop_map(
            |(project, app, role, document, sensitivity)| ActiveContext {
                project: project.and_then(|p| ProjectId::new(&p).ok()),
                app: app.map(AppId),
                role,
                document,
                sensitivity,
            },
        )
}

proptest! {
    #[test]
    fn only_the_context_project_appears(ctx in arb_ctx()) {
        let projects: Vec<_> = active_layers(&ctx)
            .into_iter()
            .filter(|l| l.kind == LayerKind::Project)
            .collect();
        match &ctx.project {
            Some(p) => {
                prop_assert_eq!(projects.len(), 1);
                prop_assert_eq!(projects[0].scope.as_deref(), Some(p.as_str()));
            }
            None => prop_assert!(projects.is_empty()),
        }
    }

    #[test]
    fn layers_are_unique_and_well_formed(ctx in arb_ctx()) {
        let layers = active_layers(&ctx);
        let unique: HashSet<_> = layers.iter().cloned().collect();
        prop_assert_eq!(unique.len(), layers.len());
        prop_assert!(layers.iter().all(|l| l.is_well_formed()));
        let kinds: HashSet<_> = layers.iter().map(|l| l.kind).collect();
        prop_assert_eq!(kinds.len(), layers.len(), "at most one layer per kind");
    }

    #[test]
    fn layers_are_in_descending_priority(ctx in arb_ctx()) {
        let layers = active_layers(&ctx);
        for w in layers.windows(2) {
            prop_assert!(
                w[0].kind.default_priority() > w[1].kind.default_priority(),
                "{} before {}", w[0], w[1]
            );
        }
        prop_assert_eq!(layers.first().map(|l| l.kind), Some(LayerKind::Temporary));
        prop_assert_eq!(layers.last().map(|l| l.kind), Some(LayerKind::Global));
    }

    #[test]
    fn role_layer_matches_context_role(ctx in arb_ctx()) {
        let roles: Vec<_> = active_layers(&ctx)
            .into_iter()
            .filter(|l| l.kind == LayerKind::Role)
            .map(|l| l.scope)
            .collect();
        let expected: Vec<_> = ctx.role.map(|r| Some(r.as_str().to_string())).into_iter().collect();
        prop_assert_eq!(roles, expected);
    }
}
