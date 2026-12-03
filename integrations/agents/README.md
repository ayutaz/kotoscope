# コーディングエージェント連携（Claude Code / Codex CLI / Gemini CLI）

ターミナルでコーディングエージェントを起動したとき、そのセッションの作業ディレクトリを KotoScope に伝えます。
KotoScope は、そのディレクトリを含む登録済みプロジェクトをアクティブにして、プロジェクト用の辞書や用語で変換します。

各エージェントの公式フック機構から、次のコマンドを1回呼びます。

```sh
kotoscope context hint --path <project dir> --agent <claude-code|codex|gemini-cli> --quiet
```

| 項目 | 内容 |
|---|---|
| いつ呼ぶか | セッション開始時（`SessionStart` イベント） |
| 終了コード | `0` = 成功（該当するプロジェクトが無い場合も `0`）、`2` = 引数不正 |
| 所要時間 | 数十 ms |
| 通信 | なし |

> 確認日：2026-12-03。下の記述は、各節に書いた公式ドキュメントでその日に確認できた内容だけを根拠にしています。確認できなかった点は「未確認」と書いています。

## ファイル

| パス | 内容 |
|---|---|
| `claude-code/settings.json.example` | Claude Code の `settings.json` に混ぜる `hooks` 断片 |
| `codex/config.toml.example` | Codex CLI の `config.toml` に追記するインライン `[hooks]` |
| `codex/hooks.json.example` | 上と同じ内容を `hooks.json` で書いたもの（どちらか一方だけを使う） |
| `gemini-cli/settings.json.example` | Gemini CLI の `settings.json` に混ぜる `hooks` 断片 |
| `kotoscope-agent-hint.sh` | 任意のラッパー。stdin の JSON から `cwd` を読む（下記） |
| `tests/run.sh` | ラッパーのテスト（`sh tests/run.sh`） |

設定例はどれもワンライナーで書いており、ラッパーを置かなくても動きます。
どの例も次の性質を持ちます。

- `kotoscope` が無い環境では何もせず、成功（終了コード 0）で終わります（`command -v kotoscope >/dev/null 2>&1 && ...`）。
- `kotoscope` が失敗しても、終了コード 0 で終わります（`; exit 0`）。エージェントを止めません。
- `kotoscope` の標準出力と標準エラー出力は捨てます。Claude Code と Codex では、`SessionStart` の標準出力がモデルのコンテキストに入るためです。
- 非同期実行（`async`）か短いタイムアウトで、エージェントを待たせません。
- コマンドは POSIX sh の構文です。Windows（PowerShell / cmd）向けの例はありません（未確認・未対応）。

既に `hooks.SessionStart` がある場合は、配列に要素を1つ足してください。ファイルごと置き換えないでください。

---

## Claude Code

参照（確認日 2026-12-03）：https://code.claude.com/docs/en/hooks

### 設定場所

| ファイル | 範囲 |
|---|---|
| `~/.claude/settings.json` | ユーザーの全プロジェクト（推奨） |
| `.claude/settings.json` | そのプロジェクトのみ（コミットして共有できる） |
| `.claude/settings.local.json` | そのプロジェクトのみ（共有しない） |

### 例（`claude-code/settings.json.example`）

```json
{
  "hooks": {
    "SessionStart": [
      {
        "hooks": [
          {
            "type": "command",
            "command": "command -v kotoscope >/dev/null 2>&1 && kotoscope context hint --path \"${CLAUDE_PROJECT_DIR:-$PWD}\" --agent claude-code --quiet >/dev/null 2>&1; exit 0",
            "async": true,
            "timeout": 5
          }
        ]
      }
    ]
  }
}
```

### 根拠（公式ドキュメントで確認したこと）

- `SessionStart` はセッションの開始時と再開時に発火します。matcher には `startup` / `resume` / `clear` / `compact` / `fork` があります。matcher を省略すると、すべてに一致します。
  - 例では matcher を省略しています。`/clear` や再開のあとにも呼び直しますが、処理が軽いので問題ありません。
