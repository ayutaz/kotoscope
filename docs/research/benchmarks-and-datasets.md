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
| 使えないデータ | BCCWJ（有償契約が必要、第三者への提供は不可）。Qiita / Zenn の記事本文（利用規約上、再配布できない）。KWDLC はライセンスが未確認。 |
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
| 論文 | 研究論文としては出ていない。YOMI-Bench の論文（NLP2026）に「研究論文としては発表されていないものの，かな文字から漢字への変換を扱う AJIMEE-Bench も公開されている」とある（<https://www.anlp.jp/proceedings/annual_meeting/2026/pdf_dir/Q4-12.pdf>）。IPA 未踏の評価書は「既存システムを大きく上回る変換精度」と述べるだけで、数値はない（<https://www.ipa.go.jp/jinzai/mitou/it/2024/nl10bi0000006qh1-att/hyouka-ok-3.pdf>）。同じ構築手順のデータで測った値は NLP2025 P1-19 にある（§3.2）。 |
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
- **zenz モデル**：すべて CC BY-SA 4.0（§2.2）。学習データの zenz-v2.5-dataset は §2.1。

### 1.4 ほかに見つかった評価系

- **YOMI-Bench**（三林・高村・谷中、NLP2026、<https://www.anlp.jp/proceedings/annual_meeting/2026/pdf_dir/Q4-12.pdf>）：LLM の日本語の読み能力を測る。タスクは「読み推定」「押韻選択」「押韻生成」の 3 つ。常用漢字表（2,136 字）から、読みが 1 つの漢字 100 字と読みが 2 つ以上の漢字 100 字を選ぶ。読み推定は「抽出した読みが正解の読みと完全に一致する場合にのみスコアを 1 点とし，データ数で割ることで正解率を算出」。論文本文は CC BY 4.0。予稿の時点ではデータは「再現性の確保および研究利用を目的として公開予定」だった。その後、arXiv 版（2607.00664、7 サブタスク・1,290 問）とデータ <https://github.com/benchmark-release/YOMI-Bench>（README に CC BY-SA 4.0）が公開されている（§2.4）。
- **akaza**（MIT、<https://github.com/akaza-im/akaza>）：`akaza-data evaluate --corpus corpus.txt` を持ち、NLP2011 の徳永・岡野原の論文にある **LCS ベースの精度・再現率**で評価する（`akaza-data/src/subcmd/evaluate.rs` のコメント「なぜこうしているかというと、mozc の論文にのっている BLEU を使用する方式より実装が楽だからです!」）。

---

## 2. コーパス・辞書・周辺データセットのライセンス

凡例：「再配布」は、評価セットに組み込んで配れるかどうか。SA は「同じライセンスで継承」の条件があること。

### 2.1 かな漢字変換の研究で使われるコーパス

| データ | 規模・形式 | ライセンス・条件 | 再配布 | 出典 |
|---|---|---|---|---|
| **BCCWJ**（現代日本語書き言葉均衡コーパス） | 約 1 億語 | 有償の利用契約（2 年の自動更新）。料金（税別）はアカデミックで学生 2.5 万円、学生以外 5 万円。一般 20 万円。商業は 40 万〜800 万円。Q&A に「第三者に貸すことはできません」、派生物を第三者に出す人は「2年ごとに契約更新」とある。 | **不可**（契約者の中だけで使う。契約書本文の条項は非公開で未確認） | <https://clrd.ninjal.ac.jp/bccwj/subscription.html>、<https://clrd.ninjal.ac.jp/bccwj/fee.html>、<https://clrd.ninjal.ac.jp/bccwj/qa.html> |
| 京都大学テキストコーパス | 注釈だけを配る。原文は含まない（"This repository does not include original sentences but include only annotation information"）。原文の復元には毎日新聞 1995 の CD-ROM が要る。 | SPDX の表示なし | 原文は不可 | <https://github.com/ku-nlp/KyotoCorpus> |
| KWDLC | 5,127 文書、15,381 文。KNP 形式で読みあり。 | LICENSE ファイルなし。README に「著作権者の許諾を得ていない」旨の記載あり。 | **未確認**（問い合わせが必要） | <https://github.com/ku-nlp/KWDLC> |
| **JWTD v2**（日本語 Wikipedia 入力誤りデータセット） | 95MB | 「このデータセットのライセンスは、日本語Wikipediaのライセンスと同じ、CC-BY-SA 3.0に従います。」 | 可（SA） | <https://nlp.ist.i.kyoto-u.ac.jp/?日本語Wikipedia入力誤りデータセット> |
| 日本語 Wikipedia | — | 投稿は CC BY-SA 4.0（2023-06-07 発効の利用規約）。古いダンプ由来のデータは 3.0 表記が多い。 | 可（SA） | <https://foundation.wikimedia.org/wiki/Policy:Terms_of_Use>、<https://ja.wikipedia.org/wiki/Wikipedia:ウィキペディアを二次利用する> |
| **zenz-v2.5-dataset**（Wikipedia 由来の読み付きデータ） | カードの記載は「約190Mペアの『左文脈-入力-変換結果』」。JSONL で、項目は `input`（カタカナ）、`output`、`left_context`。`train_wikipedia.jsonl` が 4.1GB、`train_llm-jp-corpus-v3.jsonl` が 32.4GB。 | 既定は CC BY-SA 4.0。llm-jp-corpus v3 由来の部分（CC-MAIN-2023-40）は ODC-BY と Common Crawl の利用規約に従う。読みは MeCab と ipadic-NEologd で推定し、「読み揺らし」を加えている。カードの注意書きでは、読みの正確さは重視していない。 | 可（SA と ODC-BY）。ただし読みの正確さが保証されないので、**評価の正解には不向き** | <https://huggingface.co/datasets/Miwa-Keita/zenz-v2.5-dataset> |
| **llm-jp-corpus v3** | 2.7TB、1.7T トークン | 部分ごとに異なる。ja_cc は ODC-BY と Common Crawl の規約。KAKEN と WARP は CC BY 4.0。Wikipedia は CC BY-SA 3.0。Dolma は ODC-BY。Stack はリポジトリごと。 | 可（部分ごとの条件に従う） | <https://gitlab.llm-jp.nii.ac.jp/datasets/llm-jp-corpus-v3> |
| CC-100 (ja) | 15GB | "No claims of intellectual property are made on the work of preparation of the corpus." 元の Web 文書の権利は別問題。 | 未確認（元文書の権利が残る） | <https://data.statmt.org/cc-100/> |

