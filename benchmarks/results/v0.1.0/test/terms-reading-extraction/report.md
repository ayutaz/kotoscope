# KotoScope-Bench レポート

- スキーマ: `kotoscope-bench.report.v1`
- ラベル: kotoscope benchmark run --split test
- git commit: `6f0e0cc342736a7cec613ced52488499a70e247f`
- データセット: kotoscope-bench 0.1.0
  - `conversion.jsonl` sha256 `24a0cfd68bd972c423ac507447ddd71a0afd75e45de5156544bd2162285d1874`
  - `terms.jsonl` sha256 `d4661ecc2e0fa7b80c4bbdeaabd293dcc0c5f86743ba13d61c5e36dd49cb9d79`
- 環境: macos / aarch64、論理 CPU 16、CPU Apple M4 Max、rustc 1.93.1 (01f6ddf75 2026-02-11)、ビルド release（kotoscope-bench 0.1.0）
- リーク検査: 問題なし
- 辞書の由来（SameProject）: project[angular]。辞書のプロジェクト [angular]、評価のプロジェクト [angular]、問題なし
- 辞書の由来（CrossProject）: project[kubernetes]→angular。辞書のプロジェクト [kubernetes]、評価のプロジェクト [angular]、問題なし
- 辞書の由来（SameProject）: project[kubernetes]。辞書のプロジェクト [kubernetes]、評価のプロジェクト [kubernetes]、問題なし
- 辞書の由来（CrossProject）: project[nodejs]→kubernetes。辞書のプロジェクト [nodejs]、評価のプロジェクト [kubernetes]、問題なし
- 辞書の由来（SameProject）: project[nodejs]。辞書のプロジェクト [nodejs]、評価のプロジェクト [nodejs]、問題なし
- 辞書の由来（CrossProject）: project[rust-by-example]→nodejs。辞書のプロジェクト [rust-by-example]、評価のプロジェクト [nodejs]、問題なし
- 辞書の由来（SameProject）: project[rust-by-example]。辞書のプロジェクト [rust-by-example]、評価のプロジェクト [rust-by-example]、問題なし
- 辞書の由来（CrossProject）: project[vite]→rust-by-example。辞書のプロジェクト [vite]、評価のプロジェクト [rust-by-example]、問題なし
- 辞書の由来（SameProject）: project[vite]。辞書のプロジェクト [vite]、評価のプロジェクト [vite]、問題なし
- 辞書の由来（CrossProject）: project[vue]→vite。辞書のプロジェクト [vue]、評価のプロジェクト [vite]、問題なし
- 辞書の由来（SameProject）: project[vue]。辞書のプロジェクト [vue]、評価のプロジェクト [vue]、問題なし
- 辞書の由来（CrossProject）: project[angular]→vue。辞書のプロジェクト [angular]、評価のプロジェクト [vue]、問題なし

## かな漢字変換

- role-only: ケース集合 `63d58b6ff211775749cff822519827a2abfb75ceefcaf40788aa799b185e8cb7`、設定 `d05c473435da3250a3e2d36880078c1d74475006d6828e5d0ed964546b471636`（max_rank 10、打鍵モデル Romaji）
- kotoscope-project: ケース集合 `63d58b6ff211775749cff822519827a2abfb75ceefcaf40788aa799b185e8cb7`、設定 `d05c473435da3250a3e2d36880078c1d74475006d6828e5d0ed964546b471636`（max_rank 10、打鍵モデル Romaji）
- cross-project: ケース集合 `63d58b6ff211775749cff822519827a2abfb75ceefcaf40788aa799b185e8cb7`、設定 `d05c473435da3250a3e2d36880078c1d74475006d6828e5d0ed964546b471636`（max_rank 10、打鍵モデル Romaji）

