//! `state.json`: the active context selected via `context activate` / `context hint`.

use crate::paths::write_private_file;
use kotoscope_core::{KotoError, ProjectId, Result};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct State {
    /// Active project (None = global dictionaries only).
    #[serde(default)]
    pub active_project: Option<ProjectId>,
    /// How the active project was chosen: "manual" or "hint".
    #[serde(default)]
    pub source: Option<String>,
    /// Last application id reported by an integration.
    #[serde(default)]
    pub app: Option<String>,
    /// Last AI agent CLI reported by an integration (e.g. "claude-code").
    #[serde(default)]
    pub agent: Option<String>,
    /// Unix milliseconds of the last change.
    #[serde(default)]
    pub updated_unix_ms: i64,
}

impl State {
    pub fn load(path: &Path) -> Result<Self> {
        match std::fs::read_to_string(path) {
            Ok(s) => serde_json::from_str(&s)
                .map_err(|e| KotoError::parse(format!("{}: {e}", path.display())).with_source(e)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e.into()),
        }
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        let json =
            serde_json::to_vec_pretty(self).map_err(|e| KotoError::internal(e.to_string()))?;
        write_private_file(path, &json)
    }

    pub fn touch(&mut self) {
        self.updated_unix_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_state_is_default_and_roundtrips() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("state.json");
        assert_eq!(State::load(&p).unwrap(), State::default());
        let mut s = State {
            active_project: Some(ProjectId::new("demo").unwrap()),
            ..Default::default()
        };
        s.touch();
        s.save(&p).unwrap();
        assert_eq!(State::load(&p).unwrap(), s);
    }

    #[test]
    fn invalid_project_id_in_state_is_rejected() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("state.json");
        std::fs::write(&p, r#"{"active_project":"../../etc"}"#).unwrap();
        assert!(State::load(&p).is_err());
    }
}