### 2.2 zenz（Zenzai のモデル）

- Hugging Face の API で見ると、zenz-v1、v2-gguf、v2.5-{xsmall,small,medium}、v3-small-gguf、v3.1-{small,xsmall}、v3.2-{small,xsmall}-gguf はすべて **cc-by-sa-4.0**。例：<https://huggingface.co/Miwa-Keita/zenz-v2.5-small>
- 基盤のモデルは `ku-nlp/gpt2-small-japanese-char`（CC BY-SA 4.0）。
- v3 系のカードには学習データや評価値の記載がない。

### 2.3 日本語の固有表現抽出（NER）データセット

| データ | 規模・形式 | ライセンス | 読み | 出典 |
|---|---|---|---|---|
| ストックマーク ner-wikipedia-dataset | v2.0 は 5,343 文（v1.0 は 3,926 文）。`ner.json`（text と entities[name, span, type]）。種別は 8（製品名 1,215 件など）。 | **CC BY-SA 3.0**（LICENSE.md に「商用利用も可能」。GitHub の判定は NOASSERTION） | なし | <https://github.com/stockmarkteam/ner-wikipedia-dataset> |
| llm-book/ner-wikipedia-dataset | 上の v2.0 を取りに行く読み込みスクリプトだけ。8:1:1 に分割（seed=42）。 | CC BY-SA 3.0 | なし | <https://huggingface.co/datasets/llm-book/ner-wikipedia-dataset> |
| **ku-nlp WikipediaAnnotatedCorpus** | 3,979 文書、9,419 文、固有表現 15,902。KNP 形式。 | **CC BY-SA 4.0**（README に明記） | **あり** | <https://github.com/ku-nlp/WikipediaAnnotatedCorpus> |
| KWDLC | 固有表現 8,363（IREX 基準） | 未確認（§2.1） | あり | <https://github.com/ku-nlp/KWDLC> |
| GSK2014-A 拡張固有表現タグ付きコーパス | BCCWJ と毎日新聞 '95 への注釈（のべ約 34 万）。本文は含まない。 | 誓約書が必要、有償（非会員 33,000 円）。商用・再配布は未確認。 | 未確認 | <https://www.gsk.or.jp/catalog/gsk2014-a/> |
| WikiANN ja（PAN-X） | train 2 万、validation 1 万、test 1 万。自動で付けたデータ。 | HF の表示は unknown（未確認） | なし | <https://huggingface.co/datasets/unimelb-nlp/wikiann> |
| MultiCoNER v1 / v2 | **日本語を含まない** | v2 は CC BY 4.0 | — | <https://huggingface.co/datasets/MultiCoNER/multiconer_v2> |

- KotoScope での使い道：**用語抽出器の評価**には使える（「製品名」「組織名」などの種別）。ただし読みを持つのは ku-nlp の 2 つだけで、そのうちライセンスがはっきりしているのは WikipediaAnnotatedCorpus（CC BY-SA 4.0）だけ。

### 2.4 読み推定・G2P・英語→カタカナ

| データ | 規模・形式 | ライセンス | 出典 |
|---|---|---|---|
| **JMdict / JMnedict** | JMdict_e は 219,369 エントリ、JMnedict は 743,692 エントリ（2026-12-03 の版を数えた値）。XML（EDICT 形式もあり）。 | **CC BY-SA 4.0**。商用可。SA と表示が必要。同梱する場合はライセンス文書を添付。3.0 から変わった時期は未確認。 | <https://www.edrdg.org/edrdg/licence.html> |
| Wikidata のラベル（英語 / 日本語） | 英語ラベルとカタカナの日本語ラベルの対を自分で抽出できる | **CC0** | <https://www.wikidata.org/wiki/Wikidata:Licensing> |
| wanasit/katakana `data.csv` | 114,888 対（DBpedia の ja / en を Wikidata ID で結合） | LICENSE なし（未確認） | <https://github.com/wanasit/katakana> |
| bep-eng.dic | 約 47,248 行（英単語とカタカナ） | CPAN 同梱版の先頭行は「# License GPL」。原典のライセンスは未確認。 | <https://cpan.metacpan.org/authors/id/M/MA/MASH/Lingua-JA-Yomi-0.01.tar.gz> |
| alkana | bep-eng.dic 由来 | GPL-2.0（2021 年以降更新なし） | <https://github.com/cod-sushi/alkana.py> |
| mecab-ipadic-NEologd | 読みは主にはてなキーワード由来 | Apache-2.0（README。GitHub の判定は NOASSERTION）。最終更新は 2020-09。 | <https://github.com/neologd/mecab-ipadic-neologd> |
| UniDic（cwj / csj） | 最新は 202512 版 | GPL-2.0 / LGPL-2.1 / BSD-3-Clause の三重ライセンス、商用可 | <https://clrd.ninjal.ac.jp/unidic/en/commerce_use_en.html> |
| naist-jdic（pyopenjtalk） | — | BSD-3-Clause（pyopenjtalk は MIT） | <https://github.com/r9y9/open_jtalk/blob/master/src/mecab-naist-jdic/COPYING> |
| jsut-label | JSUT BASIC5000 の手作業のカナ読み | 元の文ごとに CC BY-SA 3.0 / CC BY 2.0 / CC BY-SA 4.0 が混在 | <https://github.com/sarulab-speech/jsut-label> |
| **Joyo Kanji Yomi Benchmark**（SB Intuitions） | 常用漢字 2,136 字、例文 13,095 文に文全体のカタカナ読み | **MIT** | <https://huggingface.co/datasets/sbintuitions/joyo-kanji-yomi-benchmark> |
| YOMI-Bench | arXiv 版（2607.00664）は 7 サブタスク、合計 1,290 問 | README は CC BY-SA 4.0（GitHub の判定は null） | <https://github.com/benchmark-release/YOMI-Bench> |
| hpprc/jawiki-yomi | 2,823 件 | CC BY-SA 4.0。読みは LLM の生成なので正解には不向き | <https://huggingface.co/datasets/hpprc/jawiki-yomi> |

