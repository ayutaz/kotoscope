# KotoScope-Bench レポート

- スキーマ: `kotoscope-bench.report.v1`
- ラベル: kotoscope benchmark score --split test
- git commit: `6f0e0cc342736a7cec613ced52488499a70e247f`
- データセット: kotoscope-bench 0.1.0
  - `conversion.jsonl` sha256 `24a0cfd68bd972c423ac507447ddd71a0afd75e45de5156544bd2162285d1874`
  - `terms.jsonl` sha256 `d4661ecc2e0fa7b80c4bbdeaabd293dcc0c5f86743ba13d61c5e36dd49cb9d79`
- 環境: macos / aarch64、論理 CPU 16、CPU Apple M4 Max、rustc 1.93.1 (01f6ddf75 2026-02-11)、ビルド release（kotoscope-bench 0.1.0）
- リーク検査: 問題なし

## かな漢字変換

- anco@6da817432df43103904332a237a424a1ff015d14/baseline: ケース集合 `ccff3ab750fceff5e4f3853ad75f5c7c39ce94725e1b8eff405836e6246af7f4`、設定 `76e2da77ce32d53bc2c4cbe986aa386a9a90a9296fffcf975112176851bdd78e`（max_rank 10、打鍵モデル なし）
- anco@6da817432df43103904332a237a424a1ff015d14/kotoscope: ケース集合 `ccff3ab750fceff5e4f3853ad75f5c7c39ce94725e1b8eff405836e6246af7f4`、設定 `76e2da77ce32d53bc2c4cbe986aa386a9a90a9296fffcf975112176851bdd78e`（max_rank 10、打鍵モデル なし）

| エンジン | 件数 | Top-1 | Top-3 | Top-5 | Acc@1 95% CI | MRR | MinCER (micro) | 誤変換率 | 候補なし | KSR | 到達不能 | p50 µs | p95 µs | p99 µs |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| anco@6da817432df43103904332a237a424a1ff015d14/baseline | 1086 | 58.0% | 78.5% | 83.4% | [55.1%, 61.0%] | 0.698 | 14.9% | 42.0% | 0.0% | — | — | 0.0 | 0.0 | 0.0 |
| anco@6da817432df43103904332a237a424a1ff015d14/kotoscope | 1086 | 57.9% | 77.7% | 83.2% | [55.0%, 60.9%] | 0.696 | 15.1% | 42.1% | 0.0% | — | — | 0.0 | 0.0 | 0.0 |

### カテゴリ別

| エンジン | グループ | 件数 | Top-1 | Top-3 | Top-5 | MRR | MinCER (micro) | 誤変換率 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| anco@6da817432df43103904332a237a424a1ff015d14/baseline | general | 1086 | 58.0% | 78.5% | 83.4% | 0.698 | 14.9% | 42.0% |
| anco@6da817432df43103904332a237a424a1ff015d14/kotoscope | general | 1086 | 57.9% | 77.7% | 83.2% | 0.696 | 15.1% | 42.1% |

### プロジェクト別

| エンジン | グループ | 件数 | Top-1 | Top-3 | Top-5 | MRR | MinCER (micro) | 誤変換率 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| anco@6da817432df43103904332a237a424a1ff015d14/baseline | angular | 181 | 58.0% | 78.5% | 83.4% | 0.698 | 14.9% | 42.0% |
| anco@6da817432df43103904332a237a424a1ff015d14/baseline | kubernetes | 181 | 58.0% | 78.5% | 83.4% | 0.698 | 14.9% | 42.0% |
| anco@6da817432df43103904332a237a424a1ff015d14/baseline | nodejs | 181 | 58.0% | 78.5% | 83.4% | 0.698 | 14.9% | 42.0% |
| anco@6da817432df43103904332a237a424a1ff015d14/baseline | rust-by-example | 181 | 58.0% | 78.5% | 83.4% | 0.698 | 14.9% | 42.0% |
| anco@6da817432df43103904332a237a424a1ff015d14/baseline | vite | 181 | 58.0% | 78.5% | 83.4% | 0.698 | 14.9% | 42.0% |
| anco@6da817432df43103904332a237a424a1ff015d14/baseline | vue | 181 | 58.0% | 78.5% | 83.4% | 0.698 | 14.9% | 42.0% |
| anco@6da817432df43103904332a237a424a1ff015d14/kotoscope | angular | 181 | 58.0% | 77.9% | 83.4% | 0.697 | 14.9% | 42.0% |
| anco@6da817432df43103904332a237a424a1ff015d14/kotoscope | kubernetes | 181 | 57.5% | 77.9% | 82.9% | 0.692 | 15.3% | 42.5% |
| anco@6da817432df43103904332a237a424a1ff015d14/kotoscope | nodejs | 181 | 58.0% | 76.8% | 83.4% | 0.695 | 15.6% | 42.0% |
| anco@6da817432df43103904332a237a424a1ff015d14/kotoscope | rust-by-example | 181 | 58.0% | 78.5% | 83.4% | 0.697 | 14.9% | 42.0% |
| anco@6da817432df43103904332a237a424a1ff015d14/kotoscope | vite | 181 | 58.0% | 77.3% | 82.9% | 0.696 | 15.1% | 42.0% |
| anco@6da817432df43103904332a237a424a1ff015d14/kotoscope | vue | 181 | 58.0% | 77.9% | 83.4% | 0.696 | 14.9% | 42.0% |

### annotation 別（合成データは主要結果と分けて読む）

| エンジン | グループ | 件数 | Top-1 | Top-3 | Top-5 | MRR | MinCER (micro) | 誤変換率 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| anco@6da817432df43103904332a237a424a1ff015d14/baseline | source-gold | 1086 | 58.0% | 78.5% | 83.4% | 0.698 | 14.9% | 42.0% |
| anco@6da817432df43103904332a237a424a1ff015d14/kotoscope | source-gold | 1086 | 57.9% | 77.7% | 83.2% | 0.696 | 15.1% | 42.1% |

## 比較（基準: anco@6da817432df43103904332a237a424a1ff015d14/baseline、1086 件、ケース集合 `ccff3ab750fceff5e4f3853ad75f5c7c39ce94725e1b8eff405836e6246af7f4`）

| エンジン | Acc@1 | MRR | MinCER (micro) | KSR | 誤爆（件） | 改善（件） | 誤爆率 | McNemar p | ΔAcc@1 95% CI |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| anco@6da817432df43103904332a237a424a1ff015d14/baseline | 58.0% | 0.698 | 14.9% | — | 0 | 0 | 0.0% | 1.0000 | [0.0%, 0.0%] |
| anco@6da817432df43103904332a237a424a1ff015d14/kotoscope | 57.9% | 0.696 | 15.1% | — | 1 | 0 | 0.1% | 1.0000 | [-0.4%, 0.0%] |

