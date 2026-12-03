# kotoscope-profiles

KotoScope の職種別プロファイル、組み込み職種辞書、アプリ別プロファイル、
アクティブ文脈から使う辞書層の決定を担当する crate です。

- I/O をしません。組み込み辞書は `include_str!` でバイナリに埋め込みます。
- 依存は `kotoscope-core` のみ（ネイティブ IME フロントエンドへ組み込むため）。

## 公開 API

```rust
// 組み込み職種辞書
pub const ROLES: [Role; 3];
pub fn role_label_ja(role: Role) -> &'static str;
pub fn role_dictionary_source(role: Role) -> &'static str;
pub fn parse_role_tsv(src: &str, role: Role) -> ParsedRoleDictionary;
pub fn role_dictionary(role: Role) -> Vec<DictEntry>; // Layer::role(role.as_str()), ReadingSource::Lexicon

// アプリ別プロファイル
pub enum AppCategory { CodeEditor, Ide, Terminal, AiAgentCli, Chat, Browser, Office, Notes, GameEngine, PasswordManager, Unknown }
pub struct AppProfile { pub category: AppCategory, pub default_role: Option<Role>, pub display_name: &'static str }
pub struct ContextHint { pub path: Option<String>, pub app: Option<AppId>, pub agent: Option<String> }
pub fn classify_app(app: &AppId) -> AppProfile;
pub fn classify_hint(hint: &ContextHint) -> AppProfile;

// 文脈 → 辞書層・職種・取得可否
pub fn active_layers(ctx: &ActiveContext) -> Vec<Layer>;
pub fn effective_role(ctx: &ActiveContext, user_default: Option<Role>) -> Option<Role>;
pub fn capture_allowed(ctx: &ActiveContext, app: &AppProfile) -> bool;
pub fn learning_allowed(ctx: &ActiveContext, app: &AppProfile) -> bool;
```

## 組み込み職種辞書

`data/roles/{engineer,marketing,bizdev}.tsv`（engineer 771語、marketing 577語、bizdev 679語）。外部辞書の複製ではなく、KotoScope のために独自に作成したデータです。

```
# コメント行
表記<TAB>読み[,読み2,...]<TAB>種別<TAB>備考(省略可)
```

- 読みはひらがな（と `ー`）で、`kotoscope_core::kana::normalize_reading` を通した形そのもの。
  複数の読みはカンマ区切りで、よく使う順（先頭の読みの confidence が高い）。
- 種別は `TermKind::as_str` の名前（`tech_term`, `abbreviation`, `business_term` など）。
- 表記はファイル内で一意。読みは行内で一意。
- 不正な行は黙って捨てず、`parse_role_tsv` が行番号付きで `errors` に返します。
  組み込みデータは全行が通ることをテストで保証しています（`role_dictionary` はデバッグビルドで
  不正行があれば panic し、リリースビルドでは有効な行だけを返します）。

## 文脈 → 辞書層

`active_layers` は優先度の高い順に
`temporary` → `user` → `document` → `project` → `app` → `role` → `global`
を返します。文脈に無い要素（空文字列を含む）は飛ばします。プロジェクト層は
`ctx.project` のものだけです。

`effective_role` は「明示された role ＞ アプリの既定 role ＞ ユーザー既定」の順に決めます。
既定 role を持つのは開発系アプリ（エディタ、IDE、ターミナル、ゲームエンジン）だけで、
いずれも `engineer` です。チャット・ブラウザ・Office などは用途が人によるため既定を持ちません。

## 文脈取得と学習の安全規則

`capture_allowed` / `learning_allowed` は、入力欄の `InputSensitivity` が `Normal` で、
かつアプリが `PasswordManager` ではないときだけ `true` です。
`Unknown`（判定できない）と `Sensitive` は常に `false`（安全側に倒す）です。

## AI エージェント CLI の判別

Claude Code / Codex CLI / Gemini CLI はターミナルの中で動くため、フォーカス中のアプリ ID
（Terminal, iTerm2, Windows Terminal など）だけでは判別できません。判別はシェル連携や
明示登録（別担当のコンポーネント）が `ContextHint { agent: Some("claude-code"), .. }` を
渡すことで行います。`AppCategory::AiAgentCli` は `classify_hint` で `agent` が指定された
ときにだけ設定され、`classify_app` が返すことはありません。ホストがパスワードマネージャーの
場合は、ヒントがあっても `PasswordManager` のままです。

## アプリ別プロファイル（`classify_app`）

照合は ASCII の大文字小文字を無視し、前後の空白を除き、Windows のパス（`C:\...\Code.exe`）は
ファイル名部分だけを使います。表に無い ID は `AppCategory::Unknown` です。

載せたのは、ベンダーの公式ドキュメント・公式リポジトリ・公式フォーラムのスタッフ回答、
またはアプリ自身の `Info.plist`（実機で `CFBundleIdentifier` を読んだもの）で確認できた ID だけです。
Homebrew cask や MDM カタログなど二次情報でしか確認できなかったものは、下の「未確認」節に回しています。