- KotoScope での使い道：読みの推定器（§5.3 の方式 A・E）の**精度確認**には、Joyo Kanji Yomi Benchmark（MIT）と jsut-label が使える。英語→カタカナの辞書を同梱して配るなら Wikidata（CC0）から自分で作るのが一番縛りが緩い。JMdict は SA、bep-eng / alkana は GPL なので、組み込んで配る場合は条件に注意する。

### 2.5 日英混在（英字の技術用語を含む日本語）の評価データ

- **IME 評価用で、商用利用と再配布の両方ができる公開データは見つからなかった。**
  - AJIMEE-Bench：200 件のうち英字を含むのは 7 件、入力に英字を含むものは 0 件。
  - Mozc の回帰テスト：英字混じりの入力は各ファイル 1〜4 件程度（例：`usbさす → USB挿す`）。
- 日英のコードスイッチングの研究データは、音声寄りか、非商用か、合成のどれか：
  - JECS（テキストは CC BY 3.0、音声は非商用）<https://sites.google.com/site/shinnosuketakamichi/research-topics/jecs_corpus>
  - CS-FLEURS（CC BY-NC 4.0）<https://huggingface.co/datasets/byan/cs-fleurs>
  - SwitchLingua（CC BY-NC 4.0、利用には同意が必要）<https://huggingface.co/datasets/Shelton1013/SwitchLingua_text>
- 探した範囲：HF の検索（code-switching japanese、kana-kanji、japanese ime、katakana）、GitHub のリポジトリ検索、言語処理学会・ACL・arXiv の Web 検索。言語処理学会の予稿集を全巻通して見てはいないので、網羅できたかは未確認。

### 2.6 技術文書（プロジェクト固有用語の素材）

| 素材 | 規模 | ライセンス | 再配布 | 出典 |
|---|---|---|---|---|
| Qiita の記事 | — | 利用規約（2024-06-01 改定）で、他のユーザーが自由に使えるのはコード類だけ（第 7 条 3 項）。文章を一括で再配布してよいという条文はない。HF の `OmniAICreator/Qiita-1.07M` は MIT と表示しているが根拠がない。 | **不可** | <https://qiita.com/terms> |
| Zenn の記事 | — | 利用規約の第 6 条 3 項で、許可のない転載・二次配布を禁止 | **不可** | <https://zenn.dev/terms> |
| MDN 日本語訳（`files/ja`） | Markdown 10,818 ファイル | 散文は CC BY-SA 2.5、コードは CC0 か MIT | 可（散文は SA） | <https://github.com/mdn/translated-content/blob/main/LICENSE.md> |
| Python ドキュメント日本語訳 | PO ファイル 571（原文と訳の対） | PSF-2.0（コード例は PSF と 0BSD） | 可 | <https://github.com/python/python-docs-ja>、<https://docs.python.org/ja/3/copyright.html> |
| Kubernetes 日本語（`content/ja`） | 979 ファイル | CC BY 4.0 | 可 | <https://github.com/kubernetes/website/blob/main/LICENSE> |
| Vue 日本語 | — | CC BY 4.0（画像を除く） | 可 | <https://github.com/vuejs-translations/docs-ja> |
| React 日本語 | — | CC BY 4.0 | 可 | <https://github.com/reactjs/ja.react.dev/blob/main/LICENSE-DOCS.md> |
| Rust book 日本語版 | — | リポジトリは MIT か Apache-2.0 の選択。翻訳文に同じライセンスがかかるという明記は未確認。 | 未確認 | <https://github.com/rust-lang-ja/book-ja> |

- 英字の技術用語が多いのは MDN、Kubernetes、Python。Python の PO は原文と訳が対になっているので、英語の用語と日本語表記の対応を取り出しやすい。

---

## 3. IME 評価指標の定義

### 3.1 かな漢字変換の精度（LCS に基づく適合率・再現率・F 値）

- **森 2007「無限語彙の仮名漢字変換」**（情報処理学会論文誌 48(11)）<https://www.lsta.media.kyoto-u.ac.jp/mori/research/public/IPSJ07Nov.pdf>
  - 原文：「各文を一括変換することで得られる最尤解と正解との最長共通部分列（LCS）の文字数に基づく再現率と適合率…再現率は NLCS/NCOR と定義され，適合率は NLCS/NSYS と定義される」
  - 原文：「文字誤り率（100% − 再現率）」。**この論文の「CER」は編集距離ではない**。
- **森・笹田・Neubig 2011**（自然言語処理 18(2)）<https://www.lsta.media.kyoto-u.ac.jp/mori/research/public/NLP11Jun1.pdf>
  - 定義は上と同じ。例として「再現率 = 5/8、適合率 = 5/11」。
  - 文正解率は「変換結果が文全体に渡って一致している文の割合」。
- **徳永・岡野原 2011「日本語かな漢字変換における識別モデルの適用とその考察」**（NLP2011 C4-6）<https://www.anlp.jp/proceedings/annual_meeting/2011/pdf_dir/C4-6.pdf>
  - 原文（本調査で PDF から抽出）：「各文を一括変換することで得られる結果と正解との最長共通部分列 (Longest Common Subsequence, LCS) の文字数に基づく精度と再現率を用いた．正解コーパスに含まれる文字数を NCOR，一括変換の結果に含まれる文字数を NSYS，両者の LCS の文字数を NLCS としたとき，精度は NLCS/NCOR で，再現率は NLCS/NSYS で定義される．」
  - 注意：この論文では「精度」と「再現率」の分母が森 2007 と**逆**になっている。akaza はこの論文の方式を実装している（§1.4）。
