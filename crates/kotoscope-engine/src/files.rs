//! The KotoScope data directory, read in the same format as `kotoscope-cli` writes it.
//!
//! Mirrors `crates/kotoscope-cli/src/{paths,config,state}.rs` (`DataPaths`, `Config`,
//! `State`). The engine only **reads** `config.toml` and `state.json`; it never writes them,
//! so the CLI stays their single writer.

use kotoscope_core::{KotoError, ProjectId, Result, Role};
use serde::Deserialize;
use std::path::{Path, PathBuf};

/// Where the engine finds its data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineOptions {
    /// KotoScope data directory (`kotoscope --data-dir`, `KOTOSCOPE_HOME`).
    pub data_dir: PathBuf,
}

impl EngineOptions {
    /// Options for an explicit data directory.
    pub fn new(data_dir: impl Into<PathBuf>) -> Self {
        Self {
            data_dir: data_dir.into(),
        }
    }

    /// Same resolution order as the CLI: `flag` > `KOTOSCOPE_HOME` > the OS data directory
    /// (`ProjectDirs("dev", "KotoScope", "KotoScope")`, e.g.
    /// `~/Library/Application Support/dev.KotoScope.KotoScope` on macOS).
    ///
    /// # Errors
    /// `not_found` when no flag / variable is given and the OS data directory is unknown.
    pub fn resolve(flag: Option<&Path>) -> Result<Self> {
        if let Some(p) = flag {
            return Ok(Self::new(p));
        }
        if let Some(env) = std::env::var_os("KOTOSCOPE_HOME").filter(|v| !v.is_empty()) {
            return Ok(Self::new(PathBuf::from(env)));
        }
        let dirs =
            directories::ProjectDirs::from("dev", "KotoScope", "KotoScope").ok_or_else(|| {
                KotoError::not_found("cannot determine the OS data directory; set KOTOSCOPE_HOME")
            })?;
        Ok(Self::new(dirs.data_dir()))
    }
}

/// File names inside the data directory (same as the CLI's `DataPaths`).
#[derive(Debug, Clone)]
pub(crate) struct DataFiles {
    pub root: PathBuf,
}

impl DataFiles {
    pub fn config(&self) -> PathBuf {
        self.root.join("config.toml")
    }
    pub fn database(&self) -> PathBuf {
        self.root.join("kotoscope.db")
    }
    pub fn state(&self) -> PathBuf {
        self.root.join("state.json")
    }
}

/// The parts of `config.toml` the engine uses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct EngineConfig {
    /// `[user] role`: the role dictionary to use.
    pub role: Option<Role>,
    /// `[privacy] learning`: learn from committed candidates (normal fields only).
    pub learning: bool,
}

impl Default for EngineConfig {
    fn default() -> Self {
        // Same defaults as the CLI's `Config::default()`.
        Self {
            role: None,
            learning: true,
        }
    }
}

const CONFIG_VERSION: u32 = 1;

#[derive(Deserialize)]
struct RawConfig {
    version: u32,
    #[serde(default)]
    user: RawUser,
    #[serde(default)]
    privacy: RawPrivacy,
}

#[derive(Deserialize, Default)]
struct RawUser {
    #[serde(default)]
    role: Option<String>,
}

#[derive(Deserialize)]
struct RawPrivacy {
    #[serde(default)]
    telemetry: bool,
    #[serde(default = "yes")]
    learning: bool,
}

impl Default for RawPrivacy {
    fn default() -> Self {
        Self {
            telemetry: false,
            learning: true,
        }
    }
}

fn yes() -> bool {
    true
}

impl EngineConfig {
    /// Read `config.toml`; a missing file means the defaults (`kotoscope init` not run yet).
    ///
    /// Validation matches the CLI (`Config::validate`): version 1 only (`unsupported`),
    /// a known role (`invalid_input`), telemetry off (`unsupported`). Sections the engine
    /// does not use (`[scan]`) are not interpreted.
    pub fn load(path: &Path) -> Result<Self> {
        let text = match std::fs::read_to_string(path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(e.into()),
        };
        Self::parse(&text)
    }

    pub fn parse(text: &str) -> Result<Self> {
        let raw: RawConfig = toml::from_str(text)
            .map_err(|e| KotoError::parse(format!("config.toml: {e}")).with_source(e))?;
        if raw.version != CONFIG_VERSION {
            return Err(KotoError::unsupported(format!(
                "config version {} is not supported (expected {CONFIG_VERSION})",
                raw.version
            )));
        }
        let role = match raw.user.role.as_deref() {
            None => None,
            Some(r) => Some(Role::parse(r).ok_or_else(|| {
                KotoError::invalid_input(format!(
                    "unknown role {r:?}; use engineer, marketing or bizdev"
                ))
            })?),
        };
        if raw.privacy.telemetry {
            return Err(KotoError::unsupported(
                "telemetry is not implemented and must stay false",
            ));
        }
        Ok(Self {
            role,
            learning: raw.privacy.learning,
        })
    }
}

