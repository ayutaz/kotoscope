# KotoScope 設定アプリ（apps/desktop）

KotoScope の設定 GUI です（[ADR 0008](../../docs/adr/0008-settings-gui-tauri.md)）。Tauri v2 で作り、Windows と macOS を対象にしています。

- 状態: **Implemented**。自動テストはローカルで通っています（下の「テスト」）。実 CLI を使った GUI 上での操作の確認は、まだしていません（下の「実 CLI での確認手順」）。
- 設定・状態・辞書の読み書きは、すべてローカルの `kotoscope` CLI を `--json` で呼び出して行います。CLI と設定の解釈が食い違わないようにするためです。KotoScope の crate には依存しません。
- 外部との通信はしません。テレメトリーもありません。

## 構成

```
apps/desktop/
  index.html, src/          フロントエンド（Vite + TypeScript、フレームワークなし）
    lib/                    DOM を使わない処理（型、invoke の呼び出し、表示の整形、エラーの説明）と vitest のテスト
    ui/                     5 つの画面
  src-tauri/                Rust 側（ルートのワークスペースには入らない独立 crate）
    src/args.rs             入力の検証と、CLI の引数の組み立て
    src/runner.rs           CLI の実行（シェルを使わない）と JSON の解釈
    src/locate.rs           CLI の場所の探索（同梱 → PATH）
    src/backend.rs          機能ごとの処理（検証 → 実行 → 解釈）
    src/lib.rs              Tauri のコマンド（backend を別スレッドで呼ぶだけ）
    tests/fixtures/         実 CLI の出力の記録（テスト用。パスは匿名化）
    capabilities/default.json
  scripts/                  アイコンの原画（make-app-icon.swift）、CLI の同梱（prepare-sidecar.sh）
```

## 画面

| タブ | できること | 使う CLI |
|---|---|---|
| 状態 | CLI の場所、アクティブなプロジェクトと層、doctor の結果。未初期化なら初期化 | `doctor`, `context status`, `init` |
| プロジェクト | 一覧、追加（フォルダを選ぶ → 試しに読んだ結果を見る → 登録してスキャン）、有効化・無効化、削除（内容を見せてから確認） | `context list/activate/deactivate/remove`, `scan [--dry-run]` |
| 辞書 | 層ごとの一覧、検索、語の無効化／有効化、語の追加、読みの修正 | `dictionary list/search/disable/enable/add/correct` |
| 書き出し | 形式を選んで書き出し、書き出したファイルを検証。既存のファイルの検証 | `dictionary export --output`, `dictionary validate` |
| プライバシー | 学習のリセット（全体／プロジェクト）、全データの削除（消えるファイルを見せ、確認語を入力させてから） | `learning reset`, `purge --dry-run`, `purge --yes` |

## Tauri コマンド

フロントエンドが呼べるのは、用途ごとに型を決めた次の 20 個だけです。任意の CLI 引数は渡せません。

`cli_info`, `init_data`, `doctor`, `context_status`, `list_projects`, `scan_project(path, id, dryRun, activate)`, `activate_project(id)`, `deactivate_project`, `remove_project(id, dryRun)`, `list_layers`, `list_entries(layer, limit)`, `search_entries(query, layer, limit)`, `set_entry_enabled(surface, reading, layer, enabled)`, `add_entry(surface, reading, kind, layer)`, `correct_reading(surface, oldReading, newReading, layer)`, `export_dictionary(format, output, layers)`, `validate_dictionary(format, file)`, `reset_learning(project)`, `purge_preview`, `purge_data(confirm)`

失敗したときは `{ kind, message, exit_code }` を返します。`kind` は CLI のエラーコード（`invalid_input`, `not_found`, `policy_denied`, `limit_exceeded`, `io`, `storage`, `parse`, `unsupported`, `conflict`, `internal`）か、アプリ側の `cli_not_found`, `spawn_failed`, `unexpected_output` です。