- `CLAUDE_PROJECT_DIR` は「セッションを開始したプロジェクトのルート」です。フックのプロセスに環境変数として渡されます。
- stdin の JSON には、共通フィールドとして `cwd` が入ります。
- `"async": true` を付けると、フックはバックグラウンドで動き、Claude を待たせません。async のフックには `timeout` が適用されません。例の `timeout: 5` は、async を外したときの保険です。
- 終了コード 0 では、`SessionStart` の標準出力（プレーンテキスト）が Claude のコンテキストに追加されます。そのため、例では出力を捨てています。
  - `SessionStart` が終了コード 2 を返しても処理は止まらず、stderr が利用者に表示されるだけです。
  - そのほかの非 0 は、ブロックしないエラーとして通知が出ます。

### 任意：作業ディレクトリの移動に追従する

`CwdChanged` イベントは、メイン会話のシェルで作業ディレクトリが変わると発火します（matcher 非対応）。入力には `cwd`、`old_cwd`、`new_cwd` が入ります。
これに追従させたい場合は、stdin の `cwd` を読むラッパーを使います。

```json
"CwdChanged": [
  { "hooks": [ { "type": "command", "command": "/path/to/kotoscope-agent-hint.sh claude-code", "async": true } ] }
]
```

> 未確認：`CwdChanged` でフックのプロセスがどのディレクトリで実行されるか。そのため、`$PWD` に頼らずに stdin の `cwd` を読むラッパーを使っています。

---

## Codex CLI（OpenAI）

参照（確認日 2026-12-03）：

- https://learn.chatgpt.com/docs/hooks （フックのガイド。`developers.openai.com/codex/...` からリダイレクトされる先）
- https://learn.chatgpt.com/docs/config-file/config-reference （`features.hooks`、`hooks.<Event>[].hooks[].async`、`notify`）
- https://github.com/openai/codex/blob/main/docs/config.md （managed hooks に関する `allow_managed_hooks_only` のみ記載）

### 設定場所

インライン `[hooks]`（`config.toml`）と `hooks.json` のどちらでも書けます。

| ファイル | 範囲 |
|---|---|
| `~/.codex/config.toml`、`$CODEX_HOME/hooks.json` | ユーザー全体（推奨） |
| `<project>/.codex/config.toml`、`<project>/.codex/hooks.json` | 信頼済みプロジェクトのみ |
| `/etc/codex/hooks.json` | システム全体 |

### 例（`codex/config.toml.example`）

```toml
[[hooks.SessionStart]]
matcher = "startup|resume"

[[hooks.SessionStart.hooks]]
type = "command"
command = 'command -v kotoscope >/dev/null 2>&1 && kotoscope context hint --path "$PWD" --agent codex --quiet >/dev/null 2>&1; exit 0'
timeout = 5
async = true
```

### 根拠（公式ドキュメントで確認したこと）

- フックは既定で有効です。`[features] hooks = false` で無効にできます（`codex_hooks` は非推奨の別名）。
- `SessionStart` の matcher は `source` に当たります。値は `startup` / `resume` / `clear` / `compact` / `fork` です。
- コマンドはセッションの `cwd` を作業ディレクトリとして実行されます。そのため、`$PWD` がプロジェクトのディレクトリになります。stdin の JSON にも `cwd` があります。
- `timeout` の単位は秒です。省略すると、多くのフックで 600 秒になります。
- `async = true` にすると、Codex を待たせずにバックグラウンドで実行します。セッション終了時に、終わっていないものは取り消されます。
- `SessionStart` の標準出力（プレーンテキスト）は、開発者コンテキストとしてモデルに渡ります。そのため、例では出力を捨てています。
- 非 managed のフックは、確認して信頼するまで実行されません。信頼はフックのハッシュに対して記録されます。
  - **導入後に Codex 内で `/hooks` を開き、このフックを確認・信頼してください。** コマンドを書き換えたときも、もう一度必要です。
