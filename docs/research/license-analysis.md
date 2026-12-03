# KotoScope ライセンス互換性調査

- 調査日: 2026-12-03
- 対象: KotoScope（Rust 製の日本語 IME、OSS。本体は Apache-2.0 か MIT を予定）
- 方法: 一次情報（各リポジトリの LICENSE/COPYING/README、`gh api repos/OWNER/REPO/license`、Hugging Face の API とモデルカード、公式サイト）を直接確認した。確認できなかった点は「未確認」と書き、推測で埋めていない。
- 注意: これは技術調査であり、法的助言ではない。配布前に、最終的な同梱物の一覧と各ライセンス原文を突き合わせること。

---

## 0. 結論の要約

| 区分 | 資源 | ライセンス | 本体（MIT/Apache-2.0）への扱い |
|---|---|---|---|
| コード取り込み可 | lindera / vibrato / sudachi.rs / jpreprocess / kanalizer / e2k-rs / AzooKeyKanaKanjiConverter（Swift） | MIT / MIT OR Apache-2.0 / Apache-2.0 / BSD-3 / MIT / MIT / MIT | 著作権表示とライセンス文を残せば取り込み可 |
| データ同梱可（表示義務あり） | Mozc OSS 辞書、IPAdic、UniDic 2.x 以降（BSD を選択）、SudachiDict、mecab-ipadic-NEologd、CMUdict、naist-jdic、azooKey_dictionary_storage、kanalizer モデル、Wikidata（CC0） | NAIST/ICOT 条項・PD、三重（GPL/LGPL/BSD）、Apache-2.0、BSD 系、MIT、CC0 | 同梱可。THIRD_PARTY の表示を用意する |
| 同梱しない（実行時に任意でダウンロード） | zenz-v1〜v3.2（CC BY-SA 4.0）、JMdict/EDICT（CC BY-SA 4.0）、Wikipedia 由来データ（CC BY-SA 4.0）、e2k の学習済みモデル（作者が派生物の可能性に注意喚起） | CC BY-SA 4.0 | 本体のライセンスは変わらないが、データ部分は BY-SA で配布し、表示義務を守る |
| 使わない（使うなら別プロセス・別配布） | SKK-JISYO.L 等（GPLv2+）、alkana / bep-eng.dic（GPLv2）、KAKASI（GPLv2）、pykakasi（GPL-3.0-or-later） | GPL | 本体へのコード・データの取り込みは不可 |

推奨ライセンスは **`MIT OR Apache-2.0` のデュアルライセンス**（第 C 節）。

---

## 1. ライセンスの基礎（KotoScope に関係する範囲）

### 1.1 互換性の一次情報

- Apache-2.0 は GPLv3 と互換。GPLv2 とは非互換（特許の終了条項と補償条項が理由）。出典: https://www.gnu.org/licenses/license-list.html
- Expat（いわゆる MIT）は GPL と互換。出典: 同上
- CC BY-SA 4.0 は GPLv3 と**片方向だけ**互換。BY-SA 4.0 の素材の翻案は GPLv3 で出せるが、逆はできない。出典: https://creativecommons.org/share-your-work/licensing-considerations/compatible-licenses/ と https://www.gnu.org/licenses/license-list.html
- CC0 はパブリックドメインへの献呈で、できない場合は寛容なライセンスとして働く。ソフトウェアには推奨されていない（特許の許諾が無いため）。出典: https://www.gnu.org/licenses/license-list.html
- Rust のエコシステムでは `MIT OR Apache-2.0` が推奨されている（C-PERMISSIVE）。出典: https://rust-lang.github.io/api-guidelines/necessities.html#crate-and-its-dependencies-have-a-permissive-license-c-permissive

### 1.2 GPL の伝播（コード・別プロセス・データ）

- パイプ、ソケット、コマンドライン引数は、通常は**別個のプログラムの間で使う通信手段**とされる。ただし、複雑な内部データ構造をやり取りするほど密な連携なら、一体のプログラムとみなされうる。境界は最終的に裁判所が決める。出典: https://www.gnu.org/licenses/gpl-faq.html#MereAggregation
- プログラムの出力について、著作権法はプログラムの作者に権利を与えない、とされる。出典: https://www.gnu.org/licenses/gpl-faq.html#GPLOutput
  - ただし、GPL の**辞書データそのもの**を変換・抽出して同梱すると、それは出力ではなく**辞書の複製や翻案**になりうる。FAQ にデータ辞書を直接扱った項目は見当たらなかった（未確認）。安全側に倒して「GPL 辞書は同梱しない。同梱するなら GPL のまま別配布物にする」と扱う。

