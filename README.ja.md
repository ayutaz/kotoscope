# KotoScope

**仕事を理解する、日本語入力システム。** — Your context. Your words.

エンジニア、マーケター、ビジネス職のための、ローカルファーストで文脈を理解する日本語 IME（Windows / macOS）。

[English README](README.md)

> **状態: 開発初期（プレアルファ）。** まだ何もリリースしていません。以下の機能の多くは **Planned（予定）** か **In Progress（作業中）** です。機能ごとの状態は [docs/development/progress.md](docs/development/progress.md) を見てください。

## 何のためのものか

汎用の日本語 IME は、あなたの仕事で使う言葉を知りません。プロジェクト名、ライブラリや API の名前、社内の製品名、略語、そしてチームでの読み方です。KotoScope は次のことを目指します。

1. **利用者が明示的に登録した** Git リポジトリやローカル文書から、専門用語と読みを抽出する。
2. プロジェクト・職種（エンジニア / マーケティング / 事業開発）・アプリごとの辞書を作る。
3. いまの文脈（どのプロジェクトか、どのアプリか）に合わせて変換候補の順位を決める。

目標は、これによって既存の IME より専門用語を正確に、少ない操作で入力できることを、**再現可能な評価**（KotoScope-Bench）で示すことです。評価結果は**測定してから掲載**します。現時点で結果はありません。

## 進め方

- **まずエクスポート。** 独自 IME の完成前に、生成した辞書を既存 IME（Mozc / Google 日本語入力、Microsoft IME、macOS のユーザ辞書、ATOK、ほかに CSV/JSON/JSONL）へ書き出して使えるようにします。（Planned）
- **ネイティブ IME は後で。** Windows (TSF) と macOS (InputMethodKit) の IME を予定しています。かな漢字変換エンジンは既存の OSS を再利用する予定で、**どれを使うかは調査中**です。（Planned）

## 機能の状態（概要）

| 領域 | 状態 |
|---|---|
| 共通型・構造化エラー・かな正規化（`kotoscope-core`） | Tested（ローカル） |
| 秘密ファイル/秘密トークン判定・走査の上限（`kotoscope-security` の基本部分） | Tested（ローカル） |
| 走査、用語抽出、読み生成、辞書ストア、ランキング、プロファイル、エクスポート、ベンチマーク、CLI | In Progress（骨組み） |
| ネイティブ IME（Windows TSF / macOS InputMethodKit）、FFI、設定 GUI、VS Code / シェル連携 | Planned |
| 音声入力、AI 文章アクション | Planned（後のフェーズ） |

CI は未設定のため CI Verified の機能はまだありません。実機での確認（Real-device Verified）もまだです。詳細は [progress.md](docs/development/progress.md)。

## インストール

ソースからのビルドだけに対応しています。`rust-toolchain.toml` で指定した Rust ツールチェーンが必要です。

```sh
git clone <repository-url> kotoscope
cd kotoscope
cargo install --path crates/kotoscope-cli
```

ビルド済みのバイナリやパッケージはありません。

## CLI の使い方

> 現時点の `kotoscope` はバージョンを表示するだけです。以下は**予定している**コマンドで、まだ実装されていません。

```sh
kotoscope init                                   # ローカルの設定・データ用ディレクトリを作る
kotoscope scan ~/src/my-project                  # リポジトリを登録して走査する（ローカルのみ）
kotoscope scan ~/src/my-project --dry-run        # 読む予定のファイルを、読まずに表示する
kotoscope dictionary list
kotoscope dictionary search "けーぶいえす"
kotoscope dictionary export --format mozc -o my-project.txt
kotoscope dictionary import corrections.jsonl
kotoscope context list
kotoscope context activate my-project
kotoscope context status --json
kotoscope benchmark run
kotoscope doctor
```

予定している共通オプション: `--json`（機械可読な出力と構造化エラー）、`--dry-run`、`--verbose`。エラーは決まった終了コードに対応します（例: `2` 入力不正、`3` 見つからない、`4` セキュリティポリシーで拒否）。

## プライバシー

以下は設計方針です。現時点で実装・テスト済みなのは一部（秘密ファイル・秘密トークンの判定、走査の上限）だけで、残りは Planned です。詳しくは [progress.md](docs/development/progress.md)。

- **通常の入力経路では通信しません。** 普段の変換で外部にデータを送ることも、外部の LLM API を呼ぶこともありません。
- **テレメトリーは既定でオフです。**
- **入力ログは既定で保存しません。**
- **登録したソースだけを走査します。** 登録した root の外は読みません。symlink は既定で辿りません。`.env`、秘密鍵、認証情報のファイルは読み飛ばします。秘密情報らしい文字列は辞書語にしません。
- **機密の入力欄では安全側に動きます。** パスワード欄などの機密欄、および機密かどうか判定できないときは、文脈を読まず、学習もしません。
- 学習はプロジェクトごとに分けます。

脅威モデルと残っているリスクは [docs/architecture/threat-model.md](docs/architecture/threat-model.md) にあります。

## ドキュメント

- [アーキテクチャ概要](docs/architecture/overview.md)
- [脅威モデル](docs/architecture/threat-model.md)
- [ロードマップ](docs/development/roadmap.md) / [進捗](docs/development/progress.md) / [既知の問題](docs/development/known-issues.md)
- [設計判断の記録（ADR）](docs/adr/README.md)
- [貢献の手引き](CONTRIBUTING.md) / [セキュリティポリシー](SECURITY.md) / [行動規範](CODE_OF_CONDUCT.md)
- AI コーディングエージェント向け: [AGENTS.md](AGENTS.md)

## ライセンス

次のいずれかを選んで利用できます。

- Apache License, Version 2.0（[LICENSE-APACHE](LICENSE-APACHE)）
- MIT License（[LICENSE-MIT](LICENSE-MIT)）

ライセンスの判断は [ADR 0006](docs/adr/0006-license-mit-or-apache.md) に記録しています（状態: Proposed。依存するコード・辞書・モデルのライセンス調査の結果を待っています）。

特に明示しない限り、本プロジェクトに取り込まれることを意図して提出された貢献（Apache-2.0 の定義による）は、追加の条件なしに上記のデュアルライセンスで提供されるものとします。
