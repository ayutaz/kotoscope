# テスト戦略

- 最終更新: 2026-12-03
- 開発は TDD で進める（失敗するテストを先に書く → 通る最小の実装 → リファクタリング）。手順は [CONTRIBUTING.md](../../CONTRIBUTING.md) と [AGENTS.md](../../AGENTS.md)。
- 機能ごとの検証状態は [progress.md](progress.md)、未解決の問題は [known-issues.md](known-issues.md)、CI の構成の詳細は [ci.md](ci.md) を見る。この文書は「どんなテストがあり、どこで走るか」をまとめる。

## 件数の数え方（読む前に）

下の表の件数は、**テストを実行して数えた結果ではない**。コミット `3a69f43`（2026-12-03）の内容を `git grep` で静的に数えた、テスト関数の定義の数である。

| 対象 | 数えたもの |
|---|---|
| Rust | `#[test]`（`#[tokio::test]` を含む）の行。`proptest!` の中の関数も `#[test]` を付けるので含まれる。1 つの proptest 関数は実行時に多数の入力を試すが、1 件と数える |
| Swift | `@Test` または `func test` の行 |
| TypeScript（vitest / node:test） | 行頭の `it(` / `test(` |
| Python | `def test_` の行 |

実行したときの passed/failed の件数は、ローカルでは progress.md、CI ではワークフローの実行ログが正とする。

## テストの種類と現状

### Rust ワークスペース（`crates/*`）

| 種類 | 目的 | 置き場所・ツール | 現状（コミット 3a69f43） |
|---|---|---|---|
| Unit | 関数・型の振る舞い | 各 crate の `src/**` の `#[cfg(test)]` | 全 crate にある。crate ごとの数は下の表 |
| Integration | 公開 API を組み合わせた振る舞い | 各 crate の `tests/*.rs`（共通部品は `tests/common/`） | bench・cli・context・dictionary・engine・export・ffi・ime・indexer・pipeline・profiles・ranking・reading・security にある |
| Property | 不変条件（往復変換、冪等性、panic しない、順序の一貫性） | `proptest`。失敗した入力は `*.proptest-regressions` に残す | `proptest!` のブロックが 14 個（bench・context・core・dictionary・export・ime・profiles・protocol・ranking・reading・security）。回帰ファイルは dictionary・ime・ranking・security にある |
| Golden | 固定の入力から得る用語・読み・書き出しの期待値 | context：`tests/golden.rs` と `tests/fixtures/`（架空のプロジェクト）。export：`tests/golden.rs`。reading：`tests/spec_examples.rs`、`tests/dev_set.rs` | context の golden は、上位の用語・種類・ノイズが無いこと・入力順に依存しないことを確かめる |
| Snapshot | 書き出し形式の固定 | `insta`。export の `tests/snapshots/*.snap` | export のみ。10 形式（Mozc、Google、Microsoft IME、macOS plist / テキスト、ATOK、CSV、JSON、JSONL、Mozc の既定オプション） |
| E2E（CLI） | `kotoscope` バイナリを起動し、終了コード・標準出力・`--json` を確かめる | `crates/kotoscope-cli/tests/cli.rs`、`tests/benchmark.rs`（`assert_cmd`・`predicates`・`tempfile`） | 18 件（src 8、tests 10）。`benchmark run` の E2E を含む |
| E2E（評価） | データセットの読み込み → 評価 → レポートを通す | `crates/kotoscope-bench/tests/end_to_end.rs` | リークのあるデータセットを読み込み後に検出することを含む |
| C ABI | FFI 境界の所有権の受け渡し、panic を外に出さないこと | `crates/kotoscope-ffi/tests/c_abi.rs` | 13 件（src 4、tests 9） |
| Security | 秘密ファイル・秘密トークンを読まない／用語にしない、root 外に出ない、symlink を辿らない、上限を守る、外部通信をしない | security の単体テストと `tests/redact_props.rs`、indexer の `tests/scan.rs`（悪意ある構成の fixture）、engine の `tests/privacy.rs`（依存にネットワーク crate が無いこと、ソースにソケットやプロセス起動の API が無いこと） | 実装済み。ただし「通常の CLI 操作で外部通信が起きない」ことを実行時に確かめるテストは無く、engine の静的な検査だけ |
| Performance | 性能の大きな退行の検出 | `criterion` の `benches/`：context（extract）、dictionary（store）、ime（handle）、indexer（scan）、ranking（lookup）、reading（generate）。dictionary には `tests/perf.rs` もある | 計測の仕組みはある。p95 < 1ms などの公表値は、固定ハードウェアでの記録がまだ無い |
| Fuzz | 悪意ある入力で panic・無限ループ・過大なメモリ確保が起きないこと | `fuzz/`（`cargo-fuzz`、ワークスペースの外） | 5 ターゲット：`is_secret_path`、`looks_like_secret`、`normalize_reading`、`normalize_surface`、`redact_secrets`。DOCX/PDF/zip、JSONL、辞書形式の取り込みのターゲットはまだ無い |