### 1.3 CC BY-SA 4.0 の伝播

- ShareAlike: 翻案物（Adapted Material）を共有するときは、同じ要素の CC ライセンスか BY-SA 互換ライセンスを付ける必要がある（3(b)）。出典: https://creativecommons.org/licenses/by-sa/4.0/legalcode.en
- 表示: 作成者、著作権表示、ライセンスへの言及、免責への言及、リンク、改変の有無の表示が要る（3(a)）。出典: 同上
- データベース特別権（sui generis）がある場合は 4 節も適用される。出典: 同上
- コレクション（編集物）: コレクション全体には別のライセンスを選べるが、元の素材のライセンスは変わらない。SA 素材を含むデータベースでも、編集物全体を SA にする必要は無い。出典: https://creativecommons.org/faq/#if-i-create-a-collection-that-includes-a-work-offered-under-a-cc-license-which-licenses-may-i-choose-for-the-collection と https://creativecommons.org/faq/#if-cc-sa-licensed-content-is-included-in-a-database-does-the-entire-database-have-to-be-licensed-under-an-sa-license
- したがって、**CC BY-SA のモデルや辞書ファイルを別ファイルのまま読み込むだけなら、Rust のコード自体は MIT/Apache-2.0 のままでよい**と読める。一方で、BY-SA の辞書を加工して自前の辞書ファイルに混ぜた場合、その混ぜたファイルは BY-SA の翻案物として扱うのが安全。
- 学習済みモデルの重みが学習データの翻案物かどうか: e2k の作者は「機械学習の重みは派生物とみなされうるので、配布時は上流のライセンスを確認すること」と書いている（https://github.com/Patchethium/e2k#license）。CC の FAQ は「著作権上の許諾が必要な再利用にはライセンスが許諾を与える」と述べるにとどまる（https://creativecommons.org/faq/#what-are-the-limits-on-how-cc-licensed-works-can-be-used-in-the-development-of-new-technologies-such-as-training-of-artificial-intelligence-software）。法的な結論は**未確認**。

### 1.4 4 つの利用形態ごとの義務（一般則）

| ライセンス | コード取り込み（静的リンク） | 別プロセス連携 | データ同梱 | 実行時ダウンロード |
|---|---|---|---|---|
| MIT / BSD-2 / BSD-3 / CMUdict | 著作権表示とライセンス文をソースとバイナリの配布物に残す | 同左（同梱するなら） | 同左 | 本体側の義務は原則なし。取得元とライセンスを利用者に示すのが望ましい |
| Apache-2.0 | ライセンス文、NOTICE ファイルがあればその内容、改変したファイルへの改変表示（4 節） https://www.apache.org/licenses/LICENSE-2.0 | 同左 | 同左 | 同上 |
| NAIST/ICOT（IPAdic 系） | — | — | 著作権表示と免責の段落を必ず含める（下記 2.4） | 同上 |
| CC BY-SA 4.0 | 該当しにくい | — | 表示義務。加工したデータは BY-SA で出す | 本体のライセンスは影響を受けない。取得画面などで表示と出典を示す |
| GPLv2 / GPLv3 | 結合物全体が GPL になる。MIT/Apache-2.0 の本体では不可（Apache-2.0 は GPLv2 と非互換） | 通常は別プログラム扱い。ただし密な連携は結合物とみなされうる | GPL のデータは GPL のまま配布し、ソース（元データ）を提供 | 利用者が自分で取得するなら本体の配布物に含まれない |
| CDLA-Sharing-1.0 + 30 条の 4 限定（ReazonSpeech コーパス） | — | — | 同梱しない | 学習に使う場合のみ検討 |

**「商用利用可」と「ソース非公開可」は別の話**である。

- 例 1: JMdict は商用利用に制限が無く、ソフトウェアをオープンソースにする義務も無い。ただし辞書データを加工したものは同じ（互換）ライセンスで出す必要がある。出典: https://www.edrdg.org/edrdg/licence.html
- 例 2: GPL は商用利用も販売もできるが、バイナリを配布するならソースの提供が義務になる。
- 例 3: FunASR のモデル許諾は使用・改変・共有を許すが、「参照と学習の目的に限って提供」とも書いており、商用利用の可否ははっきりしない（未確認）。出典: https://github.com/modelscope/FunASR/blob/main/MODEL_LICENSE

---

## 2. 個別の調査結果

### 2.1 Mozc