- **Okuno & Mori 2012**（WTIM 2012）<https://aclanthology.org/W12-4802.pdf>
  - 原文："We adopt evaluation metrics based on the longest common sequence (LCS)… following (Mori et al., 1999) and (Tokunaga et al., 2011)"
  - 式：precision = N_LCS / N_SYS、recall = N_LCS / N_DAT、F = 2PR / (P+R)
  - 原文："CER… and ACC (Sentence Accuracy) are also shown… but F-score is used as our main metric"
  - 評価データは BCCWJ の人手注釈部分 44,182 文を 9:1 に分けたもの。
- Mori et al. 1999（情報処理学会論文誌）の原文は**未確認**（後続の論文が引用元として挙げているのを確認しただけ。書誌：<https://cir.nii.ac.jp/crid/1572543027084199936>）。

### 3.2 Acc@1（Top-1）と編集距離に基づく CER

- **三輪・高橋 NLP2025 P1-19「ニューラルかな漢字変換システム Zenzai」**<https://www.anlp.jp/proceedings/annual_meeting/2025/pdf_dir/P1-19.pdf>
  - Acc@1 の原文：「最上位の変換候補が正解であったような評価データの割合…複数の正解が存在することがあるため，そのうちの一つに一致すれば正解とみなす」
  - CER の原文：「文字レベルでの編集距離に基づき計算される誤り率…複数の正解が存在する場合は，最小の値を代表値とする」。式は CER = Σ EditDistance(x_i, y_i) / Σ Length(x_i)。
  - 速度は「入力1文字あたりの平均」時間で報告している。
  - 評価データは JWTD v2 から 200 件（文脈あり 100、なし 100、人手で修正）で、AJIMEE-Bench と構築手順が一致する。ただし論文中では AJIMEE-Bench という名前を使っていないので、同じデータとみなすのは推定。表 1 の値（Acc@1 / CER）：Google 日本語入力 54.0 / 6.7、AzooKeyKanaKanjiConverter（ドラフト）44.5 / 7.6、gpt-4o-2024-08-06 56.0 / 7.7、gpt-4o-mini 19.0 / 21.8、Zenzai xsmall 66.5 / 4.6、small 80.0 / 2.6、medium 86.5 / 1.7。
- **AJIMEE-Bench の `utils.py`**：`calculate_CER` は Levenshtein 距離 ÷ 正解の長さ（1 文ごと）。`calculate_MinCER` は許容解のうち最小のもの。P1-19 は**全体で合計してから割る**（マイクロ平均）のに対し、`utils.py` は 1 文ごとの値で、平均の取り方は利用者に任されている。報告するときは平均の方式を明記する。
- Top-k（k>1）の正解率を定義した一次文献は見つからなかった（**未確認**）。KotoScope では「上位 k 位以内に許容解のどれかが入っている項目の割合」と定義して使う（P1-19 の Acc@1 の自然な拡張）。

### 3.3 MRR（平均逆順位）

- **Voorhees, "The TREC-8 Question Answering Track Report"**（NIST SP 500-246）<https://nvlpubs.nist.gov/nistpubs/Legacy/SP/nistspecialpublication500-246.pdf>
  - 原文："the score computed for a submission was mean reciprocal rank… An individual question received a score equal to the reciprocal of the rank at which the first correct response was returned, or 0 if none of the five responses contained a correct answer. The score for a submission was then the mean of the individual questions' reciprocal ranks."
  - 上位 5 件で打ち切っている（MRR@5 にあたる）。KotoScope でも打ち切り位置 k を明記する（`anco evaluate` の `max_rank` から計算できる）。

### 3.4 キーストローク節約率（KSR）

- **Trnka & McCoy 2008**（ACL 短報）<https://aclanthology.org/P08-2066.pdf>
  - 原文："Keystroke savings (KS) measures the percentage reduction in keys pressed compared to letter-by-letter text entry."
  - 式：KS = (keys_normal − keys_with_prediction) / keys_normal × 100%
  - 原文："the equation alone is not enough to compute keystroke savings — actually computing keystroke savings requires a precise [definition of a keystroke …]"。**打鍵の数え方を仕様として固定する必要がある**。
- **Fowler et al. CHI 2015**<https://research.google.com/pubs/archive/43272.pdf>
  - 式 (4)：ks = 1 − (total taps required) / (total characters in test set)
  - 原文："Keystroke savings (see Equation 4) is the de-facto evaluation standard for text entry efficiency measurement"
  - 数え方：予測候補は上位 3 件。選択に 1 打鍵、単語ごとに最低 1 打鍵（スペースか候補の選択）。
- 日本語の予測入力：**Okuno 2011**（WTIM）<https://aclanthology.org/W11-3508.pdf> に "users to save 24% of keystrokes in terms of kana input" とある（先頭 3 文字を入れた時点で頻度上位 10 語を出すシミュレーション）。定義式は書かれていない。森信介の予測入力論文での KSR の定義式は**未確認**。
- KotoScope での数え方の案：ローマ字入力の打鍵数（`anco session --roman2kana` で再現）を基準に、「変換キー・候補選択・確定」をそれぞれ 1 打鍵として数え、辞書なしと辞書ありで比べる。

### 3.5 LLM を使う IME の評価

- **Zou, Lee, Fan, Li "Benchmarking LLMs for Chinese and Japanese IMEs"**（LREC 2026）<https://aclanthology.org/2026.lrec-1.337.pdf>
  - 指標：精度系は SimHash、BERTScore、BLEU、ROUGE-L、CER。効率系は完了時間、TTFT、TPS。原文："We do not treat any single metric as definitive"。
  - 日本語のデータ：単語は Yomichan JLPT vocab、文は SNOW simplified Japanese corpus（HF）、誤り訂正は新しく作った Japanese Phonetic (Romaji) Error Dataset と京大の JWTD。入力はローマ字で、句読点を除いている。
  - コード：<https://github.com/junli-cuny/llm-ime-benchmark>（GitHub の判定は MIT）。新しいデータセットのライセンスは未確認。

