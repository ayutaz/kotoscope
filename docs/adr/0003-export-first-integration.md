# ADR-0003: 独自 IME の前に、既存 IME への辞書エクスポートで価値を提供する

- 状態: Accepted
- 日付: 2026-12-03

## 背景

独自の IME（Windows TSF / macOS InputMethodKit）は実装量が大きい（事前見積もりで 165〜350 時間。`docs/development/implementation-estimate.md`）。かな漢字変換エンジンの選定も調査中である。

一方、KotoScope の差別化の中心は「リポジトリ・ローカル文書から専門用語と読みを抽出し、文脈別の辞書を作ること」であり、これは既存 IME のユーザー辞書としても使える。

既存 IME の辞書に自動で書き込む方法には、公開された取り込み機能（ファイルのインポート）を使う方法と、非公開の API・内部ファイル形式を直接操作する方法がある。後者は IME の更新で壊れたり、利用者の辞書を破損したり、規約に反したりするおそれがある。

## 決定

- 独自 IME の完成前に、`kotoscope-export` で既存 IME 向けの辞書ファイルを出力し、利用者がそれぞれの IME の**公開されたインポート機能**で取り込む形で価値を提供する。
  - 対象: Mozc/Google日本語入力、Microsoft IME、macOS ユーザ辞書、ATOK、CSV/JSON/JSONL。各形式の仕様は `docs/research/ime-dictionary-formats.md` を参照。
- **非公開 API や内部ファイルを直接書き換える自動同期は、標準機能にしない。** 将来検討する場合も、既定は無効とし、明示的なオプトイン、バックアップ、壊れたときの復元手順を必須とする。その場合は新しい ADR を書く。
- エクスポートは `--dry-run` で内容を確認でき、出力に秘密情報（`kotoscope-security` で判定）を含めない。

## 代替案

| 案 | 採らなかった理由 |
|---|---|
| 独自 IME を先に完成させる | 価値の提供と評価が大きく遅れる。エンジン選定も未確定 |
| 非公開 API・内部ファイルによる既存 IME への自動同期を標準にする | IME の更新で壊れる、利用者の辞書を壊す、規約違反のおそれがある。サポート負担が大きい |
| 既存 IME のプラグイン機構だけで提供する | 対応する IME と OS が限られ、文脈（プロジェクト/アプリ）の切り替えができない |

## 結果・影響

- 良い影響: 早い段階で実際の入力で価値を試せる。KotoScope-Bench で「既存 IME＋KotoScope 辞書」と「既存 IME のみ」を比べられる。
- 悪い影響・コスト: 文脈に応じた自動切り替え（アプリ別・プロジェクト別）は、独自 IME ができるまで手動の取り込みに頼る。IME ごとの形式差（読みの文字種、品詞、件数上限など）に対応する必要がある。
- 守るべき決まり: 各形式の出力をゴールデンテストで固定する。実際の IME に取り込めるかは実機で確認し、確認するまでは「Real-device Verified」にしない（`docs/development/progress.md`）。
- 更新が必要なドキュメント: `README.md`、`docs/development/roadmap.md`。

## 関連

- [ADR-0005](0005-process-separation.md)
- `docs/research/ime-dictionary-formats.md`
- `docs/research/competitors-direct-a.md`
