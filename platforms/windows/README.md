# KotoScope for Windows（TSF テキストサービス）

Windows 11（x64 / ARM64）向けの KotoScope IME です。TSF（Text Services Framework）のテキストサービス（TIP）として動きます。

> **重要: 一般の文の漢字変換はまだできません。**
> `kotoscope-server.exe` は `kotoscope-engine`（`EngineHandlerFactory`）で変換します。変換できるのは
> **KotoScope 辞書に入っている語、ひらがな・カタカナ、英数**だけです。辞書に無い語を漢字にする汎用のかな漢字エンジンは
> [ADR-0007](../../docs/adr/0007-kana-kanji-engine-selection.md) で Proposed（未確定）です。
> サーバの `Status` 応答には `general_conversion: false` が入ります。
> キーを一切変換しない `PassthroughHandler` も残してありますが、テストと切り分け用で、既定では使いません。

Windows の実機ではまだ一度も動かしていません。下の「状態」と「実機テストのチェックリスト」を見てください。

## 構成

```
 各アプリのプロセス（メモ帳、Edge、Word、ストアアプリ…。AppContainer・低整合性を含む）
┌──────────────────────────────────────────────┐
│ kotoscope_tip.dll  （kotoscope-tip, Rust cdylib）│
│  ・TSF: キー入力、変換中文字列、表示属性、候補ウィンドウ │
│  ・InputScope 判定（パスワード欄は送らない）          │
│  ・アプリ名 = GetModuleFileNameW(NULL) の exe 名   │
└──────────────────────┬───────────────────────┘
                       │ 名前付きパイプ（kotoscope-win-ipc）
                       │ \\.\pipe\kotoscope-<ユーザーSID>-engine
                       │ ・ユーザー専用、リモート接続拒否、AppContainer・低整合性から接続可
                       │ ・I/O タイムアウト 300ms。つながらなければキーをアプリへ渡す
┌──────────────────────▼───────────────────────┐
│ kotoscope-server.exe （ユーザーごとに 1 つ、中整合性）  │
│  ・kotoscope-protocol の Request/Response を処理   │
│  ・kotoscope-engine で変換（辞書の語・かな・英数のみ）  │
│  ・データ: KOTOSCOPE_HOME か %APPDATA%\KotoScope\KotoScope\data │
│  ・ログ: %LOCALAPPDATA%\KotoScope\logs\server.log       │
└──────────────────────────────────────────────┘
```

TIP は全アプリのプロセスに読み込まれるので、薄く保ちます。辞書・学習・変換はサーバで行います（mozc や azooKey-Windows と同じ構成。[調査文書](../../docs/research/native-ime-platforms.md) 5.2）。32bit 版 DLL も 64bit 版 DLL も、同じ 1 つのサーバに接続します。

### クレート

このディレクトリは**独立した Cargo ワークスペース**です（ルートのワークスペースには入れていません。Windows 向けにしかビルドできない `windows` クレートを使うため）。共通クレート（`kotoscope-core`、`kotoscope-protocol`）はパスで参照します。

| クレート | 種類 | 役割 |
|---|---|---|
| `kotoscope-tip` | cdylib（+ rlib） → `kotoscope_tip.dll` | TSF のテキストサービス本体。COM の登録（`DllRegisterServer` / `DllUnregisterServer`）、キーの受け取り、変換中文字列と表示属性、候補ウィンドウ（独自の Win32 ウィンドウ。UILess 用に `ITfCandidateListUIElement` の枠あり）、InputScope によるパスワード欄の判定。rlib は OS に依存しない部分を単体テストするため |
| `kotoscope-server` | bin → `kotoscope-server.exe`（+ lib） | ユーザーごとの常駐プロセス。名前付きパイプのサーバ。変換処理は `RequestHandler` / `HandlerFactory` trait で差し替える。既定は `EngineHandlerFactory`（`kotoscope-engine`。KotoScope 辞書・学習・`kotoscope-ime` の状態機械）。`PassthroughHandler` はテスト・切り分け用 |
| `kotoscope-win-ipc` | lib | TIP とサーバで共有するパイプの層。パイプ名（ユーザー SID 入り）、SDDL、クライアントのセッション（`Hello` の握手、再接続の待ち時間、再接続後の `SetContext` の再送）、パイプ所有者の確認 |

