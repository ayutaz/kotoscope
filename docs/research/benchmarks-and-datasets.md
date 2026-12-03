# KotoScope 評価設計のための調査：ベンチマーク・データセット・評価指標・比較手段

- 調査日：2026-12-03
- 方針：一次情報（論文 PDF、GitHub の LICENSE / README / ソース、Hugging Face のカード、公式配布ページ）で確かめた。確かめられなかったことは「未確認」と書く。
- 「実測」と書いたものは、この調査の中で手元（Apple M4 Max / 64GB / macOS 26 / Xcode 26.0.1 / Swift 6.2）で実際に動かした結果。

---

## 0. 要約

| 区分 | 結論 |
|---|---|
| そのまま使える既存ベンチ | **AJIMEE-Bench**（200件、CC BY-SA 3.0）と **Mozc の quality regression test**（BSD-3-Clause）。どちらも再配布できるが、条件（継承・表示）を守る。プロジェクト固有用語はほぼ含まない。 |
| 固有用語の評価 | 既存の公開ベンチは見つからない。**KotoScope-Bench を自作する**必要がある。素材は CC BY 4.0 / MIT / Apache-2.0 の日本語技術文書リポジトリ（Kubernetes 日本語版、ja.react.dev、Vue 日本語版、js-primer、Vite 日本語版など）。 |
| 使えないデータ | BCCWJ（契約が必要、再配布不可）。Qiita / Zenn の記事本文（個別の許諾がない限り再配布不可）。 |
| CLI での比較 | **azooKey の `anco evaluate`** が最も現実的。手元で 116 秒でビルドでき、評価 JSON の各項目に `user_dictionary` を書けるので、「辞書なし」と「辞書あり」を同じエンジン・同じ設定で比べられる（実測）。Mozc は `converter_main` / `quality_regression_main` があるが Bazel ビルドが必要（CI では 35〜50 分）。 |

---

## 1. 既存の IME 評価ベンチ・評価データ

### 1.1 AJIMEE-Bench（azooKey）

出典：<https://github.com/azooKey/AJIMEE-Bench>（README・`utils.py`・`JWTD_v2/v1/evaluation_items.json` を取得して確認。最終コミット 401666c、2025-01-13）

| 項目 | 内容 |
|---|---|
| 正式名 | AJIMEE-Bench (Advanced Japanese IME Evaluation Benchmark)、通称「味見ベンチ」 |
| 件数 | **200 件**（実測：`evaluation_items.json` の配列長 200）。README によれば 100 件が「左文脈付きかな漢字変換」、100 件が「文脈なしかな漢字変換」。実測でも `context_text` が空でないものは 100 件。長い入力を分割した `splitted_input_for_limited_input_length` を持つのは 33 件（実測）。 |
| 元データ | 京都大学「日本語Wikipedia入力誤りデータセット (v2)」（JWTD v2）のテストデータから、`kanji-conversion_a` 型の誤りを含む項目を 200 件抽出（README：「全体の約20%にあたります」）。 |
| 作り方 | 一部を切り出して変換対象にし、読みを推定して入力にする。README：「入力（読み）及び区切りの妥当性を人手でチェック・修正し、変換候補が一意に定まらない場合は許容解を列挙しました」。 |
| 形式 | JSON 配列。各要素は `index`（元データの行番号）、`context_text`（左文脈）、`input`（**カタカナ**の読み）、`expected_output`（許容解のリスト）、`original_text`、`splitted_input_for_limited_input_length`。 |
| ライセンス | データ：README に「**ライセンスは元データに準拠し、CC-BY-SA 3.0に従います**」。評価コード（`utils.py`・`test_utils.py`）：「ライセンスはCC0 1.0 Universalです」。GitHub の license 欄は未設定（API では `license: null`）。 |
| 再配布 | CC BY-SA 3.0 なので、表示（出典）と同一ライセンスでの継承を守れば再配布・改変できる。KotoScope-Bench に混ぜて配ると、混ぜた部分は CC BY-SA 3.0 の継承を受ける点に注意（別ファイルに分けて配るのが安全）。 |
| 指標 | `utils.py` に実装：**CER**（`Levenshtein.distance(reference, hypothesis) / len(reference)`）、**MinCER**（許容解のうち最小の CER）、**Accuracy@1**（1位の候補が許容解に含まれれば 1）。 |
| 既知の問題 | オープンな issue が 2 件：「JWTD_v2/v1 の許容解不足・文脈不足・原文由来の誤記について」、「fix: 漏れている許容解の追加」（<https://github.com/azooKey/AJIMEE-Bench/issues>）。許容解の漏れがあるので、Accuracy@1 は低めに出る可能性がある。 |
| 論文 | 研究論文としては出ていない。YOMI-Bench の論文（NLP2026）に「研究論文としては発表されていないものの，かな文字から漢字への変換を扱う AJIMEE-Bench も公開されている」とある（<https://www.anlp.jp/proceedings/annual_meeting/2026/pdf_dir/Q4-12.pdf>）。IPA 未踏の成果報告で、Zenzai が既存の日本語入力システムより高い値を示したと報告（<https://www.ipa.go.jp/jinzai/mitou/it/2024/nl10bi0000006qh1-att/seikashosai-ok-3.pdf>、数値は本調査で未確認）。 |
| KotoScope での使い道 | **一般変換の退行テスト**に使う（KotoScope 辞書を入れても一般文の変換精度が落ちないことの確認）。プロジェクト固有用語の評価には使えない。 |