| 対象 | ライセンス | 出典 |
|---|---|---|
| コード | BSD-3-Clause（Copyright Google）。GitHub API の判定は `NOASSERTION`（LICENSE が複数の条項をまとめているため） | https://github.com/google/mozc/blob/master/LICENSE |
| `src/data/dictionary*`（dictionary00〜09.txt、`connection_single_column.txt` などを含む） | LICENSE 内で `Files: src/data/dictionary*` として、(1) IPAdic の NAIST 条項と ICOT 条項、(2) 沖縄辞書のパブリックドメイン宣言 の 2 つを併記 | https://github.com/google/mozc/blob/master/LICENSE |
| OSS 辞書の中身 | 語彙は基本的に IPAdic（mecab-ipadic-2.7.0-20070801）と同じ。沖縄辞書で固有名詞を補強。Google が手で形容詞・動詞を追加。Web から集めたカタカナ語と複合語（社員証、再起動 など）を含む。郵便番号辞書は含まない | https://github.com/google/mozc/blob/master/src/data/dictionary_oss/README.txt |
| その他のデータ（emoji、symbol、single_kanji など） | 個別の LICENSE ファイルは見当たらなかった（リポジトリ全体の LICENSE は 1 つ）。個別条件は**未確認** | `gh api repos/google/mozc/git/trees/master?recursive=1` の結果 |

- 規模: `dictionary00.txt`〜`dictionary09.txt` の合計は約 60MB（テキスト）、`connection_single_column.txt` は約 36MB（GitHub API のファイルサイズ）。
- 評価: **同梱可**。条件は、BSD-3 の表示（コードを取り込む場合）と、辞書について NAIST の著作権表示と免責の段落、ICOT の NO WARRANTY 条項をすべての複製に含めること。

### 2.2 AzooKeyKanaKanjiConverter

| 対象 | ライセンス | 出典 |
|---|---|---|
| コード（Swift） | MIT | `gh api repos/azooKey/AzooKeyKanaKanjiConverter/license` → MIT、https://github.com/azooKey/AzooKeyKanaKanjiConverter/blob/main/LICENSE |
| 同梱辞書 `azooKey_dictionary_storage`（`KanaKanjiConverterModuleWithDefaultDictionary` に submodule で組み込み） | Apache-2.0 | https://github.com/azooKey/AzooKeyKanaKanjiConverter/blob/main/.gitmodules 、https://github.com/azooKey/azooKey_dictionary_storage/blob/main/LICENSE |
| 辞書データの出典 | README は「TBW」のみ。元データ（Mozc 由来かどうか等）は**未確認** | https://github.com/azooKey/azooKey_dictionary_storage |
| 絵文字辞書 `azooKey_emoji_dictionary_storage` | GitHub API でライセンス判定なし（404）。**未確認** | `gh api repos/azooKey/azooKey_emoji_dictionary_storage/license` |
| azooKey 本体（キーボードアプリ） | MIT | https://github.com/azooKey/azooKey/blob/main/LICENSE |

- 評価: コードは Swift なので直接は取り込めないが、アルゴリズムの移植は MIT の表示で可。辞書は Apache-2.0 なので同梱可（LICENSE 同梱、NOTICE があれば継承）。ただし辞書の元データの出典が書かれていないので、同梱前に作者へ確認するのが安全。

### 2.3 Zenzai / zenz モデル（Hugging Face, Miwa-Keita）

すべて HF API の `cardData.license` で確認（2026-12-03 時点）。

| モデル | ライセンス | サイズ（HF のファイル合計） | 備考 |
|---|---|---|---|
| zenz-v1 | CC BY-SA 4.0 | 約 102MB（Q8_0 gguf） | 90M パラメタ。基盤は ku-nlp/gpt2-small-japanese-char（CC BY-SA 4.0） |
| zenz-v1-checkpoints | CC BY-SA 4.0 | 約 1.1GB | |
| zenz-v2-gguf | CC BY-SA 4.0 | 約 72MB | |
| zenz-v2.5-xsmall / small / medium | CC BY-SA 4.0 | 約 45MB / 181MB / 619MB | 26M / 91M / 310M パラメタ |
| zenz-v3-small-gguf | CC BY-SA 4.0 | 約 72MB | |
| zenz-v3.1-small / -gguf | CC BY-SA 4.0 | 約 181MB / 74MB | |
| zenz-v3.1-xsmall / -gguf | CC BY-SA 4.0 | 約 45MB / 21MB | |
| zenz-v3.2-small-gguf / xsmall-gguf | CC BY-SA 4.0 | 約 74MB / 21MB | 2026-11-07 更新。右文脈に対応 |
| input_n5_lm_v1 | Apache-2.0 | 約 120MB | n-gram LM（zenz ではない） |
| base_n5_lm | ライセンス表記なし（**未確認**） | 約 45MB | |

