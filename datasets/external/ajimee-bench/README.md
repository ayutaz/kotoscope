# AJIMEE-Bench（KotoScope 形式への変換）

- 出典：azooKey/AJIMEE-Bench <https://github.com/azooKey/AJIMEE-Bench>、`JWTD_v2/v1/evaluation_items.json`。固定したコミットは `manifest.json` を参照。
- 元データ：京都大学「日本語Wikipedia入力誤りデータセット (v2)」（JWTD v2）。
- **ライセンス：CC BY-SA 3.0**（AJIMEE-Bench の README に「ライセンスは元データに準拠し、CC-BY-SA 3.0に従います」とある）。<https://creativecommons.org/licenses/by-sa/3.0/>
- 変更点：
  - `input` を片仮名からひらがなに変えた。原文の句読点（、（ など）はそのまま残している。
  - `expected_output` → `expected`、`context_text` → `left_context`（空のときは null）。
  - KotoScope の split（sha256 による dev 83 / test 117）を付けた。
- この変換物も CC BY-SA 3.0 で配布します。継承の条件があるので、KotoScope-Bench v0（`datasets/kotoscope-bench/v0/`）には混ぜていません。
- 用途：一般変換の退行確認。KotoScope の辞書を入れたときに、一般文の変換精度が落ちないかを見ます。