### 3.6 KotoScope で使う指標（提案）

| 指標 | 定義 | 主な用途 |
|---|---|---|
| Acc@1 | 1 位の候補が許容解のどれかと一致する項目の割合（P1-19 の定義） | 全タスクの主指標 |
| Top-k | 上位 k 位以内に許容解が入る項目の割合（k = 5, 10） | 辞書の語が候補に「出てはいる」かの確認 |
| MRR@k | 最初の正解の順位の逆数の平均、k 位より下は 0（Voorhees の定義） | 順位の改善の確認 |
| MinCER | 編集距離 ÷ 正解の長さ。許容解のうち最小。**マイクロ平均**（P1-19 の式） | 文単位の T2・T3 |
| 用語命中率 | 出力の中に対象の用語が正しい表記で含まれる割合 | T2 の主指標 |
| 誤爆率 | 辞書なしでは正解だったのに辞書ありで不正解になった項目の割合 | T3・T4 |
| KSR | 上の 3.4 の式、打鍵の数え方を固定 | T5（任意） |

「CER」という語は論文によって意味が違う（森 2007 は 100% − LCS 再現率、P1-19 は編集距離）。KotoScope の報告では必ず式を書く。

---

## 4. 既存のかな漢字変換エンジンを CLI で動かす手段（macOS）

### 4.1 azooKey の CLI `anco`（推奨・実測済み）

出典：<https://github.com/azooKey/AzooKeyKanaKanjiConverter/blob/main/Docs/cli.md>、<https://github.com/azooKey/AzooKeyKanaKanjiConverter/blob/main/Sources/CliTool/Subcommands/EvaluateCommand.swift>、<https://github.com/azooKey/AzooKeyKanaKanjiConverter/blob/main/install_cli.sh>

- **ライセンス**：MIT（変換器）、辞書は Apache-2.0。
- **公式の入れ方**：`./install_cli.sh`（`swift build -c release -Xcxx -xobjective-c++` のあと `sudo cp .build/release/CliTool /usr/local/bin/anco`）。Zenzai を使うときは `--zenzai`（GPU）か `--zenzai-cpu`。
- **sudo なしで使う方法（実測）**：
  ```bash
  git clone --depth 1 --recurse-submodules --shallow-submodules https://github.com/azooKey/AzooKeyKanaKanjiConverter.git
  cd AzooKeyKanaKanjiConverter
  swift build -c release -Xcxx -xobjective-c++ --product CliTool
  .build/release/CliTool evaluate items.json --config_n_best 5 --stable
  ```
  - 所要時間（実測、M4 Max、Zenzai なし）：clone 17 秒（サブモジュール込みで 78MB）、ビルド 116 秒（SwiftPM の表示は 103.53 秒）。コミット 6da8174（2026-11-29）。
  - Zenzai を付けたビルドと zenz の gguf を使う評価は**未実測**。
- **`anco evaluate` の入力**：ドキュメント（cli.md）には TSV の例があるが、**現行のソースは JSON を読む**（`@Argument(help: "query, answer, tagを備えたjsonファイルへのパス")`）。各要素の項目は `query`（ひらがな）、`answer`（正解のリスト）、`tag`、`left_context`、`right_context`、`user_dictionary`（`word` / `reading` / `hint` のリスト）。
- **辞書の有無を同じ条件で比べられる**：`user_dictionary` は項目ごとに `importDynamicUserDictionary` で読み込まれ（品詞は固有名詞、スコア `-10` 固定）、項目ごとに `stopComposition()` で状態を戻す。つまり **同じ JSON から `user_dictionary` を外した版と付けた版を作れば、エンジン・設定・入力が同じで辞書だけが違う比較になる**。
- **出力**：JSON。`stat.ranks`（正解が見つかった最高順位ごとの件数、`-1` は見つからない）、項目ごとの `outputs`（候補とスコア）、`max_rank`、`entropy`。`--stable` を付けると時刻とスコアの細かい値を落とし、差分を取りやすくなる。ここから Top-1 / Top-k / MRR はすぐ計算できる。
- **ほかの便利なオプション**（`SharedConversionOptions.swift`）：`--config_user_dictionary`（ユーザ辞書 JSON をファイルで渡す）、`--zenz`（gguf のパス）、`--config_topic`（zenz-v3 以降のトピック指定）、`--config_profile`、`--prediction_mode`、`--roman2kana`。`anco session --replay` はキー操作の再現ができ、キーストローク数を数える実験に使える。
- **実測した比較の例**（3 件の小さな試験、`--config_n_best 5`）：

  | 入力 | 辞書なしの1位 | 辞書ありの1位 |
  |---|---|---|
  | こつぶらでくえりをかく | 小粒らでクエリを書く（正解なし、`max_rank=-1`） | コツブラでクエリを書く |
  | べきとうせいをたんぽする | 冪等性を担保する | 冪等性を担保する |
  | てらふぉーむのすてーとをいこうする | テラフォームのステートを移行する | Terraformのステートを移行する |

  `stat.ranks` は辞書なし `{0: 2, -1: 1}`、辞書あり `{0: 3}`。3 件を 2 回評価して合計 1 秒程度。
- **注意**：
  - `anco evaluate` は既定辞書つきの変換器（`withDefaultDictionary()`）で動く。辞書なしの基準は「azooKey の標準辞書のみ」という意味になる。
  - `anco` は公式に「デバッグ用ツールの位置付け」とされ、0.x 版のあいだは破壊的変更がありうる（README：「マイナーバージョンの変更で破壊的変更を実施する可能性があります」）。**コミットを固定して使う**。
  - 動的ユーザ辞書の候補は固定スコア `-10` で入る。KotoScope が独自に重み付けする場合、その重みは `anco evaluate` からは渡せない（ソースを変えるか、`anco dict build` で辞書を作り直す必要がある）。

