# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog 1.1.0](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning 2.0.0](https://semver.org/spec/v2.0.0.html).

このファイルには、利用者から見える主な変更を記録します。形式は Keep a Changelog 1.1.0 に従い、バージョン番号は Semantic Versioning 2.0.0 に従います。

2026-12-03 時点で、リリース（タグ付け・公開）は一度も行っていません。ワークスペースのバージョンは `0.1.0` ですが、これは未リリースの値です。タグとリリースには利用者の承認が要ります。

各項目の検証状態（Tested / CI Verified / Real-device Verified）は [docs/development/progress.md](docs/development/progress.md)、未解決の問題は [docs/development/known-issues.md](docs/development/known-issues.md) を見てください。ここでは「何が入ったか」だけを書きます。**ネイティブ IME（macOS・Windows）は、どちらも実機の入力ではまだ確認していません。**

## [Unreleased]

### Added

#### CLI（`kotoscope`）

- サブコマンド：`init`、`scan`（増分）、`dictionary`（`list` / `search` / `export` / `validate` / `add` / `correct` / `disable` / `enable` など）、`context`（`list` / `activate` / `deactivate` / `status` / `hint` / `remove`）、`lookup`、`learning reset`、`benchmark run` / `benchmark score`、`doctor`、`purge`。
- `--json`・`--dry-run`・`--verbose`、構造化エラーと、エラーの種類ごとに決まった終了コード。
- `scan` は、走査 → 用語抽出 → 読み生成 → 辞書登録を `kotoscope-pipeline` でまとめて行う。

#### 走査と用語抽出

- `kotoscope-indexer`：ディレクトリと Git リポジトリの走査。`.gitignore`・`.kotoscopeignore` の尊重、秘密ファイルの除外、DOCX/PDF からのテキスト抽出、ファイルの指紋による増分スキャン。
- `kotoscope-context`：プロジェクト用語の抽出。対象は識別子、定義、マニフェスト（パッケージ名など）、日本語の用語、コミットメッセージ。スコアリングとノイズ除去、ゴールデンテストを含む。
  - 6f0e0cc で次を追加した。
    - 文章中の表記と2つ目の表記、略語、番号付きの語
    - 文書で説明された一般語の識別子、CLI のサブコマンド、呼び出し記法
    - 文書数によるスコア
  - dev split の抽出の再現率は 0.316 → 0.364。
- `kotoscope-pipeline`：走査から辞書までをつなぐ。英字の一般語のうち、よく使われる片仮名の外来語と重なる語（例：footer → フッター）を辞書に入れず、ベースの IME に任せる。秘密を伏せた置換文字列は辞書に入れない。

#### 読み生成

- `kotoscope-reading`：表記から読みを作る。
  - 組み込み辞書
  - ビーム探索による分割
  - 綴りの読み上げ
  - ローマ字読み
  - 規則による英語の発音推定
  - CMUdict の音素
  - 数字
- 規則を調整した（2d8e804）。
  - 長音の順序、J/app の順序
  - camelCase の動詞位置
  - ゔ の表記ゆれ
  - 子音連続の接頭辞
  - ARPAbet の規則
- 調整の結果、dev split の Top-1 は 0.890 → 0.942。

#### 辞書・候補・職種プロファイル

- `kotoscope-dictionary`：SQLite（WAL）の層構造辞書。差分の生成、ユーザーによる上書き、プロジェクトごとに分けた学習、指紋、JSONL の入出力。
- `kotoscope-ranking`：層構造の候補索引。文脈による表示の切り替え、職種との相性、選択履歴によるスコア、ロックなしの索引差し替え（arc-swap）。
- `kotoscope-profiles`：職種辞書（engineer / marketing / bizdev）、アプリの分類、文脈から有効な層を決める処理。
- `kotoscope-export`：Mozc / Google 日本語入力、Microsoft IME、macOS（plist とテキスト）、ATOK、CSV / JSON / JSONL への書き出し。各 IME の取り込み処理と同じ条件で検証する。