### 識別子

| 名前 | 値 |
|---|---|
| TIP の CLSID | `{C9C9590E-086F-4659-938E-83448A93A5C1}` |
| 言語プロファイル GUID | `{B34EE3C8-8809-42D9-ADA8-91DA94B86129}` |
| 言語 | LANGID `0x0411`（ja-JP） |
| 表示属性: 入力中 | `{F21AD1A7-49DA-474D-BA8A-5933900920D6}` |
| 表示属性: 変換中の注目文節 | `{521C968A-1619-435B-B5B2-7321CECF2CC0}` |
| 表示属性: 変換済みの文節 | `{8B62FE84-66B1-498B-AE29-89CAF86B6FEF}` |
| 登録されるカテゴリ | `GUID_TFCAT_TIP_KEYBOARD`、`GUID_TFCAT_DISPLAYATTRIBUTEPROVIDER`、`GUID_TFCAT_TIPCAP_IMMERSIVESUPPORT`、`GUID_TFCAT_TIPCAP_SYSTRAYSUPPORT`、`GUID_TFCAT_TIPCAP_UIELEMENTENABLED`、`GUID_TFCAT_TIPCAP_INPUTMODECOMPARTMENT`、`GUID_TFCAT_TIPCAP_COMLESS`（`GUID_TFCAT_TIPCAP_SECUREMODE` は secure mode での振る舞い要件が未確認のため登録しない） |
| サーバの自動起動 | `HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Run` の値 `KotoScopeServer` |
| サーバのデータ | `KOTOSCOPE_HOME`。無ければ CLI（`kotoscope`）と同じ OS の既定 `%APPDATA%\KotoScope\KotoScope\data`。辞書・学習データは CLI と共有する |
| サーバのログ | `%LOCALAPPDATA%\KotoScope\logs\server.log`（起動・停止・接続エラーのみ） |

## プライバシーとセキュリティ

TIP は入力されるすべてのキーを見る位置にあります。次のように扱います。

| 場面 | 判定 | 振る舞い |
|---|---|---|
| パスワード欄 | InputScope が `IS_PASSWORD`(31)、`IS_NUMERIC_PASSWORD`(63)、`IS_NUMERIC_PIN`(64)、`IS_ALPHANUMERIC_PIN`(65)、`IS_ALPHANUMERIC_PIN_SET`(66) | Sensitive。**キーをサーバに送らず**直接入力にする |
| プライベートな欄 | `IS_PRIVATE`(61) | Sensitive。変換はするが学習しない |
| InputScope が取れない | — | Unknown として扱う |
| キーボード無効・空のコンテキスト | `GUID_COMPARTMENT_KEYBOARD_DISABLED` / `GUID_COMPARTMENT_EMPTYCONTEXT` が非ゼロ | パススルー（何もしない） |
| secure mode（UAC の確認画面、ログオン画面） | `ActivateEx` の `TF_TMAE_SECUREMODE` | **サーバに接続しない** |
| ログ | — | **キーの内容・入力した文字列をログに書かない**。学習に失敗したときもエラーコードだけを書く |

パイプの安全対策（`kotoscope-win-ipc`）:

- パイプ名にユーザーの SID を入れ、ユーザーごとに別のサーバにつなぐ。
- `PIPE_REJECT_REMOTE_CLIENTS` でネットワーク越しの接続を拒否する。
- SDDL は `O:<SID>D:P(A;;GA;;;SY)(A;;GA;;;<SID>)(A;;GRGW;;;AC)S:(ML;;NW;;;LW)`。本人と SYSTEM のほか、AppContainer（ALL APPLICATION PACKAGES）と低整合性のプロセスから接続できる。Everyone や Authenticated Users には与えない。
- ALL RESTRICTED APPLICATION PACKAGES（`S-1-15-2-2`、LPAC。Edge の一部のプロセスなど）は、IME の要件が調査で未確認のため**既定では許可しない**。
- サーバは最初のパイプを `FILE_FLAG_FIRST_PIPE_INSTANCE` で作り、二重起動を拒否する。
- クライアント（TIP）は、接続したパイプの所有者が自分の SID であることを確かめる（別ユーザーが先にパイプを作る乗っ取りへの対策）。
- サーバに接続できない・300ms 以内に応答が無いときは、キーを消費せずアプリへ渡す（入力が止まらない）。再接続は待ち時間を延ばしながら試す。

## ビルド

### Windows 上（成果物を作る）

必要なもの: Rust（rustup）、Visual Studio 2022 以降の「C++ によるデスクトップ開発」（MSVC と Windows SDK）。x64 の Windows で ARM64 版を作るには「MSVC ARM64 ビルドツール」も入れます。

```powershell
# x64 と ARM64（既定）
.\platforms\windows\scripts\build.ps1

# 32bit 版 DLL も作る
.\platforms\windows\scripts\build.ps1 -Arch x64,arm64,x86

# リリース用（Cargo.lock を更新させない）
.\platforms\windows\scripts\build.ps1 -Arch x64,x86 -Locked
```

- `cargo build --release --target <triple>` を呼び、成果物を `platforms\windows\dist\<arch>\` に集めます（`x64` / `arm64` / `x86`）。
- 足りない rustup のターゲットは `rustup target add` で追加します（`-NoRustupTargetAdd` を付けると、案内だけして止まります）。
- 集めた DLL・exe の PE ヘッダを読み、アーキテクチャが合っているかを確かめます。
- x86 では `kotoscope_tip.dll` だけを作ります（サーバは 64bit 版を 1 つ動かせば足りる）。
- `scripts\*.ps1` は Windows PowerShell 5.1 と PowerShell 7 の両方で動くように書いています。メッセージが日本語なので **UTF-8（BOM 付き）** で保存しています（5.1 は BOM の無い UTF-8 を ANSI として読み、文字化けするため）。編集するときは BOM を消さないでください。
- 実行ポリシーで止まるときは `powershell -ExecutionPolicy Bypass -File <スクリプト>` で実行します。

スクリプトを使わない場合:

```powershell
cargo build --manifest-path platforms\windows\Cargo.toml --release --target x86_64-pc-windows-msvc
# 成果物: platforms\windows\target\x86_64-pc-windows-msvc\release\kotoscope_tip.dll, kotoscope-server.exe
```

### macOS / Linux から（型検査だけ）

リンクには MSVC が要るので、macOS / Linux では成果物は作れません。型検査はできます。

サーバは `kotoscope-engine` 経由で `rusqlite`（同梱の SQLite）に依存しています。macOS / Linux でそのまま `cargo check --target x86_64-pc-windows-msvc` を実行すると、SQLite の C コードを Windows SDK のヘッダ無しでコンパイルしようとして失敗します。次の環境変数で C のビルドを飛ばします（リンクしないので型検査専用）。

```sh
rustup target add x86_64-pc-windows-msvc
LIBSQLITE3_SYS_USE_PKG_CONFIG=1 SQLITE3_LIB_DIR=/nonexistent \
  cargo check --manifest-path platforms/windows/Cargo.toml --workspace --target x86_64-pc-windows-msvc --all-targets