crate ごとのテスト関数の数（`src` 内 / `tests/` 内）：

| crate | src | tests | crate | src | tests |
|---|---|---|---|---|---|
| kotoscope-bench | 71 | 3 | kotoscope-ime | 33 | 42 |
| kotoscope-cli | 8 | 10 | kotoscope-indexer | 33 | 28 |
| kotoscope-context | 111 | 5 | kotoscope-pipeline | 4 | 3 |
| kotoscope-core | 29 | 0 | kotoscope-profiles | 24 | 4 |
| kotoscope-dictionary | 19 | 79 | kotoscope-protocol | 10 | 0 |
| kotoscope-engine | 11 | 40 | kotoscope-ranking | 0 | 30 |
| kotoscope-export | 17 | 60 | kotoscope-reading | 39 | 26 |
| kotoscope-ffi | 4 | 9 | kotoscope-security | 58 | 6 |

合計 816。

### プラットフォーム・アプリ・連携

| 対象 | 種類 | 置き場所・実行方法 | 現状（コミット 3a69f43） |
|---|---|---|---|
| macOS IME（Swift） | Unit（かな変換、キー対応、変換セッション、候補の統合、入力欄の機密度ガード、ワイヤプロトコル、azooKey エンジン） | `platforms/macos/Tests/`（`KotoScopeIMECoreTests`、`KotoScopeAzooKeyTests`）。`swift test` | 114 件。`FFICandidateProviderTests` は、環境変数 `KOTOSCOPE_FFI_LIB` に Rust の静的ライブラリを渡したときだけ FFI を組み込んで走る |
| Windows IME（TSF、`platforms/windows`） | Unit / Integration | 独立した Cargo ワークスペース。`cargo test --manifest-path platforms/windows/Cargo.toml --workspace` | 127 件（server 54、tip 49、win-ipc 24）。Windows の API を使う部分は `cfg(windows)` で囲まれ、`tests/pipe_roundtrip.rs`（名前付きパイプの往復）は Windows でだけビルドされる。macOS・Linux では、OS に依存しない部分だけが走る |
| Windows IME の登録 | 登録の往復 | `platforms/windows/scripts/ci-check.ps1 -RegisterCycle`（管理者権限で regsvr32 の登録 → レジストリの確認 → 解除） | CI の `windows-ime` ジョブで実行する |
| 設定アプリ（`apps/desktop`） | フロントエンドの Unit（vitest） | `apps/desktop/src/**/*.test.ts`。`npm test`（`vitest run`）、`npm run typecheck` | 62 件（10 ファイル：CSP、エラー表示、書き出し、層、検証、doctor、scan など） |
| 設定アプリの Rust 側（Tauri） | Unit | `apps/desktop/src-tauri`。`cargo test`（ルートのワークスペースとは別） | 55 件 |
| VS Code 拡張（`integrations/vscode`） | Unit（`node:test`） | `src/test/*.test.ts`。`npm run compile` のあと `npm test` | 40 件 |
| シェル連携（`integrations/shell`） | E2E（偽の `kotoscope` を置き、各シェルでフックを発火させてログを確かめる） | `bash integrations/shell/tests/run.sh`。fish・pwsh は入っていれば同じテストを回す | あり |
| AI エージェント連携（`integrations/agents`） | E2E（偽の `kotoscope` で引数を記録） | `sh integrations/agents/tests/run.sh` | あり。**CI では走っていない**（`ci.yml` にジョブが無い） |

### Python（`python/`）

研究・データセット構築・評価・CI 補助のツール。