- 出典: https://huggingface.co/Miwa-Keita/zenz-v1 、https://huggingface.co/Miwa-Keita/zenz-v2.5-small 、https://huggingface.co/Miwa-Keita/zenz-v3.1-small 、https://huggingface.co/Miwa-Keita/zenz-v3.2-small-gguf 、https://huggingface.co/Miwa-Keita/input_n5_lm_v1 、https://huggingface.co/Miwa-Keita/base_n5_lm 、https://huggingface.co/ku-nlp/gpt2-small-japanese-char 、バージョンの違い: https://github.com/azooKey/AzooKeyKanaKanjiConverter/blob/main/Docs/zenzai.md
- v1 と v2.5 のモデルカードでは、基盤モデルが CC BY-SA 4.0 であることを理由に、モデル自体も CC BY-SA 4.0 で出すと明記している。
- 評価: **リポジトリやバイナリに同梱しない**。実行時に利用者の操作でダウンロードする方式を推奨。同梱する場合でも、別ファイルのまま扱えば本体のコードのライセンスは変わらない（1.3 節）。ただし、重みを改変（量子化、微調整、蒸留）して再配布するなら、その重みは CC BY-SA 4.0 で出し、出典と改変を表示する必要がある。

### 2.4 形態素解析辞書

| 辞書 | ライセンス | 出典 | 評価 |
|---|---|---|---|
| IPAdic（mecab-ipadic-2.7.0） | NAIST の条項（使用・複製・配布可。著作権表示と以下の段落を全複製に含める）＋ ICOT Free Software 条件（NO WARRANTY 条項を必ず付ける） | 条文: https://github.com/google/mozc/blob/master/LICENSE （`Files: src/data/dictionary*`）、取得元の例: https://github.com/lindera/lindera/blob/main/lindera-ipadic/build.rs | 同梱可（表示必須） |
| UniDic（現代書き言葉 cwj / 現代話し言葉 csj、最新 2025.12） | GPL v2.0 / LGPL v2.1 / 修正 BSD の三重ライセンス。Ver.2.x 以降の書き言葉と Ver.2.2.x 以降の話し言葉は営利利用が自由。成果を公表するときは UniDic 利用を明記 | https://clrd.ninjal.ac.jp/unidic/download.html 、https://clrd.ninjal.ac.jp/unidic/commerce_use.html | BSD を選べば同梱可。ただし 3.x 系はサイズが大きい（4 節） |
| UniDic 2.1.2（unidic-lite が使う版） | BSD（unidic-lite の README） | https://github.com/polm/unidic-lite | 同梱可 |
| SudachiDict（small / core / full） | Apache-2.0。UniDic（BSD 条項）と NEologd の一部を含む旨を LEGAL と README に記載 | https://github.com/WorksApplications/SudachiDict/blob/develop/LEGAL 、https://github.com/WorksApplications/SudachiDict#licenses | 同梱可（Apache-2.0 と UniDic の BSD 表示） |
| mecab-ipadic-NEologd | Apache-2.0。ただし COPYING で、はてなキーワード（著作権ははてな）、郵便番号データ、駅名一覧、人名データ、Web 抽出データを使ったと明記 | https://github.com/neologd/mecab-ipadic-neologd/blob/master/COPYING | 同梱は Apache-2.0 上は可。ただし更新が 2020-08 版で止まっている（lindera が取得する版 `mecab-ipadic-neologd-0.0.7-20200820`、https://github.com/lindera/lindera/blob/main/lindera-ipadic-neologd/build.rs）。サイズも大きい |

### 2.5 Rust の形態素解析器