```

Windows 上の実際のビルドでは、SQLite も MSVC でコンパイルされる想定です（未確認。Windows の CI 待ち）。

## テスト

| 範囲 | どこで | 内容 |
|---|---|---|
| 純 Rust の部分 | macOS / Linux / Windows | パイプ名・SID の検査、SDDL の組み立て、クライアントのセッション（握手・再接続・待ち時間）、InputScope からプライバシー区分への写し方など。`cargo test --manifest-path platforms/windows/Cargo.toml` |
| Win32 の部分 | Windows の CI（`windows-latest`。`.github/workflows/ci.yml` の `windows-ime`） | clippy、テスト、リリースビルド（同梱の SQLite を MSVC でコンパイルできるかを含む）。パイプの往復（サーバを起動して TIP 側のクライアントで `Hello` / `Status` / `Key` など）、SDDL が実際に適用されるか |
| TSF の実際の動作 | **Windows 11 の実機のみ** | 下の「実機テストのチェックリスト」。GitHub の Windows ランナーで TIP を有効にして実アプリへ入力できるという一次情報は無い（調査文書 1.8、6 章） |

## インストール（手動）

インストーラはまだありません。管理者の PowerShell からスクリプトで入れます。

```powershell
# 1. ビルド（普通の PowerShell でよい）
.\platforms\windows\scripts\build.ps1 -Arch x64,x86