| エンジン | 件数 | Top-1 | Top-3 | Top-5 | Acc@1 95% CI | MRR | MinCER (micro) | 誤変換率 | 候補なし | KSR | 到達不能 | p50 µs | p95 µs | p99 µs |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| role-only | 909 | 9.2% | 9.5% | 9.5% | [7.4%, 11.2%] | 0.094 | 93.5% | 5.3% | 85.5% | 47.1% | 820 | 0.2 | 0.6 | 0.8 |
| kotoscope-project | 909 | 28.4% | 31.2% | 31.2% | [25.4%, 31.4%] | 0.298 | 80.6% | 33.2% | 38.4% | 47.1% | 604 | 0.8 | 2.5 | 4.0 |
| cross-project | 909 | 12.9% | 14.2% | 14.2% | [10.8%, 15.2%] | 0.135 | 95.4% | 15.2% | 71.9% | 41.8% | 776 | 0.4 | 1.4 | 2.5 |

### カテゴリ別

| エンジン | グループ | 件数 | Top-1 | Top-3 | Top-5 | MRR | MinCER (micro) | 誤変換率 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| role-only | project_terms | 909 | 9.2% | 9.5% | 9.5% | 0.094 | 93.5% | 5.3% |
| kotoscope-project | project_terms | 909 | 28.4% | 31.2% | 31.2% | 0.298 | 80.6% | 33.2% |
| cross-project | project_terms | 909 | 12.9% | 14.2% | 14.2% | 0.135 | 95.4% | 15.2% |

### プロジェクト別

| エンジン | グループ | 件数 | Top-1 | Top-3 | Top-5 | MRR | MinCER (micro) | 誤変換率 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| role-only | angular | 199 | 6.0% | 6.0% | 6.0% | 0.060 | 96.9% | 3.5% |
| role-only | kubernetes | 200 | 8.0% | 8.5% | 8.5% | 0.083 | 94.6% | 4.0% |
| role-only | nodejs | 30 | 6.7% | 6.7% | 6.7% | 0.067 | 96.8% | 0.0% |
| role-only | rust-by-example | 94 | 22.3% | 23.4% | 23.4% | 0.229 | 77.1% | 6.4% |
| role-only | vite | 187 | 9.6% | 9.6% | 9.6% | 0.096 | 92.9% | 8.0% |
| role-only | vue | 199 | 7.5% | 7.5% | 7.5% | 0.075 | 94.6% | 6.0% |
| kotoscope-project | angular | 199 | 31.7% | 33.2% | 33.2% | 0.323 | 76.2% | 31.2% |
| kotoscope-project | kubernetes | 200 | 31.0% | 34.0% | 34.0% | 0.325 | 78.7% | 37.0% |
| kotoscope-project | nodejs | 30 | 13.3% | 13.3% | 13.3% | 0.133 | 95.4% | 10.0% |
| kotoscope-project | rust-by-example | 94 | 37.2% | 44.7% | 44.7% | 0.408 | 66.1% | 28.7% |
| kotoscope-project | vite | 187 | 31.6% | 34.2% | 34.2% | 0.329 | 73.3% | 29.9% |
| kotoscope-project | vue | 199 | 17.6% | 20.1% | 20.1% | 0.188 | 98.8% | 40.2% |
| cross-project | angular | 199 | 7.5% | 7.5% | 7.5% | 0.075 | 100.7% | 10.1% |
| cross-project | kubernetes | 200 | 10.0% | 11.5% | 11.5% | 0.107 | 95.6% | 11.5% |
| cross-project | nodejs | 30 | 6.7% | 6.7% | 6.7% | 0.067 | 96.8% | 0.0% |
| cross-project | rust-by-example | 94 | 22.3% | 23.4% | 23.4% | 0.229 | 82.8% | 17.0% |
| cross-project | vite | 187 | 15.5% | 16.6% | 16.6% | 0.160 | 91.8% | 16.6% |
| cross-project | vue | 199 | 15.1% | 18.1% | 18.1% | 0.165 | 98.0% | 24.1% |

### annotation 別（合成データは主要結果と分けて読む）

