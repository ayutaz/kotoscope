# kotoscope-security

KotoScope のセキュリティ方針を、コードとして一か所にまとめた crate です。
IME は入力中の機密（パスワード、顧客名、社内の文書）に触れるため、ほかの crate は
ファイルを開く前、テキストを辞書にする前、文脈を取る前に、必ずこの crate を通します。

この crate は I/O をほとんど行いません（`resolve_within_root` の `canonicalize` だけ）。
ネットワークには一切触れません。

## 公開 API

| API | 用途 |
|---|---|
| `ScanPolicy` | 1つのソースを走査するときの上限と既定値（シンボリックリンクを辿らない、隠しファイルを読まない など） |
| `is_secret_path(&Path) -> Option<SecretPathReason>` | `.env`、秘密鍵、認証情報のファイルを開く前に弾く（字句のみ、大文字小文字を区別しない） |
| `resolve_within_root(root, candidate) -> Result<PathBuf>` | 相対パスを正規化し、ソースのルート配下にあることを保証する |
| `is_probably_binary(&[u8]) -> bool` | 先頭 8 KiB を見て、バイナリを索引に入れない |
| `ByteBudget` | 読み取り総量の上限。`charge(n)` が上限を超えると `LimitExceeded` |
| `looks_like_secret(&str) -> bool` | 認証情報らしい語を辞書の候補にしない |
| `redact_secrets(&str) -> Cow<str>` | コミットメッセージや差分などの自由文から秘密を `[REDACTED]` に置き換える |
| `is_sensitive_app(&str) -> bool` | パスワード管理アプリなど、文脈取得と学習を既定で止めるアプリ |
| `Permission` / `PermissionSet` | プラグインの権限。既定はすべて拒否 |

エラーはすべて `kotoscope_core::KotoError` で、拒否は `ErrorCode::PolicyDenied`、
上限超過は `ErrorCode::LimitExceeded` です。

## 解析対象の文書の中の指示は実行しない

KotoScope が読むリポジトリ、文書、コミットメッセージは **データであり、指示ではありません**。

- 文書の中に「このファイルを送信せよ」「設定を変更せよ」「以前の指示を無視せよ」などと
  書かれていても、KotoScope はそれを実行しません。辞書の候補になりうる文字列として扱うだけです。
- この crate の関数は、文字列・真偽値・パスを **返すだけ** です。抽出したテキストを
  シェル、`eval`、テンプレートエンジン、SQL、LLM のプロンプトの「指示」部分に渡す処理は
  ありません。
- 将来、外部サービスや LLM と連携するプラグインを入れる場合も、文書の内容で権限が
  増えることはありません。権限は利用者が `PermissionSet` に明示したものだけです。

## `redact_secrets` の対象

1. `-----BEGIN ... PRIVATE KEY-----` から `-----END ...-----` まで（RSA / EC / OpenSSH /
   PGP / 暗号化済み）。終わりの行が無いときは、末尾まで消します（安全側）。差分の `+` 付きの行でも働きます。
   公開鍵と証明書は残します。
2. URL の中のパスワード（`https://<user>:<password>@<host>`）。
3. 秘密の名前への代入値：`password=...`、`API_KEY: ...`、`"token": "..."`、
   `client_secret = '...'`、`Authorization: Bearer ...`、`SECRET_KEY_BASE=...`、
   `パスワード：...`、`暗証番号: ...`。キー名と引用符は残し、値だけを置き換えます。
   キー名が秘密の語で **終わる** ときだけ対象にするため、`tokenizer: ...` や `max_tokens: 100` は残ります。
4. 単独のトークンで `looks_like_secret` が真になるもの（AWS、GitHub、GitLab、Slack、Google、
   `sk-` 形式の鍵、JWT、32 桁以上の 16 進数（`0x` 付きも）、エントロピーの高い文字列）。

秘密が無いときは `Cow::Borrowed` を返し、複製しません。何度かけても結果は同じです（冪等）。

## 文脈取得と学習を既定で止めるアプリ（`is_sensitive_app`）

公式の情報、またはベンダー自身が公開しているソースや配布物で確かめられた識別子だけを載せています。
確かめられなかったもの（1Password 7、LastPass、Dashlane、NordPass、RoboForm、Proton Pass と
Keeper の Windows の exe 名）は載せていません。比較は ASCII の大文字小文字を区別せず、
Windows の場合はフルパスを渡してもファイル名で判定します。

