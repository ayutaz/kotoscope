# KotoScope Context Hint（VS Code / Cursor 拡張）

VS Code（および Cursor など VS Code 互換エディタ）で「今どのプロジェクトで作業しているか」を
ローカルの KotoScope に知らせる拡張です。KotoScope はこのヒントを使って、そのプロジェクトの
辞書・語彙を優先します。

- 送る先はローカルの `kotoscope` 実行ファイルだけです。**ネットワーク通信・テレメトリはありません。**
- パスは KotoScope のローカル状態ファイルにだけ記録されます。
- 信頼されていないワークスペース（Restricted Mode）では動きません。

## 動作

次のときに、作業中のフォルダを `kotoscope` に渡します。

| きっかけ | 送るパス |
| --- | --- |
| アクティブなエディタが変わった | そのファイルを含むワークスペースフォルダ（入れ子なら最も深いもの） |
| ワークスペースフォルダが変わった | 同上。エディタが無ければ先頭のワークスペースフォルダ |
| ウィンドウにフォーカスが戻った | 同上 |
| ワークスペースが信頼された | 同上 |

フォルダを開いていない（ファイル単体で開いた）ときは、そのファイルのディレクトリを送ります。
リモート（Remote SSH / WSL / Dev Containers）や仮想ワークスペースのパスは送りません
（KotoScope が動くローカルマシンに存在しないため）。

実行するコマンドは次のとおりです。シェルを介さず `execFile` で直接起動します。

```
kotoscope context hint --path <フォルダの絶対パス> --app vscode --json
```

- デバウンス（既定 500ms）してから送ります。短時間の切り替えは最後の1回にまとまります。
- 直前に送ったものと同じパスは送りません。ウィンドウがフォーカスを失うと記録を消すので、
  ほかのウィンドウやターミナルでプロジェクトが切り替わったあとに戻ってくると再送します。
- 同時に起動する `kotoscope` は1つだけです。3 秒で終わらなければ打ち切ります。
- 失敗は出力チャネル「KotoScope」に記録します。通知のポップアップはセッションで最初の1回だけです。

## 設定

| 設定 | 既定 | 説明 |
| --- | --- | --- |
| `kotoscope.enabled` | `true` | ヒントを送るかどうか |
| `kotoscope.executablePath` | `"kotoscope"` | 実行ファイルのパス、または PATH から探すコマンド名。安全のためユーザー設定でのみ変更できます（ワークスペース設定では上書きできません） |
| `kotoscope.debounceMs` | `500` | 送るまでの待ち時間（ミリ秒） |

GUI から起動した VS Code は、シェルの PATH を引き継がないことがあります。`kotoscope` が見つからない
と出たら、`kotoscope.executablePath` に絶対パス（例 `/opt/homebrew/bin/kotoscope`）を設定してください。

コマンドパレット：

- `KotoScope: Send Context Hint Now` … デバウンスと重複抑止を無視して今すぐ送る
- `KotoScope: Show Log` … 出力チャネルを開く

## インストール

マーケットプレイスには公開していません。次のどちらかで入れます。Node.js 20 以上が必要です。

### .vsix を作って入れる

```sh
cd integrations/vscode
npm ci
npm run compile
npm run package          # npx で @vscode/vsce を取得して kotoscope-vscode-<version>.vsix を作る
code --install-extension kotoscope-vscode-0.1.0.vsix
# Cursor の場合
cursor --install-extension kotoscope-vscode-0.1.0.vsix
```

GUI からは、拡張機能ビューの「…」メニュー →「VSIX からのインストール…」でも入れられます。

### 開発モードで動かす

```sh
cd integrations/vscode
npm ci
npm run compile
code --extensionDevelopmentPath="$PWD"
```

## 開発

```sh
npm ci
npm test        # tsc でコンパイルし、node:test でユニットテストを実行
npm run lint    # tsc --noEmit
```

vscode API に依存しない純粋なロジックを `src/core/` に分けてあり、ユニットテストはそこを対象にします。

- `selectPath.ts` … 送るパスの選択
- `hintCommand.ts` … CLI 引数の組み立てと `--json` 出力の検証
- `runner.ts` … `execFile` による起動、タイムアウト、終了コードの分類
- `scheduler.ts` … デバウンス、重複抑止、直列化
- `failureNotifier.ts` … ログと初回のみのポップアップ

`src/extension.ts` は vscode のイベントとこれらをつなぐだけです。`runner` のテストはシバン付きの
スクリプトを偽の実行ファイルとして使うため、macOS / Linux で実行してください。
