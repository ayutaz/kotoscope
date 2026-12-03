//! Confining paths to a source root.

use kotoscope_core::{KotoError, Result};
use std::path::{Path, PathBuf};

/// Resolve `candidate` (a path relative to `root`) to a canonical path that is guaranteed to be
/// inside `root`.
///
/// Rejected with [`kotoscope_core::ErrorCode::PolicyDenied`]:
/// - absolute candidates, drive letters (`C:`), UNC / verbatim prefixes (`\\server`, `\\?\`)
///   and a leading `/` or `\`;
/// - any `..` component (split on both `/` and `\`), even if it would stay inside the root;
/// - NUL bytes;
/// - on Windows, `:` (alternate data streams) and reserved device names (`CON`, `NUL`, ...);
/// - a candidate that resolves (through symbolic links) to a location outside the root.
///
/// Both `root` and the candidate must exist, because both are canonicalized; a missing path
/// yields [`kotoscope_core::ErrorCode::NotFound`]. On Windows, the containment check ignores
/// case and the `\\?\` prefix that `canonicalize` adds.
pub fn resolve_within_root(root: &Path, candidate: &Path) -> Result<PathBuf> {
    let text = candidate.to_string_lossy();
    if candidate.is_absolute() || candidate.has_root() {
        return Err(KotoError::policy_denied(format!(
            "path {text:?} must be relative to the source root"
        )));
    }
    if let Some(why) = lexical_violation(&text, cfg!(windows)) {
        return Err(KotoError::policy_denied(format!(
            "path {text:?} rejected: {why}"
        )));
    }
    let root = std::fs::canonicalize(root).map_err(|e| {
        let code = KotoError::from(e);
        KotoError::new(
            code.code,
            format!("cannot resolve source root: {}", code.message),
        )
    })?;
    let resolved = std::fs::canonicalize(root.join(candidate)).map_err(|e| {
        let code = KotoError::from(e);
        KotoError::new(
            code.code,
            format!("cannot resolve {text:?}: {}", code.message),
        )
    })?;
    if is_within(&resolved, &root) {
        Ok(resolved)
    } else {
        Err(KotoError::policy_denied(format!(
            "path {text:?} resolves outside the source root"
        )))
    }
}

#[cfg(not(windows))]
fn is_within(path: &Path, root: &Path) -> bool {
    path.starts_with(root)
}

#[cfg(windows)]
fn is_within(path: &Path, root: &Path) -> bool {
    windows_path_within(&path.to_string_lossy(), &root.to_string_lossy())
}

/// Device names that Win32 maps to devices in every directory, with or without an extension.
const WINDOWS_RESERVED: &[&str] = &[
    "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8",
    "com9", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
];

/// Lexical checks on the candidate. `windows` enables the Windows-only rules, so that they can
/// be tested on every platform.
fn lexical_violation(candidate: &str, windows: bool) -> Option<&'static str> {
    if candidate.contains('\0') {
        return Some("NUL byte");
    }
    if candidate.starts_with(['/', '\\']) {
        return Some("absolute, UNC or verbatim path");
    }
    let mut chars = candidate.chars();
    if let (Some(d), Some(':')) = (chars.next(), chars.next()) {
        if d.is_ascii_alphabetic() {
            return Some("drive-letter path");
        }
    }
    for part in candidate.split(['/', '\\']) {
        if part == ".." {
            return Some("parent directory component");
        }
        if windows {
            if part.contains(':') {
                return Some("':' (alternate data stream)");
            }
            let stem = part.split('.').next().unwrap_or(part).to_ascii_lowercase();
            if WINDOWS_RESERVED.contains(&stem.trim_end()) {
                return Some("reserved device name");
            }
        }
    }
    None
}

