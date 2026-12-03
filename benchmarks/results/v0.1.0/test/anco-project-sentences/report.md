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

- anco@6da817432df43103904332a237a424a1ff015d14/baseline: ケース集合 `2b84c126e68e61594a89edc09b6ab9f0eb29729c7e3afbc2462a8d4108babb04`、設定 `76e2da77ce32d53bc2c4cbe986aa386a9a90a9296fffcf975112176851bdd78e`（max_rank 10、打鍵モデル なし）
- anco@6da817432df43103904332a237a424a1ff015d14/kotoscope: ケース集合 `2b84c126e68e61594a89edc09b6ab9f0eb29729c7e3afbc2462a8d4108babb04`、設定 `76e2da77ce32d53bc2c4cbe986aa386a9a90a9296fffcf975112176851bdd78e`（max_rank 10、打鍵モデル なし）
- anco@6da817432df43103904332a237a424a1ff015d14/cross-project: ケース集合 `2b84c126e68e61594a89edc09b6ab9f0eb29729c7e3afbc2462a8d4108babb04`、設定 `76e2da77ce32d53bc2c4cbe986aa386a9a90a9296fffcf975112176851bdd78e`（max_rank 10、打鍵モデル なし）
- anco@6da817432df43103904332a237a424a1ff015d14/oracle: ケース集合 `2b84c126e68e61594a89edc09b6ab9f0eb29729c7e3afbc2462a8d4108babb04`、設定 `76e2da77ce32d53bc2c4cbe986aa386a9a90a9296fffcf975112176851bdd78e`（max_rank 10、打鍵モデル なし）

| エンジン | 件数 | Top-1 | Top-3 | Top-5 | Acc@1 95% CI | MRR | MinCER (micro) | 誤変換率 | 候補なし | KSR | 到達不能 | p50 µs | p95 µs | p99 µs |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| anco@6da817432df43103904332a237a424a1ff015d14/baseline | 1311 | 48.9% | 58.7% | 60.6% | [46.2%, 51.6%] | 0.540 | 22.4% | 51.1% | 0.0% | — | — | 0.0 | 0.0 | 0.1 |
| anco@6da817432df43103904332a237a424a1ff015d14/kotoscope | 1311 | 52.9% | 65.1% | 67.6% | [50.4%, 55.8%] | 0.595 | 20.6% | 47.1% | 0.0% | — | — | 0.0 | 0.0 | 0.1 |
| anco@6da817432df43103904332a237a424a1ff015d14/cross-project | 1311 | 47.4% | 59.0% | 61.1% | [44.5%, 50.0%] | 0.534 | 24.1% | 52.6% | 0.0% | — | — | 0.0 | 0.0 | 0.1 |
| anco@6da817432df43103904332a237a424a1ff015d14/oracle | 1311 | 91.6% | 92.4% | 92.7% | [90.0%, 93.0%] | 0.921 | 4.8% | 8.4% | 0.0% | — | — | 0.0 | 0.0 | 0.0 |

### カテゴリ別

