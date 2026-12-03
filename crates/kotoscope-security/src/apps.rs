//! Applications whose input must never be captured as context or learned from.
//!
//! The list only contains identifiers confirmed from official sources; see the crate README
//! for the source of every entry.

/// macOS bundle identifiers (compared case-insensitively).
pub const SENSITIVE_BUNDLE_IDS: &[&str] = &[
    "com.1password.1password",            // 1Password 8
    "com.bitwarden.desktop",              // Bitwarden
    "org.keepassxc.keepassxc",            // KeePassXC
    "com.apple.keychainaccess",           // Keychain Access
    "com.apple.Passwords",                // Passwords (macOS 15+)
    "me.proton.pass.electron",            // Proton Pass
    "in.sinew.Enpass-Desktop",            // Enpass (bundle id seen in Info.plist)
    "in.sinew.Enpass-Desktop.App",        // Enpass (id in the vendor's Intune guide)
    "com.keepersecurity.passwordmanager", // Keeper
];

/// Windows executable file names (compared case-insensitively).
pub const SENSITIVE_EXE_NAMES: &[&str] = &[
    "1Password.exe", // 1Password 8
    "Bitwarden.exe", // Bitwarden
    "KeePassXC.exe", // KeePassXC
    "KeePass.exe",   // KeePass 2.x
    "Enpass.exe",    // Enpass
];

/// `true` if `app_id` is a password manager or similar application for which context capture
/// and learning are disabled by default.
///
/// `app_id` is a macOS bundle id (`com.bitwarden.desktop`) or a Windows executable name
/// (`KeePassXC.exe`); a full Windows or POSIX path to the executable is also accepted.
/// Comparison ignores ASCII case and surrounding whitespace.
pub fn is_sensitive_app(app_id: &str) -> bool {
    let id = app_id.trim();
    if id.is_empty() {
        return false;
    }
    let name = id.rsplit(['\\', '/']).next().unwrap_or(id);
    SENSITIVE_BUNDLE_IDS
        .iter()
        .any(|b| b.eq_ignore_ascii_case(id))
        || SENSITIVE_EXE_NAMES
            .iter()
            .any(|e| e.eq_ignore_ascii_case(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_password_managers_on_macos() {
        for id in [
            "com.1password.1password",
            "com.bitwarden.desktop",
            "org.keepassxc.keepassxc",
            "com.apple.keychainaccess",
            "com.apple.Passwords",
            "me.proton.pass.electron",
            "in.sinew.Enpass-Desktop",
            "in.sinew.Enpass-Desktop.App",
            "com.keepersecurity.passwordmanager",
        ] {
            assert!(is_sensitive_app(id), "{id}");
        }
    }

    #[test]
    fn known_password_managers_on_windows() {
        for id in [
            "1Password.exe",
            "Bitwarden.exe",
            "KeePassXC.exe",
            "KeePass.exe",
            "Enpass.exe",
        ] {
            assert!(is_sensitive_app(id), "{id}");
        }
    }

    #[test]
    fn case_whitespace_and_paths_are_normalized() {
        assert!(is_sensitive_app("  COM.BITWARDEN.DESKTOP "));
        assert!(is_sensitive_app("keepassxc.exe"));
        assert!(is_sensitive_app(
            r"C:\Program Files\KeePassXC\KeePassXC.exe"
        ));
        assert!(is_sensitive_app(
            r"C:/Users/a/AppData/Local/1Password/app/8/1Password.exe"
        ));
    }

    #[test]
    fn ordinary_apps_are_not_sensitive() {
        for id in [
            "",
            "com.microsoft.VSCode",
            "com.apple.Terminal",
            "code.exe",
            "notepad.exe",
            "com.bitwarden",
            "com.bitwarden.desktop.evil",
            "keepassxc",
            r"C:\KeePassXC.exe\notepad.exe",
        ] {
            assert!(!is_sensitive_app(id), "{id}");
        }
    }

    #[test]
    fn lists_are_lowercase_free_of_duplicates() {
        for list in [SENSITIVE_BUNDLE_IDS, SENSITIVE_EXE_NAMES] {
            let mut seen = std::collections::HashSet::new();
            for id in list {
                assert!(seen.insert(id.to_ascii_lowercase()), "duplicate {id}");
            }
        }
        for exe in SENSITIVE_EXE_NAMES {
            assert!(exe.to_ascii_lowercase().ends_with(".exe"), "{exe}");
        }
    }
}