## セキュリティ上の設定

- **CLI の呼び出し**: `std::process::Command` に引数を配列で渡します。シェルは使いません。stdin は閉じます。
  - 値は Rust 側で検証します。プロジェクト ID と層は CLI と同じ規則で、形式と語の種類は許可リストで、文字列は長さと制御文字で、パスは絶対パスかと存在するかで確かめます。
  - オプションは `--name=value` の形で渡し、自由な文字列とパスは `--` の後ろに置きます。`-foo` のような語がオプションとして読まれることはありません。
- **CLI の場所**: アプリの実行ファイルと同じフォルダ（同梱のサイドカー）を先に探し、次に PATH を探します。PATH のうち相対パスの項目（`.` など）は使わないので、カレントディレクトリは探しません。Unix では実行権限のあるファイルだけを使います。
- **CSP**（`tauri.conf.json`）: `default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self' data:; font-src 'self'; connect-src ipc: http://ipc.localhost; base-uri 'none'; form-action 'none'; frame-src 'none'; object-src 'none'`
  - 外部への接続とリモートのアセットは使えません。開発時の `devCsp` だけは、Vite の HMR とスタイルの注入のために `ws://localhost:1420` と `'unsafe-inline'`（style のみ）を足しています。
  - フロントエンドはインラインの script と style を使いません。`src/csp.test.ts` でこれを検査しています。
- **capabilities**（`capabilities/default.json`）: `dialog:allow-open`、`dialog:allow-save` と、アプリの 20 個のコマンドの `allow-*` だけです。
  - `core:default`、shell、fs、http プラグインは使いません。
  - `build.rs` の `AppManifest` でコマンドを宣言しているので、capability に載っていないコマンドは webview から呼べません。
- そのほかの設定: `withGlobalTauri: false`、`freezePrototype: true`、asset プロトコルは無効です。
- **破壊的な操作**:
  - プロジェクトの削除と学習のリセットは、確認ダイアログの後に実行します。
  - 全データの削除は、`purge --dry-run` で消えるファイルを見せ、確認語を入力させてから実行します。Rust 側でも `purge_data(confirm: false)` は CLI を呼ばずに拒否します。

## 開発

前提: Rust（ルートの `rust-toolchain.toml` の版）、Node.js 22 以降、各 OS の Tauri の前提条件（Windows は WebView2、Linux は webkit2gtk 4.1 など）。

```sh
cd apps/desktop
npm ci
npm run typecheck && npm test && npm run build      # フロントエンド
cd src-tauri
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
cd .. && npm run tauri build -- --debug --no-bundle  # アプリ本体（バンドルなし）
```

- `src-tauri` のコンパイルには `dist/` が要ります（`tauri::generate_context!` が埋め込むため）。先に `npm run build` を実行してください。
- 依存の版は固定しています。
  - Tauri は 2.12.7、tauri-plugin-dialog は 2.8.4、npm の `@tauri-apps/*` もこれに合わせた版です。
  - 2.13 系と dialog 2.9.0 の組み合わせは Rust 1.94 を要求します。リポジトリのツールチェーン（1.93.1）では使えないので、この版にしています。

### CLI を同梱して配布用にビルドする

```sh
apps/desktop/scripts/prepare-sidecar.sh      # src-tauri/binaries/kotoscope-<target-triple> を作る
cd apps/desktop
npm run tauri build -- --config src-tauri/tauri.bundle.conf.json
```

署名と公証は、IME 本体と同じく未対応です。

## テスト

- Rust: 55 件（`cargo test`）。
  - 引数の組み立てと検証、CLI の JSON の解釈とエラーの対応づけ、CLI の探索、機能ごとの処理を確かめます。
  - 機能ごとの処理のテストは、`tests/fixtures/` にある実 CLI の出力の記録を返す偽の実行器を使います。
  - Unix では、実際のプロセス（`/bin/echo`）にシェルのメタ文字を渡し、文字のまま届くことも確かめます。