# 2. インストール（「管理者として実行」した 64bit の PowerShell で）
powershell -ExecutionPolicy Bypass -File .\platforms\windows\scripts\install.ps1
```

`install.ps1` がすること:

1. 管理者権限・64bit の PowerShell であることを確かめる。OS のアーキテクチャ（x64 / ARM64）を調べ、`dist\<arch>\` の成果物のアーキテクチャと照らし合わせる。
2. 実行中の `kotoscope-server.exe`（全ユーザー分）を止める。
3. `%ProgramFiles%\KotoScope\` に `kotoscope_tip.dll` と `kotoscope-server.exe` をコピーする。`dist\x86\kotoscope_tip.dll` があれば `%ProgramFiles(x86)%\KotoScope\` にもコピーする（`%WINDIR%\IME` には置けない。調査文書 1.4）。
   - 古い DLL がアプリに読み込まれていて上書きできないときは、別名（`*.old`）に退避して再起動後の削除を予約する。
4. `icacls` で ALL APPLICATION PACKAGES（`*S-1-15-2-1`）に読み取り・実行（RX）を付ける。`S-1-15-2-2`（LPAC）は未確認のため付けない。
5. `regsvr32 /s` で登録する（64bit 版は `System32\regsvr32.exe`、32bit 版は `SysWOW64\regsvr32.exe`。どちらも同じ CLSID）。終了コードが 0 以外なら止める。登録後に `HKLM\SOFTWARE\Classes\CLSID\{CLSID}\InprocServer32` と `HKLM\SOFTWARE\Microsoft\CTF\TIP\{CLSID}` があることを確かめる。
6. `HKLM\...\Run` に `KotoScopeServer` を登録する（`-NoAutoStart` で省略）。

オプション: `-SourceDir <dir>`（成果物の場所）、`-Arch x64|arm64`（既定は OS のアーキテクチャ）、`-SkipX86`、`-NoAutoStart`。

### サーバの起動

**管理者のシェルからサーバを起動しないでください。** 昇格した（高い整合性の）まま動いてしまいます。次のどちらかにします。

- サインアウトして再サインインする（Run キーから、そのユーザーの通常の権限で起動する）。
- 管理者ではない普通の PowerShell から起動する: `Start-Process "$env:ProgramFiles\KotoScope\kotoscope-server.exe"`

### IME として有効にする

設定 > 時刻と言語 > 言語と地域 > 日本語 > 言語のオプション > キーボードの追加 で「KotoScope」を追加します。

PowerShell で追加する場合（**実機確認待ち**。インストールした管理者ではなく、使う本人の普通の PowerShell で）:

```powershell
$list = Get-WinUserLanguageList
$ja = $list | Where-Object LanguageTag -eq 'ja'
$ja.InputMethodTips.Add('0411:{C9C9590E-086F-4659-938E-83448A93A5C1}{B34EE3C8-8809-42D9-ADA8-91DA94B86129}')
Set-WinUserLanguageList $list -Force
```

調査文書 1.3 は「インストール直後から使わせるには `InstallLayoutOrTip`」としています。これはユーザーごとの設定なので、管理者として動く `install.ps1` では呼んでいません（インストーラを作るときに扱いを決める）。

## アンインストール

```powershell
# 「管理者として実行」した 64bit の PowerShell で
powershell -ExecutionPolicy Bypass -File .\platforms\windows\scripts\uninstall.ps1
```

1. 全ユーザーの `kotoscope-server.exe` を止める。
2. `regsvr32 /u /s` で 64bit 版と 32bit 版の登録を解除する（DLL を消す前に行う）。失敗したら止める（ファイルは消さない）。
3. Run キーの `KotoScopeServer` を消す。
4. `%ProgramFiles%\KotoScope` と `%ProgramFiles(x86)%\KotoScope` を消す。アプリに読み込まれていて消せない DLL は、別名に退避して**再起動後の削除を予約**する（終了コード 3010）。
5. 次が残っていないことを確かめる。残っていれば一覧を出して終了コード 1 で止める。
   - `HKLM\SOFTWARE\Classes\CLSID\{CLSID}`、`HKLM\SOFTWARE\WOW6432Node\Classes\CLSID\{CLSID}`
   - `HKLM\SOFTWARE\Microsoft\CTF\TIP\{CLSID}`、`HKLM\SOFTWARE\WOW6432Node\Microsoft\CTF\TIP\{CLSID}`
   - Run キーの値、インストール先のディレクトリ、動いているサーバ
6. 実行したユーザーの言語設定に KotoScope が残っていれば、警告して削除の手順を出す（ほかのユーザーの分は管理者のスクリプトから消せない）。

オプション:

- `-RemoveUserData`: 実行したユーザーの `%LOCALAPPDATA%\KotoScope`（ログ）と `%APPDATA%\KotoScope`（辞書・学習データ・設定）も消す。既定では消さない。**このデータは CLI（`kotoscope`）と共有している**ので、CLI を使い続けるなら付けない。`KOTOSCOPE_HOME` で別の場所にしたデータは消さない。
- `-ForceRegistryCleanup`: DLL が既に無くて `regsvr32 /u` が使えないとき、残った CLSID キーと CTF\TIP キーを直接消す（最後の手段。通常は `DllUnregisterServer` に任せる）。

## サーバの自動起動

**決定: `HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Run` に値 `KotoScopeServer` を置く。**

調査文書（`docs/research/native-ime-platforms.md`）には、サーバの自動起動をタスクスケジューラで行うか Run キーで行うかの記述がありません。そのうえで Run キーを選んだ理由:

- 全ユーザーのログオン時に、そのユーザーの通常のトークン（中整合性。管理者でも昇格していない側）で起動する。サーバはユーザーごとのパイプを持つので、この起動のされ方が合っている。
- 管理者権限で 1 つの値を書くだけなので、インストール・アンインストールでの扱いが簡単で、残骸の確認もしやすい。

代替: タスクスケジューラ（トリガー「ログオン時」、対象「Users グループ」、「最上位の特権で実行する」をオフ）。異常終了したときの再起動を設定できるのが利点です。Run キー方式ではサーバが落ちると次のサインインまで起動しませんが、TIP はサーバが無くてもキーをアプリへ渡すので入力は止まりません。サーバの安定性に問題が出たら、タスクスケジューラへの切り替えか、TIP 側からサーバを起動する方式を検討します。

## 32bit / ARM64 / ARM64X

調査文書 1.4 による扱いです。

- DLL は 32bit と 64bit で共用できません。**同じ CLSID で 32bit 版と 64bit 版を両方作り、両方登録する**のが推奨です。32bit 版だけの配布はサポートされません。`install.ps1` は `dist\x86\` に DLL があれば 32bit 側にも登録します。無い場合、32bit アプリでは KotoScope が使えません。
- サーバは 64bit 版（x64 または ARM64）を 1 つだけ動かします。32bit 版 DLL もそこへ接続します。
- **ARM64 版 Windows**: x64 アプリは x64 の DLL しか、ARM64 ネイティブのアプリは ARM64 の DLL しか読めません。x64 エミュレーションにはレジストリやフォルダの振り分けが無いため、1 つの CLSID の登録で両方に読ませるには ARM64X（または pure forwarder）の DLL が必要です。
  - **ARM64X は作っていません。** Rust だけで ARM64X DLL を作る手順は未確認です。候補は mozc・Weasel と同じく MSVC の `link /machine:arm64x` で forwarder を作る方式です。
  - 現在の `install.ps1` は ARM64 版 Windows には ARM64 版を入れます。この場合、**x64 アプリ（エミュレーションで動くもの）では KotoScope が読み込まれません**。`-Arch x64` で x64 版を入れると逆になります（警告を出します）。
  - x86 アプリ（WOW64）は 32bit 版 DLL で動く見込みです（推論。実機確認待ち）。

## 署名

- 配布するときは DLL と exe に**コード署名する前提**です。Windows 8 の互換性文書は「サードパーティ IME はデジタル署名が必須」、TSF のセキュリティ文書は「署名すべき（should）」としています（調査文書 1.5）。
- **現在の Windows 11 が未署名の TIP の読み込みを拒否するかは、調査文書で未確認です。** 未署名のまま配布されている OSS はあります。開発中は未署名で動作を確かめ、実機で結果を記録します。
- 現在の `build.ps1` の成果物は未署名です。署名の手順（証明書の置き場所、CI での署名）はまだ決めていません。

## インストーラの方針（今回は作らない）

- WiX で MSI を作る（mozc・chewing と同じ）。64bit の MSI に 32bit 版 DLL も含める（64bit 版のインストーラが強く推奨されている。調査文書 1.4）。
- ファイルの配置は MSI の標準の機能で行う。ALL APPLICATION PACKAGES への RX 付与（`icacls` 相当）は、MSI の権限設定かカスタムアクションで行う（mozc はカスタムアクション）。
- 登録は `DllRegisterServer` に任せる（`RegisterProfile` とカテゴリの登録は DLL 側の実装を 1 か所に保つ。レジストリへ直接書かない。調査文書 1.3）。解除は `DllUnregisterServer`。
- サーバの自動起動は Run キーの値を MSI のレジストリ機能で書く。
- `InstallLayoutOrTip` でインストール直後から使えるようにするかは、ユーザーごとの設定になる点を含めてインストーラを作るときに決める。
- 署名した DLL・exe を MSI に入れ、MSI 自体にも署名する。

## 既知の制限

- **一般の文の漢字変換ができない**。変換できるのは KotoScope 辞書の語、ひらがな・カタカナ、英数だけ（`Status` の `general_conversion: false`）。汎用かな漢字エンジンは未確定（ADR-0007、Proposed）。
- サーバは起動時に `kotoscope-engine` を開けないと（`config.toml` が不正など）、ログに `exit: engine failed to open: <code> (<message>)` を書いて終了する。このとき TIP はキーをそのままアプリへ渡す（入力は止まらない）。
- LPAC（`S-1-15-2-2`）を許可していないため、Edge の一部のプロセスなど LPAC のプロセスからサーバへ接続できない可能性がある（要件が未確認）。
- ARM64X の DLL を作っていないため、ARM64 版 Windows では x64 アプリか ARM64 アプリのどちらか一方でしか読み込まれない。
- `GUID_TFCAT_TIPCAP_SECUREMODE` を登録していない（secure mode での振る舞い要件が未確認）。UAC の確認画面などで KotoScope は使えない見込み。
- パスワード欄（Win32 の `ES_PASSWORD`、Chromium の `type=password`）で OS やアプリが `KEYBOARD_DISABLED` を立てるかは未確認。KotoScope は InputScope でも判定する。
- サーバは Run キーで起動するため、落ちると次のサインインまで起動しない（入力は止まらない）。
- 同じユーザーが複数のセッション（リモートデスクトップなど）で同時にサインインした場合の振る舞いは未確認（パイプ名はユーザー単位なので、2 つ目のサーバは二重起動の拒否で終了し、1 つのサーバを共有する見込み。推論）。
- インストーラが無い（スクリプトでの手動インストールのみ）。成果物は未署名。
- `install.ps1` は `InstallLayoutOrTip` を呼ばない。IME の追加は利用者が設定画面で行う。

## 状態

Windows の実機では、まだ何も動かしていません。「動作確認済み」はありません。

| 項目 | 状態 |
|---|---|
| `kotoscope-win-ipc`: パイプ名・SDDL・クライアントのセッション（純 Rust 部分） | Implemented（macOS / Linux で単体テスト。Windows の CI 待ち） |
| `kotoscope-win-ipc`: Win32 のパイプ（作成・接続・所有者の確認・タイムアウト） | Implemented（CI 待ち） |
| `kotoscope-server`: パイプのサーバ、起動・停止のログ | Implemented（CI 待ち）／実機確認待ち |
| `kotoscope-server`: `EngineHandlerFactory`（辞書の語・かな・英数の変換、学習） | Implemented（CI 待ち）／実機確認待ち |
| `kotoscope-tip`: COM 登録、TSF のプロファイル・カテゴリ登録 | Implemented（CI 待ち）／実機確認待ち |
| `kotoscope-tip`: キー処理、InputScope 判定、secure mode、候補ウィンドウ | Implemented（CI 待ち）／実機確認待ち |
| 汎用かな漢字エンジン（一般の文の漢字変換） | 未着手（ADR-0007、Proposed） |
| `scripts/build.ps1`、`install.ps1`、`uninstall.ps1` | 作成済み。PowerShell の構文検査は未実施（開発機に `pwsh` が無い）。実機確認待ち |
| x86（32bit）版 DLL | ビルドの手順のみ。実機確認待ち |
| ARM64 版 | ビルドの手順のみ。実機確認待ち（ARM64 の実機が要る） |
| ARM64X | 作らない（手順が未確認） |
| 署名、インストーラ（MSI） | 未着手 |

## 実機テストのチェックリスト

Windows 11 の実機（x64。可能なら ARM64 も）で行います。結果は `docs/development/progress.md` に記録します。

### 共通の準備

- [ ] `build.ps1 -Arch x64,x86`（ARM64 機では `-Arch arm64,x86`）が成功し、`dist\<arch>\` に DLL・exe がそろう。
- [ ] `install.ps1` が終了コード 0 で終わる。`HKLM\SOFTWARE\Classes\CLSID\{C9C9590E-…}\InprocServer32` の既定値が DLL のパス、`ThreadingModel` が `Apartment`。`HKLM\SOFTWARE\Microsoft\CTF\TIP\{C9C9590E-…}` がある。
- [ ] `icacls "%ProgramFiles%\KotoScope\kotoscope_tip.dll"` に `APPLICATION PACKAGE AUTHORITY\ALL APPLICATION PACKAGES:(RX)` がある。
- [ ] 再サインイン後、タスクマネージャーの詳細で `kotoscope-server.exe` が本人のユーザー名で動いている。整合性レベル（Process Explorer 等で確認）が「中」で、昇格していない。
- [ ] 設定で KotoScope を追加でき、タスクトレイの入力インジケーターで切り替えられる。
- [ ] サーバのログ（`%LOCALAPPDATA%\KotoScope\logs\server.log`）に、入力したキーや文字列が書かれていない。
- [ ] `%APPDATA%\KotoScope\KotoScope\data`（または `KOTOSCOPE_HOME`）の辞書が読まれる。`config.toml` を壊すと、サーバがログに `exit: engine failed to open: …` を書いて終了し、そのあいだも入力が止まらない。

### アプリごとの確認

各アプリで、KotoScope に切り替えて確認する観点:

- **読み込み**: TIP が読み込まれるか（Process Explorer でそのアプリのプロセスに `kotoscope_tip.dll` がある）。
- **変換**: ローマ字でひらがなが入る。KotoScope 辞書にある語が候補に出る。辞書に無い一般の語は漢字にならない（現状の仕様）。
- **サーバ停止時**: `kotoscope-server.exe` を終了しても、入力が止まらない・固まらない・アプリが落ちない。サーバを再起動すると再接続する。
- **アプリ名**: サーバが受け取った `SetContext` のアプリ名が、そのアプリの exe 名（小文字）になっている（ログに出す場合はアプリ名だけ）。

| アプリ | 確認する観点（上の共通の観点に加えて） |
|---|---|
| [ ] メモ帳 | 共通の観点。アプリ名が `notepad.exe` |
| [ ] Edge（通常のページの入力欄） | 共通の観点。アプリ名が `msedge.exe`。サンドボックス（低整合性・AppContainer・LPAC）のプロセスからパイプに接続できるか。できなければ LPAC（`S-1-15-2-2`）の許可が要るかを調べる |
| [ ] Word | 共通の観点。アプリ名が `winword.exe`。32bit 版 Office があれば 32bit 版 DLL が読み込まれるか |
| [ ] VS Code | 共通の観点。アプリ名が `code.exe` |
| [ ] Windows Terminal | 共通の観点。アプリ名（`windowsterminal.exe` か、ほかのプロセスか）を記録する |
| [ ] Edge のパスワード欄（`<input type="password">`） | **キーがサーバへ送られない**こと（サーバ側で Key を受け取った記録が無い）。InputScope が `IS_PASSWORD` として届くか。`KEYBOARD_DISABLED` が立つかを記録する |
| [ ] Win32 のパスワード欄（`ES_PASSWORD` のエディット。例: 資格情報の入力ダイアログ） | 同上 |
| [ ] UAC の確認画面・ログオン画面 | secure mode で起動されるか、KotoScope が出るか。出る場合もサーバに接続しないこと。画面が固まらないこと |
| [ ] ストアアプリ（例: 付箋、電卓の入力欄、設定の検索欄） | AppContainer の中で TIP が読み込まれ、パイプに接続できるか。DLL が ALL APPLICATION PACKAGES の RX で読めるか |
| [ ] 32bit アプリ（例: 32bit 版のアプリ、`%WINDIR%\SysWOW64\notepad.exe`） | 32bit 版 DLL が読み込まれ、64bit のサーバに接続できるか |
| [ ] ARM64 機の x64 アプリ・ARM64 アプリ | どちらで読み込まれるか（ARM64X が無いので片方のみの見込み）を記録する |

### アンインストール

- [ ] `uninstall.ps1` が終了コード 0（使用中のファイルがあれば 3010）で終わる。
- [ ] 上記のレジストリキー（64bit・32bit の両ビュー）、Run キーの値、`%ProgramFiles%\KotoScope`、`%ProgramFiles(x86)%\KotoScope` が残っていない（3010 のときは再起動後に確認する）。
- [ ] 32bit と 64bit の両方を登録した状態から、両方とも登録解除が成功する（2 つ目の `DllUnregisterServer` が、1 つ目で消えた TSF のプロファイルに対してエラーを返さない）。
- [ ] 再起動後、設定画面のキーボード一覧に KotoScope が出ない。アプリに `kotoscope_tip.dll` が読み込まれない。
