# KotoScope-Bench レポート

- スキーマ: `kotoscope-bench.report.v1`
- ラベル: kotoscope benchmark run --split dev
- git commit: `a961aad6fe366acaa3c41accd5819246e06e00ed`
- データセット: kotoscope-bench 0.1.0
  - `conversion.jsonl` sha256 `24a0cfd68bd972c423ac507447ddd71a0afd75e45de5156544bd2162285d1874`
  - `terms.jsonl` sha256 `d4661ecc2e0fa7b80c4bbdeaabd293dcc0c5f86743ba13d61c5e36dd49cb9d79`
- 環境: macos / aarch64、論理 CPU 16、CPU Apple M4 Max、rustc 1.93.1 (01f6ddf75 2026-02-11)、ビルド release（kotoscope-bench 0.1.0）
- リーク検査: 問題なし
- 辞書の由来（SameProject）: project[astro]。辞書のプロジェクト [astro]、評価のプロジェクト [astro]、問題なし
- 辞書の由来（CrossProject）: project[biome]→astro。辞書のプロジェクト [biome]、評価のプロジェクト [astro]、問題なし
- 辞書の由来（SameProject）: project[biome]。辞書のプロジェクト [biome]、評価のプロジェクト [biome]、問題なし
- 辞書の由来（CrossProject）: project[react]→biome。辞書のプロジェクト [react]、評価のプロジェクト [biome]、問題なし
- 辞書の由来（SameProject）: project[react]。辞書のプロジェクト [react]、評価のプロジェクト [react]、問題なし
- 辞書の由来（CrossProject）: project[tauri]→react。辞書のプロジェクト [tauri]、評価のプロジェクト [react]、問題なし
- 辞書の由来（SameProject）: project[tauri]。辞書のプロジェクト [tauri]、評価のプロジェクト [tauri]、問題なし
- 辞書の由来（CrossProject）: project[astro]→tauri。辞書のプロジェクト [astro]、評価のプロジェクト [tauri]、問題なし

## かな漢字変換

- role-only: ケース集合 `f654b1a1d7a1f338181eef4444bd067b8746d1a7b8655bcc901e1e260eb71c6e`、設定 `d05c473435da3250a3e2d36880078c1d74475006d6828e5d0ed964546b471636`（max_rank 10、打鍵モデル Romaji）
- kotoscope-project: ケース集合 `f654b1a1d7a1f338181eef4444bd067b8746d1a7b8655bcc901e1e260eb71c6e`、設定 `d05c473435da3250a3e2d36880078c1d74475006d6828e5d0ed964546b471636`（max_rank 10、打鍵モデル Romaji）
- cross-project: ケース集合 `f654b1a1d7a1f338181eef4444bd067b8746d1a7b8655bcc901e1e260eb71c6e`、設定 `d05c473435da3250a3e2d36880078c1d74475006d6828e5d0ed964546b471636`（max_rank 10、打鍵モデル Romaji）

| エンジン | 件数 | Top-1 | Top-3 | Top-5 | Acc@1 95% CI | MRR | MinCER (micro) | 誤変換率 | 候補なし | KSR | 到達不能 | p50 µs | p95 µs | p99 µs |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| role-only | 686 | 10.1% | 10.3% | 10.3% | [7.9%, 12.4%] | 0.102 | 92.2% | 7.3% | 82.7% | 42.9% | 609 | 0.2 | 0.6 | 0.8 |
| kotoscope-project | 686 | 29.0% | 33.4% | 33.4% | [25.5%, 32.7%] | 0.312 | 79.4% | 31.2% | 39.8% | 43.5% | 433 | 0.7 | 2.6 | 5.2 |
| cross-project | 686 | 15.2% | 16.6% | 16.6% | [12.5%, 17.8%] | 0.159 | 93.4% | 17.6% | 67.2% | 38.4% | 568 | 0.4 | 1.2 | 3.0 |

### カテゴリ別

| エンジン | グループ | 件数 | Top-1 | Top-3 | Top-5 | MRR | MinCER (micro) | 誤変換率 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| role-only | project_terms | 686 | 10.1% | 10.3% | 10.3% | 0.102 | 92.2% | 7.3% |
| kotoscope-project | project_terms | 686 | 29.0% | 33.4% | 33.4% | 0.312 | 79.4% | 31.2% |
| cross-project | project_terms | 686 | 15.2% | 16.6% | 16.6% | 0.159 | 93.4% | 17.6% |

### プロジェクト別

