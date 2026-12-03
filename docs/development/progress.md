# 進捗（機能ごとの検証状態）

- 最終更新: 2026-12-03
- この表は「何が、どこまで確かめられているか」を示す。誇張しない。証拠（テストの件数と日付・CI の実行 URL・実機の記録）が無い状態には上げない。
- 更新ルールは [AGENTS.md](../../AGENTS.md) の「ドキュメント更新のルール」に従う。状態を上げるときは「根拠」列に証拠を書く。
- 既知の不具合・制約は [known-issues.md](known-issues.md)、評価の数値は [results-v0.1.0.md](../benchmarks/results-v0.1.0.md) にある。

## 状態の定義

| 状態 | 意味 | 上げるための証拠 |
|---|---|---|
| Planned | 設計・計画のみ。コードが無い | 計画が roadmap.md か ADR にある |
| In Progress | コードの作成中。骨組みだけの場合を含む | ブランチまたは main にコードがある |
| Implemented | 機能のコードが揃った。自動テストは不十分 | 機能の公開 API が実装済み（固定値返し・`todo!()` 無し） |
| Tested | ローカルで自動テストが通る | `cargo test` / `uv run pytest` の結果（件数・日付）を記録 |
| CI Verified | GitHub Actions で同じテストが通る | ワークフローの実行 URL |
| Real-device Verified | 実機の OS・実アプリで手動または自動で確認した | OS とバージョン、アプリ、手順、結果の記録 |
| Blocked | 外部要因で進められない | 阻害要因と解除条件を known-issues.md に書く |

状態は左から右へ順に上がる（Blocked を除く）。下位の証拠が崩れたら（テストが落ちた等）その時点で状態を下げる。

この文書での CI Verified の扱い:

- CI Verified は、**その項目のテストを実行したジョブが成功した**ときだけ付ける。同じ実行の別のジョブが失敗していても、そのジョブの結果は使う。ただし OS ごとに結果が違うときは、通った OS を括弧で書く（例：「CI Verified（Linux・macOS）」）。
- 現時点の CI の証拠は、main に初めて push したコミット `6f0e0cc` の実行だけである（下の「CI の状況」）。それ以降のコミットの実行は進行中か取り消しで、結果はまだ無い。

## ローカルのテスト結果（2026-12-03）

環境: macOS 26.2（Apple Silicon）、Rust 1.93.1、Swift 6.2、Node（`apps/desktop`・`integrations/vscode` の lock に従う）、uv。

### Rust ワークスペース（ルート）

`CARGO_TARGET_DIR=target/agent-docs cargo test --workspace --no-fail-fast` を、コミット `3a69f43` と `599951a` のツリーでそれぞれ実行し、どちらも同じ件数で全件成功した。

合計 **818 件成功、0 件失敗、0 件 ignored**（テストのバイナリ 57 個 + doctest 15 個 = 72 個の実行結果）。

| crate | テスト | doctest | テストのバイナリ数 |
|---|---|---|---|
| kotoscope-bench | 74 | 0 | 2 |
| kotoscope-cli | 18 | 0 | 3 |
| kotoscope-context | 114 | 3 | 2 |
| kotoscope-core | 29 | 0 | 1 |
| kotoscope-dictionary | 98 | 0 | 13 |
| kotoscope-engine | 51 | 1 | 4 |
| kotoscope-export | 77 | 1 | 6 |
| kotoscope-ffi | 13 | 0 | 2 |
| kotoscope-ime | 75 | 1 | 4 |
| kotoscope-indexer | 61 | 0 | 4 |
| kotoscope-pipeline | 7 | 0 | 2 |
| kotoscope-profiles | 28 | 0 | 2 |
| kotoscope-protocol | 10 | 0 | 1 |
| kotoscope-ranking | 30 | 0 | 3 |
| kotoscope-reading | 65 | 0 | 6 |
| kotoscope-security | 62 | 0 | 2 |
| **合計** | **812** | **6** | **57** |

同じ日に、ルートで次も実行した。

