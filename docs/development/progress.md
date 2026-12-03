# 進捗（機能ごとの検証状態）

- 最終更新: 2026-12-03
- この表は「何が、どこまで確かめられているか」を示す。誇張しない。証拠（テスト名・CI の実行・実機の記録）が無い状態には上げない。
- 更新ルールは [AGENTS.md](../../AGENTS.md) の「ドキュメント更新ルール」に従う。状態を上げるときは「根拠」列に証拠を書く。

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

## ローカルのテスト結果（2026-12-03）

`cargo test --workspace`（toolchain 1.93.1、macOS）:

| crate | 結果 |
|---|---|
| kotoscope-core | 26 passed, 0 failed |
| kotoscope-security | 5 passed, 0 failed |
| その他の crate | テスト 0 件（骨組みのみ） |

`cd python && uv run pytest`: 1 passed（パッケージの読み込み確認のみ）。

`cargo clippy` / `cargo fmt --check` / `ruff` / `mypy` は、この記録の時点では実行結果を記録していない（`scripts/check.sh` 未作成）。

## 機能ごとの状態

### Rust crate

| 機能 | 状態 | 根拠・注記 |
|---|---|---|
| core: 共通型（Term, Reading, DictEntry, Layer/LayerKind, Document, ActiveContext, ProjectId, Role, InputSensitivity） | Tested | `crates/kotoscope-core` の単体テスト（層の優先度の順序、ProjectId 検証、Unknown 感度は安全側、serde 往復など） |
| core: 構造化エラー（ErrorCode → 終了コード） | Tested | `error::tests`（終了コードが一意かつ非 0、snake_case 直列化） |
| core: かな/表記正規化 | Tested | `kana::tests`（ひらがな⇔カタカナ、半角の受理、非かなの拒否、表記ゆれキー、冪等性、panic しないこと） |
| security: 秘密ファイル判定 | Tested | `paths::tests::detects_secret_files`, `allows_normal_files` |
| security: 秘密トークン判定 | Tested | `secrets::tests::detects_known_token_formats`, `ignores_normal_terms` |
| security: ScanPolicy（上限の既定値、symlink 既定で辿らない） | Tested | `policy::tests::defaults_are_safe`（既定値の確認のみ。走査への適用は indexer 実装後） |
| security: redact | Planned | コード無し |
| security: root 外アクセス防止 | Planned | コード無し（indexer 実装時に作る） |
| security: プラグイン権限（既定拒否） | Planned | コード無し |
| indexer: ディレクトリ/Git 走査、ignore 尊重、DOCX/PDF 抽出、増分スキャン | In Progress | 骨組みのみ（`lib.rs` 1 行、テスト 0 件） |
| context: 用語抽出・IME 有用度スコアリング | In Progress | 骨組みのみ |
| reading: 読み生成 | In Progress | 骨組みのみ。CMUdict の利用はライセンス確認中 |
| dictionary: SQLite（WAL）層構造辞書・学習・JSONL 入出力 | In Progress | 骨組みのみ |
| ranking: 不変インデックス・文脈スコアリング（p95 < 1ms 目標） | In Progress | 骨組みのみ。性能は未測定 |
| profiles: 職種辞書・アプリ分類・文脈→有効層 | In Progress | 骨組みのみ |
| export: Mozc/Google日本語入力、Microsoft IME、macOS、ATOK、CSV/JSON/JSONL | In Progress | 骨組みのみ |
| bench: KotoScope-Bench | In Progress | 骨組みのみ。測定結果は無い |
| cli: `kotoscope` コマンド | In Progress | 現状はバージョン表示のみ。サブコマンドは未実装 |

### Python（`python/`）

| 機能 | 状態 | 根拠・注記 |
|---|---|---|
| kotoscope-tools パッケージの雛形 | Tested | `tests/test_package.py`（1 件） |
| 研究・データセット・評価ツール | Planned | コード無し |

### 将来の構成要素

| 機能 | 状態 | 根拠・注記 |
|---|---|---|
| `crates/kotoscope-ffi`（C ABI） | Planned | ディレクトリ無し |
| Windows IME（TSF, `platforms/windows`） | Planned | ディレクトリ無し |
| macOS IME（InputMethodKit, `platforms/macos`） | Planned | ディレクトリ無し |
| かな漢字変換エンジン（既存 OSS の再利用） | Planned | 選定は調査中（ADR 未作成） |
| 設定 GUI（`apps/desktop`） | Planned | 技術選定前 |
| VS Code 連携（`integrations/vscode`） | Planned | |
| シェル連携（`integrations/shell`） | Planned | |
| 音声入力（ASR） | Planned | |
| AI 文章アクション（P2、明示操作のみ） | Planned | |

### 開発基盤

| 項目 | 状態 | 根拠・注記 |
|---|---|---|
| ローカル一括チェック `scripts/check.sh` | Planned | ファイル無し |
| GitHub Actions（CI） | Planned | `.github/` 無し、git remote 未設定。したがって CI Verified の項目は無い |
| カバレッジ計測 | Planned | 未計測 |

## 集計

- CI Verified: 0 件（CI 未設定のため）
- Real-device Verified: 0 件（ネイティブ IME 未着手のため）
