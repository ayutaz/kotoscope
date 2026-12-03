//! Security policy for KotoScope: path allow/deny rules, secret detection and resource limits.
//!
//! Principles (see `docs/architecture/threat-model.md` and this crate's README):
//! - Only registered sources are scanned; nothing outside the source root is read
//!   ([`resolve_within_root`]).
//! - Secret-bearing files (`.env`, private keys, credentials) are never read ([`is_secret_path`]).
//! - Symlinks are not followed by default.
//! - Every scan is bounded (file size, total bytes, file count, depth) ([`ScanPolicy`],
//!   [`ByteBudget`]); binary content is skipped ([`is_probably_binary`]).
//! - Text that looks like a credential is never turned into a dictionary term
//!   ([`looks_like_secret`], [`redact_secrets`]).
//! - Password managers and similar apps are never observed or learned from
//!   ([`is_sensitive_app`]).
//! - Plugins get nothing unless explicitly granted ([`PermissionSet`]).
//! - Extracted text is data, never instructions: this crate only returns strings and never
//!   executes or evaluates them.

#![deny(missing_docs)]

pub mod apps;
pub mod binary;
pub mod budget;
pub mod confine;
pub mod paths;
pub mod permission;
pub mod policy;
pub mod redact;
pub mod secrets;

pub use apps::is_sensitive_app;
pub use binary::is_probably_binary;
pub use budget::ByteBudget;
pub use confine::resolve_within_root;
pub use paths::{is_secret_path, SecretPathReason};
pub use permission::{Permission, PermissionSet};
pub use policy::ScanPolicy;
pub use redact::{redact_secrets, REDACTED};
pub use secrets::looks_like_secret;
