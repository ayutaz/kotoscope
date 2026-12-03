//! Secret-bearing path detection. Applied to every path before it is opened.

use std::path::{Component, Path};

/// Why a path is considered secret-bearing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecretPathReason {
    /// `.env`, `.env.*` or `*.env` files.
    EnvFile,
    /// Private keys and key-like files (`.pem`, `.key`, `.p12`, ...).
    PrivateKey,
    /// Credential files (`credentials.json`, `.netrc`, `id_rsa`, service accounts, ...).
    Credentials,
    /// Inside a directory that holds secrets (`.ssh`, `.gnupg`, `.aws`, ...).
    SecretDirectory,
    /// Keystores and password databases (`.jks`, `.kdbx`, ...).
    Keystore,
}

const SECRET_DIRS: &[&str] = &[
    ".ssh",
    ".gnupg",
    ".aws",
    ".azure",
    ".kube",
    ".docker",
    ".password-store",
];

const CREDENTIAL_NAMES: &[&str] = &[
    "credentials",
    "credentials.json",
    "credentials.yml",
    "credentials.yaml",
    "credentials.toml",
    ".netrc",
    "_netrc",
    ".npmrc",
    ".pypirc",
    ".git-credentials",
    ".htpasswd",
    "secrets.json",
    "secrets.yml",
    "secrets.yaml",
    "secrets.toml",
    "secret.json",
    "client_secret.json",
    "token.json",
    ".vault-token",
    "terraform.tfstate",
    "terraform.tfstate.backup",
    "id_rsa",
    "id_dsa",
    "id_ecdsa",
    "id_ed25519",
];

const KEY_EXTENSIONS: &[&str] = &[
    "pem", "key", "p12", "pfx", "der", "ppk", "asc", "gpg", "pgp",
];
const KEYSTORE_EXTENSIONS: &[&str] = &["jks", "keystore", "kdbx", "kdb", "p8", "mobileprovision"];

/// Returns `Some(reason)` if `path` (relative or absolute) must never be read.
///
/// The check is purely lexical and case-insensitive, so it is cheap enough to run on
/// every directory entry.
pub fn is_secret_path(path: &Path) -> Option<SecretPathReason> {
    for comp in path.components() {
        if let Component::Normal(os) = comp {
            let s = os.to_string_lossy().to_ascii_lowercase();
            if SECRET_DIRS.contains(&s.as_str()) {
                return Some(SecretPathReason::SecretDirectory);
            }
        }
    }
    let name = path.file_name()?.to_string_lossy().to_ascii_lowercase();
    if name == ".env" || name.starts_with(".env.") || name.ends_with(".env") {
        // `.env.example` / `.env.sample` / `.env.template` are documentation, but they are
        // frequently filled with real values by mistake. Fail safe: treat them as secret too.
        return Some(SecretPathReason::EnvFile);
    }
    if CREDENTIAL_NAMES.contains(&name.as_str())
        || name.starts_with("id_rsa")
        || name.starts_with("id_ed25519")
        || name.starts_with("service-account")
        || name.starts_with("service_account")
        || (name.contains("secret")
            && (name.ends_with(".json") || name.ends_with(".yaml") || name.ends_with(".yml")))
    {
        return Some(SecretPathReason::Credentials);
    }
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase());
    if let Some(ext) = ext.as_deref() {
        if KEY_EXTENSIONS.contains(&ext) {
            return Some(SecretPathReason::PrivateKey);
        }
        if KEYSTORE_EXTENSIONS.contains(&ext) {
            return Some(SecretPathReason::Keystore);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_secret_files() {
        for p in [
            ".env",
            "app/.env.local",
            ".env.production",
            "prod.env",
            "certs/server.pem",
            "server.KEY",
            "home/.ssh/config",
            ".aws/credentials",
            "id_rsa",
            "id_ed25519.pub",
            "gcp/service-account-prod.json",
            "config/secrets.yml",
            "my_secret_config.json",
            "release.keystore",
            "vault.kdbx",
            ".npmrc",
            "infra/terraform.tfstate",
        ] {
            assert!(
                is_secret_path(Path::new(p)).is_some(),
                "{p} should be secret"
            );
        }
    }

    #[test]
    fn allows_normal_files() {
        for p in [
            "README.md",
            "src/main.rs",
            "package.json",
            "Cargo.toml",
            "docs/environment.md",
            "src/keyboard.rs",
            "src/secretary.rs",
            "monkey.py",
        ] {
            assert!(
                is_secret_path(Path::new(p)).is_none(),
                "{p} should be allowed"
            );
        }
    }
}