| エンジン | グループ | 件数 | Top-1 | Top-3 | Top-5 | MRR | MinCER (micro) | 誤変換率 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| anco@6da817432df43103904332a237a424a1ff015d14/baseline | bizdev | 70 | 51.4% | 57.1% | 58.6% | 0.546 | 15.9% | 48.6% |
| anco@6da817432df43103904332a237a424a1ff015d14/baseline | code_mixed | 245 | 2.0% | 9.8% | 11.8% | 0.060 | 56.2% | 98.0% |
| anco@6da817432df43103904332a237a424a1ff015d14/baseline | engineer | 378 | 79.1% | 91.0% | 93.1% | 0.854 | 4.1% | 20.9% |
| anco@6da817432df43103904332a237a424a1ff015d14/baseline | ja_en_mixed | 203 | 47.3% | 60.1% | 62.1% | 0.535 | 19.9% | 52.7% |
| anco@6da817432df43103904332a237a424a1ff015d14/baseline | marketing | 75 | 45.3% | 52.0% | 52.0% | 0.487 | 16.7% | 54.7% |
| anco@6da817432df43103904332a237a424a1ff015d14/baseline | project_terms | 340 | 50.3% | 59.1% | 61.2% | 0.551 | 22.9% | 49.7% |
| anco@6da817432df43103904332a237a424a1ff015d14/kotoscope | bizdev | 70 | 55.7% | 64.3% | 65.7% | 0.604 | 13.9% | 44.3% |
| anco@6da817432df43103904332a237a424a1ff015d14/kotoscope | code_mixed | 245 | 18.0% | 30.6% | 33.5% | 0.245 | 37.6% | 82.0% |
| anco@6da817432df43103904332a237a424a1ff015d14/kotoscope | engineer | 378 | 69.6% | 83.9% | 86.8% | 0.777 | 13.0% | 30.4% |
| anco@6da817432df43103904332a237a424a1ff015d14/kotoscope | ja_en_mixed | 203 | 64.0% | 75.9% | 77.8% | 0.698 | 13.4% | 36.0% |
| anco@6da817432df43103904332a237a424a1ff015d14/kotoscope | marketing | 75 | 56.0% | 70.7% | 70.7% | 0.631 | 13.6% | 44.0% |
| anco@6da817432df43103904332a237a424a1ff015d14/kotoscope | project_terms | 340 | 51.8% | 61.8% | 64.4% | 0.575 | 24.0% | 48.2% |
| anco@6da817432df43103904332a237a424a1ff015d14/cross-project | bizdev | 70 | 50.0% | 57.1% | 58.6% | 0.537 | 17.5% | 50.0% |
| anco@6da817432df43103904332a237a424a1ff015d14/cross-project | code_mixed | 245 | 2.0% | 9.8% | 11.4% | 0.059 | 56.4% | 98.0% |
| anco@6da817432df43103904332a237a424a1ff015d14/cross-project | engineer | 378 | 73.5% | 87.8% | 90.2% | 0.812 | 9.2% | 26.5% |
| anco@6da817432df43103904332a237a424a1ff015d14/cross-project | ja_en_mixed | 203 | 52.2% | 67.0% | 69.5% | 0.593 | 18.2% | 47.8% |
| anco@6da817432df43103904332a237a424a1ff015d14/cross-project | marketing | 75 | 48.0% | 61.3% | 61.3% | 0.547 | 15.1% | 52.0% |
| anco@6da817432df43103904332a237a424a1ff015d14/cross-project | project_terms | 340 | 47.4% | 57.6% | 60.0% | 0.530 | 24.6% | 52.6% |
| anco@6da817432df43103904332a237a424a1ff015d14/oracle | bizdev | 70 | 52.9% | 58.6% | 60.0% | 0.561 | 15.6% | 47.1% |
| anco@6da817432df43103904332a237a424a1ff015d14/oracle | code_mixed | 245 | 94.3% | 94.3% | 94.3% | 0.943 | 6.2% | 5.7% |
| anco@6da817432df43103904332a237a424a1ff015d14/oracle | engineer | 378 | 100.0% | 100.0% | 100.0% | 1.000 | 0.0% | 0.0% |
| anco@6da817432df43103904332a237a424a1ff015d14/oracle | ja_en_mixed | 203 | 98.0% | 98.0% | 98.5% | 0.981 | 1.1% | 2.0% |
| anco@6da817432df43103904332a237a424a1ff015d14/oracle | marketing | 75 | 48.0% | 54.7% | 54.7% | 0.513 | 16.0% | 52.0% |
| anco@6da817432df43103904332a237a424a1ff015d14/oracle | project_terms | 340 | 94.1% | 94.7% | 95.0% | 0.944 | 3.7% | 5.9% |

### プロジェクト別

