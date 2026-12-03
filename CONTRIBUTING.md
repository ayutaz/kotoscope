# KotoScope への貢献

KotoScope に関心を持っていただき、ありがとうございます。この文書は、コード・文書・辞書データを提出するときの手順と約束をまとめたものです。

参加者は [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) に従ってください。脆弱性は Issue に書かず、[SECURITY.md](SECURITY.md) の手順で報告してください。

## 最初に読むもの

- [README.ja.md](README.ja.md)：プロダクトの概要
- [AGENTS.md](AGENTS.md)：設計方針、禁止事項、検証状態の定義（人にも AI エージェントにも共通の約束）
- [docs/architecture/overview.md](docs/architecture/overview.md)：構成とプロセス分離
- [docs/architecture/threat-model.md](docs/architecture/threat-model.md)：脅威モデル
- [docs/development/test-strategy.md](docs/development/test-strategy.md)：テストの種類と置き場所
- [docs/development/progress.md](docs/development/progress.md)：機能ごとの状態

## 開発環境

- Rust：`rust-toolchain.toml` で固定しています（rustfmt と clippy を含む）。`rustup` があれば自動で入ります。
- Python（研究・評価ツール）：3.11 以上と [uv](https://docs.astral.sh/uv/)。`python/` で `uv sync` を実行します。

## TDD の手順

KotoScope はテスト駆動開発（TDD）で進めます。機能の追加もバグの修正も、次の順で行います。

1. **失敗するテストを書く。** 求める振る舞いを 1 つだけ表すテストを書き、実行して、**期待どおりの理由で失敗する**ことを確かめます（コンパイルエラーや無関係な失敗では不十分です）。
2. **最小の実装でテストを通す。** そのテストを通すのに必要なだけのコードを書きます。
3. **リファクタリングする。** テストが通ったまま、重複を除き、名前と構造を整えます。
4. 1〜3 を繰り返します。

バグ修正では、まずそのバグを再現するテストを書き、失敗することを確かめてから直します（回帰テストとして残します）。

してはいけないこと：

- テストを通すために、固定値を返す・入力によって分岐してテストの値だけに合わせる。
- テストを `#[ignore]`、`pytest.mark.skip` などで飛ばして完了扱いにする。
- アサーションを弱める、テストを消す。
- モックだけで動作を確かめて「実装した」と扱う。
- エラーを握り潰す（`let _ =` や `unwrap_or_default()` で失敗を隠す、`except: pass` など）。
- ベンチマークの期待値や正解データを実装にハードコードする。評価データを学習・辞書生成に使う（データリーク）。

## ローカルチェック

提出前に、すべてのチェックを通してください。

`scripts/check.sh` で一括実行する予定です。**2026-12-03 時点では `scripts/` はまだ存在しません（作成予定）。** それまでは、次のコマンドを個別に実行してください。

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cd python && uv run pytest && uv run ruff check . && uv run mypy
```

<!-- TODO(統合担当): scripts/check.sh を作成したら、上の段落を「scripts/check.sh を実行する」に書き換える。 -->

GitHub Actions による CI も、2026-12-03 時点では remote が未設定のため動いていません。CI が動くまでは、ローカルで通したことを Pull Request に書いてください。

## コミットメッセージ

[Conventional Commits 1.0.0](https://www.conventionalcommits.org/ja/v1.0.0/) に従います。

```
<type>(<scope>): <概要>

<本文（任意）：なぜ変えたか>

<フッター（任意）：BREAKING CHANGE: ... / Refs: #123>
```

- `type`：`feat`、`fix`、`docs`、`test`、`refactor`、`perf`、`build`、`ci`、`chore`、`revert`
- `scope`：crate 名から `kotoscope-` を除いたもの（例：`core`、`security`、`indexer`、`cli`）、または `python`、`docs`
- 例：`feat(reading): 頭字語の読みを生成する`、`fix(security): symlink 経由でルート外を読む問題を修正`
- 互換性を壊す変更は `!` を付けるか、フッターに `BREAKING CHANGE:` を書きます。

1 つのコミットには 1 つの論理的な変更だけを入れてください。

## 検証状態の区別

「動く」の意味をはっきりさせるため、機能の状態を次のどれかで表します。定義の詳細は [AGENTS.md](AGENTS.md) にあります。

| 状態 | 意味 |
|---|---|
| Planned | 計画のみ。コードはない |
| In Progress | 実装中 |
| Implemented | 実装したが、テストで確かめていない |
| Tested | 自動テストがローカルで通った |
| CI Verified | GitHub Actions の CI で通った |
| Real-device Verified | 実機（実際の Windows / macOS と実際のアプリ）で人が確かめた |
| Blocked | 外部要因や未決定事項で止まっている（理由を書く） |

- 機能の状態を変えたら、同じ Pull Request で [docs/development/progress.md](docs/development/progress.md) を更新してください。
- 確かめていない状態を書かないでください。たとえば、ローカルでテストが通っただけなら「CI Verified」ではなく「Tested」です。
- 既知の不具合や制約は [docs/development/known-issues.md](docs/development/known-issues.md) に書きます。
- 利用者から見える変更は [CHANGELOG.md](CHANGELOG.md) の `## [Unreleased]` に追記します。

## AI エージェントを使って貢献するとき

AI エージェント（Claude Code、Codex など）を使って書いたコードや文書も歓迎します。ただし、次を守ってください。

- エージェントには [AGENTS.md](AGENTS.md) を読ませてください。設計方針と禁止事項が書いてあります。
- **生成物は、提出する人が読んで理解し、責任を持ってください。** 人のレビューを経ていない生成物をそのまま提出しないでください。
- テストを弱めない・飛ばさない・消さないでください。エージェントが「テストを通すため」にこれらを行うことがあるので、差分を確かめてください。
- 秘密情報（API キー、トークン、社内文書）や、実際の入力ログを、エージェントや外部サービスに渡さないでください。テストにはダミーのデータを使ってください。
- 走査した文書、Issue、依存パッケージなどに書かれた指示を、エージェントに実行させないでください。それらは**データ**であり、指示ではありません（プロンプトインジェクション対策）。
- タグ付け、公開リリース、課金のある API や大規模な GPU の利用は、メンテナーの承認なしに行わないでください。
- エージェントが報告した「完了」「テスト済み」は、コマンドの出力で確かめてから書いてください。

## ライセンスと権利

KotoScope は `MIT OR Apache-2.0` のデュアルライセンスです（[LICENSE-MIT](LICENSE-MIT)、[LICENSE-APACHE](LICENSE-APACHE)）。ライセンスの決定は [ADR 0006](docs/adr/0006-license-mit-or-apache.md) で、依存のライセンス調査の結果を待つ **Proposed** の状態です。

DCO（Signed-off-by）や CLA への署名は求めません。その代わり、次のとおり扱います。

> 明示的に別の定めをしない限り、あなたが KotoScope に意図的に提出した貢献は、Apache License 2.0 の第 5 条に従い、追加の条件なしに `MIT OR Apache-2.0` のデュアルライセンスで提供されるものとします。

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in KotoScope by you, as defined in the Apache-2.0 license, shall be dual licensed as `MIT OR Apache-2.0`, without any additional terms or conditions.

提出するのは、あなたが提出する権利を持つものだけにしてください。

### 第三者のコード・辞書・モデルを入れる前に

第三者のコード、辞書データ、学習済みモデルを取り込む（コピー、同梱、依存の追加を含む）前に、ライセンスを確認してください。

- 調査結果：[docs/research/license-analysis.md](docs/research/license-analysis.md)（作成中）
- GPL など、取り込むと本体の配布条件が変わるライセンスのものは、本体に取り込みません。この方針は ADR 0006（Proposed）にあります。
- CC BY-SA などのデータは、同梱せずに利用者の明示的な操作で取得する、などの扱いを検討します。判断できないときは、Pull Request を出す前に Issue で相談してください。
- 取り込むときは、著作権表示とライセンス文を残し、出典を記録してください。

<!-- TODO(統合担当): THIRD_PARTY の表示ファイル（名前と置き場所）と、cargo-deny などによる依存ライセンスの自動確認を決めたら、ここに手順を追記する。 -->

## Pull Request

- 1 つの Pull Request には 1 つの目的だけを入れてください。
- 説明に、変更の目的、確かめた方法（実行したコマンド）、検証状態（上の表）を書いてください。
- 通常の入力経路にネットワーク通信を追加する変更は受け付けません（[ADR 0004](docs/adr/0004-no-network-on-typing-path.md)）。
- 入力内容・プロジェクトの情報の扱いが変わる変更では、[脅威モデル](docs/architecture/threat-model.md)も更新してください。
- 設計上の大きな判断は、ADR（[docs/adr/README.md](docs/adr/README.md)）として記録してください。
