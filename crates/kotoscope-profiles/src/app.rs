//! App profiles: classify the focused application from its [`AppId`]
//! (macOS bundle id or lowercased Windows executable name).

use kotoscope_core::{AppId, Role};

/// Broad category of the focused application.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AppCategory {
    /// Text / code editor (VS Code, Cursor, ...).
    CodeEditor,
    /// Full IDE (JetBrains IDEs, Visual Studio, Xcode, ...).
    Ide,
    /// Terminal emulator or shell host.
    Terminal,
    /// AI coding agent running in a terminal (Claude Code, Codex CLI, Gemini CLI).
    /// Only ever set from an explicit [`ContextHint`], never from the app id alone.
    AiAgentCli,
    /// Chat (Slack, Discord, Teams).
    Chat,
    /// Web browser. Browser-based apps such as Google Docs are classified here.
    Browser,
    /// Office suite (Word, Excel, PowerPoint, Outlook).
    Office,
    /// Note-taking app (Notion, ...).
    Notes,
    /// Game engine editor (Unity, ...).
    GameEngine,
    /// Password manager. Context capture and learning are always disabled.
    PasswordManager,
    /// Not recognized.
    Unknown,
}

impl AppCategory {
    /// Every category, for exhaustive tests and UIs.
    pub const ALL: [AppCategory; 11] = [
        AppCategory::CodeEditor,
        AppCategory::Ide,
        AppCategory::Terminal,
        AppCategory::AiAgentCli,
        AppCategory::Chat,
        AppCategory::Browser,
        AppCategory::Office,
        AppCategory::Notes,
        AppCategory::GameEngine,
        AppCategory::PasswordManager,
        AppCategory::Unknown,
    ];
}

/// What KotoScope knows about an application.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AppProfile {
    /// Category of the app.
    pub category: AppCategory,
    /// Role to assume in this app when the user did not pick one explicitly.
    pub default_role: Option<Role>,
    /// Human-readable app name.
    pub display_name: &'static str,
}

impl AppProfile {
    /// Profile used for unrecognized apps.
    pub const UNKNOWN: AppProfile = AppProfile {
        category: AppCategory::Unknown,
        default_role: None,
        display_name: "Unknown",
    };
}

/// Explicit context hint supplied by shell integration or manual registration
/// (handled by another component). This is the only way to detect AI agent CLIs,
/// which run inside an ordinary terminal and cannot be told apart by app id.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct ContextHint {
    /// Working directory / file path reported by the integration (used by project resolution).
    pub path: Option<String>,
    /// Host application, if known.
    pub app: Option<AppId>,
    /// Agent name such as `"claude-code"`, `"codex-cli"` or `"gemini-cli"`.
    pub agent: Option<String>,
}

/// One known application: every id it may report, and its profile.
struct AppRule {
    /// macOS bundle ids and lowercased Windows exe names.
    ids: &'static [&'static str],
    profile: AppProfile,
}

/// Build a profile in a `const` context.
const fn profile(
    category: AppCategory,
    default_role: Option<Role>,
    display_name: &'static str,
) -> AppProfile {
    AppProfile {
        category,
        default_role,
        display_name,
    }
}

const ENG: Option<Role> = Some(Role::Engineer);