| ライブラリ | コード | 同梱辞書・配布辞書 | 出典 |
|---|---|---|---|
| lindera 7.3.0 | MIT（crates.io も MIT） | crate 自体は辞書を含まない。`embed-ipadic` などの feature でビルド時に取り込める。配布 zip: ipadic 約 10.5MB、unidic（2.1.2）約 46MB、jumandic 約 22MB、sudachidict 約 131MB、ipadic-neologd 約 142MB、unidic-cwj 約 744MB、unidic-csj 約 758MB | https://github.com/lindera/lindera/blob/main/LICENSE 、https://github.com/lindera/lindera/releases/tag/v7.3.0 、https://github.com/lindera/lindera/blob/main/lindera/Cargo.toml |
| vibrato 0.5.3 | MIT OR Apache-2.0（LICENSE-MIT と LICENSE-APACHE） | 辞書は同梱せず、Releases で配布（v0.5.0: ipadic-mecab-2_7_0 約 7.7MB、unidic-mecab-2_1_2 約 34MB、unidic-cwj-3_1_1 約 402MB、compact 版 約 23.5MB、naist-jdic 約 10MB、jumandic 約 14MB、BCCWJ で再学習した `bccwj-suw+...` 版） | https://github.com/daac-tools/vibrato 、https://github.com/daac-tools/vibrato/releases/tag/v0.5.0 |
| sudachi.rs | Apache-2.0 | crate は辞書を含まない（README に明記）。SudachiDict を別途ダウンロード。PyPI の wheel: core 約 77MB、small 約 42MB | https://github.com/WorksApplications/sudachi.rs/blob/develop/LICENSE 、https://github.com/WorksApplications/sudachi.rs#2-download-a-sudachi-dictionary 、https://pypi.org/project/SudachiDict-core/ |
| jpreprocess（OpenJTalk の Rust 書き直し） | BSD-3-Clause | naist-jdic（BSD-3、NAIST）を使う | https://github.com/jpreprocess/jpreprocess 、https://github.com/jpreprocess/naist-jdic/blob/main/COPYING |

- vibrato の `bccwj-suw+...` 辞書は BCCWJ（現代日本語書き言葉均衡コーパス）で再学習したもの。BCCWJ 由来の重みの配布条件は**未確認**なので、使うなら原典を確かめること。
- jumandic のライセンスは**未確認**。

### 2.6 読み生成に使える資源

