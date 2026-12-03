# KotoScope

**仕事を理解する、日本語入力システム。** — Your context. Your words.

[![CI](https://github.com/ayutaz/kotoscope/actions/workflows/ci.yml/badge.svg)](https://github.com/ayutaz/kotoscope/actions/workflows/ci.yml)

[English README](README.md)

KotoScope は、ローカルファーストの日本語入力システムです。利用者が登録した Git リポジトリやローカルの文書から、プロジェクトの用語（製品名、ライブラリや API の名前、略語、識別子など）を抽出し、読みを生成して、IME の変換候補として出します。通常の入力では、外部の LLM も外部との通信も使いません。

> **状態: 開発初期（v0.1.0 相当、未リリース）。** ビルド済みのバイナリやインストーラはありません。**実機で検証済み（Real-device Verified）の機能はまだありません。** macOS / Windows の IME は、実際の入力ソースとしてはまだ一度も動かしていません。機能ごとの状態は [docs/development/progress.md](docs/development/progress.md) を見てください。

## 仕組み

1. **走査**: 登録したディレクトリや Git リポジトリを読み、秘密ファイルを除いて、コード・文書（Markdown、DOCX、PDF など）・コミットメッセージからテキストを取り出す（`kotoscope-indexer`、`kotoscope-security`）。
2. **用語抽出**: 識別子、定義、マニフェストの名前、日本語の用語などを拾い、IME の候補として役立つ順に点数を付ける（`kotoscope-context`）。日本語でよく使う片仮名の外来語（「フッター」など）と重なる英語の一般語は辞書に入れず、ベースの IME に任せる（`kotoscope-pipeline`）。
3. **読み生成**: 表記から読みを作る（組み込み辞書、分割、綴りの規則、ローマ字、英語の発音辞書 CMUdict など。`kotoscope-reading`）。
4. **辞書と順位付け**: プロジェクト・職種（engineer / marketing / bizdev）・ユーザーの層に分けて SQLite に保存し（`kotoscope-dictionary`）、いまの文脈（どのプロジェクトか、どのアプリか）で候補の順位を決める（`kotoscope-ranking`、`kotoscope-profiles`）。
5. **使い方は 2 通り**: 既存の IME のユーザー辞書に書き出す（`kotoscope-export`）か、KotoScope の IME（macOS / Windows）から候補として使う。

## いまできること・できないこと

状態の定義（Implemented / Tested / CI Verified / Real-device Verified）は [progress.md](docs/development/progress.md) のとおりです。下の表は 2026-12-03 時点の要約で、詳しい根拠は各 README にあります。

| 領域 | 状態 | 補足 |
|---|---|---|
| CLI（`kotoscope`）: 初期化、走査、辞書の検索・編集・書き出し、文脈、候補の確認、学習の消去、診断、全削除、評価 | Tested（ローカル） | [crates/kotoscope-cli](crates/kotoscope-cli) |
| 走査・用語抽出・読み生成・辞書・順位付け・職種辞書（Rust の crate） | Tested（ローカル） | `crates/*/README.md` |
| 既存 IME 向けの書き出し（Mozc / Google 日本語入力、Microsoft IME、macOS、ATOK、CSV / JSON / JSONL） | Tested（ローカル） | 各 IME への取り込みは実機で未確認（[crates/kotoscope-export](crates/kotoscope-export/README.md)） |
| macOS IME（InputMethodKit） | Implemented | かな漢字変換は [AzooKeyKanaKanjiConverter](https://github.com/azooKey/AzooKeyKanaKanjiConverter)（コミット固定）。KotoScope の候補は C ABI（`crates/kotoscope-ffi`）経由。ロジックは `swift test` でテストあり。**入力ソースとしての実機確認はまだ**（[platforms/macos](platforms/macos/README.md)） |
| Windows IME（TSF） | Implemented | **一般の文の漢字変換はできません**。変換できるのは KotoScope 辞書の語、ひらがな・カタカナ、英数だけです。汎用のかな漢字エンジンは未確定です（[ADR-0007](docs/adr/0007-kana-kanji-engine-selection.md)、Proposed）。**Windows の実機ではまだ一度も動かしていません**（[platforms/windows](platforms/windows/README.md)） |
| 設定アプリ（Tauri v2） | Implemented | CLI を `--json` で呼ぶ GUI。実際の CLI を使った画面操作の確認はまだ（[apps/desktop](apps/desktop/README.md)） |
| エディタ・シェル・AI エージェント CLI との連携（作業中のフォルダを `kotoscope context hint` で知らせる） | Implemented | [VS Code / Cursor](integrations/vscode/README.md)、[シェル](integrations/shell/README.md)、[AI エージェント CLI](integrations/agents/README.md) |
| 署名・公証・インストーラ | 未着手 | |
| 音声入力、AI による文章の操作 | Planned | |

- **Real-device Verified の機能はありません。** IME として実際のアプリで入力した記録はまだありません。
- CI（GitHub Actions）のワークフローはありますが、CI Verified に上げたかどうかは progress.md の記録に従います。

## 評価結果（KotoScope-Bench v0）

再現可能な評価セット KotoScope-Bench v0 での実測値です。全文、測定条件、限界は **[docs/benchmarks/results-v0.1.0.md](docs/benchmarks/results-v0.1.0.md)** にあります。

- 測定日 2026-12-03、KotoScope のコミット `6f0e0cc`、Apple M4 Max（macOS、aarch64）、release ビルド、Rust 1.93.1。
- 調整には dev split だけを使い、test split は設定を固定したあとに 1 回だけ評価しました。以下は特記のない限り **test split** の値です。
- 文単位の比較は、**同じ AzooKeyKanaKanjiConverter（`anco evaluate`、コミット `6da8174`、Zenzai なし）に、KotoScope の辞書を付けない場合と付けた場合**の比較です。他社の IME との比較ではありません。

| 評価 | 結果（test） |
|---|---|
| 読み生成（表記 → 読み、1,109 語） | Top-1 0.925、Top-3 0.947。組み込み辞書に無い語（915 語）の Top-1 0.915 |
| 用語抽出（コード → 用語、全体の再現率） | 0.358（dev 0.364） |
| プロジェクト用語の入力（読み → 表記、KotoScope の候補索引だけ、909 件） | Top-1: 職種辞書のみ 0.092 → 同じプロジェクトの辞書 0.284（英字の語は 0.110 → 0.424）。索引の検索の p95 は 2.5 µs |
| 文単位の変換（anco、1,311 件） | Top-1: 辞書なし 0.489 → 同じプロジェクトの KotoScope 辞書 0.529（差 +0.040、95% CI [+0.018, +0.064]、McNemar p = 0.0008）。Top-5: 0.606 → 0.676 |
| 一般文の回帰（anco、181 文 × 6 辞書 = 1,086 件） | Top-1: 0.580 → 0.579（悪化 1 件、改善 0 件、p = 1.0） |

改善が大きいのは英字の固有名・識別子が入る文です（ja_en_mixed 0.473 → 0.640、code_mixed 0.020 → 0.180）。一方で、**悪くなる条件もあります**。

- **engineer の項目では悪化します**（Top-1 0.791 → 0.696）。外来語の英字表記（「レンダリング」が「Rendering」になる）が残っているためで、未解決です（[known-issues.md](docs/development/known-issues.md)）。
- **別のプロジェクトの辞書を有効にすると悪化します**（Top-1 0.489 → 0.474、差 −0.015、p = 0.017）。作業中のプロジェクトに合わせて辞書を切り替えることが前提です。
- marketing / bizdev の文は合成テンプレートで、実文ではありません。gold の読み・用語は LLM の注釈や規則による抽出を含み、人による確認はまだです。
- 文単位の評価は anco だけで行いました。KotoScope の IME そのもの（実機の入力ソース）や、Mozc / MS-IME / ATOK などへの書き出し辞書での効果は測っていません。

## 使い方（CLI）

### ビルドとインストール

ソースからのビルドだけに対応しています。[rust-toolchain.toml](rust-toolchain.toml) で指定した Rust ツールチェーン（1.93.1）が必要です。

```sh
git clone https://github.com/ayutaz/kotoscope.git
cd kotoscope
cargo install --path crates/kotoscope-cli
```

### クイックスタート

```sh
kotoscope init                                         # データディレクトリ、config.toml、辞書 DB を作る
kotoscope scan ~/src/my-project --dry-run              # 何も保存せずに、抽出される用語を見る
kotoscope scan ~/src/my-project --activate             # 走査して辞書を作り、そのプロジェクトを有効にする
kotoscope dictionary export --format mozc -o my-project.txt   # 既存 IME のユーザー辞書として書き出す
kotoscope dictionary validate --format mozc my-project.txt    # 書き出したファイルを検査する
kotoscope lookup りあくと                               # 読みに対する候補を、いまの文脈の順位で見る
kotoscope context hint --path ~/src/my-project --app vscode   # 作業中のフォルダを知らせる（連携機能が使う）
kotoscope doctor                                       # 設定・データ・プライバシー設定を確認する
kotoscope purge --yes                                  # KotoScope のデータをすべて削除する（--dry-run で対象だけ表示）
```

- 書き出し形式（`--format`）: `mozc`、`google`、`microsoft-ime`、`macos`（plist）、`macos-text`、`atok`、`csv`、`json`、`jsonl`。形式ごとの仕様は [crates/kotoscope-export/README.md](crates/kotoscope-export/README.md)。
- 2 回目以降の `scan` は、変わったファイルだけを読み直します（`--full` で全部）。`--no-git` で Git の履歴を読みません。`--role engineer|marketing|bizdev` で職種を指定できます。
- そのほかのコマンド: `dictionary list|search|add|disable|enable|correct|reading|import`、`context list|activate|deactivate|status|remove`、`learning reset`、`benchmark run|score`。`kotoscope <command> --help` で確認できます。
- 共通オプション: `--json`（機械可読な出力と構造化エラー）、`--data-dir`（または環境変数 `KOTOSCOPE_HOME`）、`-v` / `-q`。

### IME と設定アプリ

- macOS IME: [platforms/macos/README.md](platforms/macos/README.md)（Swift 6.1 以上、macOS 13 以降。ad-hoc 署名の開発ビルドのみ）
- Windows IME: [platforms/windows/README.md](platforms/windows/README.md)（Windows 11。スクリプトでの手動インストールのみ、未署名）
- 設定アプリ: [apps/desktop/README.md](apps/desktop/README.md)

## プライバシーとセキュリティ

- **通常の入力では通信しません。** 変換のために外部へデータを送ることも、外部の LLM API を呼ぶこともありません（[ADR-0004](docs/adr/0004-no-network-on-typing-path.md)）。
- **テレメトリーはありません。** 機能自体が無く、設定の `telemetry` は `false` 以外を受け付けません。
- **入力ログを保存しません。** Windows IME のサーバのログにも、キーや入力した文字列は書きません。学習するのは確定した候補だけで、`kotoscope learning reset` で消せます。
- **パスワード欄では学習しません。** Windows は InputScope、macOS は secure input で機密の入力欄を判定し、パスワード欄ではキーを変換に渡しません。判定できないときも、文脈の取得と学習はしません。この判定はまだ実機で確認していません。
- **登録したソースだけを読みます。** 登録した root の外は読まず、symlink は既定で辿りません。`.env`、秘密鍵、認証情報のファイルは開く前に除外し、秘密情報らしい文字列は伏せてから扱い、辞書の語にしません。
- **`kotoscope purge --yes` で、辞書・学習・状態・設定をすべて削除します。**

脅威モデルと残っているリスクは [docs/architecture/threat-model.md](docs/architecture/threat-model.md)、脆弱性の報告方法は [SECURITY.md](SECURITY.md) にあります。

## 評価の再現

```sh
scripts/fetch-bench-sources.sh --split dev          # 固定コミットの評価用コード（約 0.5 GB）
benchmarks/azookey/build.sh                         # anco をビルドする（約 2 分）
benchmarks/azookey/run-kotoscope-bench.sh --split dev
```

読み生成・用語抽出・用語の入力だけなら `kotoscope benchmark run --split dev --sources datasets/cache/code` でも実行できます。test split は公開する結果のためだけに使ってください（[docs/benchmarks/protocol.md](docs/benchmarks/protocol.md)）。公開した結果の生データは [benchmarks/results/v0.1.0/](benchmarks/results/v0.1.0/) にあります。

## リポジトリの構成

| パス | 内容 |
|---|---|
| [crates/](crates/) | Rust のコア（走査、用語抽出、読み生成、辞書、順位付け、書き出し、入力の状態機械、エンジン、C ABI、評価、CLI） |
| [platforms/macos/](platforms/macos/README.md) | macOS IME（Swift、InputMethodKit、AzooKeyKanaKanjiConverter） |
| [platforms/windows/](platforms/windows/README.md) | Windows IME（Rust、TSF の TIP と per-user のサーバ。独立した Cargo ワークスペース） |
| [apps/desktop/](apps/desktop/README.md) | 設定アプリ（Tauri v2） |
| [integrations/](integrations/) | VS Code / Cursor 拡張、シェル、AI エージェント CLI との連携 |
| [datasets/](datasets/) | KotoScope-Bench の評価データ |
| [benchmarks/](benchmarks/) | 評価ハーネス（azooKey anco）と公開した結果 |
| [python/](python/) | 研究・データセット作成・検査用の Python ツール |
| [docs/](docs/) | 設計、ADR、脅威モデル、評価の手順、進捗、調査 |

## ドキュメント

- [アーキテクチャ概要](docs/architecture/overview.md) / [脅威モデル](docs/architecture/threat-model.md)
- [ロードマップ](docs/development/roadmap.md) / [進捗](docs/development/progress.md) / [既知の問題](docs/development/known-issues.md)
- [設計判断の記録（ADR）](docs/adr/README.md)
- [評価の手順](docs/benchmarks/protocol.md) / [v0.1.0 の評価結果](docs/benchmarks/results-v0.1.0.md)
- [貢献の手引き](CONTRIBUTING.md) / [セキュリティポリシー](SECURITY.md) / [行動規範](CODE_OF_CONDUCT.md)
- AI コーディングエージェント向け: [AGENTS.md](AGENTS.md)

## ライセンス

次のいずれかを選んで利用できます（[ADR-0006](docs/adr/0006-license-mit-or-apache.md)）。

- Apache License, Version 2.0（[LICENSE-APACHE](LICENSE-APACHE)）
- MIT License（[LICENSE-MIT](LICENSE-MIT)）

同梱している第三者のデータとソフトウェア（CMUdict、Mozc の辞書から作った片仮名語の一覧、評価データ、macOS IME に組み込む AzooKeyKanaKanjiConverter など）のライセンスは [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) にあります。

特に明示しない限り、本プロジェクトに取り込まれることを意図して提出された貢献（Apache-2.0 の定義による）は、追加の条件なしに上記のデュアルライセンスで提供されるものとします。