- フロントエンド: vitest（`npm test`）。表示の整形、エラーの説明、入力の検証、invoke の名前と引数、CSP に反する書き方がないことを確かめます。

偽の実行器を使うテストは、CLI の出力の形との対応を確かめるものです。実 CLI との結合は、次の手順で確かめてください。

## 実 CLI での確認手順

統合のあとに、実際の CLI で一度通して確かめるための手順です。普段のデータを汚さないよう、一時的なデータディレクトリを使います。アプリは環境変数を CLI にそのまま渡すので、`KOTOSCOPE_HOME` が効きます。

```sh
# リポジトリのルートで
cargo build -p kotoscope-cli
export KOTOSCOPE_HOME="$(mktemp -d)"
export PATH="$PWD/target/debug:$PATH"        # CLI を PATH の先頭に置く
cd apps/desktop && npm ci && npm run tauri dev
```

| # | 操作 | 期待する結果 |
|---|---|---|
| 1 | 状態タブを開く | CLI の場所が `target/debug/kotoscope`（PATH）と出る。doctor の config が fail（未初期化）で、「初期化する」ボタンが出る |
| 2 | 初期化する | doctor がすべて ok になる。`$KOTOSCOPE_HOME` に `config.toml` と `kotoscope.db` ができる |
| 3 | プロジェクト → 追加でリポジトリのフォルダ（例: このリポジトリ）を選ぶ | 試しに読んだ結果（ファイル数・語数・上位の語と読み）が出て、`$KOTOSCOPE_HOME` は変わらない |
| 4 | 「スキャン後にこのプロジェクトを有効にする」に印を付けて「登録してスキャン」 | 一覧に出て、有効の印が付く。状態タブの層に `project:<id>` が出る |
| 5 | 辞書 → 層 `project:<id>` を選ぶ | 語の一覧が出る |
| 6 | 1 語を無効にする、もう一度有効にする | 行の表示が切り替わる。`kotoscope dictionary list --layer project:<id>` の結果と一致する |
| 7 | 語を追加（例: 琴鏡／ことかがみ）、読みを修正（きんきょう） | `kotoscope dictionary search 琴鏡` で新しい読みが出る |
| 8 | 書き出し → mozc を選び、保存先を指定 | 書き出した語数と、検証の結果（valid）が出る。ファイルができる |
| 9 | 書き出し → 中身が壊れたテキストファイルを検証 | 「形式の検証で N 件のエラー」が parse のエラーとして出る |
| 10 | `PATH` から CLI を外して起動し直す | 状態タブに「kotoscope CLI が見つかりません」が出る（`cli_not_found`） |
| 11 | プライバシー → 学習をリセット | 確認のあとに、消した件数が出る |
| 12 | プライバシー → 全データ削除 | 消えるファイルの一覧が出る。確認語「削除」を入力したときだけ実行でき、`$KOTOSCOPE_HOME` が空になる |

Windows では `export` の代わりに PowerShell の `$env:KOTOSCOPE_HOME`、`$env:Path` を使います。CLI を呼ぶたびにコンソールの窓が出ないこと（`CREATE_NO_WINDOW`）も確かめてください。

## 既知の制約

- CLI の呼び出しにタイムアウトと中止がありません。大きなリポジトリのスキャン中は、その操作の結果を待つことになります。CLI は別スレッドで動くので、画面は固まりません。
- 語の無効化／有効化は、先頭の読みを指定して呼びます。読みが複数ある語で、ほかの読みを選ぶ UI はありません。
- CLI の既定のデータディレクトリ（`KOTOSCOPE_HOME` か OS の既定）を使います。アプリから別のディレクトリは選べません。
- 職種（role）の選択と、`dictionary import` の画面はまだありません。
- 英語の UI はありません（将来対応）。
- Windows ではまだビルドも実行もしていません。CI の matrix で確かめる予定です。