| エンジン | グループ | 件数 | Top-1 | Top-3 | Top-5 | MRR | MinCER (micro) | 誤変換率 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| anco@6da817432df43103904332a237a424a1ff015d14/baseline | angular | 352 | 40.6% | 49.1% | 50.3% | 0.448 | 29.2% | 59.4% |
| anco@6da817432df43103904332a237a424a1ff015d14/baseline | kubernetes | 337 | 43.3% | 54.6% | 56.1% | 0.489 | 29.5% | 56.7% |
| anco@6da817432df43103904332a237a424a1ff015d14/baseline | nodejs | 86 | 60.5% | 66.3% | 66.3% | 0.638 | 16.1% | 39.5% |
| anco@6da817432df43103904332a237a424a1ff015d14/baseline | rust-by-example | 207 | 34.8% | 44.9% | 47.3% | 0.401 | 27.8% | 65.2% |
| anco@6da817432df43103904332a237a424a1ff015d14/baseline | vite | 175 | 72.6% | 85.7% | 87.4% | 0.794 | 8.5% | 27.4% |
| anco@6da817432df43103904332a237a424a1ff015d14/baseline | vue | 154 | 65.6% | 73.4% | 78.6% | 0.707 | 8.1% | 34.4% |
| anco@6da817432df43103904332a237a424a1ff015d14/kotoscope | angular | 352 | 49.7% | 63.1% | 65.1% | 0.567 | 23.1% | 50.3% |
| anco@6da817432df43103904332a237a424a1ff015d14/kotoscope | kubernetes | 337 | 50.1% | 63.5% | 65.9% | 0.571 | 23.0% | 49.9% |
| anco@6da817432df43103904332a237a424a1ff015d14/kotoscope | nodejs | 86 | 69.8% | 74.4% | 74.4% | 0.724 | 13.5% | 30.2% |
| anco@6da817432df43103904332a237a424a1ff015d14/kotoscope | rust-by-example | 207 | 42.0% | 57.0% | 59.9% | 0.500 | 22.4% | 58.0% |
| anco@6da817432df43103904332a237a424a1ff015d14/kotoscope | vite | 175 | 69.1% | 82.3% | 84.0% | 0.759 | 12.7% | 30.9% |
| anco@6da817432df43103904332a237a424a1ff015d14/kotoscope | vue | 154 | 53.2% | 59.7% | 64.9% | 0.582 | 21.3% | 46.8% |
| anco@6da817432df43103904332a237a424a1ff015d14/cross-project | angular | 352 | 39.2% | 52.0% | 52.8% | 0.453 | 30.5% | 60.8% |
| anco@6da817432df43103904332a237a424a1ff015d14/cross-project | kubernetes | 337 | 42.7% | 54.9% | 57.0% | 0.490 | 30.5% | 57.3% |
| anco@6da817432df43103904332a237a424a1ff015d14/cross-project | nodejs | 86 | 62.8% | 67.4% | 67.4% | 0.655 | 15.6% | 37.2% |
| anco@6da817432df43103904332a237a424a1ff015d14/cross-project | rust-by-example | 207 | 34.3% | 44.9% | 47.3% | 0.399 | 27.3% | 65.7% |
| anco@6da817432df43103904332a237a424a1ff015d14/cross-project | vite | 175 | 70.9% | 86.3% | 88.6% | 0.789 | 10.8% | 29.1% |
| anco@6da817432df43103904332a237a424a1ff015d14/cross-project | vue | 154 | 58.4% | 67.5% | 72.7% | 0.642 | 14.2% | 41.6% |
| anco@6da817432df43103904332a237a424a1ff015d14/oracle | angular | 352 | 91.5% | 92.0% | 92.0% | 0.917 | 4.9% | 8.5% |
| anco@6da817432df43103904332a237a424a1ff015d14/oracle | kubernetes | 337 | 91.7% | 92.0% | 92.3% | 0.919 | 6.6% | 8.3% |
| anco@6da817432df43103904332a237a424a1ff015d14/oracle | nodejs | 86 | 93.0% | 94.2% | 94.2% | 0.936 | 5.0% | 7.0% |
| anco@6da817432df43103904332a237a424a1ff015d14/oracle | rust-by-example | 207 | 96.6% | 98.1% | 98.1% | 0.973 | 1.1% | 3.4% |
| anco@6da817432df43103904332a237a424a1ff015d14/oracle | vite | 175 | 88.0% | 90.3% | 90.9% | 0.893 | 5.3% | 12.0% |
| anco@6da817432df43103904332a237a424a1ff015d14/oracle | vue | 154 | 88.3% | 88.3% | 89.0% | 0.884 | 4.6% | 11.7% |

### annotation 別（合成データは主要結果と分けて読む）

