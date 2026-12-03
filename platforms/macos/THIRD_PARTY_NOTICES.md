# サードパーティのライセンス表記（macOS IME）

`platforms/macos` の KotoScope.app に組み込む、または同梱する第三者のソフトウェアとデータ。
`scripts/build-app.sh` は、下表のライセンスファイルを `KotoScope.app/Contents/Resources/Licenses/` にコピーする。

確認日: 2026-12-03（`gh api` と、SwiftPM が取得したチェックアウト内の LICENSE ファイルで確認）

## 組み込むもの（静的リンク）

| コンポーネント | 版（`Package.resolved`） | ライセンス | 用途 |
|---|---|---|---|
| [AzooKeyKanaKanjiConverter](https://github.com/azooKey/AzooKeyKanaKanjiConverter) | コミット `6da817432df43103904332a237a424a1ff015d14`（固定） | MIT（Copyright (c) 2023 Miwa / Ensan） | かな漢字変換エンジン |
| [swift-algorithms](https://github.com/apple/swift-algorithms) | 1.2.1 | Apache-2.0 | AzooKey の依存 |
| [swift-collections](https://github.com/apple/swift-collections) | 1.7.7 | Apache-2.0 | AzooKey の依存 |
| [swift-numerics](https://github.com/apple/swift-numerics) | 1.1.1 | Apache-2.0 | AzooKey の依存（間接） |
| [swift-tokenizers](https://github.com/ensan-hcl/swift-tokenizers)（huggingface/swift-transformers のフォーク） | 0.0.1 | Apache-2.0 | AzooKey の依存（EfficientNGram）。Zenzai 無効のため実行時には使わない |
| [Jinja](https://github.com/johnmai-dev/Jinja) | 1.1.2 | MIT（v1.1.2 の LICENSE ファイル。GitHub API の表示は現行 HEAD の Apache-2.0） | swift-tokenizers の依存 |

- AzooKeyKanaKanjiConverter の Package Traits（`Zenzai` / `ZenzaiCPU`）は**有効にしない**。
  そのため llama.cpp（`ZenzBackend.xcframework`）はリンクされず、zenz モデル（CC BY-SA 4.0）も同梱しない。
  なお SwiftPM は依存解決の時点で `ZenzBackend.xcframework.zip`（バイナリターゲット）を取得するが、
  ビルド成果物には含まれない。
- `SwiftyMarisa` と `swift-argument-parser` は AzooKey の Package.swift に記載があるが、
  前者は Zenzai 有効時のみ、後者は CLI ツール（`anco`）のみの依存で、KotoScope.app にはリンクされない。

## 同梱するデータ

| データ | 版 | ライセンス | 配置 |
|---|---|---|---|
| [azooKey_dictionary_storage](https://github.com/ensan-hcl/azooKey_dictionary_storage)（AzooKey の既定辞書） | AzooKey `6da8174` のサブモジュール `b96b78357d5697eea1809850aad0a8032995aa65` | Apache-2.0 | `KotoScope.app/Contents/Resources/AzooKeyDictionary` |

## 同梱しないもの

| データ | 理由 |
|---|---|
| [azooKey_emoji_dictionary_storage](https://github.com/ensan-hcl/azooKey_emoji_dictionary_storage)（`67b822603391b01238d7b80b8b61b63f966cf357`） | リポジトリにライセンスの記載が無い（GitHub API の license も空）。AzooKey のリソースバンドルには含まれるが、`build-app.sh` は `Dictionary` だけをコピーし、変換器は `TextReplacer.empty` を使う |
| zenz モデル（Zenzai） | CC BY-SA 4.0、GPU 推奨。ADR-0007 により既定で無効 |

## 設計を参考にしたもの（コードの複製はしていない）

| プロジェクト | ライセンス | 参考にした点 |
|---|---|---|
| [azooKey-Desktop](https://github.com/azooKey/azooKey-Desktop)（`42173d3`） | MIT | Info.plist の 2 モード構成、確定直後に空の `setMarkedText` を送らない扱い、activate 中に `attributes(forCharacterIndex:)` を呼ばない扱い、文節確定（先頭候補の確定と残りの再変換）の流れ |
| [fcitx5-macos](https://github.com/fcitx/fcitx5-macos)（`6322853`） | GPL-3.0 | secure input を有効にしたプロセスとクライアントの bundle ID を照合する方法、パスワード入力専用アプリの扱い（方法のみ参考。コードは使っていない） |
| [vChewing-macOS](https://github.com/vChewing/vChewing-macOS)（`0d0b283`） | MulanPSL-2.0 ほか | IORegistry の `kCGSSessionSecureInputPID` から secure input の PID を得る方法（方法のみ参考。コードは使っていない） |