| 資源 | ライセンス | 出典 | 評価 |
|---|---|---|---|
| CMUdict（約 13.5 万行） | BSD-2 型（CMU）。README には「研究・商用を問わず利用は完全に無制限。再配布時は出典の明記をお願いする」 | https://github.com/cmusphinx/cmudict/blob/master/LICENSE 、https://github.com/cmusphinx/cmudict/blob/master/README | 同梱可 |
| JMdict / EDICT | CC BY-SA 4.0。ソフトウェアに使う場合は文書や About 画面などで利用と出典を示し、ライセンス文を同梱する。データは定期的に最新版へ更新する手順が必要。商用利用の制限なし、ソフトウェアの公開義務なし。加工物は同じか互換のライセンスで | https://www.edrdg.org/edrdg/licence.html | 実行時ダウンロード推奨。「定期更新の手順」が義務なので、同梱して固定する方式は不向き |
| SKK 辞書（SKK-JISYO.S/M/L/ML、JIS2、JIS3_4、geo、law、wrong、jinmei、lisp） | GPLv2 以降 | https://github.com/skk-dev/dict/blob/master/committers.md 、SKK-JISYO.L 冒頭のヘッダー https://github.com/skk-dev/dict/blob/master/SKK-JISYO.L | 同梱しない |
| SKK-JISYO.edict / edict2 | CC BY-SA 3.0（committers.md の記載。現在の EDRDG のライセンスは 4.0） | 同上 | JMdict と同じ扱い |
| SKK-JISYO.pubdic+ | Pubdic+ 独自条件（「いかなる利用方法も可」） | 同上 | 条件はヘッダーを要確認 |
| SKK-JISYO.okinawa、zipcode | パブリックドメイン（zipcode を作るプログラムは GPL） | 同上 | 同梱可 |
| bep-eng.dic（英語→カタカナ） | 辞書単体のライセンスは**未確認**。BEP の Linux ページでは「英語カタカナ読みに、石川准氏作のスクリーンリーダ『グラスルーツ』の辞書を利用させていただいている」とある | http://www.argv.org/bep/Linux/ （取得は Wayback Machine 経由: http://web.archive.org/web/2024/http://www.argv.org/bep/Linux/） | 同梱しない |
| alkana（bep-eng.dic を使う Python ライブラリ） | GPLv2（README と PyPI）。リポジトリは cod-sushi/alkana.py → zomysan/alkana.py に移動 | https://github.com/zomysan/alkana.py | 同梱しない |
| KAKASI | GPL バージョン 2。最新は 2.3.6 | http://kakasi.namazu.org/index.html.ja | 同梱しない |
| pykakasi | GPL-3.0-or-later | https://github.com/miurahr/pykakasi/blob/main/COPYING 、https://pypi.org/project/pykakasi/ | 同梱しない |
| cutlet（日本語→ローマ字） | MIT。内部で fugashi（MIT AND BSD-3-Clause）と MeCab 辞書（unidic-lite 推奨）を使う | https://github.com/polm/cutlet/blob/main/LICENSE | 方向が逆（日→ローマ字）。参考程度 |
| e2k（英語→カタカナ RNN） | コード: Unlicense（2025-04 に変更。初版の LICENSE は別だった）。辞書: CC BY-SA（Wiktionary、JMdict/EDICT）。アクセント予測: UniDic（GPLv2/LGPLv2.1/BSD）。N-gram: CMUdict（BSD-2）。作者は「重みは派生物とみなされうる」と注意 | https://github.com/Patchethium/e2k#license 、`gh api repos/Patchethium/e2k/commits?path=LICENSE` | コードは自由。**C2K/P2K の重みは CC BY-SA の学習データ由来なので、実行時ダウンロード扱い**が安全 |
| e2k-rs（sevenc-nanashi 版、crates.io `e2k` 0.2.3） | MIT。README は e2k を WTFPL と記載（旧版の条件） | https://github.com/sevenc-nanashi/e2k-rs | 同上 |
| kanalizer（VOICEVOX、英単語→読み） | コード MIT。HF のモデル（c2k.safetensors 約 4.4MB）とデータセット（約 5.6MB）も MIT。データセット v3 は CMUdict の単語などを入力に、LLM（設定では deepseek/deepseek-r1）で読みを生成したもの | https://github.com/VOICEVOX/kanalizer 、https://huggingface.co/VOICEVOX/kanalizer-model 、https://huggingface.co/datasets/VOICEVOX/kanalizer-dataset/blob/main/dataset/README.md | **同梱可**。LLM の出力を学習データに使うことについての、LLM 提供者の利用規約上の扱いは**未確認** |
| Wikipedia 由来の読み | 本文は CC BY-SA 4.0 と GFDL のデュアル。再利用にはリンク等で著者を示し、改変は CC BY-SA 4.0 以降で | https://en.wikipedia.org/wiki/Wikipedia:Copyrights | 実行時ダウンロード扱い |
| Wikidata 由来の読み（Lexeme を含む構造化データ） | CC0。その他の名前空間のテキストは CC BY-SA 4.0 | https://www.wikidata.org/wiki/Wikidata:Licensing | 同梱可（構造化データに限る） |
| OpenJTalk | 修正 BSD（Nagoya Institute of Technology） | https://github.com/r9y9/open_jtalk/blob/1.11/src/COPYING | 同梱可 |
| pyopenjtalk | MIT。辞書 `open_jtalk_dic_utf_8-1.11` を実行時に GitHub Releases からダウンロードする | https://github.com/r9y9/pyopenjtalk/blob/master/LICENSE.md 、https://github.com/r9y9/pyopenjtalk/blob/master/pyopenjtalk/__init__.py | 参考（Python） |
| OpenJTalk の辞書（naist-jdic） | BSD-3（NAIST） | https://github.com/jpreprocess/naist-jdic/blob/main/COPYING | 同梱可 |
| pyopenjtalk-plus（tsukumijima） | GitHub API の判定は `NOASSERTION`。**未確認** | `gh api repos/tsukumijima/pyopenjtalk-plus/license` | — |

### 2.7 G2P と英語→カタカナ転写モデル（Hugging Face）

| モデル | ライセンス | サイズ | 出典 |
|---|---|---|---|
| VOICEVOX/kanalizer-model | MIT | 約 4.4MB | https://huggingface.co/VOICEVOX/kanalizer-model |
| e2k の重み（GitHub Releases） | 2.6 節を参照 | C2K 約 4.4MB、turbo 約 1.1MB | https://github.com/Patchethium/e2k/releases |
| ayousanz/cc-g2pnp-japanese-g2p-conformer-ctc（日本語 G2P） | MIT | 約 1.0GB（.pt） | https://huggingface.co/ayousanz/cc-g2pnp-japanese-g2p-conformer-ctc |
| pyon0024/tinyllama-katakana-converter | Apache-2.0（基盤 TinyLlama-1.1B-Chat） | 約 4.4GB | https://huggingface.co/pyon0024/tinyllama-katakana-converter |

- HF で「english katakana」を検索したが、該当は 0 件だった（2026-12-03、API 検索）。「e2k」で引っかかる YanSong97 などのモデルは名前が似ているだけで、英語→カタカナとは関係が無いと見られる（中身は**未確認**）。

### 2.8 音声認識モデル（将来用）