| アプリ | 分類 / 既定 role | macOS bundle id | Windows exe | 出典 |
|---|---|---|---|---|
| VS Code | CodeEditor / engineer | `com.microsoft.VSCode` | `code.exe` | https://github.com/microsoft/vscode/blob/main/copilot_shim/src/policy.rs , https://github.com/microsoft/vscode/blob/main/test/sanity/src/context.ts , 実機 Info.plist |
| VS Code Insiders | CodeEditor / engineer | `com.microsoft.VSCodeInsiders` | `code - insiders.exe` | 同上 |
| Cursor | CodeEditor / engineer | `com.todesktop.230313mzl4w4u92` | `cursor.exe` | https://forum.cursor.com/t/cursor-bundle-identifier/779 （スタッフ回答） |
| Zed | CodeEditor / engineer | `dev.zed.Zed` | `zed.exe` | https://github.com/zed-industries/zed/blob/main/crates/zed/Cargo.toml , https://github.com/zed-industries/zed/blob/main/script/bundle-windows.ps1 |
| IntelliJ IDEA | Ide / engineer | `com.jetbrains.intellij.ce`（Community） | `idea64.exe` | https://github.com/JetBrains/intellij-community/blob/master/build/src/org/jetbrains/intellij/build/IdeaCommunityProperties.kt , https://www.jetbrains.com/help/idea/working-with-the-ide-features-from-command-line.html |
| PyCharm | Ide / engineer | `com.jetbrains.pycharm.ce`（Community） | `pycharm64.exe` | https://github.com/JetBrains/intellij-community/blob/master/python/build/src/org/jetbrains/intellij/build/pycharm/PyCharmCommunityProperties.kt , https://www.jetbrains.com/help/pycharm/working-with-the-ide-features-from-command-line.html |
| WebStorm / GoLand / CLion / Rider / PhpStorm / RubyMine / DataGrip | Ide / engineer | （未確認） | `webstorm64.exe` `goland64.exe` `clion64.exe` `rider64.exe` `phpstorm64.exe` `rubymine64.exe` `datagrip64.exe` | 各 IDE の公式ヘルプ「Command-line interface」（例 https://www.jetbrains.com/help/webstorm/working-with-the-ide-features-from-command-line.html ） |
| RustRover | Ide / engineer | （未確認） | `rustrover.exe` | https://www.jetbrains.com/help/rust/working-with-the-ide-features-from-command-line.html |
| Android Studio | Ide / engineer | （未確認） | `studio64.exe` | https://developer.android.com/studio/install |
| Visual Studio | Ide / engineer | （mac 版なし） | `devenv.exe` | https://learn.microsoft.com/en-us/visualstudio/ide/reference/devenv-command-line-switches |
| Xcode | Ide / engineer | `com.apple.dt.Xcode` | — | 実機 Info.plist |
| Windows Terminal | Terminal / engineer | — | `windowsterminal.exe` | https://github.com/microsoft/terminal/blob/main/src/cascadia/WindowsTerminal/WindowsTerminal.vcxproj , https://learn.microsoft.com/en-us/windows/terminal/command-line-arguments |
| Windows PowerShell / PowerShell 7 | Terminal / engineer | — | `powershell.exe` / `pwsh.exe` | https://learn.microsoft.com/en-us/powershell/module/microsoft.powershell.core/about/about_powershell_exe , https://learn.microsoft.com/en-us/powershell/module/microsoft.powershell.core/about/about_pwsh |
| コマンドプロンプト | Terminal / engineer | — | `cmd.exe` | https://learn.microsoft.com/en-us/windows-server/administration/windows-commands/cmd |
| macOS ターミナル | Terminal / engineer | `com.apple.Terminal` | — | https://support.apple.com/guide/deployment/dep9ddb7e0b5/web , 実機 Info.plist |
| iTerm2 | Terminal / engineer | `com.googlecode.iterm2` | — | https://github.com/gnachman/iTerm2/blob/master/iTerm2.xcodeproj/project.pbxproj , 実機 Info.plist |
| Ghostty | Terminal / engineer | `com.mitchellh.ghostty` | — | https://github.com/ghostty-org/ghostty/blob/main/macos/Ghostty.xcodeproj/project.pbxproj |
| WezTerm | Terminal / engineer | `com.github.wez.wezterm` | `wezterm-gui.exe` | https://github.com/wezterm/wezterm/blob/main/assets/macos/WezTerm.app/Contents/Info.plist , https://wezterm.org/install/windows.html |
| Alacritty | Terminal / engineer | `org.alacritty` | `alacritty.exe` | https://github.com/alacritty/alacritty/blob/master/extra/osx/Alacritty.app/Contents/Info.plist , https://github.com/alacritty/alacritty/blob/master/alacritty/windows/wix/alacritty.wxs |
| Unity Editor | GameEngine / engineer | `com.unity3d.UnityEditor5.x`（2022.3〜6000.3 で共通） | `unity.exe` | 実機 Info.plist , https://docs.unity3d.com/6000.0/Documentation/Manual/EditorCommandLineArguments.html |
| Slack | Chat / — | `com.tinyspeck.slackmacgap` | `slack.exe` | https://slack.com/help/articles/11906214948755 , https://slack.com/help/articles/360048367814 |
| Discord | Chat / — | `com.hnc.Discord` | （未確認） | 実機 Info.plist |
| Microsoft Teams（新） | Chat / — | `com.microsoft.teams2` | `ms-teams.exe` | https://learn.microsoft.com/en-us/microsoftteams/teams-client-bulk-install , https://learn.microsoft.com/en-us/troubleshoot/microsoftteams/teams-administration/include-exclude-teams-from-antivirus-dlp |
| Microsoft Teams（classic） | Chat / — | `com.microsoft.teams` | `teams.exe` | https://learn.microsoft.com/microsoftteams/teams-classic-client-uninstall , 同上 |
| Google Chrome | Browser / — | `com.google.Chrome` | `chrome.exe` | https://support.google.com/chrome/a/answer/9020077 , https://chromium.googlesource.com/chromium/src/+/main/chrome/common/chrome_constants.cc |
| Microsoft Edge | Browser / — | （未確認） | `msedge.exe` | https://learn.microsoft.com/en-us/microsoft-edge/devtools/protocol/ |
| Safari | Browser / — | `com.apple.Safari` | — | 実機 Info.plist |
| Firefox | Browser / — | `org.mozilla.firefox` | `firefox.exe` | https://support.mozilla.org/en-US/kb/customizing-firefox-macos-using-configuration-prof , https://github.com/mozilla-firefox/firefox/blob/main/browser/app/moz.build |
| Microsoft Word / Excel / PowerPoint | Office / — | `com.microsoft.Word` / `com.microsoft.Excel` / `com.microsoft.Powerpoint` | `winword.exe` / `excel.exe` / `powerpnt.exe` | https://learn.microsoft.com/en-us/microsoft-365-apps/mac/set-preference-per-app , https://support.microsoft.com/en-us/article/command-line-switches-for-microsoft-office-products-079164cd-4ef5-4178-b235-441737deb3a6 |
| Microsoft Outlook | Office / — | `com.microsoft.Outlook` | `outlook.exe`（従来版）, `olk.exe`（新 Outlook） | https://learn.microsoft.com/en-us/microsoft-365-apps/mac/deploy-preferences-for-office-for-mac , 同上 |
| Notion | Notes / — | `notion.id` | （未確認） | https://www.notion.com/help/deploy-notion-for-macos |
| 1Password 8 | PasswordManager | `com.1password.1password` | （未確認） | https://support.1password.com/mobile-device-management/ |
| Bitwarden | PasswordManager | `com.bitwarden.desktop` | `bitwarden.exe` | https://github.com/bitwarden/clients/blob/main/apps/desktop/electron-builder.json （appId / productName） |
| KeePassXC | PasswordManager | `org.keepassxc.keepassxc` | `keepassxc.exe` | https://github.com/keepassxreboot/keepassxc/blob/develop/src/CMakeLists.txt , https://github.com/keepassxreboot/keepassxc/blob/develop/CMakeLists.txt |
| キーチェーンアクセス / パスワード | PasswordManager | `com.apple.keychainaccess` / `com.apple.Passwords` | — | 実機 Info.plist |