| 範囲 | 置き場所 | 現状 |
|---|---|---|
| CI 補助（カバレッジ判定、ベンチ比較、版の検査、リンク検査、辞書 TSV の検証、GitHub Actions の出力） | `python/tests/test_*.py` | あり |
| データセット構築（取得、読み、形態素、分割、重複とリークの検査、テンプレート） | `python/tests/bench_data/` | あり |
| azooKey（anco）比較の結果処理 | `python/tests/anco/` | あり |
| anco 本体を使う結合テスト | `python/tests/anco/integration/` | 3 件。既定の `pytest` では収集しない。`pytest -m anco` で明示し、anco のビルド（`benchmarks/azookey/build.sh`）が要る。CI では走らない |

`def test_` は合計 285（anco の結合テスト 3 件を含む）。

```sh
cd python
uv run pytest          # 既定（anco の結合テストを除く）
uv run pytest -m anco  # anco の結合テストだけ
uv run ruff check .
uv run ruff format --check .
uv run mypy            # strict
```

### 評価データ（KotoScope-Bench）のリーク防止

評価の数値は、テストそのものではないが、テストと同じく「作り方で結果を偽らない」ための検査を自動で行っている。数値と手順は [results-v0.1.0.md](../benchmarks/results-v0.1.0.md)、評価の約束は [protocol.md](../benchmarks/protocol.md)、データの構成は [datasets/README.md](../../datasets/README.md) を見る。

- **dev/test の分離**：分割は project 単位（同じ project が両方の split に入らない）。調整は dev だけで行い、test は手動で、リリースの評価のときだけ走らせる。CI（`benchmark.yml`）は `--split dev` だけを走らせる。
- **リーク検査（Rust）**：`kotoscope-bench` の `leak.rs`。`check_split_leaks`（project の重複、id の重複、dev と同じ test ケース、manifest との不一致）と `check_dictionary_provenance`（辞書を作った project と評価する project の組み合わせが漏れていないか）。レポートは、リーク検査をしていない結果に警告を付ける。
- **リーク検査（Python）**：データセットを作るとき（`bench_data/split.py`、`checks.py`）に、正規化後の一致と文字 3-gram の近さで dev と test の重複を除く。`test_bd_dataset_files.py` が、出来上がったファイルに重複・リークが無いことを確かめる。
- **読み生成の dev セット**：`crates/kotoscope-reading/tests/dev_set.rs` が、dev セットの語が読みの辞書（lexicon）に入っていないことを確かめる。

## CI での実行場所

ワークフローの全体像は [ci.md](ci.md)。テストの観点で並べると次のとおり。

| テスト | ワークフロー / ジョブ | OS | きっかけ |
|---|---|---|---|
| `cargo fmt --check`、clippy（`-D warnings`）、`cargo doc`（`-D warnings`） | `ci.yml` / `rust-lint` | ubuntu-latest | push(main)、PR、手動 |
| Rust ワークスペースの全テスト（`cargo test --workspace --all-targets --all-features`）、doc テスト、release ビルド、CLI のスモークテスト | `ci.yml` / `rust` | ubuntu-latest、ubuntu-24.04-arm、windows-latest、macos-latest（Apple Silicon）、windows-11-arm（`continue-on-error`） | 同上 |
| Python（ruff check / format、mypy、pytest） | `ci.yml` / `python` | ubuntu-latest | 同上 |
| 辞書 TSV の検証、Markdown のリンク検査、`scripts/*.sh` の shellcheck | `ci.yml` / `data-and-docs` | ubuntu-latest | 同上 |
| Swift（`swift build`、`swift test`、FFI を組み込んだ `swift test`） | `ci.yml` / `macos-ime` | macos-latest | 同上 |
| Windows IME（clippy、`cargo test`、release ビルド、`ci-check.ps1 -RegisterCycle`） | `ci.yml` / `windows-ime` | windows-latest | 同上 |
| 設定アプリ（`npm run typecheck`、vitest、`npm run build`、Tauri 側の fmt / clippy / `cargo test`） | `ci.yml` / `desktop` | ubuntu-latest、macos-latest、windows-latest | 同上 |
| VS Code 拡張（compile、`npm test`） | `ci.yml` / `vscode` | ubuntu-latest | 同上 |
| シェル連携（shellcheck、`tests/run.sh`） | `ci.yml` / `shell-integration` | ubuntu-latest、macos-latest | 同上 |
| カバレッジ（`cargo llvm-cov`、pytest-cov、crate ごとの目標の判定） | `coverage.yml` | ubuntu-latest | push(main)、PR、手動 |
| criterion ベンチ、CLI の評価（dev split） | `benchmark.yml` | ubuntu-latest | 週 1、手動、PR（`benchmark` ラベルのときだけ） |
| fuzz（各ターゲット 60 秒） | `security.yml` / `fuzz-smoke` | ubuntu-latest | push(main)、PR、毎日、手動 |
| fuzz（各ターゲット既定 900 秒）、release ビルドでのテスト、依存を最新にしたテスト、AddressSanitizer | `nightly.yml` | ubuntu-latest | 毎日、手動 |

