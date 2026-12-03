# datasets/

| ディレクトリ | 中身 | ライセンス |
|---|---|---|
| `kotoscope-bench/v0/` | KotoScope-Bench v0（用語の正解と変換ケース） | 各行の出典のライセンスに従う（CC BY 4.0 / MIT / MIT OR Apache-2.0 / BSD-3-Clause）。`ATTRIBUTION.md` を参照 |
| `external/ajimee-bench/` | AJIMEE-Bench を同じ形式に変換したもの（一般変換の退行確認用） | **CC BY-SA 3.0**（継承あり）。v0 には混ぜない |
| `cache/` | 取得したリポジトリ（.gitignore 済み、コミットしない） | — |

再生成は `scripts/build-bench-data.sh`（下の「再生成の手順」）で行います。

---

# データカード：KotoScope-Bench v0（0.1.0、2026-12-03）

## 目的

業務やプロジェクトに固有の用語（`Kubernetes`、`useState`、`コンテナランタイム`）を、日本語 IME がどれだけ正しく出せるかを測る評価データです。人手の正解付けをせず、**公開されている日本語の技術文書の原文そのものを正解**にしています。

## ファイル

| ファイル | 件数 | 内容 |
|---|---|---|
| `v0/terms.jsonl` | 1,863 | 用語と読みの正解（形式は `docs/benchmarks/protocol.md` §2.2） |
| `v0/conversion.jsonl` | 3,082 | 変換ケース：ひらがなの入力 → 原文の表記 |
| `v0/manifest.json` | — | 出典（project・リポジトリ・固定コミット・ライセンス・split）、件数、sha256 |
| `v0/sources.lock.json` | 24 リポジトリ | 固定したコミット。本体（コード）リポジトリも含む（下記） |
| `v0/annotations/llm_readings.jsonl` | 1,014 語 | LLM が付けた英字用語の読み（再生成の入力。コミットする） |
| `v0/annotations/wikidata_readings.jsonl` | 143 語 | Wikidata（CC0）の片仮名ラベル（照合だけに使う） |
| `v0/stats.json` | — | カテゴリ・split・注釈種別ごとの件数、重複除去の件数 |
| `v0/ATTRIBUTION.md` | — | 出典表示 |
| `external/ajimee-bench/conversion.jsonl` | 200 | AJIMEE-Bench（dev 83 / test 117） |

### 件数（`conversion.jsonl`）

| category | dev | test | 計 | 注釈種別 |
|---|---|---|---|---|
| project_terms | 296 | 420 | 716 | derived 455 / cross-checked 52 / silver-llm 209 |
| ja_en_mixed | 239 | 281 | 520 | cross-checked 210 / silver-llm 310 |
| code_mixed | 139 | 325 | 464 | cross-checked 6 / silver-llm 458 |
| engineer | 326 | 458 | 784 | derived 784 |
| general | 117 | 181 | 298 | source-gold 298（Mozc の回帰テスト） |
| marketing | 60 | 90 | 150 | **synthetic-template** 150 |
| bizdev | 60 | 90 | 150 | **synthetic-template** 150 |

### 件数（`terms.jsonl`）

- split：dev 754 / test 1,109。
- project：angular 199、astro 199、biome 92、js-primer 200、kubernetes 200、nodejs 30、react 200、repomix 68、rust-by-example 94、tauri 195、vite 187、vue 199。
- 注釈：derived 779（片仮名語 778 と括弧書き 1）、cross-checked 145、silver-llm 939。
- kind（kotoscope-core の TermKind の語彙）：tech_term 778（片仮名語）、identifier 359、abbreviation 168、file_path 21、command 20、null 517（英字の語。製品名・人名・ライブラリ名を規則では区別できないため分類しない）。

## 出典

文書（正解の出どころ）は 12 プロジェクトで、ライセンスは GitHub API と LICENSE 本文で確かめました（2026-12-03）。コミットは `manifest.json` と `sources.lock.json` に固定しています。