Google Docs などのブラウザ内アプリは、ブラウザの ID しか取れないため `Browser` として扱います。

### 未確認（表に載せていないもの）

二次情報（Homebrew cask、MDM カタログ、第三者記事）でしか確認できなかったため、載せていません。
一次情報で確認できたら表に追加してください。

- JetBrains 有償版 IDE の macOS bundle id: `com.jetbrains.intellij`（IDEA Ultimate）, `com.jetbrains.pycharm`（PyCharm Pro）,
  `com.jetbrains.WebStorm`, `com.jetbrains.goland`, `com.jetbrains.CLion`, `com.jetbrains.rustrover`,
  `com.jetbrains.rider`, `com.jetbrains.PhpStorm`, `com.jetbrains.rubymine`, `com.jetbrains.datagrip`。EAP 版は `-EAP` 付き。
- Android Studio の macOS bundle id（`com.google.android.studio`）。
- Microsoft Edge の macOS bundle id（`com.microsoft.edgemac`。MDM の設定ドメイン `com.microsoft.Edge` とは別）。
- Discord の Windows exe（`discord.exe`）、1Password の Windows exe（`1password.exe`）。
- Notion・Obsidian の Windows exe（公式にはインストーラ名しか無い）、Obsidian の macOS bundle id（`md.obsidian`）。
- Warp（macOS `dev.warp.Warp-Stable`、Windows exe 不明）。

### 既知の制約

- Windows Terminal の中では、フォーカス先の exe は `windowsterminal.exe` になり、中で動いている
  `cmd` / `powershell` / `pwsh` は区別できません。従来の conhost ウィンドウでどの PID が返るかは未検証です。
- WezTerm の Windows 版は画面を持つ `wezterm-gui.exe` だけを載せています（`wezterm.exe` は起動用）。
