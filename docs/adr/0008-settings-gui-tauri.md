# ADR-0008: 設定 GUI に Tauri v2 を使う

- 状態: Accepted
- 日付: 2026-12-03

## 背景

設定 GUI（プロジェクトの登録・スキャン、辞書の閲覧・修正・無効化、職種の選択、エクスポート、
学習のリセット、全データ削除）は Windows と macOS の両方で必要。常駐しない補助アプリであり、
入力のホットパスには関与しない。メモリ使用量と起動時間を抑え、Rust のコア crate を直接使いたい。

## 決定

`apps/desktop` に Tauri v2 で実装する。バックエンドは Rust で KotoScope の crate（dictionary, pipeline,
profiles, export）を直接呼ぶ。フロントエンドはフレームワークなしの TypeScript（依存を最小にする）。

- 外部ネットワークへのアクセスを許可しない（Tauri の capability / CSP で `connect-src` を自身に限定）。
- 重い処理（スキャン）は Tauri のバックグラウンドスレッドで行い、UI と IME をブロックしない。

## 代替案

| 案 | 長所 | 短所 |
|---|---|---|
| Electron | 実績、豊富な UI 部品 | Chromium 同梱でメモリと配布サイズが大きい（要件「安易に Electron を採用しない」） |
| ネイティブ（SwiftUI ＋ WinUI 3） | OS に最も馴染む | 2 系統の UI を保守する負担。個人＋AI 開発体制では重い |
| egui / iced（純 Rust） | 依存が軽い、単一バイナリ | 日本語フォントの同梱と、GUI 内の日本語入力（IME 連携）の品質に不安 |
| Tauri v2 | OS の WebView（WKWebView / WebView2）を使い軽量、Rust コアを直接呼べる | WebView の差異、Windows は WebView2 ランタイムが必要（Windows 11 は標準搭載） |

## 影響

- 設定 GUI はあくまで補助で、CLI（`kotoscope`）だけで全機能が使える状態を保つ。
- macOS / Windows のパッケージ署名は IME 本体と同じ扱い（`docs/development/progress.md` で Blocked 管理）。
