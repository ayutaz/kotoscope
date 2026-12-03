//! Plugin permission model (for future integrations with external services).
//!
//! Everything is denied unless it was granted explicitly. Grants are exact: there are no
//! wildcards, a granted host does not cover its subdomains, and a granted source id does not
//! cover other sources. Grants are validated when they are added, so a [`PermissionSet`] never
//! contains a malformed or wildcard permission.

use kotoscope_core::{KotoError, Layer, Result};
use serde::{Deserialize, Serialize};
use std::fmt;

/// One capability a plugin can ask for.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Permission {
    /// Read the documents of one registered source (exact source id).
    ReadSource {
        /// The registered source id.
        source_id: String,
    },
    /// Connect to one host (exact DNS name or IP literal, no port, no scheme).
    Network {
        /// Host name, compared ASCII-case-insensitively.
        host: String,
    },
    /// Read the active input context (focused app, project, surrounding text).
    ReadActiveContext,
    /// Read entries of one dictionary layer.
    ReadDictionary {
        /// The layer, including its scope.
        layer: Layer,
    },
    /// Add or change entries of one dictionary layer.
    WriteDictionary {
        /// The layer, including its scope.
        layer: Layer,
    },
}

/// The permissions granted to one plugin. Empty (deny everything) by default.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Vec<Permission>", into = "Vec<Permission>")]
pub struct PermissionSet {
    granted: Vec<Permission>,
}

impl PermissionSet {
    /// An empty set: every [`PermissionSet::check`] fails.
    pub fn new() -> Self {
        Self::default()
    }

    /// Grant `permission`. Fails with [`kotoscope_core::ErrorCode::InvalidInput`] if it is
    /// malformed or contains a wildcard. Granting twice is a no-op.
    pub fn grant(&mut self, permission: Permission) -> Result<()> {
        let p = normalize(permission)
            .map_err(|why| KotoError::invalid_input(format!("invalid permission grant: {why}")))?;
        if !self.granted.contains(&p) {
            self.granted.push(p);
        }
        Ok(())
    }

    /// Remove a grant. Returns `true` if it was present.
    pub fn revoke(&mut self, permission: &Permission) -> bool {
        let Ok(p) = normalize(permission.clone()) else {
            return false;
        };
        let before = self.granted.len();
        self.granted.retain(|g| g != &p);
        self.granted.len() != before
    }

    /// `Ok(())` if exactly `requested` was granted, otherwise
    /// [`kotoscope_core::ErrorCode::PolicyDenied`].
    pub fn check(&self, requested: &Permission) -> Result<()> {
        match normalize(requested.clone()) {
            Ok(p) if self.granted.contains(&p) => Ok(()),
            _ => Err(KotoError::policy_denied(format!(
                "permission not granted: {requested}"
            ))),
        }
    }

    /// `true` if [`PermissionSet::check`] would succeed.
    pub fn is_granted(&self, requested: &Permission) -> bool {
        self.check(requested).is_ok()
    }

    /// Granted permissions, in the order they were granted.
    pub fn iter(&self) -> impl Iterator<Item = &Permission> {
        self.granted.iter()
    }

    /// Number of grants.
    pub fn len(&self) -> usize {
        self.granted.len()
    }

    /// `true` if nothing is granted.
    pub fn is_empty(&self) -> bool {
        self.granted.is_empty()
    }
}

/// Maximum length of a source id.
const MAX_SOURCE_ID_CHARS: usize = 128;

/// Validate a permission and bring it into canonical form (lowercase host without trailing
/// dot). Returns a human-readable reason on failure.
fn normalize(p: Permission) -> std::result::Result<Permission, String> {
    match p {
        Permission::ReadSource { source_id } => {
            validate_source_id(&source_id)?;
            Ok(Permission::ReadSource { source_id })
        }
        Permission::Network { host } => Ok(Permission::Network {
            host: normalize_host(&host)?,
        }),
        Permission::ReadActiveContext => Ok(Permission::ReadActiveContext),
        Permission::ReadDictionary { layer } => {
            validate_layer(&layer)?;
            Ok(Permission::ReadDictionary { layer })
        }
        Permission::WriteDictionary { layer } => {
            validate_layer(&layer)?;
            Ok(Permission::WriteDictionary { layer })
        }
    }
}

fn has_wildcard(s: &str) -> bool {
    s.contains(['*', '?'])
}