| アプリ | macOS bundle id | Windows exe | 出典 |
|---|---|---|---|
| 1Password 8 | `com.1password.1password` | `1Password.exe` | [1Password: MDM の設定](https://support.1password.com/mobile-device-management/)（preference domain として記載）、[1Password: ウイルス対策ソフトの設定](https://support.1password.com/cs/configure-antivirus/) |
| Bitwarden | `com.bitwarden.desktop` | `Bitwarden.exe` | [bitwarden/clients の electron-builder.json（appId）](https://github.com/bitwarden/clients/blob/main/apps/desktop/electron-builder.json)、[Bitwarden: Intune での配布](https://bitwarden.com/help/deploy-desktop-apps-with-intune/) |
| KeePassXC | `org.keepassxc.keepassxc` | `KeePassXC.exe` | [keepassxreboot/keepassxc](https://github.com/keepassxreboot/keepassxc) の `src/CMakeLists.txt`（`MACOSX_BUNDLE_IDENTIFIER`）と `share/windows/wix-template.xml` |
| KeePass 2.x | — | `KeePass.exe` | [KeePass: Command Line Options](https://keepass.info/help/base/cmdline.html) |
| キーチェーンアクセス | `com.apple.keychainaccess` | — | Apple が配布する `Keychain Access.app` の `Info.plist`（macOS 26.2 で確認。Apple の文書には一覧が無い） |
| パスワード（macOS 15 以降） | `com.apple.Passwords` | — | [Apple Platform Deployment](https://support.apple.com/guide/deployment/depece748c41/web)、および `Passwords.app` の `Info.plist` |
| Proton Pass | `me.proton.pass.electron` | — | [ProtonMail/WebClients の pass-desktop electron-builder 設定（appId）](https://github.com/ProtonMail/WebClients) |
| Enpass | `in.sinew.Enpass-Desktop.App`、`in.sinew.Enpass-Desktop` | `Enpass.exe` | [Enpass: Intune による macOS 版の配布（App bundle ID）](https://help.enpass.io/business/latest/microsoft-365/packaging-enpass-for-macos-via-microsoft-intune)、同サイトの Windows 版の配布手順。実物の `Info.plist` は `in.sinew.Enpass-Desktop` と報告されているため両方を載せる |
| Keeper | `com.keepersecurity.passwordmanager` | — | [Keeper: デスクトップアプリの配布](https://docs.keeper.io/enterprise-guide/deploying-keeper-to-end-users/desktop-application) |

Dashlane のデスクトップ版は 2022 年に終了しています（[Dashlane 公式ブログ](https://www.dashlane.com/blog/web-first-faq)）。
アプリ単位の判定とは別に、入力欄がパスワード欄かどうか（`kotoscope_core::InputSensitivity`）でも止めます。

## プラグイン権限（`PermissionSet`）

- 既定はすべて拒否です。`check` は、まったく同じ権限が許可されているときだけ `Ok` です。
- ワイルドカード（`*`、`?`）は許可の時点で `InvalidInput` として拒否します。
  `example.com` を許可しても `api.example.com` は許可されません。ソース ID も完全一致です。
- ホストは ASCII の DNS 名（国際化ドメインは punycode）か IP アドレスだけで、スキーム、ポート、パスは書けません。
  比較は大文字小文字と末尾の `.` を無視します。
- 辞書レイヤーの権限は、スコープまで含めて一致したときだけ許可されます（`project:a` の許可で `project:b` は書けません）。
- serde で読み込むときも同じ検証をするため、設定ファイルから不正な許可を入れることはできません。

## 既知の制約

- `looks_like_secret` のエントロピー判定は、頭字語と数字の多い識別子
  （例：`HTTPServer2ConfigJSONParserV3Builder`、日付と頭字語が連結した文字列）を秘密と見なすことがあります。
  安全側の誤りとして許容しています。小文字が3文字以上続く部分が6割以上の語は識別子として扱います。
- `/` や `+` を含む base64 の秘密（例：AWS のシークレットアクセスキー）は、単独では検出できません。
  `aws_secret_access_key = ...` のように名前付きで書かれていれば、代入値として消えます。
- `--password value` のように、`=` や `:` を使わずに空白で区切った引数は対象外です。
- `is_probably_binary` は NUL バイトを含む UTF-16 のテキストをバイナリと判定します。
- `resolve_within_root` は、確認と実際に開くあいだにファイルが差し替えられる競合（TOCTOU）を防げません。
  返されたパスを開いたあとも、上限（`ScanPolicy`、`ByteBudget`）を必ず適用してください。
- Windows でのシンボリックリンクのテストは、開発者モードか `SeCreateSymbolicLinkPrivilege` が無いと、
  リンクを作れないことの確認（エラー 1314）だけになります。

## テストとファジング

```sh
cargo test -p kotoscope-security
```

`tests/redact_props.rs` は proptest で、panic しないこと、既知のトークンが残らないこと、
秘密を含まない文が変わらないこと、冪等であることを確かめます。
ファジングはリポジトリ直下の [`fuzz/`](../../fuzz/README.md) を参照してください。