### 4.2 Mozc の `converter_main` / `quality_regression_main`（本物の Mozc、ただしビルドが重い）

出典：<https://github.com/google/mozc/blob/master/src/converter/converter_main.cc>、<https://github.com/google/mozc/blob/master/src/converter/BUILD.bazel>、<https://github.com/google/mozc/blob/master/docs/build_mozc_in_osx.md>、<https://github.com/google/mozc/blob/master/.github/workflows/macos.yaml>

- **CLI の有無**：あり。
  - `//converter:converter_main`（`testonly`）：標準入力から 1 行ずつ読み（`std::getline(std::cin, line)`）、変換結果を出す。フラグは `--engine_name`（default / oss / mock）、`--user_profile_dir`（ユーザ辞書などを置くディレクトリ）、`--max_conversion_candidates_size` など。
  - `//converter:quality_regression_main`：`--test_files` に §1.2 の TSV を渡すと、OK / NG を TSV で出す（`src/converter/evaluation.bzl` がこの使い方をしている）。
- **ビルド手順（公式、macOS）**：Xcode 16 以上（Command Line Tools だけでは不可）、Bazelisk、Python 3.12 以上、CMake（Qt 用）。IME 本体の `.pkg` を作るときは `python3 build_tools/update_deps.py`、`python3 build_tools/build_qt.py --release --confirm_license`、`bazelisk build package --config release_build`。`converter_main` だけなら Qt は要らないはずだが、**本調査では確かめていない**。
- **所要時間の目安**：GitHub Actions（`runs-on: macos-26`、Qt のビルドと `.pkg` 作成を含む）の直近の成功 5 回は 35〜115 分（2026-11-25〜12-02、`gh run list` で取得）。`converter_main` だけを手元で作る時間は**未実測**（手元でのビルドは今回の実行権限の都合で実施していない）。
- **ユーザ辞書を入れた比較**：`--user_profile_dir` 配下のユーザ辞書（protobuf 形式の `user_dictionary.db`）を読む作りのため、KotoScope 辞書を Mozc 形式に変換して置けば比較できるはずだが、**手順は未確認**。
- **ビルドせずに使う方法**：GitHub Actions の成果物 `Mozc_arm64.pkg` は IME 本体であり、CLI の変換器は含まれない。インストールすると macOS に入力ソースが追加される（評価用には重い）。

### 4.3 mozcpy（Mozc の辞書を MeCab で引く近似）

出典：<https://pypi.org/project/mozcpy/>、<https://github.com/ikegami-yukino/mozcpy>

- `pip install mozcpy` で入る（純 Python の wheel、0.3.0 は 2026-10-19 公開）。依存は `mecab`、`medie`。
- 使い方：`mozcpy.Converter().convert('まほうしょうじょ', n_best=10)`。
- **中身は Mozc の変換エンジンではない**。`Makefile` を見ると、Mozc の `dictionary_oss/dictionary*.txt` と連接コストから MeCab のシステム辞書を作り、MeCab の最小コスト解析で「変換」している（`mozcpy/mozcpy.py` は `MeCab.Tagger(...).parseNBest(...)` を呼ぶだけ）。README も「Mozc dictionary reader for Python」と書いている。
- ライセンス：WTFPL（リポジトリの LICENSE）。辞書部分は Mozc の辞書条項（IPAdic 等）に従う。
- ユーザ辞書：MeCab のユーザ辞書（`-u`）の仕組みで足せるはずだが、mozcpy の API には引数がなく**未確認**。
- 位置づけ：「Mozc の辞書と連接コストを使った参考値」。Mozc 本体の結果とは別物として扱う。手元での動作は**未実測**（今回の実行権限の都合でインストールしていない）。

### 4.4 akaza（`akaza-data check` / `evaluate`）

出典：<https://github.com/akaza-im/akaza>、<https://github.com/akaza-im/akaza/blob/main/akaza-data/README.md>

- MIT。Rust 製。IBus（Linux）向けの IME だが、開発者向け CLI `akaza-data` がある。
- `cargo build --package akaza-data --release` で作る。`akaza-data check --format json --candidates 3 きょうはいいてんきですね`、標準入力から複数行も読める。`akaza-data evaluate --corpus corpus.txt --model-dir ...` で LCS ベースの精度・再現率を出す。
- モデルは日本語 Wikipedia・青空文庫・CC-100 から作る（README）。
- **macOS でビルドできるかは未確認**（ワークスペースに `ibus-sys` などの Linux 専用クレートがあり、`--package akaza-data` だけなら通る可能性はある）。

### 4.5 macOS 標準 API（読みのクロスチェック用。かな漢字変換ではない）

- `CFStringTokenizer` の `kCFStringTokenizerAttributeLatinTranscription` で、漢字かな交じり文からローマ字の読みを取れる。これを `CFStringTransform(..., kCFStringTransformLatinHiragana, ...)` でひらがなにできる（Apple の公開 API、Swift スクリプトで実測）。
  - 実測の例：`形態素解析 → けいたい|そ|かいせき`、`依存性注入 → いぞん|せい|ちゅうにゅう`、`冪等性 → べき|とう|せい`、`永続化層 → えいぞく|か|そう`、`認可サーバ → にんか|さあば`。
  - 長音は `さあば` のように母音で出るので、比較の前に長音を正規化する必要がある。
- かな → 漢字の変換を CLI から呼べる公開 API は見つからなかった（ことえりの変換エンジンを外から呼ぶ方法は**未確認**）。

### 4.6 比較のまとめ