/// Known applications. Only ids confirmed from primary sources (vendor docs, official
/// repositories, or the app's own `Info.plist`) are listed; see README for sources.
const APPS: &[AppRule] = &[
    // --- code editors ---
    AppRule {
        ids: &["com.microsoft.VSCode", "code.exe"],
        profile: profile(AppCategory::CodeEditor, ENG, "Visual Studio Code"),
    },
    AppRule {
        ids: &["com.microsoft.VSCodeInsiders", "code - insiders.exe"],
        profile: profile(
            AppCategory::CodeEditor,
            ENG,
            "Visual Studio Code - Insiders",
        ),
    },
    AppRule {
        ids: &["com.todesktop.230313mzl4w4u92", "cursor.exe"],
        profile: profile(AppCategory::CodeEditor, ENG, "Cursor"),
    },
    AppRule {
        ids: &["dev.zed.Zed", "zed.exe"],
        profile: profile(AppCategory::CodeEditor, ENG, "Zed"),
    },
    // --- IDEs ---
    AppRule {
        ids: &["com.jetbrains.intellij.ce", "idea64.exe"],
        profile: profile(AppCategory::Ide, ENG, "IntelliJ IDEA"),
    },
    AppRule {
        ids: &["com.jetbrains.pycharm.ce", "pycharm64.exe"],
        profile: profile(AppCategory::Ide, ENG, "PyCharm"),
    },
    AppRule {
        ids: &["webstorm64.exe"],
        profile: profile(AppCategory::Ide, ENG, "WebStorm"),
    },
    AppRule {
        ids: &["goland64.exe"],
        profile: profile(AppCategory::Ide, ENG, "GoLand"),
    },
    AppRule {
        ids: &["clion64.exe"],
        profile: profile(AppCategory::Ide, ENG, "CLion"),
    },
    AppRule {
        ids: &["rustrover.exe"],
        profile: profile(AppCategory::Ide, ENG, "RustRover"),
    },
    AppRule {
        ids: &["rider64.exe"],
        profile: profile(AppCategory::Ide, ENG, "Rider"),
    },
    AppRule {
        ids: &["phpstorm64.exe"],
        profile: profile(AppCategory::Ide, ENG, "PhpStorm"),
    },
    AppRule {
        ids: &["rubymine64.exe"],
        profile: profile(AppCategory::Ide, ENG, "RubyMine"),
    },
    AppRule {
        ids: &["datagrip64.exe"],
        profile: profile(AppCategory::Ide, ENG, "DataGrip"),
    },
    AppRule {
        ids: &["studio64.exe"],
        profile: profile(AppCategory::Ide, ENG, "Android Studio"),
    },
    AppRule {
        ids: &["devenv.exe"],
        profile: profile(AppCategory::Ide, ENG, "Visual Studio"),
    },
    AppRule {
        ids: &["com.apple.dt.Xcode"],
        profile: profile(AppCategory::Ide, ENG, "Xcode"),
    },
    // --- terminals ---
    AppRule {
        ids: &["windowsterminal.exe"],
        profile: profile(AppCategory::Terminal, ENG, "Windows Terminal"),
    },
    AppRule {
        ids: &["powershell.exe"],
        profile: profile(AppCategory::Terminal, ENG, "Windows PowerShell"),
    },
    AppRule {
        ids: &["pwsh.exe"],
        profile: profile(AppCategory::Terminal, ENG, "PowerShell"),
    },
    AppRule {
        ids: &["cmd.exe"],
        profile: profile(AppCategory::Terminal, ENG, "Command Prompt"),
    },
    AppRule {
        ids: &["com.apple.Terminal"],
        profile: profile(AppCategory::Terminal, ENG, "Terminal"),
    },
    AppRule {
        ids: &["com.googlecode.iterm2"],
        profile: profile(AppCategory::Terminal, ENG, "iTerm2"),
    },
    AppRule {
        ids: &["com.mitchellh.ghostty"],
        profile: profile(AppCategory::Terminal, ENG, "Ghostty"),
    },
    AppRule {
        ids: &["com.github.wez.wezterm", "wezterm-gui.exe"],
        profile: profile(AppCategory::Terminal, ENG, "WezTerm"),
    },
    AppRule {
        ids: &["org.alacritty", "alacritty.exe"],
        profile: profile(AppCategory::Terminal, ENG, "Alacritty"),
    },
    // --- game engines ---
    AppRule {
        ids: &["com.unity3d.UnityEditor5.x", "unity.exe"],
        profile: profile(AppCategory::GameEngine, ENG, "Unity Editor"),
    },
    // --- chat ---
    AppRule {
        ids: &["com.tinyspeck.slackmacgap", "slack.exe"],
        profile: profile(AppCategory::Chat, None, "Slack"),
    },
    AppRule {
        ids: &["com.hnc.Discord"],
        profile: profile(AppCategory::Chat, None, "Discord"),
    },
    AppRule {
        ids: &["com.microsoft.teams2", "ms-teams.exe"],
        profile: profile(AppCategory::Chat, None, "Microsoft Teams"),
    },
    AppRule {
        ids: &["com.microsoft.teams", "teams.exe"],
        profile: profile(AppCategory::Chat, None, "Microsoft Teams (classic)"),
    },
    // --- browsers (Google Docs etc. run here) ---
    AppRule {
        ids: &["com.google.Chrome", "chrome.exe"],
        profile: profile(AppCategory::Browser, None, "Google Chrome"),
    },
    AppRule {
        ids: &["msedge.exe"],
        profile: profile(AppCategory::Browser, None, "Microsoft Edge"),
    },
    AppRule {
        ids: &["com.apple.Safari"],
        profile: profile(AppCategory::Browser, None, "Safari"),
    },
    AppRule {
        ids: &["org.mozilla.firefox", "firefox.exe"],
        profile: profile(AppCategory::Browser, None, "Firefox"),
    },
    // --- office ---
    AppRule {
        ids: &["com.microsoft.Word", "winword.exe"],
        profile: profile(AppCategory::Office, None, "Microsoft Word"),
    },
    AppRule {
        ids: &["com.microsoft.Excel", "excel.exe"],
        profile: profile(AppCategory::Office, None, "Microsoft Excel"),
    },
    AppRule {
        ids: &["com.microsoft.Powerpoint", "powerpnt.exe"],
        profile: profile(AppCategory::Office, None, "Microsoft PowerPoint"),
    },
    AppRule {
        ids: &["com.microsoft.Outlook", "outlook.exe", "olk.exe"],
        profile: profile(AppCategory::Office, None, "Microsoft Outlook"),
    },
    // --- notes ---
    AppRule {
        ids: &["notion.id"],
        profile: profile(AppCategory::Notes, None, "Notion"),
    },
    // --- password managers: never capture, never learn ---
    AppRule {
        ids: &["com.1password.1password"],
        profile: profile(AppCategory::PasswordManager, None, "1Password"),
    },
    AppRule {
        ids: &["com.bitwarden.desktop", "bitwarden.exe"],
        profile: profile(AppCategory::PasswordManager, None, "Bitwarden"),
    },
    AppRule {
        ids: &["org.keepassxc.keepassxc", "keepassxc.exe"],
        profile: profile(AppCategory::PasswordManager, None, "KeePassXC"),
    },
    AppRule {
        ids: &["com.apple.keychainaccess"],
        profile: profile(AppCategory::PasswordManager, None, "Keychain Access"),
    },
    AppRule {
        ids: &["com.apple.Passwords"],
        profile: profile(AppCategory::PasswordManager, None, "Passwords"),
    },
];