| チェック | 結果 |
|---|---|
| `cargo fmt --all -- --check` | 成功 |
| `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings` | 成功（警告 0） |
| `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --all-features --locked` | `599951a` で**失敗**（`crates/kotoscope-cli/src/cli.rs` の doc コメントの `<engine>` が閉じていない HTML タグと解釈された）。`8f1aaba` で修正のコミットがあるが、ローカルでの再実行はしていない |
| `scripts/validate-dictionaries.sh` | `3a69f43` のツリーで 4 ファイル・5,022 件、エラー 0 |

### Windows ワークスペース（`platforms/windows`、macOS 上で実行）

`cargo test --manifest-path platforms/windows/Cargo.toml --workspace --no-fail-fast`（`599951a`）: 合計 **122 件成功、0 件失敗**。

| crate | 件数 | 注記 |
|---|---|---|
| kotoscope-server | 49 | `tests/pipe_roundtrip.rs` は Windows 専用のため macOS では 0 件 |
| kotoscope-tip | 49 | macOS で動くのは純 Rust の部分だけ（TSF・COM の呼び出しは Windows 専用） |
| kotoscope-win-ipc | 24 | 同上（Win32 のパイプは Windows 専用） |

### macOS IME（`platforms/macos`）

| コマンド | 結果 |
|---|---|
| `swift test`（Rust エンジンをリンクしない） | 12 スイート・112 件成功 |
| `ARCHS=arm64 scripts/build-ffi.sh` のあと `KOTOSCOPE_FFI_LIB=<出力した .a> swift test` | 13 スイート・114 件成功（`FFICandidateProvider (linked libkotoscope_ffi)` を含む） |
| `KOTOSCOPE_FFI_LIB=<同上> scripts/build-app.sh`（最後に `--self-test`） | 成功。self-test の出力: `kanji → 感じ / 漢字 / 幹事 / カンジ / 完治`、KotoScope 辞書は「接続済み（kotoscope-engine/0.1.0 … / kotoscope-ffi 0.1.0 (protocol 1)）」 |

いずれも `3a69f43` のツリー（`599951a` までに Swift のコードの変更は無い）。self-test は IMKServer を起動せず、入力ソースにも登録しない。**実機の入力ではない。**

### 設定アプリ（`apps/desktop`）

| コマンド | 結果 |
|---|---|
| `npm test`（vitest） | 10 ファイル・62 件成功（`3a69f43`） |
| `npm run typecheck` | 成功（`3a69f43`） |
| `cd src-tauri && cargo test` | 55 件成功（`599951a`） |

### Python（`python/`）

`uv run pytest`: **340 件成功**（`3a69f43` と `599951a` の両方）。

### 連携（`integrations/`）

| コマンド | 結果 |
|---|---|
| `cd integrations/vscode && npm test` | 40 件成功 |
| `bash integrations/shell/tests/run.sh` | 45 件成功、0 件失敗（開発機に `pwsh` が無いため PowerShell のフックは実行されない） |
| `sh integrations/agents/tests/run.sh` | 26 件成功、0 件失敗 |

いずれも `3a69f43` のツリー（`599951a` までに `integrations/` の変更は無い）。

## CI の状況（2026-12-03）

リポジトリは `ayutaz/kotoscope`（public）。main への push で CI・Coverage・Security・Scorecard が動く。Benchmark・Nightly・Release のワークフローは main ではまだ一度も実行されていない。

### `6f0e0cc` の実行（結果が出ている唯一のコミット）

- CI: <https://github.com/ayutaz/kotoscope/actions/runs/47085493900>（全体は failure）
- Coverage: <https://github.com/ayutaz/kotoscope/actions/runs/47085494144>（success）
- Security: <https://github.com/ayutaz/kotoscope/actions/runs/47085494109>（失敗あり。CodeQL (swift) は記録時点で queued）
- Scorecard: <https://github.com/ayutaz/kotoscope/actions/runs/47085493949>（success）

