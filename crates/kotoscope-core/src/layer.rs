//! Dictionary layers and their default priorities.

use serde::{Deserialize, Serialize};
use std::fmt;

/// Kind of dictionary layer. A concrete [`Layer`] adds a scope (project id, app id, ...).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LayerKind {
    /// Built-in / shipped global dictionary.
    Global,
    /// Role (職種) dictionary: engineer, marketing, bizdev.
    Role,
    /// Team dictionary (future extension).
    Team,
    /// Application-specific dictionary (scope = app id).
    App,
    /// Project-specific dictionary generated from a repository / directory (scope = project id).
    Project,
    /// Document-specific dictionary (scope = document id).
    Document,
    /// Entries the user explicitly added or corrected.
    User,
    /// Short-lived context dictionary (e.g. current session); never persisted across resets.
    Temporary,
}

impl LayerKind {
    /// Default priority; higher wins on ties. Users can override per context.
    pub fn default_priority(self) -> u8 {
        match self {
            LayerKind::Global => 10,
            LayerKind::Role => 30,
            LayerKind::Team => 35,
            LayerKind::App => 40,
            LayerKind::Project => 50,
            LayerKind::Document => 60,
            LayerKind::User => 70,
            LayerKind::Temporary => 80,
        }
    }

    /// Whether a layer of this kind requires a scope string.
    pub fn requires_scope(self) -> bool {
        matches!(
            self,
            LayerKind::Role
                | LayerKind::Team
                | LayerKind::App
                | LayerKind::Project
                | LayerKind::Document
        )
    }

    pub fn as_str(self) -> &'static str {
        match self {
            LayerKind::Global => "global",
            LayerKind::Role => "role",
            LayerKind::Team => "team",
            LayerKind::App => "app",
            LayerKind::Project => "project",
            LayerKind::Document => "document",
            LayerKind::User => "user",
            LayerKind::Temporary => "temporary",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "global" => LayerKind::Global,
            "role" => LayerKind::Role,
            "team" => LayerKind::Team,
            "app" => LayerKind::App,
            "project" => LayerKind::Project,
            "document" => LayerKind::Document,
            "user" => LayerKind::User,
            "temporary" => LayerKind::Temporary,
            _ => return None,
        })
    }
}

impl fmt::Display for LayerKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A concrete dictionary layer: kind + optional scope.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Layer {
    pub kind: LayerKind,
    /// Project id / app id / role name / document id. `None` for global, user, temporary.
    pub scope: Option<String>,
}

impl Layer {
    pub fn global() -> Self {
        Self {
            kind: LayerKind::Global,
            scope: None,
        }
    }
    pub fn user() -> Self {
        Self {
            kind: LayerKind::User,
            scope: None,
        }
    }
    pub fn temporary() -> Self {
        Self {
            kind: LayerKind::Temporary,
            scope: None,
        }
    }
    pub fn project(id: impl Into<String>) -> Self {
        Self {
            kind: LayerKind::Project,
            scope: Some(id.into()),
        }
    }
    pub fn app(id: impl Into<String>) -> Self {
        Self {
            kind: LayerKind::App,
            scope: Some(id.into()),
        }
    }
    pub fn role(name: impl Into<String>) -> Self {
        Self {
            kind: LayerKind::Role,
            scope: Some(name.into()),
        }
    }
    pub fn document(id: impl Into<String>) -> Self {
        Self {
            kind: LayerKind::Document,
            scope: Some(id.into()),
        }
    }
    pub fn team(id: impl Into<String>) -> Self {
        Self {
            kind: LayerKind::Team,
            scope: Some(id.into()),
        }
    }

    /// Parse the [`Display`](fmt::Display) form: `global`, `user`, `temporary`,
    /// `project:<id>`, `app:<id>`, `role:<name>`, `document:<id>`, `team:<id>`.
    pub fn parse(s: &str) -> crate::Result<Self> {
        let (kind, scope) = match s.split_once(':') {
            Some((k, sc)) => (k, Some(sc.to_string())),
            None => (s, None),
        };
        let kind = LayerKind::parse(kind).ok_or_else(|| {
            crate::KotoError::invalid_input(format!("unknown layer kind in {s:?}"))
        })?;
        let layer = Layer { kind, scope };
        if layer.is_well_formed() {
            Ok(layer)
        } else if kind.requires_scope() {
            Err(crate::KotoError::invalid_input(format!(
                "layer {s:?} needs a scope, e.g. `{kind}:<id>`"
            )))
        } else {
            Err(crate::KotoError::invalid_input(format!(
                "layer `{kind}` takes no scope"
            )))
        }
    }

    /// `true` if the scope presence matches what the kind requires.
    pub fn is_well_formed(&self) -> bool {
        self.kind.requires_scope() == self.scope.as_deref().is_some_and(|s| !s.is_empty())
    }
}

impl fmt::Display for Layer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.scope {
            Some(s) => write!(f, "{}:{}", self.kind, s),
            None => write!(f, "{}", self.kind),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn priorities_are_strictly_ordered() {
        use LayerKind::*;
        let order = [Global, Role, Team, App, Project, Document, User, Temporary];
        for w in order.windows(2) {
            assert!(w[0].default_priority() < w[1].default_priority(), "{:?}", w);
        }
    }

    #[test]
    fn parse_roundtrip() {
        use LayerKind::*;
        for k in [Global, Role, Team, App, Project, Document, User, Temporary] {
            assert_eq!(LayerKind::parse(k.as_str()), Some(k));
        }
        assert_eq!(LayerKind::parse("nope"), None);
    }

    #[test]
    fn well_formedness() {
        assert!(Layer::global().is_well_formed());
        assert!(Layer::project("a").is_well_formed());
        assert!(!Layer {
            kind: LayerKind::Project,
            scope: None
        }
        .is_well_formed());
        assert!(!Layer {
            kind: LayerKind::Global,
            scope: Some("x".into())
        }
        .is_well_formed());
        assert_eq!(Layer::project("kotoscope").to_string(), "project:kotoscope");
    }

    #[test]
    fn parse_display_roundtrip() {
        for l in [
            Layer::global(),
            Layer::user(),
            Layer::temporary(),
            Layer::project("a-b"),
            Layer::role("engineer"),
            Layer::app("code.exe"),
        ] {
            assert_eq!(Layer::parse(&l.to_string()).unwrap(), l);
        }
        assert!(Layer::parse("project").is_err());
        assert!(Layer::parse("project:").is_err());
        assert!(Layer::parse("global:x").is_err());
        assert!(Layer::parse("bogus:x").is_err());
    }
}