| エンジン | グループ | 件数 | Top-1 | Top-3 | Top-5 | MRR | MinCER (micro) | 誤変換率 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| role-only | cross-checked | 44 | 6.8% | 6.8% | 6.8% | 0.068 | 97.8% | 15.9% |
| role-only | derived | 383 | 6.8% | 6.8% | 6.8% | 0.068 | 94.8% | 2.3% |
| role-only | silver-llm | 482 | 11.4% | 11.8% | 11.8% | 0.116 | 92.2% | 6.6% |
| kotoscope-project | cross-checked | 44 | 25.0% | 27.3% | 27.3% | 0.261 | 76.1% | 52.3% |
| kotoscope-project | derived | 383 | 9.1% | 10.7% | 10.7% | 0.099 | 123.4% | 42.0% |
| kotoscope-project | silver-llm | 482 | 44.0% | 47.9% | 47.9% | 0.459 | 50.3% | 24.5% |
| cross-project | cross-checked | 44 | 20.5% | 20.5% | 20.5% | 0.205 | 85.9% | 20.5% |
| cross-project | derived | 383 | 5.7% | 6.8% | 6.8% | 0.063 | 104.0% | 14.4% |
| cross-project | silver-llm | 482 | 17.8% | 19.5% | 19.5% | 0.186 | 90.0% | 15.4% |

## 比較（基準: role-only、909 件、ケース集合 `63d58b6ff211775749cff822519827a2abfb75ceefcaf40788aa799b185e8cb7`）

| エンジン | Acc@1 | MRR | MinCER (micro) | KSR | 誤爆（件） | 改善（件） | 誤爆率 | McNemar p | ΔAcc@1 95% CI |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| role-only | 9.2% | 0.094 | 93.5% | 47.1% | 0 | 0 | 0.0% | 1.0000 | [0.0%, 0.0%] |
| kotoscope-project | 28.4% | 0.298 | 80.6% | 47.1% | 11 | 185 | 1.2% | 0.0000 | [16.2%, 21.8%] |
| cross-project | 12.9% | 0.135 | 95.4% | 41.8% | 8 | 41 | 0.9% | 0.0000 | [2.3%, 5.1%] |

## 読み生成

| 方式 | グループ | 件数 | Top-1 | Top-3 | Top-5 | MRR | 空出力 | 不正な候補 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| kotoscope-reading | 全体 | 1109 | 92.5% | 94.7% | 94.8% | 0.936 | 0 | 0 |
| kotoscope-reading | in_lexicon | 194 | 97.4% | 99.0% | 99.0% | 0.982 | 0 | 0 |
| kotoscope-reading | out_of_lexicon | 915 | 91.5% | 93.8% | 93.9% | 0.926 | 0 | 0 |
| kotoscope-reading | kind=abbreviation | 99 | 96.0% | 98.0% | 98.0% | 0.970 | 0 | 0 |
| kotoscope-reading | kind=command | 11 | 81.8% | 81.8% | 81.8% | 0.818 | 0 | 0 |
| kotoscope-reading | kind=file_path | 8 | 87.5% | 87.5% | 87.5% | 0.875 | 0 | 0 |
| kotoscope-reading | kind=identifier | 223 | 84.3% | 87.4% | 87.4% | 0.857 | 0 | 0 |
| kotoscope-reading | kind=tech_term | 463 | 100.0% | 100.0% | 100.0% | 1.000 | 0 | 0 |
| kotoscope-reading | kind=unknown | 305 | 86.6% | 91.5% | 91.8% | 0.890 | 0 | 0 |

## 用語抽出

| システム | プロジェクト | 正解語数 | 予測語数 | Precision | Recall | F1 | P@50 | P@100 | P@500 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| kotoscope-context[angular] | angular | 198 | 3050 | 2.8% | 42.4% | 5.2% | 34.0% | 26.0% | 11.8% |
| kotoscope-context[kubernetes] | kubernetes | 198 | 3001 | 2.6% | 39.9% | 4.9% | 36.0% | 26.0% | 10.2% |
| kotoscope-context[nodejs] | nodejs | 30 | 3052 | 0.1% | 6.7% | 0.1% | 0.0% | 1.0% | 0.4% |
| kotoscope-context[rust-by-example] | rust-by-example | 92 | 985 | 3.9% | 41.3% | 7.1% | 10.0% | 7.0% | 5.4% |
| kotoscope-context[vite] | vite | 185 | 3005 | 2.5% | 40.5% | 4.7% | 40.0% | 28.0% | 10.6% |
| kotoscope-context[vue] | vue | 194 | 3002 | 1.4% | 22.2% | 2.7% | 26.0% | 21.0% | 7.2% |

