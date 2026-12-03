# ADR-0006: ライセンスを `MIT OR Apache-2.0` にする

- 状態: Accepted（2026-12-03、`docs/research/license-analysis.md` の完成を受けて）
- 日付: 2026-12-03

## 背景

KotoScope は OSS として公開し、個人・企業の両方に使ってもらいたい。将来の商用モジュール（`docs/business/business-model.md`）とも両立させたい。

Rust のエコシステムでは `MIT OR Apache-2.0` のデュアルライセンスが推奨されている（Rust API Guidelines C-PERMISSIVE: https://rust-lang.github.io/api-guidelines/necessities.html#crate-and-its-dependencies-have-a-permissive-license-c-permissive ）。

ただし、かな漢字変換エンジン、辞書データ、読み生成・ASR のモデルには GPL や CC BY-SA のものがあり、取り込み方によっては本体の配布条件に影響する。調査は別担当が `docs/research/license-analysis.md` で進めている（作成中）。現時点の調査の推奨も `MIT OR Apache-2.0` である（同文書 C.1 節）。

## 決定（提案）

- 本体（`crates/`、`python/`、ドキュメント）のライセンスを `MIT OR Apache-2.0` のデュアルライセンスとする。`Cargo.toml` と `python/pyproject.toml` には既に `license = "MIT OR Apache-2.0"` と書いてある。
- リポジトリ直下に `LICENSE-MIT` と `LICENSE-APACHE` を置く（著作権者 "KotoScope contributors"）。
- コントリビューションは、特に断りが無い限り同じ `MIT OR Apache-2.0` で提供されたものとする（`CONTRIBUTING.md`）。DCO・CLA は求めない。
- GPL のコード・辞書データは本体に取り込まない。CC BY-SA のデータ・モデルは同梱せず、必要なら利用者の明示操作で別途ダウンロードする形を検討する。
- 同梱するサードパーティのデータ・コードの表示は `THIRD_PARTY_NOTICES`（または `licenses/`）にまとめる（未作成）。

## Accepted にする条件

- [ ] `docs/research/license-analysis.md` が完成し、採用するかな漢字変換エンジンと辞書のライセンスが本体と整合することを確認した。
- [ ] 同梱物の一覧と、それぞれの表示義務（THIRD_PARTY_NOTICES）を用意した。
- [ ] 依存ライセンスの検査（例: `cargo-deny`）を CI に入れた。

## 代替案

| 案 | 採らなかった理由（暫定） |
|---|---|
| Apache-2.0 のみ | 特許条項があり企業に採用されやすいが、GPLv2 と非互換で、GPLv2 のプロジェクトから取り込めない |
| MIT のみ | 特許の明示的な許諾が無い。Rust の慣行から外れる |
| GPL-3.0 / AGPL | 取り込める資源は増えるが、企業での採用と商用モジュールの非公開提供が難しくなる（`docs/business/business-model.md` 第5節） |
| MPL-2.0 | ファイル単位のコピーレフトで中間的だが、Rust エコシステムとの整合が `MIT OR Apache-2.0` より弱い |

## 結果・影響

- 良い影響: Rust の crate と組み合わせやすい。企業が採用しやすい。商用モジュールを別に提供する余地が残る。
- 悪い影響・コスト: GPL の辞書（例: SKK 系）やツールは本体で使えない。CC BY-SA のモデル・データの扱いに注意が必要。
- 守るべき決まり: 新しい依存・データを追加するときは、ライセンスを確認し、許可リストにないものは ADR か Issue で判断を残す。
- 更新が必要なドキュメント: `README.md`、`README.ja.md`、`CONTRIBUTING.md`、`docs/business/business-model.md`。

## 関連

- `docs/research/license-analysis.md`（作成中）
- [ADR-0001](0001-rust-core-workspace.md)
- `docs/business/business-model.md`


## 承認時の追記（2026-12-03）

`docs/research/license-analysis.md` の結論に基づき Accepted とする。あわせて次を守る。

- 同梱してよい: Mozc OSS 辞書・IPAdic（NAIST/ICOT の表示を全複製に含める）、UniDic（BSD を選択）、
  SudachiDict（Apache-2.0 ＋ UniDic の BSD 表示）、CMUdict（BSD 型）、naist-jdic・OpenJTalk（BSD-3）、
  Wikidata（CC0）、AzooKeyKanaKanjiConverter（MIT）とその既定辞書（Apache-2.0）。
- 同梱しない（利用者の明示操作による実行時ダウンロードのみ）: zenz 系モデル（CC BY-SA 4.0）、JMdict（CC BY-SA 4.0）、
  Wikipedia 由来データ、e2k の重み、音声認識モデル。
- 使わない: SKK-JISYO 系（GPLv2+）、alkana・bep-eng.dic（GPLv2）、KAKASI・pykakasi（GPL）、
  GPL/AGPL の競合 IME のコード（Meltype, Sumibi, Espanso, VoiceInk, Asteria 等。設計の参考に留める）。
- 依存の混入は `deny.toml`（cargo-deny）で検査し、第三者の表示は `THIRD_PARTY_NOTICES.md` にまとめる。
- KotoScope-Bench の外部データのうち CC BY-SA のもの（AJIMEE-Bench 等）は `datasets/external/` に分離し、
  元のライセンスを継承して表示する。