| ジョブ | 結果 | 内容・失敗の原因 |
|---|---|---|
| [Rust (ubuntu-latest)](https://github.com/ayutaz/kotoscope/actions/runs/47085493900/job/144180315098) | 成功 | clippy、`cargo test --workspace --all-targets`、doctest、CLI の release ビルドと smoke test |
| [Rust (macos-latest)](https://github.com/ayutaz/kotoscope/actions/runs/47085493900/job/144180314979) | 成功 | 同上 |
| [Rust (ubuntu-24.04-arm)](https://github.com/ayutaz/kotoscope/actions/runs/47085493900/job/144180314988) | 成功 | 同上 |
| [Rust (windows-latest)](https://github.com/ayutaz/kotoscope/actions/runs/47085493900/job/144180315019) | **失敗** | `kotoscope-engine` の `files::tests::hint_dirs_are_canonical_and_missing_ones_are_none`（期待値に `\\?\` の接頭辞が付く）。cargo test はここで止まったので、engine より後の crate は Windows で実行されていない。`2e070b0` で修正のコミット、CI 未確認 |
| [Rust (windows-11-arm)](https://github.com/ayutaz/kotoscope/actions/runs/47085493900/job/144180315034) | **失敗** | 同上 |
| [Rust lint (fmt, clippy, doc)](https://github.com/ayutaz/kotoscope/actions/runs/47085493900/job/144180314870) | **失敗** | fmt と clippy は通過、`cargo doc` で `kotoscope-bench` の doc が private の `NO_PROJECT` にリンク。`2e070b0` で修正。ローカルでは続けて `kotoscope-cli` の doc でも失敗し、`8f1aaba` で修正のコミット。CI 未確認 |
| [Python tooling](https://github.com/ayutaz/kotoscope/actions/runs/47085493900/job/144180314779) | 成功 | ruff check、ruff format --check、mypy、pytest |
| [Dictionaries, docs, scripts](https://github.com/ayutaz/kotoscope/actions/runs/47085493900/job/144180315816) | **失敗** | `crates/kotoscope-reading/data/lexicon.tsv:4: format directive has no 'reading' or 'readings' column`。`2e070b0` で修正（ローカルの検証はエラー 0）。CI 未確認 |
| [macOS IME (Swift)](https://github.com/ayutaz/kotoscope/actions/runs/47085493900/job/144180386652) | 成功 | `swift build`、`swift test`、`build-ffi.sh`（universal）、Rust エンジンをリンクした `swift test` |
| [Windows IME (TSF DLL)](https://github.com/ayutaz/kotoscope/actions/runs/47085493900/job/144180386644) | **失敗** | ログでは clippy、`cargo test`（パイプの往復 `pipe_roundtrip` 5 件を含む）、release ビルド、DLL の export の確認、`regsvr32` の登録までは成功。登録解除のあとに `HKLM:\SOFTWARE\Classes\CLSID\{C9C9590E-…}` が残り、`ci-check.ps1` が失敗。`2e070b0` で修正のコミット、CI 未確認 |
| [Desktop settings app (ubuntu-latest)](https://github.com/ayutaz/kotoscope/actions/runs/47085493900/job/144180386704) | 成功 | |
| [Desktop settings app (macos-latest)](https://github.com/ayutaz/kotoscope/actions/runs/47085493900/job/144180386817) | 成功 | |
| [Desktop settings app (windows-latest)](https://github.com/ayutaz/kotoscope/actions/runs/47085493900/job/144180386659) | **失敗** | `backend::tests::scan_validates_before_running`（Windows では `NotFound` でなく `InvalidInput`）。`2e070b0` で修正のコミット、CI 未確認 |
| [VS Code extension](https://github.com/ayutaz/kotoscope/actions/runs/47085493900/job/144180386744) | 成功 | compile、`xvfb-run npm test` |
| [Shell integration (ubuntu-latest)](https://github.com/ayutaz/kotoscope/actions/runs/47085493900/job/144180386737) | 成功 | shellcheck、テスト 42 件（`pwsh` のフックを含む） |
| [Shell integration (macos-latest)](https://github.com/ayutaz/kotoscope/actions/runs/47085493900/job/144180386613) | 成功 | |
| Installer build | skipped | |
| [Rust + Python coverage](https://github.com/ayutaz/kotoscope/actions/runs/47085494144/job/144180314563) | 成功 | crate ごとの行カバレッジ（下の「カバレッジ」） |
| [cargo deny](https://github.com/ayutaz/kotoscope/actions/runs/47085494109/job/144180315523) | **失敗** | RustSec の勧告（RUSTSEC-2026-0194、-0195、-0367〜-0369 など） |
| [cargo audit](https://github.com/ayutaz/kotoscope/actions/runs/47085494109/job/144180315718) | **失敗** | 9 件の脆弱性（`zip` 6、`quick-xml` 2、`libsqlite3-sys` 1）と、保守されていない `ttf-parser` の警告 |
| [Secret scanning (TruffleHog)](https://github.com/ayutaz/kotoscope/actions/runs/47085494109/job/144180315831) | **失敗** | 検証済みの秘密は 0 件、未検証の URI 2 件で終了コード 183 |
| SBOM、pip-audit、zizmor、Fuzz smoke、CodeQL（rust / python / actions / javascript-typescript） | 成功 | 同じ Security の実行 |
| CodeQL (swift) | 記録時点で queued | |

### それ以降のコミット

- `2e070b0`（CI の失敗の修正）: 実行は後続の push で取り消し（cancelled）。
- `599951a`、`8f1aaba`: 記録時点で pending / queued。結果が出たらこの節を更新する。

### カバレッジ（`6f0e0cc`、Coverage ジョブ、行カバレッジ）

| 対象 | 行 | 割合 | 目標 |
|---|---|---|---|
| kotoscope-bench | 2764/2887 | 95.74% | 80% |
| kotoscope-cli | 1154/1791 | **64.43%** | 80%（**未達**） |
| kotoscope-context | 3314/3426 | 96.73% | 80% |
| kotoscope-core | 640/652 | 98.16% | 90% |
| kotoscope-dictionary | 1526/1542 | 98.96% | 95% |
| kotoscope-engine | 715/761 | 93.96% | 80% |
| kotoscope-export | 1856/1893 | 98.05% | 80% |
| kotoscope-ffi | 149/170 | 87.65% | 80% |
| kotoscope-ime | 1416/1446 | 97.93% | 80% |
| kotoscope-indexer | 1143/1283 | 89.09% | 80% |
| kotoscope-pipeline | 335/339 | 98.82% | 80% |
| kotoscope-profiles | 509/525 | 96.95% | 80% |
| kotoscope-protocol | 219/227 | 96.48% | 80% |
| kotoscope-ranking | 320/323 | 99.07% | 80% |
| kotoscope-reading | 2119/2212 | 95.80% | 90% |
| kotoscope-security | 1215/1221 | 99.51% | 95% |
| python | 2339/2677 | 87.37% | 80% |

Swift・TypeScript・Windows ワークスペースのカバレッジは計測していない。

## 機能ごとの状態

### Rust crate（ルートのワークスペース）

CI の根拠は、どれも `6f0e0cc` の Rust (ubuntu-latest / macos-latest / ubuntu-24.04-arm) ジョブ。Windows の Rust ジョブは失敗している（上記）。

| 機能 | 状態 | 根拠・注記 |
|---|---|---|
| core: 共通型、構造化エラー（ErrorCode → 終了コード）、かな・表記の正規化 | CI Verified（Linux・macOS） | ローカル 29 件。Windows の Rust ジョブでは engine の失敗より前に実行され成功 |
| security: 秘密ファイル・秘密トークンの判定、redact（PEM、秘密名の代入）、root 外アクセス防止、バイナリ判定、バイト上限、機密アプリ、プラグイン権限（既定拒否） | CI Verified（Linux・macOS） | ローカル 62 件（`tests/redact_props.rs` を含む）。fuzz target 5 個（`fuzz/`）は Security の Fuzz smoke ジョブで成功 |
| indexer: ディレクトリ・Git の安全な走査、ignore の尊重、秘密の除外、DOCX/PDF 抽出、増分の指紋 | CI Verified（Linux・macOS） | ローカル 61 件。制約は [README](../../crates/kotoscope-indexer/README.md) と known-issues |
| context: プロジェクト用語の抽出（識別子・定義・マニフェスト・日本語の語・コミット）とスコア、ノイズ除去 | CI Verified（Linux・macOS） | ローカル 114 件 + doctest 3 件（golden テストを含む）。dev の抽出の再現率 0.364、test 0.358（[results §2](../benchmarks/results-v0.1.0.md#2-用語抽出コード--用語)） |
| reading: 読み生成（組み込み辞書、分割、綴り、ローマ字、規則 G2P、CMUdict、数字） | CI Verified（Linux・macOS） | ローカル 65 件。test の Top-1 0.925（[results §1](../benchmarks/results-v0.1.0.md#1-読み生成表記--読み)）。CMUdict は BSD-2-Clause 相当で同梱（`THIRD_PARTY_NOTICES.md`） |
| dictionary: SQLite（WAL）の層構造辞書、差分生成、利用者の上書き、プロジェクトごとに分けた学習、指紋、JSONL 入出力 | CI Verified（Linux・macOS） | ローカル 98 件（並行・性質・性能のテストを含む） |
| ranking: 層ごとの候補索引、文脈での可視性、職種の親和度、選択履歴、lock-free の差し替え | CI Verified（Linux・macOS） | ローカル 30 件。索引の Lookup p95 は 2.5〜2.6 µs（[results §3](../benchmarks/results-v0.1.0.md#3-プロジェクト用語の入力読み--表記kotoscope-単体)、索引の検索のみ） |
| profiles: 職種辞書（engineer / marketing / bizdev）、アプリ分類、文脈 → 有効な層 | CI Verified（Linux・macOS） | ローカル 28 件 |
| export: Mozc / Google 日本語入力、Microsoft IME、macOS（plist・テキスト）、ATOK、CSV / JSON / JSONL と、取り込み側と同等の検証 | CI Verified（Linux・macOS） | ローカル 77 件 + doctest 1 件。**各 IME への実際の取り込みは未確認** |
| pipeline: 走査 → 用語 → 読み → 辞書。一般的な外来語と同じ英語の語を除外、伏せ字の除外 | CI Verified（Linux・macOS） | ローカル 7 件 |
| protocol: IME とエンジンの通信形式（Hello、SetContext、Lookup、Commit、Key、SetMode、SelectCandidate、SetConfig、CommitComposition、Status など） | CI Verified（Linux・macOS） | ローカル 10 件 |
| ime: ローマ字入力の状態機械、変換エンジンの trait、辞書エンジン（`DictionaryEngine`）、英語の候補 | CI Verified（Linux・macOS） | ローカル 75 件 + doctest 1 件。**一般文の漢字変換はしない**（ADR-0007） |
| engine: 要求の処理（辞書・順位付け・Composer）、学習の規則、通信しないことの検査 | CI Verified（Linux・macOS） | ローカル 51 件 + doctest 1 件。Windows の Rust ジョブでは 1 件失敗（`2e070b0` で修正、CI 未確認）。性能は [engine の README](../../crates/kotoscope-engine/README.md#性能実測)（lookup prefix p95 53.6 µs、1 回の測定） |
| ffi: macOS 向け C ABI（`ks_engine_new` / `ks_engine_call` など） | CI Verified（Linux・macOS） | ローカル 13 件（`tests/c_abi.rs` 9 件）。Swift からの呼び出しは macOS IME (Swift) ジョブで成功 |
| bench: KotoScope-Bench の指標・検証・リーク検査・評価器・レポート、外部候補（anco）の採点 | CI Verified（Linux・macOS） | ローカル 74 件。結果は [results-v0.1.0.md](../benchmarks/results-v0.1.0.md) |
| cli: `init`、`scan`（増分）、`dictionary`（list / search / export / validate / import / add / disable / enable / correct / reading）、`context`（list / activate / deactivate / status / hint / remove）、`lookup`、`learning`、`benchmark`、`doctor`、`purge` | CI Verified（Linux・macOS） | ローカル 18 件。CI の Rust ジョブで release ビルドと smoke test。**行カバレッジ 64.43% で目標 80% に未達** |

### 評価（KotoScope-Bench v0）

| 項目 | 状態 | 根拠・注記 |
|---|---|---|
| データセット（用語 1,863、変換ケース 3,082、プロジェクト単位の dev/test 分割） | Implemented | `datasets/kotoscope-bench/v0`。**gold は人による抜き取り確認をしていない**（[datasets/README.md](../../datasets/README.md)） |
| 読み・用語抽出・用語入力の評価（`kotoscope benchmark run`） | CI Verified（Linux・macOS） | bench / cli のテスト。dev の CLI 評価は CI の Benchmark ワークフローにあるが、main では未実行 |
| 文単位の評価（azooKey anco ＋ KotoScope 辞書） | Implemented | 1 回の手動の測定（[results §4](../benchmarks/results-v0.1.0.md#4-文単位の変換azookey-anco--kotoscope-辞書)）。スクリプト `benchmarks/azookey/run-kotoscope-bench.sh` に自動テストは無い |

評価の要点（[results-v0.1.0.md](../benchmarks/results-v0.1.0.md) から引用。macOS / Apple M4 Max での実測、test は 1 回だけ評価）:

- 文単位（test、1,311 件）: 辞書なし Top-1 0.489 → 同じプロジェクトの KotoScope 辞書 **0.529**（+0.040 [+0.018, +0.064]、McNemar p = 0.0008）。別プロジェクトの辞書では 0.474（−0.015、p = 0.017）と**悪化**。
- 項目別（test）: ja_en_mixed 0.473 → 0.640、code_mixed 0.020 → 0.180 と改善する一方、**engineer は 0.791 → 0.696 と悪化**。
- 一般文の回帰（test、1,086 件）: 0.580 → 0.579（悪化 1 / 改善 0、p = 1.0）。
- 実機の IME（入力ソース）としての評価ではない。

### macOS IME（`platforms/macos`、InputMethodKit ＋ AzooKeyKanaKanjiConverter）

| 機能 | 状態 | 根拠・注記 |
|---|---|---|
| ロジック（`KotoScopeIMECore`：protocol の JSON、候補統合、文脈判定、キー変換、変換の状態機械） | CI Verified | ローカル `swift test` 112 件、CI の [macOS IME (Swift)](https://github.com/ayutaz/kotoscope/actions/runs/47085493900/job/144180386652) |
| AzooKey アダプタ（`KotoScopeAzooKey`、コミット `6da8174` 固定の実辞書） | CI Verified | 同上 |
| Rust エンジンとの接続（`FFICandidateProvider` ＋ `libkotoscope_ffi.a`） | CI Verified | ローカル 114 件（リンクあり）、同じ CI ジョブの「swift test with the Rust engine linked」 |
| `.app` の組み立てと `--self-test` | Tested | ローカルの `build-app.sh`（FFI リンクあり）で成功（上記）。CI では `build-app.sh` を実行していない |
| IMK の入力処理（`InputController`、候補パネル、secure input の検出、入力メニュー） | Implemented | **入力ソースとして登録して入力した記録は無い** |
| 署名・公証・配布パッケージ | Planned | Developer ID が必要。ad-hoc 署名の開発ビルドのみ |

### Windows IME（`platforms/windows`、TSF。独立した Cargo ワークスペース）

**Windows の実機では一度も動かしていない。** CI の Windows IME ジョブは失敗している（上記）。

| 機能 | 状態 | 根拠・注記 |
|---|---|---|
| `kotoscope-win-ipc` の純 Rust 部分（パイプ名、SDDL の文字列、クライアントのセッション） | Tested | macOS でローカル 24 件 |
| `kotoscope-server` の純 Rust 部分（要求の処理、`EngineHandlerFactory`、再接続後の SetMode / SetConfig の再送） | Tested | macOS でローカル 49 件（`engine_handler` 5 件、`session_loop` 5 件を含む） |
| `kotoscope-tip` の純 Rust 部分（キーの対応、InputScope の判定など） | Tested | macOS でローカル 49 件 |
| Win32 のパイプ（作成・接続・所有者の確認・タイムアウト）、サーバの起動・停止 | Implemented | CI のログでは `pipe_roundtrip` 5 件が成功したが、ジョブ全体は失敗したため CI Verified にしない |
| TIP の COM 登録・TSF のプロファイルとカテゴリの登録 | Implemented | CI のログで DLL の export の確認と `regsvr32` の登録は成功、登録解除で CLSID のキーが残って失敗（`2e070b0` で修正のコミット、CI 未確認） |
| TIP のキー処理、変換中文字列、表示属性、候補ウィンドウ、secure mode | Implemented | 実機確認待ち |
| 一般文の漢字変換 | Planned | 汎用かな漢字エンジンは未確定（ADR-0007 の Windows 部分は Proposed）。`Status` は `general_conversion: false` を返す |
| `scripts/build.ps1`・`install.ps1`・`uninstall.ps1` | Implemented | **一度も実行していない**（開発機に `pwsh` が無い）。CI で実行しているのは `ci-check.ps1` だけ |
| x86（32bit）・ARM64 版、ARM64X、署名、インストーラ（MSI） | Planned | ビルド手順のみ、または未着手 |

### 設定アプリ（`apps/desktop`、Tauri v2。ADR-0008）

| 機能 | 状態 | 根拠・注記 |
|---|---|---|
| 5 つの画面（状態・プロジェクト・辞書・書き出し・プライバシー）と、CLI を `--json` で呼ぶ型付きのコマンド 20 個、CSP と最小の capability | CI Verified（Linux・macOS） | ローカル vitest 62 件・cargo test 55 件、CI の Desktop ジョブ（ubuntu・macos）。CLI との結合は、実 CLI の出力を記録した fixture を返す偽の実行器で確かめたもの |
| 実 CLI を使った画面操作 | Implemented | **未確認**（README の「実 CLI での確認手順」は未実施） |
| Windows でのビルドと実行 | Implemented | CI の Desktop (windows-latest) でテスト 1 件が失敗（`2e070b0` で修正のコミット、CI 未確認）。Windows での実行は未確認 |

### 連携（`integrations/`）

| 機能 | 状態 | 根拠・注記 |
|---|---|---|
| VS Code / Cursor 拡張（作業中のフォルダを `kotoscope context hint` で送る） | CI Verified | ローカル 40 件、CI の [VS Code extension](https://github.com/ayutaz/kotoscope/actions/runs/47085493900/job/144180386744)。実際のエディタでの確認は無い |
| シェルのフック（bash / zsh / fish / PowerShell） | CI Verified（Linux・macOS） | ローカル 45 件（PowerShell は未実行）、CI の Shell integration（ubuntu で `pwsh` を含む 42 件、macos も成功） |
| AI エージェント CLI のフック（Claude Code / Codex / Gemini CLI） | Tested | ローカル 26 件。CI のジョブは無い |

### Python（`python/`、研究・データセット・評価の道具）

| 機能 | 状態 | 根拠・注記 |
|---|---|---|
| `kotoscope-tools`（データセットの構築 `bench_data`、辞書の検証、外来語リストの構築、anco の比較、リンク検査、カバレッジの判定など） | CI Verified | ローカル 340 件、CI の [Python tooling](https://github.com/ayutaz/kotoscope/actions/runs/47085493900/job/144180314779)（ruff・mypy・pytest） |

### 未着手

| 機能 | 状態 | 根拠・注記 |
|---|---|---|
| 音声入力（ASR） | Planned | |
| AI 文章アクション（P2、明示操作のみ） | Planned | |
| Windows の汎用かな漢字エンジン | Planned | ADR-0007（Proposed） |

### 開発基盤

| 項目 | 状態 | 根拠・注記 |
|---|---|---|
| ローカル一括チェック `scripts/check.sh` | Implemented | ファイルはある。この記録では check.sh 自体は実行せず、中の各チェックを個別に実行した |
| GitHub Actions（ci / coverage / security / scorecard / benchmark / nightly / release）と dependabot | Implemented | 動いている（上の「CI の状況」）。CI ワークフロー全体はまだ一度も成功していない |
| カバレッジ計測（cargo-llvm-cov、Python） | CI Verified | [Coverage の実行](https://github.com/ayutaz/kotoscope/actions/runs/47085494144)。kotoscope-cli は目標未達 |

## 集計（2026-12-03）

- CI Verified: 上の表のうち CI のジョブの成功を根拠にした項目（Rust crate はすべて Linux・macOS のみ）。根拠はすべて `6f0e0cc` の実行。
- Real-device Verified: **0 件**。macOS の IME を入力ソースとして登録して入力した記録、Windows の実機で動かした記録、書き出した辞書を各 IME に取り込んだ記録は、どれも無い。