/// Windows containment check on path strings: ignores case, `/` vs `\`, and the `\\?\`
/// (`\\?\UNC\`) prefix.
#[cfg_attr(not(windows), allow(dead_code))]
fn windows_path_within(path: &str, root: &str) -> bool {
    fn canon(s: &str) -> String {
        let s = s.replace('/', "\\");
        let s = if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
            format!(r"\\{rest}")
        } else if let Some(rest) = s.strip_prefix(r"\\?\") {
            rest.to_string()
        } else {
            s
        };
        s.trim_end_matches('\\').to_lowercase()
    }
    let (path, root) = (canon(path), canon(root));
    path == root
        || path
            .strip_prefix(&root)
            .is_some_and(|rest| rest.starts_with('\\'))
}

#[cfg(test)]
mod tests {
    use super::*;
    use kotoscope_core::ErrorCode;
    use std::fs;

    fn setup() -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("root");
        fs::create_dir_all(root.join("src")).unwrap();
        fs::write(root.join("src/main.rs"), "fn main() {}").unwrap();
        fs::write(dir.path().join("outside.txt"), "secret").unwrap();
        (dir, root)
    }

    #[test]
    fn resolves_files_inside_root() {
        let (_d, root) = setup();
        let p = resolve_within_root(&root, Path::new("src/main.rs")).unwrap();
        assert!(p.is_absolute());
        assert!(p.ends_with("src/main.rs"));
        assert!(p.starts_with(fs::canonicalize(&root).unwrap()));
        let p = resolve_within_root(&root, Path::new("./src")).unwrap();
        assert!(p.ends_with("src"));
        let p = resolve_within_root(&root, Path::new("")).unwrap();
        assert_eq!(p, fs::canonicalize(&root).unwrap());
    }

    #[test]
    fn rejects_parent_components_even_when_inside() {
        let (_d, root) = setup();
        for c in ["../outside.txt", "src/../src/main.rs", "src/..", ".."] {
            let e = resolve_within_root(&root, Path::new(c)).unwrap_err();
            assert_eq!(e.code, ErrorCode::PolicyDenied, "{c}");
        }
    }

    #[test]
    fn rejects_absolute_candidates() {
        let (d, root) = setup();
        let abs = d.path().join("outside.txt");
        let e = resolve_within_root(&root, &abs).unwrap_err();
        assert_eq!(e.code, ErrorCode::PolicyDenied);
        // Even an absolute path that is inside the root: callers must pass relative paths.
        let inside = root.join("src/main.rs");
        let e = resolve_within_root(&root, &inside).unwrap_err();
        assert_eq!(e.code, ErrorCode::PolicyDenied);
    }

    #[test]
    fn missing_paths_are_not_found() {
        let (d, root) = setup();
        let e = resolve_within_root(&root, Path::new("nope.txt")).unwrap_err();
        assert_eq!(e.code, ErrorCode::NotFound);
        let e = resolve_within_root(&d.path().join("no-root"), Path::new("a")).unwrap_err();
        assert_eq!(e.code, ErrorCode::NotFound);
    }

    #[cfg(unix)]
    #[test]
    fn symlink_escaping_root_is_denied() {
        use std::os::unix::fs::symlink;
        let (d, root) = setup();
        symlink(d.path().join("outside.txt"), root.join("link.txt")).unwrap();
        symlink(d.path(), root.join("linkdir")).unwrap();
        for c in ["link.txt", "linkdir", "linkdir/outside.txt"] {
            let e = resolve_within_root(&root, Path::new(c)).unwrap_err();
            assert_eq!(e.code, ErrorCode::PolicyDenied, "{c}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn symlink_inside_root_is_resolved() {
        use std::os::unix::fs::symlink;
        let (_d, root) = setup();
        symlink(root.join("src/main.rs"), root.join("alias.rs")).unwrap();
        let p = resolve_within_root(&root, Path::new("alias.rs")).unwrap();
        assert_eq!(p, fs::canonicalize(root.join("src/main.rs")).unwrap());
    }

    #[cfg(unix)]
    #[test]
    fn root_given_through_a_symlink_works() {
        use std::os::unix::fs::symlink;
        let (d, root) = setup();
        let alias = d.path().join("root-alias");
        symlink(&root, &alias).unwrap();
        let p = resolve_within_root(&alias, Path::new("src/main.rs")).unwrap();
        assert!(p.starts_with(fs::canonicalize(&root).unwrap()));
    }

    #[cfg(windows)]
    #[test]
    fn symlink_escaping_root_is_denied() {
        use std::os::windows::fs::{symlink_dir, symlink_file};
        let (d, root) = setup();
        // Creating symlinks needs Developer Mode or SeCreateSymbolicLinkPrivilege.
        // ERROR_PRIVILEGE_NOT_HELD (1314) is the only accepted failure.
        match symlink_file(d.path().join("outside.txt"), root.join("link.txt")) {
            Ok(()) => {
                symlink_dir(d.path(), root.join("linkdir")).unwrap();
                for c in ["link.txt", "linkdir", r"linkdir\outside.txt"] {
                    let e = resolve_within_root(&root, Path::new(c)).unwrap_err();
                    assert_eq!(e.code, ErrorCode::PolicyDenied, "{c}");
                }
            }
            Err(e) => {
                assert_eq!(e.raw_os_error(), Some(1314), "{e}");
                eprintln!("symlink privilege not held; symlink escape not exercised");
            }
        }
    }

    #[cfg(windows)]
    #[test]
    fn windows_case_and_verbatim_prefix() {
        let (_d, root) = setup();
        let upper = PathBuf::from(root.to_string_lossy().to_uppercase());
        let p = resolve_within_root(&upper, Path::new(r"SRC\MAIN.RS")).unwrap();
        assert!(p.to_string_lossy().to_lowercase().ends_with(r"src\main.rs"));
    }

    #[test]
    fn lexical_rules_common() {
        for c in [
            "/etc/passwd",
            r"\Windows\System32",
            r"\\server\share\x",
            r"\\?\C:\x",
            "//server/share",
            "C:x",
            r"c:\x",
            "..",
            r"..\..\x",
            r"a\..\b",
            "a/../b",
            "a\0b",
        ] {
            assert!(lexical_violation(c, false).is_some(), "{c:?}");
            assert!(lexical_violation(c, true).is_some(), "{c:?} (windows)");
        }
        for c in [
            "",
            ".",
            "src/main.rs",
            "a/b.c/d",
            "...",
            "..a",
            "a..",
            "日本語/文書.md",
        ] {
            assert_eq!(lexical_violation(c, false), None, "{c:?}");
            assert_eq!(lexical_violation(c, true), None, "{c:?} (windows)");
        }
    }

    #[test]
    fn lexical_rules_windows_only() {
        for c in [
            "file.txt:secret",
            "a/b:c",
            "CON",
            "nul.txt",
            r"dir\Com1",
            "LPT9.log",
            "aux",
        ] {
            assert!(lexical_violation(c, true).is_some(), "{c:?}");
            assert_eq!(lexical_violation(c, false), None, "{c:?}");
        }
        for c in ["console.txt", "com10", "lpt", "nullable.rs"] {
            assert_eq!(lexical_violation(c, true), None, "{c:?}");
        }
    }

    #[test]
    fn windows_containment_ignores_case_and_prefix() {
        let root = r"C:\Users\Foo\proj";
        for p in [
            r"C:\Users\Foo\proj",
            r"C:\Users\Foo\proj\",
            r"\\?\C:\Users\Foo\proj\a.txt",
            r"c:\users\foo\PROJ\src\main.rs",
            "C:/Users/Foo/proj/a",
        ] {
            assert!(windows_path_within(p, root), "{p}");
        }
        assert!(windows_path_within(
            r"\\?\C:\Users\Foo\proj\a",
            r"\\?\c:\users\foo\proj"
        ));
        for p in [
            r"C:\Users\Foo\proj2\a",
            r"C:\Users\Foo",
            r"D:\Users\Foo\proj\a",
            r"\\?\D:\Users\Foo\proj",
        ] {
            assert!(!windows_path_within(p, root), "{p}");
        }
        assert!(windows_path_within(
            r"\\?\UNC\server\share\dir\f",
            r"\\server\share\dir"
        ));
        assert!(!windows_path_within(
            r"\\?\UNC\server\share\dir2",
            r"\\server\share\dir"
        ));
    }
}