CI で走らないもの：`integrations/agents/tests/run.sh`、Python の anco 結合テスト（`-m anco`）、KotoScope-Bench の test split、実機での IME 操作（下の「実機テストと CI の区別」）。

注記：

- `nightly.yml` の `large-tests` は環境変数 `KOTOSCOPE_LARGE_TESTS=1` を付けて走るが、コミット 3a69f43 の時点で、この変数を見て有効になるテストはまだ無い。
- `cfg(windows)` の部分は、`rust`・`windows-ime`・`desktop` の Windows ランナーでだけビルドとテストが行われる。ローカルの macOS では確かめられない。

### 初回の実行結果（2026-12-03）

`ci.yml` の main での初回の実行（コミット `6f0e0cc`、<https://github.com/ayutaz/kotoscope/actions/runs/47085493900>）では、全体の判定（`CI OK`）が failure になった。次のジョブが失敗した。**CI Verified と言える状態ではない。** 失敗の原因と対処は [next-actions.md](next-actions.md) と [known-issues.md](known-issues.md) で扱う。

| 結果 | ジョブ |
|---|---|
| 成功 | Rust（ubuntu-latest、ubuntu-24.04-arm、macos-latest）、Python、macOS IME（Swift）、設定アプリ（ubuntu-latest、macos-latest）、VS Code 拡張、シェル連携（ubuntu-latest、macos-latest） |
| 失敗 | Rust lint（fmt / clippy / doc）、Rust（windows-latest、windows-11-arm）、辞書・文書・スクリプトの検査、Windows IME、設定アプリ（windows-latest） |

`security.yml` の同じコミットの実行（<https://github.com/ayutaz/kotoscope/actions/runs/47085494109>）では、`fuzz-smoke` は成功、`cargo-deny`・`cargo-audit`・秘密情報の検査は失敗している。この実行は、CodeQL（swift）が queued のまま、まだ終わっていない。

CI の失敗には、修正のコミット（`2e070b0`、`8f1aaba`）が入った。修正後の実行の結果は、この記録の時点ではまだ出ていない。

## カバレッジ

計測は `coverage.yml` で行う。判定の強さはリポジトリ変数 `KOTOSCOPE_COVERAGE_MODE` で決まり、未設定なら `warn`（目標未達でも失敗にしない）。

目標（行カバレッジ。`coverage.yml` と `kotoscope_tools.coverage_gate` の設定と同じ）：

| 対象 | 目標 |
|---|---|
| kotoscope-dictionary、kotoscope-security | 95% |
| kotoscope-core、kotoscope-reading | 90% |
| その他の crate | 80% |
| Python（`kotoscope_tools`） | 80% |

最初の記録（main、コミット `6f0e0cc`、<https://github.com/ayutaz/kotoscope/actions/runs/47085494144>、ubuntu-latest）：

- Rust 全体：行 93.70%（`cargo llvm-cov report --summary-only` の TOTAL）。
- Python 全体：87%（pytest-cov の TOTAL）。
- 目標を下回ったのは `kotoscope-cli` の 64.43%（目標 80%）だけ。ほかの crate はすべて目標以上（最小は `kotoscope-ffi` の 87.65%）。

測っていない範囲：`platforms/windows`（別ワークスペース、かつ Linux では `cfg(windows)` の部分がビルドされない）、`apps/desktop/src-tauri`、Swift、TypeScript（設定アプリ・VS Code 拡張）。

目標値は数字合わせのためのものではない。カバレッジを上げるためだけの、何も確かめないテストを書かない。

## ローカルでの一括実行

`scripts/check.sh` が、`ci.yml` の Rust・Python・データと文書の部分を 1 つの OS で順に実行する。1 つでも失敗すれば非 0 で終わる。