- 信頼していないプロジェクトでは、プロジェクト側の `.codex/`（config、hooks）が読まれません。ユーザー側とシステム側のフックは読まれます。
- Codex 独自の環境変数としてドキュメントにあるのは、プラグイン用の `PLUGIN_ROOT` などだけです。`CLAUDE_PROJECT_DIR` に当たるものはありません。
  - ラッパーは、`codex` 指定のときに `CLAUDE_PROJECT_DIR` を読みません（Claude Code のシェルから codex を起動した場合の取り違えを防ぐため）。

### 未確認

- `SessionStart` が非 0 で終わったときの扱い。例では、常に終了コード 0 にして避けています。
- `config.toml` と `hooks.json` の両方に同じフックを書いた場合に、2回実行されるかどうか。どちらか一方だけに書いてください。
- `timeout` と `type` / `command` の行は、config-reference の確認できた範囲には見当たりませんでした。フックのガイド（learn.chatgpt.com/docs/hooks）の記述とインライン例に従っています。
- `notify`（`array<string>`、「通知のときに JSON ペイロードを受け取るコマンド」）もありますが、セッション開始時に発火する保証は確認できませんでした。この用途には使いません。

---

## Gemini CLI（Google）

参照（確認日 2026-12-03）：

- https://github.com/google-gemini/gemini-cli/blob/main/docs/hooks/index.md
- https://github.com/google-gemini/gemini-cli/blob/main/docs/hooks/reference.md
- https://github.com/google-gemini/gemini-cli/blob/main/docs/hooks/writing-hooks.md
- https://github.com/google-gemini/gemini-cli/blob/main/docs/hooks/best-practices.md
- https://github.com/google-gemini/gemini-cli/blob/main/docs/reference/configuration.md

### 設定場所

| ファイル | 範囲 |
|---|---|
| `~/.gemini/settings.json` | ユーザー全体（推奨） |
| `<project>/.gemini/settings.json` | そのプロジェクトのみ |
| `/etc/gemini-cli/settings.json`（macOS は `/Library/Application Support/GeminiCli/settings.json`） | システム全体 |

### 例（`gemini-cli/settings.json.example`）

```json
{
  "hooks": {
    "SessionStart": [
      {
        "matcher": "*",
        "hooks": [
          {
            "name": "kotoscope-context-hint",
            "type": "command",
            "command": "command -v kotoscope >/dev/null 2>&1 && kotoscope context hint --path \"${GEMINI_PROJECT_DIR:-$PWD}\" --agent gemini-cli --quiet >/dev/null 2>&1; echo '{}'",
            "timeout": 3000,
            "description": "Tell KotoScope (local Japanese IME) which project this session is in. Local only, no network."
          }
        ]
      }
    ]
  }
}
```

### 根拠（公式ドキュメントで確認したこと）

- フックのイベントは `SessionStart`、`SessionEnd`、`BeforeAgent`、`AfterAgent`、`BeforeModel`、`AfterModel`、`BeforeToolSelection`、`BeforeTool`、`AfterTool`、`PreCompress`、`Notification` です。
  - `SessionStart` の `source` は `startup` / `resume` / `clear` です。
  - ライフサイクル系の matcher は完全一致で、`"*"` か `""` はすべてに一致します。
