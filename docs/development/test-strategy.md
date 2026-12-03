# テスト戦略

- 最終更新: 2026-12-03
- 開発は TDD で進める（失敗するテストを先に書く → 通る最小の実装 → リファクタリング）。手順は [CONTRIBUTING.md](../../CONTRIBUTING.md) と [AGENTS.md](../../AGENTS.md)。
- 「予定」と書いた種別は、まだ仕組みが無い。導入したらこの文書と progress.md を更新する。

## テストの種別

| 種別 | 目的 | 置き場所 | 実行方法 | 現状 |
|---|---|---|---|---|
| Unit | 関数・型の振る舞い | 各 crate の `src/**` 内 `#[cfg(test)] mod tests` | `cargo test -p <crate>` | core 26 件、security 5 件 |
| Integration | crate の公開 API を組み合わせた振る舞い（走査 → 抽出 → 辞書など） | 各 crate の `tests/*.rs` | `cargo test -p <crate> --test <name>` | 予定 |
| E2E | `kotoscope` バイナリを実際に起動し、終了コード・標準出力・`--json` を確かめる | `crates/kotoscope-cli/tests/`（`assert_cmd`・`predicates`・`tempfile`） | `cargo test -p kotoscope-cli` | 予定 |
| Regression | 直した不具合の再発防止 | 不具合のあった crate のテストに置き、テスト名か注記に issue 番号を書く | `cargo test --workspace` | 予定 |
| Property | 不変条件（正規化の冪等性、往復変換、panic しないこと） | 各 crate の tests（`proptest`） | `cargo test` | core の `kana::tests` で使用中（ひらがな⇔カタカナ往復、読み正規化の冪等性、`normalize_surface` が panic しない）。他は予定 |
| Fuzz | 悪意ある入力（DOCX/PDF/zip、JSONL、各辞書形式の取り込み）で panic・無限ループ・過大なメモリ確保が起きないこと | `fuzz/`（`cargo-fuzz`） | `cargo +nightly fuzz run <target>` | 予定 |
| Snapshot | エクスポート形式・CLI 出力の固定 | テストの隣の `snapshots/`（`insta`） | `cargo test`、差分の確認は `cargo insta review` | 予定 |
| Golden | 固定のサンプルリポジトリ・文書から生成した用語と読みの期待値 | `tests/fixtures/`（入力）と `tests/golden/`（期待値） | `cargo test` | 予定 |
| Performance | ranking の候補取得 p95 < 1ms など | 各 crate の `benches/`（`criterion`） | `cargo bench -p <crate>` | 予定 |
| Security | 秘密ファイルを読まない、秘密トークンを用語にしない、symlink を辿らない、root 外に出ない、上限を守る、悪意ある `.gitignore`・Git 設定・文書内の指示に従わない、通常入力時に外部通信をしない | `crates/kotoscope-security` の単体テストと、indexer/cli の統合テスト。悪意ある fixture は `tests/fixtures/malicious/` | `cargo test --workspace` | 秘密ファイル・秘密トークン・ScanPolicy 既定値のみ |
| Platform Compatibility | Windows・macOS・Linux でのビルドとテスト、ネイティブ IME の実アプリでの動作 | CI のマトリクスと、実機の確認手順書（`docs/development/` に置く予定） | CI と実機の手順 | 予定 |

### Python（`python/`）

研究・データセット・評価ツール用。

```sh
cd python
uv run pytest          # テスト（python/tests/）
uv run ruff check .    # lint
uv run mypy            # 型検査（strict）
```

現状は 1 件（パッケージの読み込み確認）。

### 一括実行

```sh
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all -- --check
cd python && uv run pytest && uv run ruff check . && uv run mypy
scripts/check.sh   # 上記の一括実行（未作成。known-issues.md #4）
```

## カバレッジ目標

まだ計測していない。計測方法と目標は次のとおり。

- 計測: `cargo llvm-cov --workspace`（`rust-toolchain.toml` に `llvm-tools-preview` を入れてある。`cargo-llvm-cov` は別途インストール）、Python は `uv run pytest --cov`（`pytest-cov` は dev 依存に登録済み）。
- 目標（行カバレッジ）:
  - core・security・dictionary・ranking: 90% 以上
  - indexer・context・reading・export・profiles: 80% 以上
  - cli: E2E で全サブコマンドと主なエラー経路を通す
- 目標値は数字合わせのためのものではない。カバレッジを上げるためだけの、何も確かめないテストを書かない。

## 禁止事項

- 固定値を返す実装でテストを通すこと。
- `#[ignore]`・`skip`・テストの削除・アサーションの緩和で、失敗を隠すこと（一時的に無効化するなら、理由と issue を書き、known-issues.md に載せる）。
- モックだけで確かめたものを「完成」「Tested」と扱うこと。外部境界（OS の API、既存 IME）をモックにした場合は、その旨を progress.md に書き、実機の確認は別に行う。
- エラーを握り潰してテストを通すこと（`unwrap_or_default` で失敗を隠す、`let _ =` で Result を捨てる、など）。
- ベンチマークの期待値や結果をハードコードすること。評価データを学習・辞書生成に使うこと（データリーク）。
- テストで外部ネットワークに接続すること。テストで利用者の実ファイル（ホームディレクトリなど）を読むこと（`tempfile` と fixture を使う）。
- CI の失敗を正常扱いすること（`continue-on-error` で隠す、再実行で偶然通ったものを確認済みとする）。
- 実際の秘密情報を fixture に入れること。秘密トークンのテストには、形式だけを真似た偽の値を使う。

## 実機テストと CI の区別

| | CI（GitHub Actions） | 実機 |
|---|---|---|
| 確かめること | ビルド、自動テスト、lint、書式、性能の退行の目安 | ネイティブ IME が実際の OS・実アプリで動くこと、既存 IME に書き出した辞書を取り込めること、機密入力欄の検出 |
| 記録する状態 | CI Verified | Real-device Verified |
| 証拠 | ワークフロー実行の URL | OS とバージョン、アプリとバージョン、手順、結果（スクリーンショットや動画があれば添付） |

- CI のランナーで自動テストが通っても、IME が実アプリで動くことの証明にはならない。Real-device Verified は実機の記録があるときだけ付ける。
- 性能値は CI のランナーでは揺れるため、p95 などの公表値は実機（環境を記録）で測る。CI では大きな退行の検出にだけ使う。