/// Classify an application by macOS bundle id or Windows executable name.
///
/// Matching is ASCII case-insensitive, surrounding whitespace is ignored and a
/// Windows path (`C:\...\Code.exe`) is reduced to its file name. Never returns
/// [`AppCategory::AiAgentCli`]; use [`classify_hint`] for that.
pub fn classify_app(app: &AppId) -> AppProfile {
    let key = normalize_app_key(&app.0);
    if key.is_empty() {
        return AppProfile::UNKNOWN;
    }
    APPS.iter()
        .find(|rule| rule.ids.iter().any(|id| id.eq_ignore_ascii_case(key)))
        .map_or(AppProfile::UNKNOWN, |rule| rule.profile)
}

/// Trim and reduce a Windows / POSIX path to its last component.
fn normalize_app_key(raw: &str) -> &str {
    let trimmed = raw.trim();
    trimmed.rsplit(['\\', '/']).next().unwrap_or(trimmed).trim()
}

/// Known AI agent CLIs: (hint name, display name).
const AGENTS: &[(&str, &str)] = &[
    ("claude-code", "Claude Code"),
    ("codex-cli", "Codex CLI"),
    ("gemini-cli", "Gemini CLI"),
];

/// Display name for agents not listed in [`AGENTS`].
const GENERIC_AGENT_NAME: &str = "AI agent CLI";