/// The part of `state.json` the engine uses (written by `kotoscope context activate|hint`).
#[derive(Deserialize, Default)]
struct RawState {
    #[serde(default)]
    active_project: Option<ProjectId>,
}

/// Active project recorded in `state.json`; a missing file means none.
///
/// # Errors
/// `parse` for malformed JSON or an invalid project id; `io` for read failures.
pub(crate) fn load_active_project(path: &Path) -> Result<Option<ProjectId>> {
    match std::fs::read_to_string(path) {
        Ok(s) => serde_json::from_str::<RawState>(&s)
            .map(|st| st.active_project)
            .map_err(|e| KotoError::parse(format!("{}: {e}", path.display())).with_source(e)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}

/// Canonical directory for a path hint, as the CLI's `canonical_dir` (symlinks and `..`
/// resolved, Windows `\\?\` prefix removed). `None` if it does not exist or is not a
/// directory: `kotoscope context hint` treats both as "no project", never as an error.
pub(crate) fn canonical_hint_dir(path: &Path) -> Option<String> {
    let c = std::fs::canonicalize(path).ok()?;
    if !c.is_dir() {
        return None;
    }
    let s = c.to_string_lossy().into_owned();
    Some(match s.strip_prefix(r"\\?\") {
        Some(rest) if !rest.starts_with("UNC\\") => rest.to_string(),
        _ => s,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use kotoscope_core::ErrorCode;

    #[test]
    fn config_defaults_match_the_cli() {
        let c = EngineConfig::parse("version = 1").unwrap();
        assert_eq!(c, EngineConfig::default());
        assert!(c.learning);
        // The CLI's full default file (`Config::default().to_toml()`) parses.
        let cli = "version = 1\n\n[user]\n\n[scan]\ninclude_git_history = true\nmax_commits = 500\ninclude_working_diff = false\nmax_file_bytes = 2097152\nmax_files = 50000\nmax_terms = 3000\nexclude = []\n\n[privacy]\ntelemetry = false\nlearning = true\n";
        assert_eq!(EngineConfig::parse(cli).unwrap(), EngineConfig::default());
    }

    #[test]
    fn config_validation_matches_the_cli() {
        let c = EngineConfig::parse("version = 1\n[user]\nrole = \"bizdev\"").unwrap();
        assert_eq!(c.role, Some(Role::BizDev));
        let code = |t: &str| EngineConfig::parse(t).unwrap_err().code;
        assert_eq!(code("version = 2"), ErrorCode::Unsupported);
        assert_eq!(
            code("version = 1\n[user]\nrole = \"chef\""),
            ErrorCode::InvalidInput
        );
        assert_eq!(
            code("version = 1\n[privacy]\ntelemetry = true"),
            ErrorCode::Unsupported
        );
        assert_eq!(code("version = "), ErrorCode::Parse);
    }

    #[test]
    fn missing_files_are_defaults() {
        let d = tempfile::tempdir().unwrap();
        assert_eq!(
            EngineConfig::load(&d.path().join("config.toml")).unwrap(),
            EngineConfig::default()
        );
        assert_eq!(
            load_active_project(&d.path().join("state.json")).unwrap(),
            None
        );
    }

    #[test]
    fn state_json_written_by_the_cli_is_read() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("state.json");
        std::fs::write(
            &p,
            "{\n  \"active_project\": \"demo\",\n  \"source\": \"hint\",\n  \"app\": \"code.exe\",\n  \"agent\": null,\n  \"updated_unix_ms\": 5\n}",
        )
        .unwrap();
        assert_eq!(
            load_active_project(&p).unwrap(),
            Some(ProjectId::new("demo").unwrap())
        );
        std::fs::write(&p, r#"{"active_project":"../../etc"}"#).unwrap();
        assert_eq!(load_active_project(&p).unwrap_err().code, ErrorCode::Parse);
    }

    #[test]
    fn explicit_data_dir_wins() {
        let o = EngineOptions::resolve(Some(Path::new("/tmp/x"))).unwrap();
        assert_eq!(o.data_dir, PathBuf::from("/tmp/x"));
    }

    #[test]
    fn hint_dirs_are_canonical_and_missing_ones_are_none() {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir(d.path().join("a")).unwrap();
        let canon = std::fs::canonicalize(d.path().join("a")).unwrap();
        let got = canonical_hint_dir(&d.path().join("a").join("..").join("a")).unwrap();
        // Windows: std::fs::canonicalize returns a verbatim `\\?\C:\...` path; the hint
        // directory drops that prefix so that it compares equal to editor-supplied paths.
        assert!(!got.starts_with(r"\\?\"), "{got}");
        assert_eq!(std::fs::canonicalize(&got).unwrap(), canon);
        assert_eq!(canonical_hint_dir(&d.path().join("missing")), None);
        std::fs::write(d.path().join("f"), b"").unwrap();
        assert_eq!(canonical_hint_dir(&d.path().join("f")), None);
    }
}