#### ネイティブ IME とエンジン

- `kotoscope-protocol`：IME のフロントエンドとエンジンの間の通信形式（JSON の Request / Response）。`SetMode`、`SelectCandidate`、`SetConfig`、`CommitComposition` を含む。
- `kotoscope-ime`：ローマ字かな変換、文節、候補選択、日英モードレス入力の状態機械。`ConversionEngine` trait と、辞書の語・かな・英数だけを出す `DictionaryEngine` を含む。
- `kotoscope-engine`：protocol の要求を処理するエンジン。辞書ストア、候補索引、入力の状態機械をまとめる。
- `kotoscope-ffi`：macOS 用の C ABI。
- macOS IME（`platforms/macos`）：InputMethodKit の IME（ADR-0007）。
  - かな漢字変換は AzooKeyKanaKanjiConverter（コミット `6da8174` に固定）を使う。
  - KotoScope の C ABI で、KotoScope の候補を統合する。
  - `.app` を組み立てるスクリプトを含む。
  - 状態は Implemented。入力ソースとしての実機の確認はまだ。
- Windows IME（`platforms/windows`）：TSF のテキストサービス（TIP、Rust cdylib）、ユーザーごとの名前付きパイプによる IPC、`kotoscope-server.exe`。
  - サーバは `kotoscope-engine` で変換する。
  - 再接続したあと、直前の SetMode / SetConfig を送り直す。
  - 状態は Implemented。Windows の実機ではまだ動かしていない。
  - **一般文の漢字変換はまだできない**。汎用のかな漢字エンジンが ADR-0007 で Proposed のため。

#### 設定アプリと連携

- 設定アプリ（`apps/desktop`、Tauri v2、ADR-0008）：画面は状態、プロジェクト、辞書、書き出し、プライバシーの5つ。
  - CLI を型付きのコマンドで呼び出す。
  - 厳しい CSP を設定し、capability は最小限にした。
- VS Code / Cursor 拡張（`integrations/vscode`）：作業中のフォルダを `kotoscope context hint` で知らせる。
- シェル連携（`integrations/shell`）：zsh、bash、fish、PowerShell のフック。
- コーディングエージェント連携（`integrations/agents`）：Claude Code、Codex CLI、Gemini CLI の SessionStart フックの例と、補助スクリプト。

#### 評価（KotoScope-Bench）

- `kotoscope-bench`：次の機能を持つ。
  - 指標
  - データセットの検証
  - dev/test split のリーク検査
  - 評価器とレポート
  - 信頼区間と McNemar 検定
  - 外部エンジン（azooKey の anco）の候補リストの採点（`benchmark score`）
- KotoScope-Bench v0（`datasets/kotoscope-bench/v0`）：用語 1,863 件と変換ケース 3,082 件。split はプロジェクト単位で dev/test に分けた。再生成の手順と、固定コミットのソース一覧を含む。
- AJIMEE-Bench を同じ形式に変換したデータ（`datasets/external/ajimee-bench`、CC BY-SA 3.0、v0 には混ぜない）。
- azooKey anco の比較用ハーネス（`benchmarks/azookey`）。条件は baseline / kotoscope / oracle / 別プロジェクト。
  - エンドツーエンドの評価スクリプト（`run-kotoscope-bench.sh`）を含む。
- 評価結果の文書 [docs/benchmarks/results-v0.1.0.md](docs/benchmarks/results-v0.1.0.md) と、生データ（`benchmarks/results/v0.1.0/`）。
  - 調整は dev split だけで行った。test split は1回だけ評価した。
  - test split の文単位の変換：同じプロジェクトの辞書で Top-1 が 0.489 → 0.529。差は +0.040 [95% CI +0.018, +0.064]、McNemar p = 0.0008。
  - engineer の項目と、別プロジェクトの辞書では悪化した（同文書 §4.1）。

#### セキュリティ