fn validate_source_id(id: &str) -> std::result::Result<(), String> {
    let n = id.chars().count();
    if n == 0 || n > MAX_SOURCE_ID_CHARS {
        return Err(format!(
            "source id must be 1..={MAX_SOURCE_ID_CHARS} characters"
        ));
    }
    if has_wildcard(id) {
        return Err(format!("wildcards are not allowed in source id {id:?}"));
    }
    if id.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(format!(
            "source id {id:?} must not contain whitespace or control characters"
        ));
    }
    Ok(())
}

fn validate_layer(layer: &Layer) -> std::result::Result<(), String> {
    if !layer.is_well_formed() {
        return Err(format!("layer {layer} is not well formed"));
    }
    if layer.scope.as_deref().is_some_and(has_wildcard) {
        return Err(format!("wildcards are not allowed in layer {layer}"));
    }
    Ok(())
}

/// Lowercase DNS name (LDH labels, no trailing dot), dotted IPv4, or bracketed IPv6.
fn normalize_host(host: &str) -> std::result::Result<String, String> {
    if has_wildcard(host) {
        return Err(format!("wildcards are not allowed in host {host:?}"));
    }
    if let Some(inner) = host.strip_prefix('[') {
        let inner = inner
            .strip_suffix(']')
            .ok_or_else(|| format!("unterminated IPv6 literal {host:?}"))?;
        let ip: std::net::Ipv6Addr = inner
            .parse()
            .map_err(|_| format!("invalid IPv6 literal {host:?}"))?;
        return Ok(format!("[{ip}]"));
    }
    let h = host.strip_suffix('.').unwrap_or(host).to_ascii_lowercase();
    if h.is_empty() || h.len() > 253 {
        return Err(format!("host {host:?} must be 1..=253 characters"));
    }
    for label in h.split('.') {
        let ok = (1..=63).contains(&label.len())
            && label
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
            && !label.starts_with('-')
            && !label.ends_with('-');
        if !ok {
            return Err(format!(
                "host {host:?} must be a plain DNS name (ASCII, punycode for IDN) or an IP \
                 literal, without scheme, port or path"
            ));
        }
    }
    Ok(h)
}

impl TryFrom<Vec<Permission>> for PermissionSet {
    type Error = KotoError;
    fn try_from(list: Vec<Permission>) -> Result<Self> {
        let mut set = Self::new();
        for p in list {
            set.grant(p)?;
        }
        Ok(set)
    }
}

impl From<PermissionSet> for Vec<Permission> {
    fn from(set: PermissionSet) -> Self {
        set.granted
    }
}

