# ADR-0001: コアを Rust のワークスペースで実装する

- 状態: Accepted
- 日付: 2026-12-03

## 背景

KotoScope は Windows（TSF）と macOS（InputMethodKit）の両方で動く日本語 IME を目指す。走査・用語抽出・読み生成・辞書・ランキングといったコアの処理は、両 OS と CLI で共有したい。

制約:

- IME プロセスは各アプリに入力を返す経路にいるため、クラッシュやメモリ破壊が入力全体を止める。安全性と予測できる遅延が必要（候補の参照は p95 < 1ms が目標）。
- ネイティブの IME フロントエンド（Windows は C/C++/Rust から COM、macOS は Swift/Objective-C）から呼べる必要がある。
- 開発は個人＋AI エージェント主体。型とテストでミスを早く検出できる言語が望ましい。
- 既存の日本語処理 OSS（形態素解析など）の多くに Rust 実装がある（候補は `docs/research/license-analysis.md` 2.5 節）。

## 決定

- コアは Rust で実装し、Cargo ワークスペース `crates/` に責務ごとの crate を置く（`kotoscope-core`, `-security`, `-indexer`, `-context`, `-reading`, `-dictionary`, `-ranking`, `-profiles`, `-export`, `-bench`, `-cli`）。
- `kotoscope-core` は I/O と重い依存を持たない（ネイティブ IME にリンクできるようにする）。
- ネイティブ IME からは、将来 `crates/kotoscope-ffi`（C ABI）を通して呼ぶ。macOS のフロントエンドは Swift、Windows は TSF の実装言語を別途決める（未確定）。
- ツールチェーンは `rust-toolchain.toml` で固定する（現時点で 1.93.1、MSRV は 1.89。2026-12-03 に、脆弱性の修正版の rusqlite・zip が要求するため 1.85 から引き上げ）。
- 研究・データセット・評価の補助ツールは `python/` に置き、製品のホットパスには含めない。

## 代替案

| 案 | 採らなかった理由 |
|---|---|
| C++ | TSF や Mozc との親和性は高いが、メモリ安全性をテストとレビューだけで担保する必要があり、AI エージェント主体の開発ではリスクが大きい。依存管理とクロスプラットフォームのビルドも Cargo より手間がかかる |
| Go | GC による停止が入力の遅延目標と相性が悪い。C ABI で IME プロセスに埋め込むとランタイムの扱いが重い |
| Swift | macOS（InputMethodKit）には最適だが、Windows の TSF 実装と共有するコアとしてはツールチェーンとエコシステムが弱い。macOS のフロントエンドには使う |

## 結果・影響

- 良い影響: メモリ安全性、`cargo test` / `clippy` / `fmt` による一貫したチェック、crate 単位での責務分離とテスト。
- 悪い影響・コスト: FFI 境界（Swift・TSF との間）の設計とテストが必要。ビルド時間が長くなりやすい。
- 守るべき決まり: `cargo test --workspace`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo fmt --all -- --check` を通す。`kotoscope-core` に I/O を入れない。
- 更新が必要なドキュメント: `docs/architecture/overview.md`、`AGENTS.md`。

## 関連

- [ADR-0005](0005-process-separation.md)（プロセス分離）
- [ADR-0006](0006-license-mit-or-apache.md)（ライセンス）
- `docs/research/native-ime-platforms.md`