| project | 文書リポジトリ（対象パス） | ライセンス | split |
|---|---|---|---|
| kubernetes | kubernetes/website（`content/ja`） | CC BY 4.0 | test |
| react | reactjs/ja.react.dev（`src/content`） | CC BY 4.0（LICENSE-DOCS.md） | dev |
| vue | vuejs-translations/docs-ja（`src`） | CC BY 4.0（画像を除く） | test |
| js-primer | js-primer/js-primer（`source`） | 文章 CC BY 4.0、コード MIT | test |
| vite | vitejs/docs-ja | MIT | test |
| angular | angular/angular-ja（`adev-ja/src/content`、`*.en.md` を除く） | MIT | test |
| astro | withastro/docs（`src/content/docs/ja`） | MIT | dev |
| tauri | tauri-apps/tauri-docs（`src/content/docs/ja`） | MIT | dev |
| biome | biomejs/website（`src/content/docs/ja`） | MIT | dev |
| nodejs | nodejs/nodejs.org（`apps/site/pages/ja`） | MIT | test |
| repomix | yamadashy/repomix（`website/client/src/ja`） | MIT | dev |
| rust-by-example | rust-lang-ja/rust-by-example-ja（`src`） | MIT OR Apache-2.0 | test |
| （general） | google/mozc（`src/data/test/quality_regression_test` の `oss.tsv`・`regression.tsv`） | BSD-3-Clause | 項目ごと |

- **本体（コード）リポジトリ**（kubernetes/kubernetes、react/react、vuejs/core、vitejs/vite、angular/angular、withastro/astro、tauri-apps/tauri、biomejs/biome、nodejs/node、rust-lang/rust-by-example）は `sources.lock.json` にだけ `role: "code"` でコミットを固定しています。正解データはそこから取っていません。評価のときに KotoScope の辞書をプロジェクトのコードから作るための素材です。`manifest.json` の `sources` は 1 プロジェクト 1 行（project の重複不可）という評価ライブラリの規則があるので、文書リポジトリだけを載せています。
- Mozc の general は項目ごとに split を分けているので、`manifest.json` では `mozc-quality-regression-dev` と `mozc-quality-regression-test` の 2 行にしています（同じリポジトリ・同じコミット）。
- 使わなかったもの：Qiita / Zenn（利用規約上、再配布できない）、BCCWJ、ライセンスが未確認のもの（rust-lang-ja/book-ja など）。

## 作り方（人手の正解付けなし）

KotoScope の読み生成器（`crates/kotoscope-reading`）、用語抽出器（`crates/kotoscope-context`）、`crates/*/data/` は**読んでも使ってもいません**。正解が評価対象の出力に引きずられないようにするためです。

1. **文の抽出**：Markdown / MDX / Hugo から、読者に見える文だけを取り出します。コードブロック、HTML コメント、front matter、表、JSX タグは除きます。URL やショートコードを除いた箇所は「切れ目」として扱い、切れ目をまたぐフレーズは作りません。
2. **用語の候補**（`python/src/kotoscope_tools/bench_data/terms.py`）：
   - 片仮名語：片仮名・ー・・が 3 字以上続くもの。
   - 英字語：空白 1 つで区切られた英単語 1〜3 語で、インラインコードの外にあるもの。4 語以上は英文とみなして除きます。英語の機能語（the、of など）を含むものも除きます。
   - コード：インラインコードのうち、識別子のような 1〜2 トークンのもの（`--flag` や長いパスは除く）。
   - 選ぶ条件：そのプロジェクトで 3 回以上、2 ファイル以上に出ること。**12 プロジェクトの半分を超えるプロジェクトに出る語は一般語として除きます**（例：ファイル、データ）。種類ごとに頻度の上位を取り、上限は片仮名 80・英字 60・略語 20・コード 40 です。この上限は出現頻度だけで決め、評価の結果は見ていません。