```sh
scripts/check.sh               # Rust と Python の全部
scripts/check.sh --rust-only   # fmt、clippy、test（all targets と doc）、cargo doc、release ビルドと CLI のスモークテスト
scripts/check.sh --python-only # uv sync、ruff check / format、mypy、pytest、辞書の検証、リンク検査、shellcheck
scripts/check.sh --no-release  # release ビルドとスモークテストを省く
scripts/check.sh --keep-going  # 失敗しても最後まで回し、失敗した手順をまとめて表示する
```

`check.sh` に入っていないもの（必要に応じて個別に実行する）：

```sh
(cd platforms/macos && swift test)                                  # macOS
cargo test --manifest-path platforms/windows/Cargo.toml --workspace # Windows 以外では cfg(windows) の部分は走らない
(cd apps/desktop && npm ci && npm run typecheck && npm test)
(cd apps/desktop/src-tauri && cargo test --locked)
(cd integrations/vscode && npm ci && npm run compile && npm test)
bash integrations/shell/tests/run.sh
sh integrations/agents/tests/run.sh
cargo +nightly fuzz run <target>                                    # fuzz/ の中で
cargo llvm-cov --workspace                                          # カバレッジ
cargo bench -p <crate>                                              # 性能（公表値は固定ハードウェアで scripts/bench-local.sh）
```

## 足りないもの

事実として、次はまだ無い。進め方の優先度は [next-actions.md](next-actions.md) で決める。

- DOCX/PDF/zip、JSONL、各辞書形式の取り込みの fuzz ターゲット。
- `integrations/agents` のテストを CI で走らせるジョブ。
- 「通常の CLI 操作で外部通信が起きない」ことを実行時に確かめるテスト（engine の静的な検査はある）。
- `kotoscope-cli` のカバレッジの目標達成（64.43% < 80%）。
- 性能の公表値（ranking の p95 < 1ms など）の、固定ハードウェアでの記録。
- ネイティブ IME の実機での確認（Real-device Verified の記録）。

## 禁止事項

- 固定値を返す実装でテストを通すこと。
- `#[ignore]`・`skip`・テストの削除・アサーションの緩和で、失敗を隠すこと（一時的に無効化するなら、理由と issue を書き、known-issues.md に載せる）。
- モックだけで確かめたものを「完成」「Tested」と扱うこと。外部境界（OS の API、既存 IME）をモックにした場合は、その旨を progress.md に書き、実機の確認は別に行う。
- エラーを握り潰してテストを通すこと（`unwrap_or_default` で失敗を隠す、`let _ =` で Result を捨てる、など）。
- ベンチマークの期待値や結果をハードコードすること。評価データを学習・辞書生成に使うこと（データリーク）。test split を見て調整すること。
- テストで外部ネットワークに接続すること。テストで利用者の実ファイル（ホームディレクトリなど）を読むこと（`tempfile` と fixture を使う）。
- CI の失敗を正常扱いすること（`continue-on-error` で隠す、再実行で偶然通ったものを確認済みとする）。`windows-11-arm` の `continue-on-error` は、ランナーのイメージが新しいための一時的な例外で、安定を確かめたら外す（[ci.md](ci.md)）。
- 実際の秘密情報を fixture に入れること。秘密トークンのテストには、形式だけを真似た偽の値を使う。

## 実機テストと CI の区別

| | CI（GitHub Actions） | 実機 |
|---|---|---|
| 確かめること | ビルド、自動テスト、lint、書式、カバレッジ、性能の大きな退行の目安、Windows の TIP の登録と解除 | ネイティブ IME が実際の OS・実アプリで動くこと（入力ソースの登録、候補ウィンドウ、パスワード欄）、既存 IME に書き出した辞書を取り込めること、署名・公証・インストーラの実インストール |
| 記録する状態 | CI Verified | Real-device Verified |
| 証拠 | ワークフロー実行の URL | OS とバージョン、アプリとバージョン、手順、結果（スクリーンショットや動画があれば添付） |

- CI のランナーで自動テストが通っても、IME が実アプリで動くことの証明にはならない。Real-device Verified は実機の記録があるときだけ付ける。GitHub-hosted runner で確かめられないことの一覧は [ci.md](ci.md) の「GitHub-hosted runner で検証できないこと」にある。
- 性能値は CI のランナーでは揺れるため、p95 などの公表値は実機（環境を記録）で測る。CI では大きな退行の検出にだけ使う。