| エンジン | グループ | 件数 | Top-1 | Top-3 | Top-5 | MRR | MinCER (micro) | 誤変換率 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| role-only | astro | 199 | 12.6% | 13.1% | 13.1% | 0.128 | 89.5% | 6.5% |
| role-only | biome | 92 | 10.9% | 10.9% | 10.9% | 0.109 | 91.1% | 7.6% |
| role-only | react | 200 | 7.0% | 7.0% | 7.0% | 0.070 | 96.1% | 7.0% |
| role-only | tauri | 195 | 10.3% | 10.8% | 10.8% | 0.105 | 91.7% | 8.2% |
| kotoscope-project | astro | 199 | 35.2% | 40.7% | 40.7% | 0.379 | 72.1% | 29.1% |
| kotoscope-project | biome | 92 | 27.2% | 31.5% | 31.5% | 0.292 | 82.2% | 28.3% |
| kotoscope-project | react | 200 | 22.0% | 24.0% | 24.0% | 0.230 | 91.0% | 36.0% |
| kotoscope-project | tauri | 195 | 30.8% | 36.4% | 36.4% | 0.336 | 74.8% | 29.7% |
| cross-project | astro | 199 | 22.6% | 24.6% | 24.6% | 0.236 | 85.4% | 14.6% |
| cross-project | biome | 92 | 16.3% | 17.4% | 17.4% | 0.168 | 95.0% | 19.6% |
| cross-project | react | 200 | 9.5% | 10.0% | 10.0% | 0.098 | 102.2% | 21.5% |
| cross-project | tauri | 195 | 12.8% | 14.9% | 14.9% | 0.138 | 92.7% | 15.9% |

### annotation 別（合成データは主要結果と分けて読む）

| エンジン | グループ | 件数 | Top-1 | Top-3 | Top-5 | MRR | MinCER (micro) | 誤変換率 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| role-only | cross-checked | 69 | 18.8% | 21.7% | 21.7% | 0.203 | 79.1% | 14.5% |
| role-only | derived | 283 | 3.2% | 3.2% | 3.2% | 0.032 | 98.9% | 4.9% |
| role-only | silver-llm | 334 | 14.1% | 14.1% | 14.1% | 0.141 | 89.2% | 7.8% |
| kotoscope-project | cross-checked | 69 | 43.5% | 49.3% | 49.3% | 0.464 | 56.7% | 29.0% |
| kotoscope-project | derived | 283 | 2.5% | 3.5% | 3.5% | 0.029 | 126.5% | 39.9% |
| kotoscope-project | silver-llm | 334 | 48.5% | 55.4% | 55.4% | 0.519 | 48.2% | 24.3% |
| cross-project | cross-checked | 69 | 33.3% | 34.8% | 34.8% | 0.341 | 69.2% | 26.1% |
| cross-project | derived | 283 | 3.2% | 3.2% | 3.2% | 0.032 | 109.5% | 15.9% |
| cross-project | silver-llm | 334 | 21.6% | 24.3% | 24.3% | 0.229 | 85.3% | 17.4% |

## 比較（基準: role-only、686 件、ケース集合 `f654b1a1d7a1f338181eef4444bd067b8746d1a7b8655bcc901e1e260eb71c6e`）

| エンジン | Acc@1 | MRR | MinCER (micro) | KSR | 誤爆（件） | 改善（件） | 誤爆率 | McNemar p | ΔAcc@1 95% CI |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| role-only | 10.1% | 0.102 | 92.2% | 42.9% | 0 | 0 | 0.0% | 1.0000 | [0.0%, 0.0%] |
| kotoscope-project | 29.0% | 0.312 | 79.4% | 43.5% | 5 | 135 | 0.7% | 0.0000 | [15.7%, 22.0%] |
| cross-project | 15.2% | 0.159 | 93.4% | 38.4% | 5 | 40 | 0.7% | 0.0000 | [3.1%, 7.0%] |

## 読み生成

| 方式 | グループ | 件数 | Top-1 | Top-3 | Top-5 | MRR | 空出力 | 不正な候補 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| kotoscope-reading | 全体 | 754 | 94.2% | 96.3% | 96.6% | 0.952 | 0 | 0 |
| kotoscope-reading | in_lexicon | 183 | 97.3% | 98.9% | 98.9% | 0.981 | 0 | 0 |
| kotoscope-reading | out_of_lexicon | 571 | 93.2% | 95.4% | 95.8% | 0.943 | 0 | 0 |
| kotoscope-reading | kind=abbreviation | 69 | 100.0% | 100.0% | 100.0% | 1.000 | 0 | 0 |
| kotoscope-reading | kind=command | 9 | 100.0% | 100.0% | 100.0% | 1.000 | 0 | 0 |
| kotoscope-reading | kind=file_path | 13 | 69.2% | 92.3% | 92.3% | 0.782 | 0 | 0 |
| kotoscope-reading | kind=identifier | 136 | 87.5% | 92.6% | 93.4% | 0.901 | 0 | 0 |
| kotoscope-reading | kind=tech_term | 315 | 100.0% | 100.0% | 100.0% | 1.000 | 0 | 0 |
| kotoscope-reading | kind=unknown | 212 | 89.2% | 92.0% | 92.5% | 0.907 | 0 | 0 |

## 用語抽出

| システム | プロジェクト | 正解語数 | 予測語数 | Precision | Recall | F1 | P@50 | P@100 | P@500 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| kotoscope-context[astro] | astro | 197 | 3046 | 2.6% | 39.6% | 4.8% | 54.0% | 37.0% | 10.8% |
| kotoscope-context[biome] | biome | 90 | 3055 | 1.0% | 34.4% | 2.0% | 22.0% | 15.0% | 4.4% |
| kotoscope-context[react] | react | 198 | 3015 | 1.9% | 28.8% | 3.5% | 16.0% | 11.0% | 5.0% |
| kotoscope-context[tauri] | tauri | 190 | 3009 | 2.7% | 42.1% | 5.0% | 34.0% | 24.0% | 10.2% |