| モデル | ライセンス | サイズ | 出典 |
|---|---|---|---|
| Whisper（OpenAI） | コードと重みとも MIT（GitHub README）。HF のモデルカードは large-v3・small・base・tiny が apache-2.0、large-v3-turbo が mit と表記が分かれる | large-v3-turbo 約 1.6GB | https://github.com/openai/whisper#license 、https://huggingface.co/openai/whisper-large-v3 、https://huggingface.co/openai/whisper-large-v3-turbo |
| kotoba-whisper v2.0 / v2.2 / bilingual-v1.0 | Apache-2.0。ReazonSpeech の `all` サブセットで学習 | v2.0 約 1.5GB | https://huggingface.co/kotoba-tech/kotoba-whisper-v2.0 |
| ReazonSpeech モデル（nemo-v2、k2-v2、espnet-v2） | Apache-2.0 | k2-v2 の int8 エンコーダ 約 155MB | https://huggingface.co/reazon-research/reazonspeech-k2-v2 、https://github.com/reazon-research/ReazonSpeech |
| ReazonSpeech コーパス | CDLA-Sharing-1.0。利用は日本の著作権法 30 条の 4 の目的に限ると同意が必要 | — | https://huggingface.co/datasets/reazon-research/reazonspeech |
| sherpa-onnx（本体） | Apache-2.0 | — | https://github.com/k2-fsa/sherpa-onnx |
| sherpa-onnx の日本語モデル | `sherpa-onnx-zipformer-ja-reazonspeech-2024-08-01`（約 713MB の tar.bz2、元は reazonspeech-k2-v2 で Apache-2.0）、`zipformer-ja-en-reazonspeech-2025-01-17`（約 438MB、ライセンス**未確認**）、`nemo-parakeet-tdt_ctc-0.6b-ja-35000-int8`（約 489MB。元の nvidia/parakeet-tdt_ctc-0.6b-ja は CC BY 4.0）、`sense-voice-zh-en-ja-ko-yue`（int8 版 約 163MB。SenseVoiceSmall は FunASR Model License） | 左記 | https://github.com/k2-fsa/sherpa-onnx/releases/tag/asr-models 、https://k2-fsa.github.io/sherpa/onnx/pretrained_models/offline-transducer/zipformer-transducer-models.html 、https://huggingface.co/nvidia/parakeet-tdt_ctc-0.6b-ja 、https://huggingface.co/FunAudioLLM/SenseVoiceSmall 、https://github.com/modelscope/FunASR/blob/main/MODEL_LICENSE |

- 評価: どれもサイズが大きいので、**実行時ダウンロード**にする。商用での使いやすさは Whisper（MIT）、ReazonSpeech モデル（Apache-2.0）、kotoba-whisper（Apache-2.0）が明快。SenseVoice は独自許諾で、「参照と学習の目的に限る」という文言と、誹謗の禁止に違反すると許諾が自動で消える条項があるので、既定にしない。

---

## C. 推奨

### C.1 本体のライセンス

**`MIT OR Apache-2.0`（デュアル）を推奨する。**

理由:

1. Rust の API Guidelines（C-PERMISSIVE）が、エコシステムとの互換性を最大にしたい crate にこの形を推奨している。依存する lindera（MIT）、vibrato（MIT OR Apache-2.0）、sudachi.rs（Apache-2.0）、kanalizer（MIT）といずれも整合する。
2. Apache-2.0 は特許の許諾と NOTICE の仕組みがあり、企業が採用しやすい。
3. Apache-2.0 は GPLv2 と非互換だが、MIT を選べる形にしておけば、GPLv2 のプロジェクト（例: SKK 系、fcitx/ibus の周辺）からも取り込める。

実装上の決まり:

- `Cargo.toml` に `license = "MIT OR Apache-2.0"`。`LICENSE-MIT` と `LICENSE-APACHE` を置く。
- `THIRD_PARTY_NOTICES`（または `licenses/` ディレクトリ）を作り、同梱するデータの著作権表示と条文を全文で収録する。特に IPAdic/Mozc 辞書の NAIST と ICOT の段落は「全複製に含める」が条件。
- `cargo-deny` などで依存の許可リストを `MIT`、`Apache-2.0`、`BSD-2-Clause`、`BSD-3-Clause`、`Unlicense`、`ISC`、`Zlib`、`Unicode-3.0` 程度に絞り、GPL や CC BY-SA の混入を CI で止める。

### C.2 同梱してよい資源（本体リポジトリとバイナリに入れてよい）

