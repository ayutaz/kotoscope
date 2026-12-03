# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog 1.1.0](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning 2.0.0](https://semver.org/spec/v2.0.0.html).

このファイルには、利用者から見える主な変更を記録します。形式は Keep a Changelog 1.1.0 に従い、バージョン番号は Semantic Versioning 2.0.0 に従います。

2026-12-03 時点で、リリース（タグ付け・公開）は一度も行っていません。ワークスペースのバージョンは `0.1.0` ですが、これは未リリースの値です。

## [Unreleased]

### Added

- Rust ワークスペース（`crates/*`）と 11 個の crate の骨組み：
  `kotoscope-core`, `kotoscope-security`, `kotoscope-indexer`, `kotoscope-context`, `kotoscope-reading`, `kotoscope-dictionary`, `kotoscope-ranking`, `kotoscope-profiles`, `kotoscope-export`, `kotoscope-bench`, `kotoscope-cli`。
  `kotoscope-core` と `kotoscope-security` 以外は、まだ中身がありません（In Progress）。
- `kotoscope-core`：
  - 共通の型（`Term`, `TermKind`, `Reading`, `ReadingSource`, `Provenance`, `DictEntry`, `Layer`, `LayerKind`, `Document`, `DocKind`, `ActiveContext`, `ProjectId`, `AppId`, `Role`, `InputSensitivity`）。
  - 構造化エラー（`KotoError`, `ErrorCode`）と、CLI の終了コードへの対応。
  - かなと表記の正規化。
- `kotoscope-security`：
  - 秘密ファイルのパス判定（`is_secret_path`）。
  - 秘密トークンらしい文字列の判定（`looks_like_secret`）。
  - 走査の上限を表す `ScanPolicy`。
- `kotoscope` CLI のバイナリ（現時点ではバージョンを表示するだけ）。
- 研究・データセット・評価用の Python ツールの骨組み（`python/`、uv、pytest、ruff、mypy）。
- 調査文書（`docs/research/`：競合、ベンチマークとデータセット、IME の辞書形式、ネイティブ IME の基盤、読み生成、ライセンス）。一部は作成中です。
- 文書：README（英語・日本語）、`AGENTS.md`、`CLAUDE.md`、`CONTRIBUTING.md`、`SECURITY.md`、`CODE_OF_CONDUCT.md`、アーキテクチャ概要、脅威モデル、ADR、開発の文書（ロードマップ、進捗、既知の問題、テスト戦略、見積もり、次の作業）、ビジネスモデルの仮説。
- ライセンス文（`LICENSE-MIT`, `LICENSE-APACHE`）。`MIT OR Apache-2.0` の決定は ADR 0006 で Proposed です。
