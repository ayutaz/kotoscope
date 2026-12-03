//! Security policy for KotoScope: path allow/deny rules, secret detection and resource limits.
//!
//! Principles (see `docs/architecture/threat-model.md`):
//! - Only registered sources are scanned; nothing outside the source root is read.
//! - Secret-bearing files (`.env`, private keys, credentials) are never read.
//! - Symlinks are not followed by default.
//! - Every scan is bounded (file size, total bytes, file count, depth).
//! - Text that looks like a credential is never turned into a dictionary term.

pub mod paths;
pub mod policy;
pub mod secrets;

pub use paths::{is_secret_path, SecretPathReason};
pub use policy::ScanPolicy;
pub use secrets::looks_like_secret;
