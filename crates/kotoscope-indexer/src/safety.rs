//! Root confinement.

use std::path::{Path, PathBuf};

use kotoscope_core::{KotoError, Result};

/// Canonicalize `path` and require it to lie inside `canonical_root`.
///
/// Private stand-in for `kotoscope_security::resolve_within_root` (planned).
/// `canonical_root` must already be canonical.
pub(crate) fn resolve_within_root(canonical_root: &Path, path: &Path) -> Result<PathBuf> {
    let resolved = std::fs::canonicalize(path)?;
    if resolved.starts_with(canonical_root) {
        Ok(resolved)
    } else {
        Err(KotoError::policy_denied(
            "path resolves outside the source root",
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kotoscope_core::ErrorCode;
    use std::fs;

    #[test]
    fn accepts_paths_inside_root() {
        let dir = tempfile::tempdir().unwrap();
        let root = fs::canonicalize(dir.path()).unwrap();
        fs::create_dir(root.join("a")).unwrap();
        fs::write(root.join("a/b.txt"), "x").unwrap();
        let got = resolve_within_root(&root, &root.join("a/../a/b.txt")).unwrap();
        assert_eq!(got, root.join("a/b.txt"));
    }

    #[test]
    fn rejects_paths_outside_root() {
        let outer = tempfile::tempdir().unwrap();
        let outer_c = fs::canonicalize(outer.path()).unwrap();
        fs::create_dir(outer_c.join("root")).unwrap();
        fs::write(outer_c.join("outside.txt"), "x").unwrap();
        let root = outer_c.join("root");
        let err = resolve_within_root(&root, &root.join("../outside.txt")).unwrap_err();
        assert_eq!(err.code, ErrorCode::PolicyDenied);
    }

    #[cfg(unix)]
    #[test]
    fn rejects_symlink_escaping_root() {
        let outer = tempfile::tempdir().unwrap();
        let outer_c = fs::canonicalize(outer.path()).unwrap();
        fs::create_dir(outer_c.join("root")).unwrap();
        fs::write(outer_c.join("outside.txt"), "x").unwrap();
        let root = outer_c.join("root");
        std::os::unix::fs::symlink(outer_c.join("outside.txt"), root.join("link.txt")).unwrap();
        let err = resolve_within_root(&root, &root.join("link.txt")).unwrap_err();
        assert_eq!(err.code, ErrorCode::PolicyDenied);
    }

    #[test]
    fn missing_path_is_not_found() {
        let dir = tempfile::tempdir().unwrap();
        let root = fs::canonicalize(dir.path()).unwrap();
        let err = resolve_within_root(&root, &root.join("nope")).unwrap_err();
        assert_eq!(err.code, ErrorCode::NotFound);
    }
}