| エンジン | グループ | 件数 | Top-1 | Top-3 | Top-5 | MRR | MinCER (micro) | 誤変換率 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| anco@6da817432df43103904332a237a424a1ff015d14/baseline | cross-checked | 104 | 44.2% | 56.7% | 58.7% | 0.505 | 23.0% | 55.8% |
| anco@6da817432df43103904332a237a424a1ff015d14/baseline | derived | 593 | 77.4% | 89.4% | 91.9% | 0.839 | 4.1% | 22.6% |
| anco@6da817432df43103904332a237a424a1ff015d14/baseline | silver-llm | 469 | 14.1% | 21.7% | 23.2% | 0.178 | 48.7% | 85.9% |
| anco@6da817432df43103904332a237a424a1ff015d14/baseline | synthetic-template | 145 | 48.3% | 54.5% | 55.2% | 0.516 | 16.3% | 51.7% |
| anco@6da817432df43103904332a237a424a1ff015d14/kotoscope | cross-checked | 104 | 56.7% | 68.3% | 69.2% | 0.625 | 16.8% | 43.3% |
| anco@6da817432df43103904332a237a424a1ff015d14/kotoscope | derived | 593 | 64.8% | 78.1% | 81.3% | 0.724 | 17.2% | 35.2% |
| anco@6da817432df43103904332a237a424a1ff015d14/kotoscope | silver-llm | 469 | 36.2% | 47.3% | 49.7% | 0.419 | 28.9% | 63.8% |
| anco@6da817432df43103904332a237a424a1ff015d14/kotoscope | synthetic-template | 145 | 55.9% | 67.6% | 68.3% | 0.618 | 13.7% | 44.1% |
| anco@6da817432df43103904332a237a424a1ff015d14/cross-project | cross-checked | 104 | 46.2% | 58.7% | 59.6% | 0.523 | 23.2% | 53.8% |
| anco@6da817432df43103904332a237a424a1ff015d14/cross-project | derived | 593 | 71.8% | 86.5% | 89.4% | 0.797 | 8.6% | 28.2% |
| anco@6da817432df43103904332a237a424a1ff015d14/cross-project | silver-llm | 469 | 16.2% | 24.3% | 26.0% | 0.202 | 47.8% | 83.8% |
| anco@6da817432df43103904332a237a424a1ff015d14/cross-project | synthetic-template | 145 | 49.0% | 59.3% | 60.0% | 0.542 | 16.2% | 51.0% |
| anco@6da817432df43103904332a237a424a1ff015d14/oracle | cross-checked | 104 | 100.0% | 100.0% | 100.0% | 1.000 | 0.0% | 0.0% |
| anco@6da817432df43103904332a237a424a1ff015d14/oracle | derived | 593 | 99.0% | 99.3% | 99.5% | 0.992 | 0.1% | 1.0% |
| anco@6da817432df43103904332a237a424a1ff015d14/oracle | silver-llm | 469 | 93.2% | 93.2% | 93.4% | 0.932 | 6.5% | 6.8% |
| anco@6da817432df43103904332a237a424a1ff015d14/oracle | synthetic-template | 145 | 50.3% | 56.6% | 57.2% | 0.536 | 15.8% | 49.7% |

## 比較（基準: anco@6da817432df43103904332a237a424a1ff015d14/baseline、1311 件、ケース集合 `2b84c126e68e61594a89edc09b6ab9f0eb29729c7e3afbc2462a8d4108babb04`）

| エンジン | Acc@1 | MRR | MinCER (micro) | KSR | 誤爆（件） | 改善（件） | 誤爆率 | McNemar p | ΔAcc@1 95% CI |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| anco@6da817432df43103904332a237a424a1ff015d14/baseline | 48.9% | 0.540 | 22.4% | — | 0 | 0 | 0.0% | 1.0000 | [0.0%, 0.0%] |
| anco@6da817432df43103904332a237a424a1ff015d14/kotoscope | 52.9% | 0.595 | 20.6% | — | 94 | 147 | 7.2% | 0.0008 | [1.8%, 6.4%] |
| anco@6da817432df43103904332a237a424a1ff015d14/cross-project | 47.4% | 0.534 | 24.1% | — | 42 | 22 | 3.2% | 0.0169 | [-2.7%, -0.3%] |
| anco@6da817432df43103904332a237a424a1ff015d14/oracle | 91.6% | 0.921 | 4.8% | — | 0 | 560 | 0.0% | 0.0000 | [40.0%, 45.3%] |