### 1.2 Mozc の評価データ

出典：<https://github.com/google/mozc/tree/master/src/data/test/quality_regression_test>、<https://github.com/google/mozc/blob/master/src/converter/quality_regression_util.cc>、<https://github.com/google/mozc/blob/master/LICENSE>

| ファイル | 件数（コメント行を除く、実測） | 内容 |
|---|---|---|
| `src/data/test/quality_regression_test/oss.tsv` | 500 | 不具合報告（ラベル `oss_issue12` など）由来の回帰テスト。例：`これはうれしいごさんです	.*誤算.*	Conversion Match` |
| `src/data/test/quality_regression_test/regression.tsv` | 183 | 一般語の回帰テスト。例：`ごたんとうしゃ	ご担当者	Conversion Expected` |
| `src/data/test/quality_regression_test/myoji.tsv` | 50,612 | 名字の予測テスト。先頭行のコメント：「Extracted from third_party/myoji_yurai/myoji_yurai_all.def」。例：`myoji	あい	安居	Prediction Expected	30` |
| `src/data/dictionary_oss/evaluation.tsv` | 683 行（ヘッダ込み 684） | 上記テストを OSS 辞書で実行した結果。列は `status / input / output / command / argument / version`。例：`OK:	これはうれしいごさんです	これは嬉しい誤算です	Conversion Match	.*誤算.*	2.26.4423` |

- **形式**：TSV。列は `label / key（ひらがなの読み） / value（期待値） / command / （任意で順位など）`。
- **command の種類**（`quality_regression_util.cc` で定義）：`Conversion Expected` / `Conversion Not Expected` / `Conversion Match`（正規表現が一致）/ `Conversion Not Match` / `ReverseConversion Expected` / `Prediction Expected` / `Suggestion Expected` / `ZeroQuery Expected` と、それぞれの `Not` 版。`Conversion Expected 2` のように数字を付けると「上位 N 位以内」の意味になる（`regression.tsv` に `おだい	お題	Conversion Expected 2` がある）。
- **ライセンス**：リポジトリの `LICENSE` は BSD-3-Clause（Google）。`quality_regression_test/BUILD.bazel` も BSD ヘッダと `licenses(["notice"])`。ただし `LICENSE` は `src/data/dictionary*` に IPAdic（NAIST）の条項と沖縄辞書（Public Domain）の条項を別途付けている。GitHub の license 判定は `NOASSERTION`（複数ライセンスが混在するため）。
- **注意**：`myoji.tsv` の元になった `third_party/myoji_yurai` は OSS リポジトリに含まれておらず、元データのライセンスは**未確認**。再配布するなら `oss.tsv` と `regression.tsv` に絞るのが安全。
- **KotoScope での使い道**：命令の書式（`Conversion Expected N` / `Not Expected`）は、KotoScope-Bench の「上位 N 位以内に入るべき」「出てはいけない誤変換」を書く形式としてそのまま借りられる。

### 1.3 azooKey / Zenzai（zenz）の評価データ

- **AzooKeyKanaKanjiConverter**（MIT、<https://github.com/azooKey/AzooKeyKanaKanjiConverter>）：評価用の CLI `anco evaluate` を持つ（§4.1）。評価データそのものはリポジトリ同梱ではなく、AJIMEE-Bench が公開の評価データにあたる。
- **既定の辞書**：`azooKey_dictionary_storage`（Apache-2.0、<https://github.com/azooKey/azooKey_dictionary_storage>、サブモジュールの LICENSE を実物で確認）。
- **zenz モデル**：Hugging Face の `Miwa-Keita/zenz-v1-checkpoints`、`zenz-v2-gguf`、`zenz-v2.5-small` などは cc-by-sa-4.0 のタグが付いている（<https://huggingface.co/Miwa-Keita>）。各モデルの詳細は §2.3。

### 1.4 ほかに見つかった評価系

- **YOMI-Bench**（三林・高村・谷中、NLP2026、<https://www.anlp.jp/proceedings/annual_meeting/2026/pdf_dir/Q4-12.pdf>）：LLM の日本語の読み能力を測る。タスクは「読み推定」「押韻選択」「押韻生成」の 3 つ。常用漢字表（2,136 字）から、読みが 1 つの漢字 100 字と読みが 2 つ以上の漢字 100 字を選ぶ。読み推定は「抽出した読みが正解の読みと完全に一致する場合にのみスコアを 1 点とし，データ数で割ることで正解率を算出」。論文本文は CC BY 4.0。データは「再現性の確保および研究利用を目的として公開予定」とあり、**公開状況は未確認**。
- **akaza**（MIT、<https://github.com/akaza-im/akaza>）：`akaza-data evaluate --corpus corpus.txt` を持ち、NLP2011 の徳永・岡野原の論文にある **LCS ベースの精度・再現率**で評価する（`akaza-data/src/subcmd/evaluate.rs` のコメント「なぜこうしているかというと、mozc の論文にのっている BLEU を使用する方式より実装が楽だからです!」）。

---

## 2. コーパス・辞書・周辺データセットのライセンス

<!-- SUBAGENT_DATA -->

---

## 3. IME 評価指標の定義

<!-- SUBAGENT_METRICS -->

---

## 4. 既存のかな漢字変換エンジンを CLI で動かす手段（macOS）

<!-- ENGINES -->

---

## 5. KotoScope-Bench の設計案

<!-- DESIGN -->