| 手段 | 本物の変換器か | 辞書あり/なしの比較 | macOS での準備 | 推奨度 |
|---|---|---|---|---|
| `anco evaluate`（azooKey） | はい | 評価 JSON の `user_dictionary` で項目ごとに指定できる（実測） | `swift build` で約 2 分（実測） | **第一候補** |
| `anco evaluate --zenz`（Zenzai） | はい（ニューラル） | 同上 | gguf の取得と Zenzai trait 付きのビルド（未実測） | 第二候補（LLM 系の基準） |
| Mozc `converter_main` / `quality_regression_main` | はい | `--user_profile_dir` で可能なはず（未確認） | Bazel（CI で 35 分以上、手元は未実測） | 時間があれば |
| mozcpy | いいえ（Mozc 辞書 + MeCab） | MeCab のユーザ辞書で可能なはず（未確認） | `pip install` | 参考値 |
| akaza-data | はい（n-gram） | `--user-data` は学習データ。ユーザ辞書の渡し方は未確認 | cargo（macOS は未確認） | 参考値 |

---

## 5. KotoScope-Bench の設計案

この節は調査結果をもとにした**提案**であり、まだ検証していない。

### 5.1 基本の考え方：「原文が正解」なので人手の正解付けが要らない

- 公開リポジトリの日本語文書（README、docs、コメント）の**原文そのものを正解の出力**とする。人が書いた文なので、表記（`Terraform` か `テラフォーム` か、`冪等性` か `べき等性` か）もそのプロジェクトでの実際の書き方になる。
- 人手が要るのは「入力（読み）」だけで、これを**複数の方式で自動推定して一致したものだけを採る**（§5.3）。
- KotoScope が本番でやること（プロジェクトから辞書を作り、そのプロジェクトで新しい文を書く）をそのまま再現する：
  1. リポジトリの文書を「辞書作成用（train）」と「評価用（test）」に分ける（§5.5）。
  2. KotoScope は train だけを見て辞書を作る。
  3. test の文を読みに変え、エンジンに入れ、原文が出るかを測る。

### 5.2 素材の選び方（ライセンス）

再配布できる条件をはっきり示しているものだけを使う。本調査で LICENSE を確かめたもの（GitHub API と LICENSE 本文、2026-12-03 時点）：

| リポジトリ | 文書のライセンス | 中身 | 出典 |
|---|---|---|---|
| kubernetes/website（`content/ja`） | CC BY 4.0 | Kubernetes 日本語ドキュメント | <https://github.com/kubernetes/website> |
| reactjs/ja.react.dev | CC BY 4.0 | React 日本語ドキュメント | <https://github.com/reactjs/ja.react.dev> |
| vuejs-translations/docs-ja | CC BY 4.0（画像を除く、LICENSE に明記） | Vue 日本語ドキュメント | <https://github.com/vuejs-translations/docs-ja/blob/main/LICENSE> |
| asciidwango/js-primer | 文章 CC BY 4.0、コード MIT（README に明記） | JavaScript の入門書 | <https://github.com/asciidwango/js-primer#license> |
| vitejs/docs-ja | MIT | Vite 日本語ドキュメント | <https://github.com/vitejs/docs-ja> |
| angular/angular-ja | MIT | Angular 日本語ドキュメント | <https://github.com/angular/angular-ja> |
| rust-lang-ja/book-ja | LICENSE-APACHE を確認（MIT との二重ライセンスかは未確認） | Rust 日本語版の本 | <https://github.com/rust-lang-ja/book-ja> |
| azooKey/azooKey | MIT | 日本語のコメント・文書を含む IME | <https://github.com/azooKey/azooKey> |
| megagonlabs/ginza | MIT | 日本語 NLP ライブラリ | <https://github.com/megagonlabs/ginza> |
| llm-jp/llm-jp-eval | Apache-2.0 | 日本語 LLM 評価ツール | <https://github.com/llm-jp/llm-jp-eval> |

- §2.6 の MDN 日本語訳（散文は CC BY-SA 2.5）と Python ドキュメント日本語訳（PSF-2.0）も使える。MDN は SA なので別のサブセットにする。
- GitHub の判定が `NOASSERTION` のもの（VOICEVOX/voicevox など）は、LICENSE を個別に読んでから使う。
- NC（非営利）・ND（改変禁止）のもの、ライセンスが書かれていないもの、Qiita / Zenn の記事は使わない。
- 各項目に `repo`、`commit`、`path`、`license` を持たせ、配布物に帰属表示（ATTRIBUTION）を付ける。CC BY-SA のもの（AJIMEE-Bench など）は別のサブセットに分けて配る。
- 翻訳ドキュメントは「英語の固有名詞・API 名が日本語文に混ざる」ので、**日英混在の評価にもそのまま使える**（§2.5 で見たとおり、日英混在の公開評価データは見つからなかった）。

### 5.3 評価対象の用語と読みの決め方（クロスチェック）

**用語の候補**（KotoScope の抽出器とは**別の**単純な規則で選ぶ。同じ抽出器で正解を作ると循環するため）：

- カタカナ語の連続、ASCII の識別子（`useEffect`、`kubectl`、`PersistentVolume`）、漢字の複合語のうち、一般コーパス（Wikipedia など）に比べて test 文書での出現が多いもの。
- 一般のエンジン（辞書なしの anco）が test 文書の読みから**そのまま正しく出せる語は「易しい語」として別集計**する。KotoScope の効果が出るのは主に「辞書なしで失敗する語」なので、この区別がないと平均で効果が薄まる。

**読みの推定**（少なくとも 3 方式を使い、一致したものだけを採る）：

| 方式 | 対象 | 備考 |
|---|---|---|
| A. 形態素解析器の読み（MeCab + UniDic、または Sudachi） | 漢字・かな | UniDic は BSD を選べる（§2.4）。推定器の精度は Joyo Kanji Yomi Benchmark（MIT）で事前に測る |
| B. macOS の `CFStringTokenizer`（§4.5） | 漢字・かな | 長音を母音で返すので正規化が必要（実測） |
| C. LLM に読みを出させる | すべて | 単独では採らない。A・B と一致したときだけ採る |
| D. 文書内の証拠 | 英語・固有名詞 | 「Kubernetes（クバネティス）」のような括弧書きのカタカナ、同じ文書内の表記ゆれ |
| E. 英語→カタカナの辞書（Wikidata のラベル（CC0）、JMdict のカタカナ語（CC BY-SA 4.0）など、§2.4） | 英語の用語 | GPL の bep-eng / alkana は同梱しない |
| F. 往復の確認 | すべて | 推定した読みと用語を `user_dictionary` に入れた anco で、その読みから用語が出るかを見る。出なければ読みか区切りがおかしい |

