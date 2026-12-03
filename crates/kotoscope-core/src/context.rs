//! Active input context: which project / app / role the user is working in,
//! and whether the focused field is sensitive.

use crate::error::{KotoError, Result};
use serde::{Deserialize, Serialize};
use std::fmt;

/// A project id: `[a-z0-9][a-z0-9._-]{0,63}`. Used as dictionary scope and in file names,
/// so it is deliberately restrictive.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct ProjectId(String);

impl ProjectId {
    pub fn new(id: &str) -> Result<Self> {
        let ok = !id.is_empty()
            && id.len() <= 64
            && id
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
            && id.chars().all(|c| {
                c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '_' | '-')
            })
            && !id.contains("..");
        if ok {
            Ok(Self(id.to_string()))
        } else {
            Err(KotoError::invalid_input(format!(
                "invalid project id {id:?}: use 1-64 chars of [a-z0-9._-], starting with [a-z0-9]"
            )))
        }
    }

    /// Derive a project id from an arbitrary name (e.g. a directory name):
    /// lowercase, map invalid chars to `-`, trim, truncate. Falls back to `project`.
    pub fn slugify(name: &str) -> Self {
        let mut s: String = name
            .chars()
            .map(|c| {
                let c = c.to_ascii_lowercase();
                if c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '_' | '-') {
                    c
                } else {
                    '-'
                }
            })
            .collect();
        while s.contains("--") {
            s = s.replace("--", "-");
        }
        let s = s
            .trim_matches(|c| c == '-' || c == '_')
            .chars()
            .take(64)
            .collect::<String>();
        Self::new(&s).unwrap_or_else(|_| Self("project".into()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for ProjectId {
    type Error = KotoError;
    fn try_from(s: String) -> Result<Self> {
        Self::new(&s)
    }
}
impl From<ProjectId> for String {
    fn from(p: ProjectId) -> String {
        p.0
    }
}
impl fmt::Display for ProjectId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// An application identifier: macOS bundle id (`com.microsoft.VSCode`) or
/// Windows executable name, lowercased (`code.exe`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AppId(pub String);

impl AppId {
    /// Normalize a raw platform identifier: trim; for Windows executables
    /// (a path or a name ending in `.exe`) keep only the lowercased file name.
    /// macOS bundle ids keep their case (they are matched case-insensitively by consumers).
    pub fn normalized(raw: &str) -> Self {
        let t = raw.trim();
        let file = t.rsplit(['\\', '/']).next().unwrap_or(t);
        if file.to_ascii_lowercase().ends_with(".exe") {
            AppId(file.to_ascii_lowercase())
        } else {
            AppId(t.to_string())
        }
    }
}

/// Job role profile (職種別プロファイル).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Engineer,
    Marketing,
    #[serde(rename = "bizdev")]
    BizDev,
}

impl Role {
    pub const ALL: [Role; 3] = [Role::Engineer, Role::Marketing, Role::BizDev];

    pub fn as_str(self) -> &'static str {
        match self {
            Role::Engineer => "engineer",
            Role::Marketing => "marketing",
            Role::BizDev => "bizdev",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        match s.to_ascii_lowercase().as_str() {
            "engineer" => Some(Role::Engineer),
            "marketing" | "marketer" => Some(Role::Marketing),
            "bizdev" | "business" => Some(Role::BizDev),
            _ => None,
        }
    }
}

/// Sensitivity of the focused input field.
///
/// Security rule: anything other than `Normal` must disable context capture and learning.
/// When the platform cannot tell (`Unknown`), we fail safe.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InputSensitivity {
    Normal,
    /// Password / secure input / explicitly marked sensitive.
    Sensitive,
    /// The platform could not determine the field type.
    #[default]
    Unknown,
}

impl InputSensitivity {
    pub fn allows_learning(self) -> bool {
        self == InputSensitivity::Normal
    }
    pub fn allows_context_capture(self) -> bool {
        self == InputSensitivity::Normal
    }
}

/// The context used to pick dictionaries and rank candidates.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ActiveContext {
    pub project: Option<ProjectId>,
    pub app: Option<AppId>,
    pub role: Option<Role>,
    pub document: Option<String>,
    pub sensitivity: InputSensitivity,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn project_id_validation() {
        assert!(ProjectId::new("kotoscope").is_ok());
        assert!(ProjectId::new("piper-plus_2.0").is_ok());
        for bad in [
            "",
            "Upper",
            "-lead",
            "a/b",
            "a..b",
            "..",
            "日本語",
            &"a".repeat(65),
        ] {
            assert!(ProjectId::new(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn project_id_slugify() {
        assert_eq!(ProjectId::slugify("My Project!").as_str(), "my-project");
        assert_eq!(ProjectId::slugify("llama.cpp").as_str(), "llama-cpp");
        assert_eq!(ProjectId::slugify("日本語").as_str(), "project");
        assert!(ProjectId::new(ProjectId::slugify(&"x".repeat(200)).as_str()).is_ok());
    }

    #[test]
    fn project_id_serde_validates() {
        assert!(serde_json::from_str::<ProjectId>("\"ok-id\"").is_ok());
        assert!(serde_json::from_str::<ProjectId>("\"../etc\"").is_err());
    }

    #[test]
    fn unknown_sensitivity_fails_safe() {
        assert!(!InputSensitivity::default().allows_learning());
        assert!(!InputSensitivity::Unknown.allows_context_capture());
        assert!(!InputSensitivity::Sensitive.allows_learning());
        assert!(InputSensitivity::Normal.allows_learning());
    }

    #[test]
    fn app_id_normalization() {
        assert_eq!(
            AppId::normalized(r"C:\Program Files\Microsoft VS Code\Code.exe").0,
            "code.exe"
        );
        assert_eq!(
            AppId::normalized(" WindowsTerminal.EXE ").0,
            "windowsterminal.exe"
        );
        assert_eq!(
            AppId::normalized("com.microsoft.VSCode").0,
            "com.microsoft.VSCode"
        );
    }

    #[test]
    fn role_parse() {
        assert_eq!(Role::parse("Engineer"), Some(Role::Engineer));
        assert_eq!(Role::parse("bizdev"), Some(Role::BizDev));
        assert_eq!(Role::parse("x"), None);
        assert_eq!(serde_json::to_string(&Role::BizDev).unwrap(), "\"bizdev\"");
    }
}
