# KotoScope シェル連携

ターミナルでカレントディレクトリを移ったとき、その場所を KotoScope に知らせるフックです。
KotoScope は受け取ったディレクトリ（プロジェクト）を手がかりに、変換候補の優先度を調整します。

フックが呼ぶのは次のコマンドだけです。

```
kotoscope context hint --path <カレントディレクトリの絶対パス> --app <app-id> --quiet
```

- バックグラウンドで起動し、終了を待ちません。プロンプトの表示は遅れません。
- 標準出力・標準エラーは捨てます。ジョブ番号や完了通知も表示しません。
- `kotoscope` が見つからないときは何もしません（エラーも出しません）。

## いつ呼ぶか

| 場面 | 呼ぶか |
| --- | --- |
| シェルの起動時（フックを読み込んだ時点）の現ディレクトリ | 1回呼ぶ |
| `cd` などで別のディレクトリに移ったとき | 1回呼ぶ |
| 同じディレクトリへの `cd`（`cd .` など）、プロンプトの再表示 | 呼ばない |
| 別のディレクトリに移ってから元に戻ったとき | 戻り先でも呼ぶ |
| 同じファイルを2回読み込んだとき | 二重には登録しない・呼ばない |

シェルごとの発火のきっかけ:

| シェル | きっかけ |
| --- | --- |
| zsh | `chpwd` フック（`add-zsh-hook` で登録） |
| bash | `PROMPT_COMMAND`（プロンプト表示時に `PWD` を前回と比べる） |
| fish | `function … --on-variable PWD` |
| PowerShell | `prompt` 関数を包む（元の `prompt` の結果をそのまま返す） |

## 設定方法

`/path/to/kotoscope` はこのリポジトリを置いた場所に読み替えてください。

### zsh

`~/.zshrc` に追加:

```zsh
source /path/to/kotoscope/integrations/shell/kotoscope.zsh
```

### bash

`~/.bashrc` に追加:

```bash
source /path/to/kotoscope/integrations/shell/kotoscope.bash
```

既存の `PROMPT_COMMAND` は保ったまま末尾に足します。文字列形式なら改行区切りで、
bash 5.1 以降の配列形式なら要素として1つ足します。フックは直前のコマンドの終了コード（`$?`）を変えません。
`PROMPT_COMMAND` を後から丸ごと上書きする設定（一部のプロンプトテーマなど）がある場合は、その後に `source` してください。

### fish（3.0 以降）

`~/.config/fish/config.fish` に追加:

```fish
source /path/to/kotoscope/integrations/shell/kotoscope.fish
```

### PowerShell（7 以降、Windows PowerShell 5.1）

`$PROFILE` に追加:

```powershell
. /path/to/kotoscope/integrations/shell/kotoscope.ps1
```

プロンプトテーマ（oh-my-posh、Starship など）が `prompt` を定義する場合は、その設定の**後**に読み込んでください。
ファイルシステム以外の場所（`HKLM:` など）にいるときは呼びません。

## 環境変数

| 変数 | 意味 | 既定 |
| --- | --- | --- |
| `KOTOSCOPE_BIN` | 呼び出す実行ファイル。`/` を含めばそのパスを、含まなければ `PATH` から探します。見つからなければ何もしません（`PATH` 上の `kotoscope` にも代えません）。 | `kotoscope` |
| `KOTOSCOPE_DISABLE` | `1` にすると何もしません。呼び出しのたびに見るので、シェルの途中で切り替えられます。 | 未設定 |

## app id の判別

全シェルで同じ規則です。上から順に見て、最初に当てはまったものを使います。

| 条件 | `--app` |
| --- | --- |
| `TERM_PROGRAM=iTerm.app` | `iterm2` |
| `TERM_PROGRAM=Apple_Terminal` | `apple-terminal` |
| `TERM_PROGRAM=vscode` | `vscode` |
| `WT_SESSION` が空でない | `windows-terminal` |
| それ以外 | `terminal` |

`TERM_PROGRAM` を `WT_SESSION` より先に見るのは、Windows Terminal から起動した VS Code の統合ターミナルが
`WT_SESSION` を引き継いでいることがあるためです。

## 無効にする

- 一時的に: `export KOTOSCOPE_DISABLE=1`（fish は `set -gx KOTOSCOPE_DISABLE 1`、PowerShell は `$env:KOTOSCOPE_DISABLE = '1'`）。
  戻すときは変数を消します。
- ずっと: シェルの設定ファイルから `source` の行を消します。

## プライバシー

- フックは、ローカルの `kotoscope` コマンドにカレントディレクトリのパスと端末アプリの種類を渡すだけです。
  ネットワーク通信はしません。`kotoscope context hint` もネットワーク通信をしない契約です。
- 記録はこのマシンの中にだけ残ります。コマンド履歴や入力した内容は送りません。

## テスト

```sh
integrations/shell/tests/run.sh
```

一時ディレクトリに偽の `kotoscope`（受け取った引数をログに1行ずつ追記するだけの代役）を置いて `PATH` の先頭に入れ、
各シェルを非対話で起動してフックを読み込み → `cd` → プロンプト相当の処理を発火させ、ログを待って確かめます
（zsh は `zsh -f`、bash は `PROMPT_COMMAND` を明示的に実行、fish は `emit fish_prompt`、PowerShell は `prompt` を呼ぶ）。
確かめる内容: 読み込み時の1回、`cd` 時の引数（空白・日本語を含むパス）、同じディレクトリでは呼ばないこと、
二重読み込み、`kotoscope` が無いときに黙ること、`KOTOSCOPE_BIN`、app id の判別、`KOTOSCOPE_DISABLE`、
bash の `PROMPT_COMMAND`（文字列・配列）を壊さないこと。

fish・pwsh はインストールされていれば同じテストを回し、無ければ「未インストールのため実行しない」と表示します。
失敗が1件でもあれば非0で終わります。`KOTOSCOPE_TEST_TIMEOUT`（秒、既定 5）でログ待ちの上限を変えられます。