/// Classify from an explicit [`ContextHint`].
///
/// A non-empty `agent` turns the profile into [`AppCategory::AiAgentCli`] (engineer role),
/// except when the host app is a password manager, which always stays a password manager.
pub fn classify_hint(hint: &ContextHint) -> AppProfile {
    let host = hint.app.as_ref().map_or(AppProfile::UNKNOWN, classify_app);
    let agent = hint
        .agent
        .as_deref()
        .map(str::trim)
        .filter(|a| !a.is_empty());
    match agent {
        Some(_) if host.category == AppCategory::PasswordManager => host,
        Some(agent) => AppProfile {
            category: AppCategory::AiAgentCli,
            default_role: Some(Role::Engineer),
            display_name: AGENTS
                .iter()
                .find(|(name, _)| name.eq_ignore_ascii_case(agent))
                .map_or(GENERIC_AGENT_NAME, |(_, display)| display),
        },
        None => host,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(s: &str) -> AppId {
        AppId(s.to_string())
    }

    #[test]
    fn unknown_app_is_unknown() {
        assert_eq!(
            classify_app(&id("com.example.nothing")),
            AppProfile::UNKNOWN
        );
        assert_eq!(classify_app(&id("")), AppProfile::UNKNOWN);
        assert_eq!(classify_app(&id("notepad.exe.bak")), AppProfile::UNKNOWN);
    }

    #[test]
    fn matching_is_case_insensitive_and_strips_windows_paths() {
        let mac = classify_app(&id("com.microsoft.VSCode"));
        assert_eq!(mac.category, AppCategory::CodeEditor);
        assert_eq!(classify_app(&id("COM.MICROSOFT.vscode")), mac);
        let win = classify_app(&id(
            r"C:\Users\me\AppData\Local\Programs\Microsoft VS Code\Code.exe",
        ));
        assert_eq!(win.category, AppCategory::CodeEditor);
        assert_eq!(
            classify_app(&id("  code.exe ")).category,
            AppCategory::CodeEditor
        );
    }

    #[test]
    fn app_id_alone_never_yields_ai_agent() {
        assert!(!APPS.is_empty());
        for rule in APPS {
            for key in rule.ids {
                assert_ne!(
                    classify_app(&id(key)).category,
                    AppCategory::AiAgentCli,
                    "{key}"
                );
            }
        }
    }

    #[test]
    fn required_apps_are_classified() {
        use AppCategory::*;
        let cases: &[(&str, AppCategory, Option<Role>)] = &[
            ("com.microsoft.VSCode", CodeEditor, Some(Role::Engineer)),
            ("code.exe", CodeEditor, Some(Role::Engineer)),
            (
                "com.todesktop.230313mzl4w4u92",
                CodeEditor,
                Some(Role::Engineer),
            ),
            ("cursor.exe", CodeEditor, Some(Role::Engineer)),
            ("idea64.exe", Ide, Some(Role::Engineer)),
            ("com.jetbrains.intellij.ce", Ide, Some(Role::Engineer)),
            ("rustrover.exe", Ide, Some(Role::Engineer)),
            ("devenv.exe", Ide, Some(Role::Engineer)),
            ("windowsterminal.exe", Terminal, Some(Role::Engineer)),
            ("powershell.exe", Terminal, Some(Role::Engineer)),
            ("pwsh.exe", Terminal, Some(Role::Engineer)),
            ("com.apple.Terminal", Terminal, Some(Role::Engineer)),
            ("com.googlecode.iterm2", Terminal, Some(Role::Engineer)),
            (
                "com.unity3d.UnityEditor5.x",
                GameEngine,
                Some(Role::Engineer),
            ),
            ("unity.exe", GameEngine, Some(Role::Engineer)),
            ("com.tinyspeck.slackmacgap", Chat, None),
            ("slack.exe", Chat, None),
            ("com.hnc.Discord", Chat, None),
            ("com.google.Chrome", Browser, None),
            ("chrome.exe", Browser, None),
            ("msedge.exe", Browser, None),
            ("com.apple.Safari", Browser, None),
            ("notion.id", Notes, None),
            ("com.microsoft.Word", Office, None),
            ("com.microsoft.word", Office, None),
            ("winword.exe", Office, None),
            ("com.microsoft.Excel", Office, None),
            ("excel.exe", Office, None),
            ("com.microsoft.Powerpoint", Office, None),
            ("powerpnt.exe", Office, None),
            ("com.microsoft.Outlook", Office, None),
            ("outlook.exe", Office, None),
            ("olk.exe", Office, None),
            ("com.microsoft.teams2", Chat, None),
            ("ms-teams.exe", Chat, None),
            ("com.microsoft.teams", Chat, None),
            ("teams.exe", Chat, None),
            ("com.1password.1password", PasswordManager, None),
            ("org.keepassxc.keepassxc", PasswordManager, None),
            ("com.apple.keychainaccess", PasswordManager, None),
            ("com.apple.Passwords", PasswordManager, None),
        ];
        for (key, category, role) in cases {
            let p = classify_app(&id(key));
            assert_eq!((p.category, p.default_role), (*category, *role), "{key}");
        }
    }

    #[test]
    fn table_ids_are_unique_and_lookup_is_consistent() {
        let mut seen = std::collections::HashSet::new();
        for rule in APPS {
            assert!(!rule.ids.is_empty());
            assert_ne!(rule.profile.category, AppCategory::Unknown);
            for key in rule.ids {
                assert!(seen.insert(key.to_ascii_lowercase()), "duplicate id {key}");
                assert_eq!(classify_app(&id(key)), rule.profile, "{key}");
            }
        }
    }

    #[test]
    fn agent_hint_cannot_override_password_manager() {
        let hint = ContextHint {
            app: Some(id("org.keepassxc.keepassxc")),
            agent: Some("claude-code".into()),
            ..Default::default()
        };
        assert_eq!(classify_hint(&hint).category, AppCategory::PasswordManager);
    }

    #[test]
    fn agent_hint_marks_ai_agent_cli() {
        let hint = ContextHint {
            path: Some("/work/repo".into()),
            app: Some(id("com.apple.Terminal")),
            agent: Some("claude-code".into()),
        };
        let p = classify_hint(&hint);
        assert_eq!(p.category, AppCategory::AiAgentCli);
        assert_eq!(p.default_role, Some(Role::Engineer));
        assert_eq!(p.display_name, "Claude Code");
        assert_eq!(
            classify_hint(&ContextHint {
                agent: Some("codex-cli".into()),
                ..Default::default()
            })
            .display_name,
            "Codex CLI"
        );
        assert_eq!(
            classify_hint(&ContextHint {
                agent: Some("Gemini-CLI".into()),
                ..Default::default()
            })
            .display_name,
            "Gemini CLI"
        );
        let other = classify_hint(&ContextHint {
            agent: Some("my-agent".into()),
            ..Default::default()
        });
        assert_eq!(other.category, AppCategory::AiAgentCli);
    }

    #[test]
    fn hint_without_agent_falls_back_to_app() {
        let hint = ContextHint {
            app: Some(id("com.microsoft.VSCode")),
            agent: Some("  ".into()),
            ..Default::default()
        };
        assert_eq!(
            classify_hint(&hint),
            classify_app(&id("com.microsoft.VSCode"))
        );
        assert_eq!(classify_hint(&ContextHint::default()), AppProfile::UNKNOWN);
    }
}