- `kotoscope-security`：
  - 秘密ファイルと秘密トークンの判定
  - 伏せ字化（PEM ブロック、秘密らしい名前への代入を含む）
  - ルート外へのアクセスの防止
  - バイナリの判定
  - 読み込むバイト数の上限
  - 機密性の高いアプリの判定
  - プラグイン権限（既定は拒否）
- indexer は、トークンの伏せ字化より先に `kotoscope-security` の伏せ字化を通す（978a9f8）。
- fuzz ターゲット（`fuzz/`）：`is_secret_path`、`looks_like_secret`、`normalize_reading`、`normalize_surface`、`redact_secrets`。

#### 開発基盤

- GitHub Actions：ci、coverage、benchmark、security、scorecard、nightly、release。ほかに dependabot、`deny.toml`、検査スクリプト（`scripts/`）。
  - release ワークフローは、タグでビルドと検証だけを行う。GitHub Release は、手動の実行で下書きとして作る。
  - CI の初回の実行は失敗した。修正のコミットは入ったが、CI の結果はまだ確かめていない（[docs/development/next-actions.md](docs/development/next-actions.md)）。
- Python ツール（`python/`）：
  - 辞書 TSV の検証
  - 文書のリンク検査
  - バージョンの整合確認
  - カバレッジの判定
  - ベンチマークデータの生成と比較
  - Mozc OSS 辞書からの外来語一覧の生成
  - anco との連携
- `kotoscope-core`：`Layer::parse`、`ReadingSource::as_str` / `parse`、`Role::ALL`、`AppId::normalized`、`Layer` / `Provenance` の順序。
- 文書：
  - アーキテクチャ、脅威モデル
  - ADR 0001〜0008
  - 調査文書（`docs/research/`）、競合比較
  - 評価の手順（`docs/benchmarks/protocol.md`）
  - 開発の文書（ロードマップ、進捗、既知の問題、テスト戦略、見積もり、次の作業、CI）
  - ビジネスモデルの仮説

### Changed

- ライセンス `MIT OR Apache-2.0` を決めた ADR 0006 を Accepted にした。
- ADR-0007 の状態：macOS（AzooKeyKanaKanjiConverter）は Accepted。Windows の汎用かな漢字エンジンは Proposed。
- ADR-0008（設定 GUI に Tauri を使う）を追加し、Accepted にした。
- macOS の Swift テストは、CI で Rust エンジンをリンクして実行する（b50deba）。
- Windows の CI で、TIP の export の確認と、登録・登録解除を一巡させる（b50deba）。

### Fixed

- Windows で TIP の登録を解除したとき、CLSID のキー自体が残る問題（2e070b0）。
- Windows で、ヒントのディレクトリの正規化と、設定アプリの走査前の検証のテストが通らない問題（2e070b0）。
- 読み辞書 `lexicon.tsv` の形式指定の行が、辞書の検証で拒否される問題（2e070b0）。
- `kotoscope-server` のヘルプが、`install.ps1` が書き込む HKLM の Run キーを案内するようになった（896733b）。
- 秘密を伏せた置換文字列（`[REDACTED]`）が、辞書の語として登録される不具合（1ab911b）。
- コードから取った英語の一般語（footer、fallback など）が、日本語の文章で使う片仮名より上に出る問題（1ab911b）。
  - dev split で文単位の Top-1 が、辞書なしの 0.459 から 0.422 に下がっていた。

### Security

- 走査では、秘密ファイルを読まず、シンボリックリンクを既定で辿らず、ルートの外に出ない。読み込むバイト数の上限を守る。
- 抽出した語は、辞書に入れる前に伏せ字化を通す。
- 入力の経路で外部と通信しない（ADR-0004）。設定アプリ・VS Code 拡張・シェル連携も外部と通信しない。
- Windows の名前付きパイプは、ユーザー専用にし、リモートからの接続を拒否する。
- TIP は、InputScope でパスワード欄を判定し、その入力をサーバへ送らない。
- macOS IME は、Secure Input を検出する。
