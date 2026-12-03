//! Active context → which dictionary layers to consult, which role to use,
//! and whether context capture / learning is allowed.

use crate::app::{classify_app, AppCategory, AppProfile};
use kotoscope_core::{ActiveContext, Layer, Role};

/// Decide the dictionary layers that apply to `ctx`, highest priority first.
///
/// Order: `temporary`, `user`, `document(ctx.document)`, `project(ctx.project)`,
/// `app(ctx.app)`, `role(ctx.role)`, `global`. Context elements that are absent
/// (or empty strings) are skipped, so every returned layer is well formed and
/// only the project in `ctx.project` can appear.
pub fn active_layers(ctx: &ActiveContext) -> Vec<Layer> {
    let non_empty = |s: &String| !s.is_empty();
    let document = ctx.document.as_ref().filter(|d| non_empty(d));
    let app = ctx.app.as_ref().map(|a| &a.0).filter(|a| non_empty(a));

    let mut layers = Vec::with_capacity(7);
    layers.push(Layer::temporary());
    layers.push(Layer::user());
    layers.extend(document.map(|d| Layer::document(d.as_str())));
    layers.extend(ctx.project.as_ref().map(|p| Layer::project(p.as_str())));
    layers.extend(app.map(|a| Layer::app(a.as_str())));
    layers.extend(ctx.role.map(|r| Layer::role(r.as_str())));
    layers.push(Layer::global());
    layers
}

/// Resolve the role to use: explicit `ctx.role` > the focused app's default role
/// (see [`classify_app`]) > `user_default`.
pub fn effective_role(ctx: &ActiveContext, user_default: Option<Role>) -> Option<Role> {
    ctx.role
        .or_else(|| ctx.app.as_ref().and_then(|a| classify_app(a).default_role))
        .or(user_default)
}

/// `true` only when the focused field is [`InputSensitivity::Normal`] and the app is
/// not a password manager. Anything else (including `Unknown`) fails safe to `false`.
///
/// [`InputSensitivity::Normal`]: kotoscope_core::InputSensitivity::Normal
pub fn capture_allowed(ctx: &ActiveContext, app: &AppProfile) -> bool {
    ctx.sensitivity.allows_context_capture() && app.category != AppCategory::PasswordManager
}

/// `true` only when learning from the typed text is allowed. Same rule as
/// [`capture_allowed`]: never in password managers or non-`Normal` fields.
pub fn learning_allowed(ctx: &ActiveContext, app: &AppProfile) -> bool {
    ctx.sensitivity.allows_learning() && app.category != AppCategory::PasswordManager
}

#[cfg(test)]
mod tests {
    use super::*;
    use kotoscope_core::{AppId, InputSensitivity, LayerKind, ProjectId};

    fn full_ctx() -> ActiveContext {
        ActiveContext {
            project: Some(ProjectId::new("kotoscope").unwrap()),
            app: Some(AppId("com.microsoft.VSCode".into())),
            role: Some(Role::Marketing),
            document: Some("doc-1".into()),
            sensitivity: InputSensitivity::Normal,
        }
    }

    fn profile(category: AppCategory) -> AppProfile {
        AppProfile {
            category,
            default_role: None,
            display_name: "test",
        }
    }

    #[test]
    fn full_context_yields_all_layers_in_priority_order() {
        let layers = active_layers(&full_ctx());
        assert_eq!(
            layers,
            vec![
                Layer::temporary(),
                Layer::user(),
                Layer::document("doc-1"),
                Layer::project("kotoscope"),
                Layer::app("com.microsoft.VSCode"),
                Layer::role("marketing"),
                Layer::global(),
            ]
        );
    }

    #[test]
    fn empty_context_yields_only_unscoped_layers() {
        let layers = active_layers(&ActiveContext::default());
        assert_eq!(
            layers,
            vec![Layer::temporary(), Layer::user(), Layer::global()]
        );
    }

    #[test]
    fn missing_or_empty_elements_are_skipped() {
        let ctx = ActiveContext {
            project: None,
            app: Some(AppId(String::new())),
            role: Some(Role::BizDev),
            document: Some(String::new()),
            sensitivity: InputSensitivity::Normal,
        };
        let layers = active_layers(&ctx);
        assert_eq!(
            layers,
            vec![
                Layer::temporary(),
                Layer::user(),
                Layer::role("bizdev"),
                Layer::global()
            ]
        );
        assert!(layers.iter().all(Layer::is_well_formed));
        assert!(!layers.iter().any(|l| l.kind == LayerKind::App));
    }

    #[test]
    fn explicit_role_wins_over_app_and_user_default() {
        let ctx = full_ctx(); // VS Code (engineer by default) with explicit Marketing
        assert_eq!(
            effective_role(&ctx, Some(Role::BizDev)),
            Some(Role::Marketing)
        );
    }

    #[test]
    fn app_default_role_wins_over_user_default() {
        let ctx = ActiveContext {
            role: None,
            ..full_ctx()
        };
        assert_eq!(
            effective_role(&ctx, Some(Role::BizDev)),
            Some(Role::Engineer)
        );
    }

    #[test]
    fn user_default_is_the_fallback() {
        let ctx = ActiveContext {
            role: None,
            app: Some(AppId("com.tinyspeck.slackmacgap".into())),
            ..full_ctx()
        };
        assert_eq!(effective_role(&ctx, Some(Role::BizDev)), Some(Role::BizDev));
        let none = ActiveContext::default();
        assert_eq!(effective_role(&none, None), None);
        assert_eq!(
            effective_role(&none, Some(Role::Marketing)),
            Some(Role::Marketing)
        );
    }

    #[test]
    fn capture_and_learning_need_normal_sensitivity() {
        let app = profile(AppCategory::CodeEditor);
        for (s, expected) in [
            (InputSensitivity::Normal, true),
            (InputSensitivity::Sensitive, false),
            (InputSensitivity::Unknown, false),
        ] {
            let ctx = ActiveContext {
                sensitivity: s,
                ..full_ctx()
            };
            assert_eq!(capture_allowed(&ctx, &app), expected, "{s:?}");
            assert_eq!(learning_allowed(&ctx, &app), expected, "{s:?}");
        }
    }

    #[test]
    fn default_context_fails_safe() {
        let ctx = ActiveContext::default(); // sensitivity defaults to Unknown
        let app = profile(AppCategory::Unknown);
        assert!(!capture_allowed(&ctx, &app));
        assert!(!learning_allowed(&ctx, &app));
    }

    #[test]
    fn password_manager_never_captures_or_learns() {
        let ctx = full_ctx(); // Normal sensitivity
        let pm = profile(AppCategory::PasswordManager);
        assert!(!capture_allowed(&ctx, &pm));
        assert!(!learning_allowed(&ctx, &pm));
    }

    #[test]
    fn every_non_password_category_allows_capture_in_normal_fields() {
        let ctx = full_ctx();
        for c in AppCategory::ALL {
            let allowed = capture_allowed(&ctx, &profile(c));
            assert_eq!(allowed, c != AppCategory::PasswordManager, "{c:?}");
        }
    }
}