3. **読み**（`readings.py`）：
   - `derived`：片仮名語は書かれたとおりにひらがなへ変えたもの。英字語は、著者が文書に書いた括弧書きの片仮名（`Kubernetes（クバネティス）` / `サービス（Service）`）から取ります。訳語や展開形（`CRI（コンテナランタイムインターフェース）`）を拾わないよう、子音の並びが似ていること（`sounds_alike`）を条件にしています。
   - `silver-llm`：LLM（claude-opus-5-5）の注釈者が付けた読み。注釈者には表記・種別・プロジェクト名だけを渡し、KotoScope のコードとデータ、文書の本文、Web は見せていません。1 語に最大 4 つまでの許容読みがあります。月名の略記など 7 語は注釈者が「用語ではない」と判断して除きました。
   - `cross-checked`：独立した 2 つの手段で読みが一致したもの（文書の括弧書き = LLM、または LLM = Wikidata の項目の日本語ラベルや別名の片仮名）。Wikidata は照合にだけ使い、Wikidata だけにある読みは足しません。
4. **変換ケース**（`phrases.py`）：用語を含む文から、用語と前後の数語（左は最大 6 字、右は 4〜10 字で、句読点・英字・数字をまたがない）を切り出します。`expected` は原文の表記そのものです。`input` の日本語部分の読みは、**Sudachi（sudachidict_core）と UniDic（unidic-lite）の 2 つの解析器が一致した場合だけ**採ります。仮名は書かれたとおりに読みます。用語部分は 3. の最初の読みです。`left_context` は、同じ文の中でフレーズの直前にある最大 30 字です。
   - category の決め方：コード → `code_mixed`。2 プロジェクト以下にしか出ない語 → `project_terms`。3 プロジェクト以上に出る片仮名語 → `engineer`。3 プロジェクト以上に出る英字語・略語（一般語として terms から除いた `API`・`JavaScript` なども含む）→ `ja_en_mixed`。
   - 1 プロジェクト 1 用語あたり 2 ケースまで、1 プロジェクト 1 カテゴリあたり 80 件まで、1 カテゴリ 1,000 件まで。どの出現を採るかは sha256 の順で決めています。
5. **general**：Mozc の `oss.tsv` と `regression.tsv` のうち、順位の指定がない `Conversion Expected`（1 位で出るべきもの）で、読みがひらがなだけの行を使います。
6. **marketing / bizdev（合成）**：ライセンスがはっきりした日本語の営業・事業開発の文書は見つからなかったため、手書きのテンプレート（各 20 文。`templates.py`）の `{X}` に、同じ split の用語の表記をそのまま入れています。**実際の入力ログではなく、人が書いた文でもありません。** `annotation` は `synthetic-template` です。主要な結果には混ぜず、別に集計してください。テンプレートも split ごとに分けているので、dev と test で同じ骨組みの文は出ません。用語との組み合わせは意味として不自然なもの（例：「Podの広告を配信します」）を含みます。

## split の使い方（リーク防止）

- **プロジェクト単位**で分けています。sha256(project 名) の順に並べた先頭 40%（5 件）が dev、残り（7 件）が test です。
  - dev：astro、biome、react、repomix、tauri。
  - test：angular、js-primer、kubernetes、nodejs、rust-by-example、vite、vue。
- **test は「未見プロジェクト」の評価用です。開発中に test の中身を見てチューニングしないでください**（閾値、辞書の作り方、プロンプト、規則のいずれも）。調整には dev だけを使います。
- dev と test の重複は除いています。正規化（NFKC・小文字化・空白と記号の除去）後に一致するもの（10 件）と、文字 3-gram の Jaccard 係数が 0.8 以上のもの（9 件）を dev 側から削りました。split の中で完全に重複するもの（7 件）も削りました。
- 同じ表記の用語が dev と test の両方のプロジェクトに出ることはあります（132 表記。例：`Docker`、`DOM`、`Cargo`）。これは実際の技術語の分布なので、消していません。
- `source` は `repo@commit:path#L行` です。KotoScope の辞書をその文書リポジトリから作る評価では、**評価に使ったファイルを辞書作成の入力に入れない**でください（入れると原文がそのまま答えになります）。

## 品質検査（自動。`python/tests/bench_data/test_bd_dataset_files.py` と `bench_data check`）