- **採る条件**：漢字かなは A と B が一致（正規化後）。英語は D か E のどちらかと C が一致。一致しなかったものは捨てるか「要確認」に回す。
- **ゆれの扱い**：読みが複数ありうる語（例：`Kubernetes` の「クバネティス / クーベネティス」）は、一致した読みを全部入力の候補として残し、**どの読みでも正解が出るか**を測る。
- **品質の見積もり**：採った項目からランダムに 100〜200 件だけ人が見て、読みの誤り率を報告する（全件の人手付けは不要、誤り率の信頼区間を付ける）。

### 5.4 タスクの種類

| タスク | 入力 | 正解 | 主な指標 |
|---|---|---|---|
| T1 用語単体 | 用語の読み（ひらがな） | 用語の表記（許容表記のリスト） | Top-1 / Top-k / MRR |
| T2 文脈つき | 用語を含む文節〜句の読み（左文脈あり・なしの両方） | 原文の該当部分 | 文単位の Acc@1、MinCER、**用語の命中率**（出力に用語が正しく含まれるか） |
| T3 退行 | AJIMEE-Bench と Mozc の `regression.tsv` / `oss.tsv` の読み | 元の正解 | Acc@1、MinCER（辞書ありで下がらないこと） |
| T4 誤爆 | **別のプロジェクト**の文書の読み | 原文 | 辞書ありで正解率が下がる割合（他プロジェクトの用語が邪魔をしないか） |
| T5 打鍵数（任意） | `anco session --replay` でキー列を再生 | — | KSR（§3） |

**テンプレート文・合成データの扱い**：

- `{用語}の設定を変更する`、`{用語}を使って〜する` のようなテンプレート文は、**文の解析の難しさを取り除いて用語の変換だけを見る**ための補助（T1 と T2 の中間）として使う。
- LLM で作った文は「合成」の印を付けて**別に集計し、主要な結果には混ぜない**。LLM の作文は語の並びが自然な文と違い、変換器の得意不得意を歪めるため。
- テンプレートや合成文の正解表記は原文から取った用語表記をそのまま使い、作り手が表記を勝手に決めないようにする。

### 5.5 データの分け方とリークの防止

- **リポジトリ単位の分割（開発用と試験用）**：KotoScope の抽出器や閾値を調整するときに見てよいリポジトリ（dev）と、最終評価まで一切見ないリポジトリ（test）を分ける。例：dev 5 件、test 10 件。
- **リポジトリ内の文書単位の分割（辞書作成用と評価用）**：
  - 第一案は**時間で分ける**（あるコミット以前のファイルで辞書を作り、それ以後に追加・変更された文書で評価する）。本番の使い方（既存のプロジェクトで新しい文を書く）に一番近い。
  - 第二案はファイル単位のハッシュで分ける。同じファイルの文を train と test にまたがらせない。
- **重複の除去**：版ごとのドキュメント（例：Kubernetes の旧版ディレクトリ）、フォーク、同じ文の再掲を、段落単位の MinHash などで検出し、似た段落が train と test にまたがらないようにする。版違いの同じ文書は同じ側に入れる。
- **用語の扱いの区別**：test の用語のうち「train に出てくる語（辞書で拾えるはずの語）」と「train に出てこない語（未知語）」を分けて集計する。前者が KotoScope の主な評価対象。
- **事前学習データへの混入**：公開ドキュメントは LLM（zenz、読み推定の LLM）の学習に入っている可能性がある。git の日付で「モデルの学習時期より後に追加された文書」を別に集計して差を見る。
- **固定**：使ったコミット、エンジンのコミット、辞書、オプションをマニフェストに記録する。

### 5.6 比較の条件（同じエンジン、同じ入力、辞書だけを変える）

エンジンは `anco evaluate` をコミット固定で使い、オプション（`--config_n_best`、予測の有無、学習なし）を全条件でそろえる。評価 JSON は同じものを使い、`user_dictionary` だけを差し替える（§4.1 で動作を実測済み）。

| 条件 | `user_dictionary` | 意味 |
|---|---|---|
| A. 基準 | なし | 既存 IME（azooKey の標準辞書のみ） |
| B. KotoScope | KotoScope が train から作った辞書 | 本命 |
| C. 上限 | 正解の用語と確認済みの読み | 辞書が完璧だった場合の上限 |
| D. 素朴な辞書 | train のカタカナ語・ASCII 語を 1 方式の読みで全部入れたもの | 「とりあえず全部登録」との差を見るための比較対象 |
| E. 他プロジェクトの辞書 | 別リポジトリから作った辞書 | 誤爆の確認（T4） |

- Zenzai（`--zenz`）でも同じ A〜E を回し、「ニューラル変換＋辞書」の効果も見る。
- Mozc（`quality_regression_main`）は、ビルドできた場合に A だけでも並べる（他エンジンとの水準の比較）。
- **統計**：項目単位の対応のある比較なので、Acc@1 の差は McNemar 検定、MRR などはブートストラップの 95% 信頼区間を付ける。リポジトリ単位でも集計し、特定の 1 リポジトリに結果が引っ張られていないかを見る。

### 5.7 規模と作業量の目安

- 目安：test 10 リポジトリ × 用語 100〜300 件 × T1/T2 で、数千件。読みのクロスチェックで捨てる分を見込んで、候補は 1.5〜2 倍集める。
- 人手：読みの抜き取り確認 100〜200 件程度と、捨てた項目のうち重要そうなものの確認。
- 実行時間：anco evaluate は 3 件×2 条件で約 1 秒（実測、Zenzai なし）。Zenzai ありの速度は未実測。