- `SessionStart` は助言のみで、起動は決してブロックされません。
- `type` は `"command"` のみ対応です。`timeout` の単位は**ミリ秒**で、既定は 60000 です。
- フックは同期的に動きます（遅いフックはエージェントのループを遅らせる）。async に当たる設定はドキュメントにありません。そのため、例では `timeout: 3000` と短めにしています。
- 終了コード 0 では、stdout が JSON として解釈されます。「stdout には最後の JSON だけを出す。空でもよいので、必ず有効な JSON を出す」とされており、例では `echo '{}'` を出します。
- 環境変数 `GEMINI_PROJECT_DIR` を使えます。互換のため、`CLAUDE_PROJECT_DIR` も別名として設定されます。stdin の JSON には `cwd` が入ります。
- `hooksConfig.enabled`（既定 `true`）でフック全体を切り替えられます。`/hooks disable kotoscope-context-hint` のように、名前を指定して個別に無効にすることもできます。
- プロジェクトのフックは既定で信頼されません。`name` と `command` からフックの識別子が作られ、変わると新しい未信頼のフックとして警告されます。

### 未確認

- フックのコマンドが見つからないときの挙動。例では `command -v` で避けています。
- フックのコマンドを実行するシェルと、作業ディレクトリ。例では `GEMINI_PROJECT_DIR` が無いときだけ `$PWD` を使います。

---

## 任意：ラッパー `kotoscope-agent-hint.sh`

stdin のフック JSON から `cwd` を読みたい場合（Claude Code の `CwdChanged` など）は、ラッパーを使えます。
置き場所の例は `~/.local/bin/kotoscope-agent-hint.sh` です（実行権限を付ける）。

```sh
kotoscope-agent-hint.sh claude-code   # or: codex / gemini-cli
```

- ディレクトリを決める順番（最初に見つかった、実在するディレクトリを使う）：
  1. stdin の JSON の `cwd`（`jq` があれば `jq`、無ければ `sed` で抽出）
  2. エージェント固有の環境変数（`claude-code` は `CLAUDE_PROJECT_DIR`、`gemini-cli` は `GEMINI_PROJECT_DIR`、`codex` は無し）
  3. `$PWD`
- 常に終了コード 0 で終わります。何も出力しません（`gemini-cli` のときだけ `{}` を出す）。
  - `kotoscope` が無いとき、エージェント名が不正なとき、`kotoscope` が失敗したときも同じです。
- 依存するのは POSIX sh、`head`、`tr`、`sed` だけです。`jq` は任意です。

設定例の `command` を、たとえば `"/Users/you/.local/bin/kotoscope-agent-hint.sh claude-code"` に置き換えます（`async` と `timeout` はそのまま）。

テスト：

```sh
sh integrations/agents/tests/run.sh                  # /bin/sh で実行
HOOK_SH=/bin/dash sh integrations/agents/tests/run.sh # dash で実行
```

---

## プライバシー

- フックが KotoScope に渡すのは、ディレクトリのパスと、エージェント名（`claude-code` / `codex` / `gemini-cli`）だけです。
  - プロンプト、会話、ファイルの内容、セッション ID は渡しません。ラッパーも、stdin の JSON からは `cwd` だけを取り出して捨てます。
- `kotoscope context hint` は、ローカルの状態ファイルを更新するだけです。ネットワークへの通信はしません。
- フックの出力は捨てています。そのため、KotoScope の情報がエージェント（モデル）のコンテキストに入ることはありません。

## kotoscope が未インストールの場合

どの例も、`command -v kotoscope` が失敗すれば何も実行せず、終了コード 0 で終わります（Gemini CLI は `{}` を出して 0）。
エラー表示やエージェントの停止は起きません。設定ファイルだけを先に配っておいても安全です。

## 手動での確認が必要な点

- 実際の各エージェントで、フックが発火して `kotoscope` が呼ばれること。
  - たとえば、`kotoscope` の代わりに引数をログに書く偽のスクリプトを PATH に置いて、起動してみる。
- Codex は `/hooks` で信頼したあとに発火すること。Gemini CLI は、プロジェクト側に置いた場合の信頼の警告。
- Claude Code で async にしたとき、`-p`（非対話）モードでも数十 ms のうちに完了すること。
  - ドキュメントによると、`-p` の終了時には実行中の async フックが kill されます。
