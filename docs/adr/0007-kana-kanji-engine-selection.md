# ADR-0007: かな漢字変換エンジンの選定とネイティブIMEの構成

- 状態: Accepted（macOS）／ Proposed（Windows の汎用かな漢字エンジン）
- 日付: 2026-12-03
- 関連: `docs/research/native-ime-platforms.md`, `docs/research/competitors-direct-a.md`,
  `docs/research/license-analysis.md`, `docs/research/benchmarks-and-datasets.md`

## 背景

KotoScope の価値は「業務コンテキストに基づく候補の最適化」であり、一般的なかな漢字変換エンジンを
ゼロから作ることは目的ではない。既存の高品質エンジンを再利用し、KotoScope の辞書・ランキングを
その上に重ねる。

## 決定

### 共通

- フロントエンドとエンジンの通信は `kotoscope-protocol`（JSON の Request/Response）に統一する。
  macOS は C ABI（`kotoscope-ffi`）、Windows は名前付きパイプで同じ型を運ぶ。
- 変換の流れ: 既存エンジンの候補 ＋ KotoScope の文脈辞書候補（`kotoscope-ranking`）を統合し、
  プロジェクト層・ユーザー層の候補を文脈に応じて上位に出す。
- 入力時に外部ネットワークへアクセスしない（ADR-0004）。

### macOS: AzooKeyKanaKanjiConverter を採用

- コード MIT、既定辞書 Apache-2.0。SwiftPM で組み込め、純正の azooKey-Desktop が InputMethodKit での実例。
- 英字表記の読み（`GitHub` 等）とユーザー辞書に対応し、評価用 CLI `anco evaluate` で
  「辞書なし／KotoScope 辞書あり」を同一エンジンで比較できる（ベンチマークの基準エンジンにもなる）。
- 0.x のため、コミットを固定して使う。
- Zenzai（zenz モデル）は重みが CC BY-SA 4.0 で GPU 推奨のため、既定では無効。将来、利用者が
  明示的に有効化した場合のみ実行時ダウンロードする（同梱しない）。

### Windows: TIP（Rust cdylib）＋ kotoscope-server.exe の別プロセス構成

- TIP は全アプリのプロセス（AppContainer を含む）に読み込まれるため、薄く保ち、
  変換・辞書・学習は per-user の名前付きパイプの先のサーバで行う（mozc / azooKey-Windows と同じ構成）。
- サーバは `kotoscope-ime`（ローマ字かな変換・文節・候補の状態機械）と `ConversionEngine` trait を使う。
- **汎用かな漢字エンジンは未確定（Proposed）**。候補:
  - karukan-engine（Rust、MIT OR Apache-2.0。モデル重みのライセンス未確認）
  - Mozc（BSD-3。Bazel ビルド、別プロセス連携）
  - AzooKeyKanaKanjiConverter の Windows 移植（第三者の azooKey-Windows は alpha 段階）
  - libakaza（MIT。ただし既定モデルに GPL-2.0 の SKK 辞書由来データを含むため不採用）
- 確定までは、KotoScope 辞書候補＋ひらがな・カタカナ・英数の変換だけを行う
  `DictionaryEngine` で動かし、**一般文の漢字変換ができないことを明記**する。

## 代替案

- Mozc を両 OS で使う: 品質・実績は最良だが、Bazel ビルドと C++ のフォークが重く、
  macOS では Swift 製エンジンより組み込みコストが高い。品質の比較基準として別プロセスで並べて評価する。
- 自前のかな漢字エンジン: 目的外（KotoScope の差別化ではない）ため不採用。

## 影響

- macOS の配布には Developer ID 署名と公証が必要（Mac App Store では IME を配布できない）。
- Windows の配布にはコード署名が必要または強く推奨。署名・公証・実機での入力操作は
  AI エージェントだけでは完了できないため、`docs/development/progress.md` で Blocked として管理する。
