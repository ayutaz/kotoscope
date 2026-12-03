//! `config.toml`: reproducible, human-editable settings.

use kotoscope_core::{KotoError, Result, Role};
use serde::{Deserialize, Serialize};

pub const CONFIG_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub version: u32,
    #[serde(default)]
    pub user: UserConfig,
    #[serde(default)]
    pub scan: ScanConfig,
    #[serde(default)]
    pub privacy: PrivacyConfig,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UserConfig {
    /// Default role profile: "engineer", "marketing" or "bizdev".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct ScanConfig {
    pub include_git_history: bool,
    pub max_commits: usize,
    pub include_working_diff: bool,
    pub max_file_bytes: u64,
    pub max_files: usize,
    pub max_terms: usize,
    /// Extra gitignore-style exclude patterns applied to every source.
    pub exclude: Vec<String>,
}

impl Default for ScanConfig {
    fn default() -> Self {
        Self {
            include_git_history: true,
            max_commits: 500,
            include_working_diff: false,
            max_file_bytes: 2 * 1024 * 1024,
            max_files: 50_000,
            max_terms: 3000,
            exclude: Vec::new(),
        }
    }
}

/// Privacy switches. Defaults are the safe values and the CLI never changes them silently.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct PrivacyConfig {
    /// Telemetry is not implemented; the key exists so that the default is explicit.
    pub telemetry: bool,
    /// Learn from committed conversions (only in fields classified as normal, never in password fields).
    pub learning: bool,
}

impl Default for PrivacyConfig {
    fn default() -> Self {
        Self {
            telemetry: false,
            learning: true,
        }
    }
}

impl Default for Config {
    fn default() -> Self {
        Self {
            version: CONFIG_VERSION,
            user: UserConfig::default(),
            scan: ScanConfig::default(),
            privacy: PrivacyConfig::default(),
        }
    }
}

impl Config {
    pub fn parse(text: &str) -> Result<Self> {
        let cfg: Config = toml::from_str(text)
            .map_err(|e| KotoError::parse(format!("config.toml: {e}")).with_source(e))?;
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn to_toml(&self) -> Result<String> {
        toml::to_string_pretty(self).map_err(|e| KotoError::internal(e.to_string()).with_source(e))
    }

    pub fn validate(&self) -> Result<()> {
        if self.version != CONFIG_VERSION {
            return Err(KotoError::unsupported(format!(
                "config version {} is not supported (expected {CONFIG_VERSION})",
                self.version
            )));
        }
        if let Some(r) = &self.user.role {
            if Role::parse(r).is_none() {
                return Err(KotoError::invalid_input(format!(
                    "unknown role {r:?}; use engineer, marketing or bizdev"
                )));
            }
        }
        if self.privacy.telemetry {
            return Err(KotoError::unsupported(
                "telemetry is not implemented and must stay false",
            ));
        }
        Ok(())
    }

    pub fn role(&self) -> Option<Role> {
        self.user.role.as_deref().and_then(Role::parse)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_roundtrip() {
        let c = Config::default();
        let t = c.to_toml().unwrap();
        assert_eq!(Config::parse(&t).unwrap(), c);
        assert!(!c.privacy.telemetry);
    }

    #[test]
    fn rejects_unknown_keys_and_bad_values() {
        assert!(Config::parse("version = 1\nfoo = 2").is_err());
        assert!(Config::parse("version = 2").is_err());
        assert!(Config::parse("version = 1\n[user]\nrole = \"chef\"").is_err());
        assert!(Config::parse("version = 1\n[privacy]\ntelemetry = true").is_err());
        let c = Config::parse("version = 1\n[user]\nrole = \"bizdev\"").unwrap();
        assert_eq!(c.role(), Some(Role::BizDev));
    }
}