impl fmt::Display for Permission {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Permission::ReadSource { source_id } => write!(f, "read_source:{source_id}"),
            Permission::Network { host } => write!(f, "network:{host}"),
            Permission::ReadActiveContext => f.write_str("read_active_context"),
            Permission::ReadDictionary { layer } => write!(f, "read_dictionary:{layer}"),
            Permission::WriteDictionary { layer } => write!(f, "write_dictionary:{layer}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kotoscope_core::{ErrorCode, LayerKind};

    fn net(h: &str) -> Permission {
        Permission::Network { host: h.into() }
    }
    fn src(s: &str) -> Permission {
        Permission::ReadSource {
            source_id: s.into(),
        }
    }

    #[test]
    fn empty_set_denies_everything() {
        let set = PermissionSet::new();
        assert!(set.is_empty());
        for p in [
            src("repo"),
            net("example.com"),
            Permission::ReadActiveContext,
            Permission::ReadDictionary {
                layer: Layer::user(),
            },
            Permission::WriteDictionary {
                layer: Layer::project("kotoscope"),
            },
        ] {
            let e = set.check(&p).unwrap_err();
            assert_eq!(e.code, ErrorCode::PolicyDenied, "{p}");
            assert!(e.message.contains(&p.to_string()));
        }
    }

    #[test]
    fn exact_grants_are_allowed() {
        let mut set = PermissionSet::new();
        set.grant(src("repo-a")).unwrap();
        set.grant(net("api.example.com")).unwrap();
        set.grant(Permission::ReadActiveContext).unwrap();
        set.grant(Permission::WriteDictionary {
            layer: Layer::project("kotoscope"),
        })
        .unwrap();
        assert_eq!(set.len(), 4);
        set.check(&src("repo-a")).unwrap();
        set.check(&net("api.example.com")).unwrap();
        set.check(&Permission::ReadActiveContext).unwrap();
        set.check(&Permission::WriteDictionary {
            layer: Layer::project("kotoscope"),
        })
        .unwrap();
    }

    #[test]
    fn grants_do_not_generalize() {
        let mut set = PermissionSet::new();
        set.grant(src("repo-a")).unwrap();
        set.grant(net("example.com")).unwrap();
        set.grant(Permission::WriteDictionary {
            layer: Layer::project("a"),
        })
        .unwrap();
        assert!(!set.is_granted(&src("repo-b")));
        assert!(!set.is_granted(&src("repo-a/sub")));
        assert!(!set.is_granted(&net("api.example.com")));
        assert!(!set.is_granted(&net("example.com.evil.net")));
        assert!(!set.is_granted(&Permission::WriteDictionary {
            layer: Layer::project("b")
        }));
        assert!(!set.is_granted(&Permission::ReadDictionary {
            layer: Layer::project("a")
        }));
        assert!(!set.is_granted(&Permission::ReadActiveContext));
    }

    #[test]
    fn host_comparison_ignores_case_and_trailing_dot() {
        let mut set = PermissionSet::new();
        set.grant(net("API.Example.COM.")).unwrap();
        assert!(set.is_granted(&net("api.example.com")));
        assert!(set.is_granted(&net("api.example.com.")));
        assert_eq!(set.iter().next(), Some(&net("api.example.com")));
    }

    #[test]
    fn ip_literals_are_accepted() {
        let mut set = PermissionSet::new();
        set.grant(net("127.0.0.1")).unwrap();
        set.grant(net("[::1]")).unwrap();
        assert!(set.is_granted(&net("127.0.0.1")));
        assert!(set.is_granted(&net("[::1]")));
    }

    #[test]
    fn wildcards_and_malformed_grants_are_rejected() {
        for p in [
            net("*"),
            net("*.example.com"),
            net(""),
            net("."),
            net("https://example.com"),
            net("example.com:443"),
            net("example.com/path"),
            net("exa mple.com"),
            net("-example.com"),
            net("example-.com"),
            net("a..b"),
            net("例え.jp"),
            net(&format!("{}.com", "a".repeat(64))),
            net(&format!("{}com", "a.".repeat(127))),
            net("[::1"),
            net("[zz::1]"),
            src(""),
            src("*"),
            src("repo-?"),
            src(" repo"),
            src("repo\n"),
            src(&"r".repeat(129)),
            Permission::WriteDictionary {
                layer: Layer {
                    kind: LayerKind::Project,
                    scope: None,
                },
            },
            Permission::ReadDictionary {
                layer: Layer {
                    kind: LayerKind::Project,
                    scope: Some("*".into()),
                },
            },
        ] {
            let mut set = PermissionSet::new();
            let e = set.grant(p.clone()).unwrap_err();
            assert_eq!(e.code, ErrorCode::InvalidInput, "{p:?}");
            assert!(set.is_empty());
            assert!(!set.is_granted(&p));
        }
    }

    #[test]
    fn granting_twice_is_a_noop_and_revoke_works() {
        let mut set = PermissionSet::new();
        set.grant(net("example.com")).unwrap();
        set.grant(net("EXAMPLE.com")).unwrap();
        assert_eq!(set.len(), 1);
        assert!(set.revoke(&net("Example.com")));
        assert!(!set.revoke(&net("example.com")));
        assert!(!set.revoke(&net("*")));
        assert!(set.is_empty());
        assert!(!set.is_granted(&net("example.com")));
    }

    #[test]
    fn serde_roundtrip_validates() {
        let mut set = PermissionSet::new();
        set.grant(src("repo")).unwrap();
        set.grant(Permission::ReadActiveContext).unwrap();
        set.grant(Permission::ReadDictionary {
            layer: Layer::global(),
        })
        .unwrap();
        let json = serde_json::to_string(&set).unwrap();
        let back: PermissionSet = serde_json::from_str(&json).unwrap();
        assert_eq!(back, set);
        let bad = r#"[{"kind":"network","host":"*.example.com"}]"#;
        assert!(serde_json::from_str::<PermissionSet>(bad).is_err());
    }

    #[test]
    fn display_is_stable() {
        assert_eq!(src("r").to_string(), "read_source:r");
        assert_eq!(net("h").to_string(), "network:h");
        assert_eq!(
            Permission::ReadActiveContext.to_string(),
            "read_active_context"
        );
        assert_eq!(
            Permission::ReadDictionary {
                layer: Layer::user()
            }
            .to_string(),
            "read_dictionary:user"
        );
        assert_eq!(
            Permission::WriteDictionary {
                layer: Layer::app("x")
            }
            .to_string(),
            "write_dictionary:app:x"
        );
    }
}