| 資源 | 条件 |
|---|---|
| Mozc OSS 辞書（`src/data/dictionary_oss`） | BSD-3（Google）、NAIST、ICOT の NO WARRANTY、沖縄辞書 PD の表示を同梱 |
| IPAdic 2.7.0 | NAIST と ICOT の段落を同梱 |
| UniDic 2.1.2（または 2.x 以降を BSD で） | 修正 BSD の表示。成果を公表するときは UniDic の利用を明記 |
| SudachiDict small/core | Apache-2.0 の文と、LEGAL にある UniDic の BSD 表示 |
| naist-jdic / OpenJTalk のコード | BSD-3 の表示 |
| CMUdict | BSD 型の表示。出典の明記（お願いの形） |
| kanalizer のモデル（約 4.4MB） | MIT の表示 |
| Wikidata の Lexeme 等の構造化データ | CC0（表示義務なしだが、出典を書くのが望ましい） |
| azooKey_dictionary_storage | Apache-2.0。元データの出典が未記載なので、同梱前に作者へ確認 |
| 自作の技術用語読み辞書 | KotoScope 本体と同じライセンス（または CC0）で自作する。GPL や BY-SA の辞書から写さない |

### C.3 ビルド時・実行時ダウンロードにすべき資源

| 資源 | 理由 | 方式 |
|---|---|---|
| zenz-v1〜v3.2 | CC BY-SA 4.0、21MB〜 | 実行時、利用者が選んでダウンロード。取得画面にライセンスと出典を表示 |
| JMdict/EDICT | CC BY-SA 4.0、定期更新の手順が義務 | 実行時にダウンロードと更新。About 画面で謝辞（起動画面だけでは不十分とライセンスに明記） |
| Wikipedia 由来の読み | CC BY-SA 4.0 | 別配布のデータパック（BY-SA）として |
| e2k の C2K/P2K の重み | 学習データが CC BY-SA。作者自身が派生物の可能性を指摘 | 実行時ダウンロード（任意）。既定は kanalizer |
| UniDic 3.x / SudachiDict full / NEologd / lindera unidic-cwj | 100MB〜750MB と大きい | ビルド時 feature か実行時ダウンロード |
| ASR モデル（Whisper、kotoba-whisper、ReazonSpeech、sherpa-onnx） | 数百 MB〜数 GB | 実行時ダウンロード。SenseVoice は既定にしない |

### C.4 使わない資源

- SKK-JISYO.S/M/L/ML 等（GPLv2+）、alkana と bep-eng.dic（GPLv2。辞書単体の条件は未確認）、KAKASI（GPLv2）、pykakasi（GPL-3.0-or-later）。
- どうしても使う場合は、(a) 本体とは別のリポジトリ・別の配布物（GPL）として出し、(b) KotoScope 本体はファイル形式だけを知っていて利用者が自分で置く、という形にする。本体のコードに取り込んだり、辞書を変換して本体のデータに混ぜたりはしない。
- ReazonSpeech コーパスそのもの（30 条の 4 限定）。

---

## 付録: 確認に使ったコマンド

```sh
# GitHub のライセンス判定
gh api repos/google/mozc/license                       # NOASSERTION（BSD-3 + NAIST/ICOT + PD の複合）
gh api repos/azooKey/AzooKeyKanaKanjiConverter/license # MIT
gh api repos/azooKey/azooKey_dictionary_storage/license # Apache-2.0
gh api repos/lindera/lindera/license                   # MIT
gh api repos/daac-tools/vibrato/license                # Apache-2.0（LICENSE-MIT も併存）
gh api repos/WorksApplications/sudachi.rs/license      # Apache-2.0
gh api repos/neologd/mecab-ipadic-neologd/license      # NOASSERTION（COPYING は Apache-2.0）
gh api repos/cmusphinx/cmudict/license                 # NOASSERTION（BSD-2 型）
gh api repos/miurahr/pykakasi/license                  # GPL-3.0
gh api repos/polm/cutlet/license                       # MIT
gh api repos/Patchethium/e2k/license                   # Unlicense
gh api repos/cod-sushi/alkana.py/license               # GPL-2.0（zomysan/alkana.py へ移動）
gh api repos/r9y9/pyopenjtalk/license                  # NOASSERTION（LICENSE.md は MIT）
gh api repos/openai/whisper/license                    # MIT
gh api repos/k2-fsa/sherpa-onnx/license                # Apache-2.0
gh api repos/reazon-research/ReazonSpeech/license      # Apache-2.0
gh api repos/VOICEVOX/kanalizer                        # MIT
gh api repos/jpreprocess/jpreprocess                   # BSD-3-Clause
# Hugging Face
curl -s https://huggingface.co/api/models/Miwa-Keita/zenz-v3.1-small   # cardData.license = cc-by-sa-4.0
```