- スキーマ：契約外のフィールドがないこと、型、`split` と `category` と `annotation` が決められた値であること、`kind` が TermKind の語彙か null であること。
- 読みと入力：ひらがなと「ー」だけ、空でない、長すぎない（読み 40 字・入力 120 字・正解 80 字以下）。
- 出典：`expected`（と `left_context`）が、固定したコミットのファイルの記録した行から始まる文に**そのまま含まれる**こと。Mozc の行は TSV の該当行と一致すること。
- 重複：id、用語、ケースの重複がないこと。リーク：同じ project が両方の split にないこと、dev と test で正規化後に同じケースがないこと。
- `manifest.json`：件数と sha256 がファイルと一致すること、sources が 1 project 1 行で、split が dev / test であること。
- 規模：各カテゴリが 100〜1,000 件で、配布物が 10MB 未満であること（v0 は約 3.3MB）。
- 評価ライブラリでも確認しました。`kotoscope_bench::dataset::load_dataset` と `leak::check_split_leaks` で v0 を読み、問題は出ませんでした。
- 独立した手段どうしの一致率は、読みの品質の目安になります（人手の確認ではありません）。
  - 文書の括弧書きと LLM：13 / 14 語が一致。
  - Wikidata と LLM：128 / 140 語が一致。不一致の多くは、同じ英語ラベルを持つ別の項目との照合でした（例：`MB` → ミオグロビン）。

## 既知の限界と偏り

- **人による抜き取り確認をまだしていません。** 調査文書 §5.3 は 100〜200 件の抜き取りを勧めています。`silver-llm`（用語 939 件、ケース 977 件）は、1 つの LLM 注釈者だけによる読みです。誤りや、実際によく使われる読みの漏れがありえます。
- Sudachi と UniDic が一致しても、両方が同じように間違えている可能性があります。読みは文脈から切り離した短い区間で解析しています。
- `expected` は原文の表記 1 つだけです。別の正しい表記（`Pod` に対する「ポッド」など）は含まないので、Acc@1 は低めに出ます。
- 片仮名語の読みは表記から機械的に決まるので、`engineer` と片仮名の `project_terms` は既存の IME でも易しめです。英字・コードの語と分けて集計してください。
- 素材は Web フロントエンドとインフラの翻訳文書に偏っています。kubernetes は文の数が多いので、上限（用語 200、カテゴリあたり 80）で抑えています。nodejs は文書が少なく、用語は 30 です。
- 公開文書なので、LLM や zenz の事前学習に入っている可能性があります。
- `left_context` は 30 字で機械的に切っているので、単語の途中から始まることがあります。
- general は Mozc の不具合報告に由来する回帰テストなので、普通の文より難しい例に偏っています。

## 再生成の手順

```bash
scripts/build-bench-data.sh            # 固定コミットを取得（gh / git が必要）→ 生成 → 検査
scripts/build-bench-data.sh --offline  # datasets/cache があればネットワークなしで再生成
```

- ネットワークを使う段：`fetch`（`gh api` でコミットを固定、`git` で depth 1 の sparse clone）。`--refresh-wikidata` を付けたときは Wikidata の SPARQL も使います（100 語ずつ、約 7 回）。
- それ以外の段（抽出・生成・検査・manifest）は、`datasets/cache/` とコミット済みのファイル（`sources.lock.json`、`annotations/`）からオフラインで動きます。同じ入力からは同じバイト列が出ます（2 回生成して sha256 が一致することを確認済み）。
- `--refresh` を付けると最新のコミットに固定し直します。版が変わるので、`BENCH_VERSION` を上げてください。新しい用語に LLM の読みが要る場合、`llm-request` がその一覧を `datasets/cache/llm_request.tsv` に出します。読みのない語は、捏造せずにデータから除かれます。
- Python の依存は `sudachipy`、`sudachidict_core`（Apache-2.0）、`fugashi`（MIT）、`unidic-lite`（MIT / UniDic は BSD-3-Clause）です。
