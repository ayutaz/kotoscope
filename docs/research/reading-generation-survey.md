# 読み生成方式の比較（KotoScope 実装者向け）

- 調査日: 2026-12-03
- 目的: 英語の技術用語（PostgreSQL、Kubernetes、ONNX、llama.cpp、GitHub Actions、RAG、CoreML など）と、漢字かな混じりの語に、ひらがなの読みを自動で付ける方式を選ぶための材料をそろえる。
- ライセンスの詳細と根拠は `license-analysis.md` を参照。ここでは方式の比較に必要な範囲だけを再掲する。
- 確認できなかった数値は「未確認」と書いた。

---

## 1. 問題の分解

技術用語の読みは、性質の違う 4 種類が混ざっている。方式は 1 つで済まず、種類ごとに振り分ける必要がある。

| 種類 | 例 | 必要な処理 |
|---|---|---|
| A. 発音できる英単語 | Kubernetes、Actions | 英単語→カタカナの転写 |
| B. 慣用読みが決まっている略語 | ONNX、RAG | 辞書（規則では当たらない） |
| C. 文字ごとに読む略語 | ML（CoreML の後半）、SQL | アルファベット読みの規則と、A/C の判定 |
| D. 記号・大文字小文字・数字が混ざる複合語 | llama.cpp、PostgreSQL、GitHub | 分割（`.`、CamelCase、数字の境目）してから A〜C に振る |

下の表は、KotoScope が**正解として定めたい読みの例**である。外部の出典は無く、評価用データを作るときに決める値の見本として置く（要確認）。

| 表記 | 期待する読みの例 | 種類 |
|---|---|---|
| Kubernetes | くーばねてぃす / くばねてぃす | A（揺れあり） |
| PostgreSQL | ぽすとぐれすきゅーえる | D → A + C |
| ONNX | おにきす | B |
| RAG | らぐ | B |
| CoreML | こあえむえる | D → A + C |
| GitHub Actions | ぎっとはぶあくしょんず | D → A + A |
| llama.cpp | らまどっとしーぴーぴー | D → A + 記号 + C |

読みに揺れがある語（Kubernetes など）は、候補を複数返せる設計にしておくとよい。

---

## 2. 英語技術用語の読み生成方式

### 2.1 方式の一覧

| 方式 | 代表的な実装・資源 | ライセンス | サイズ | 精度の公開情報 | Rust から |
|---|---|---|---|---|---|
| (1) 自作の技術用語辞書 | KotoScope 内で作る | 本体と同じにできる | 数十 KB〜 | — | そのまま |
| (2) 英語→カタカナ辞書の参照 | alkana（bep-eng.dic） | GPLv2 | data.py 約 1.8MB、wheel 約 371KB | 未知語は `None` を返す（辞書に無い語は出ない）。収録語数は未確認 | 移植不可（GPL） |
| (2') 同上 | JMdict/EDICT の外来語の見出し | CC BY-SA 4.0 | — | — | データとして読める（実行時ダウンロード） |
| (2'') 同上 | Wikidata の Lexeme | CC0 | — | 技術用語の網羅度は未確認 | データとして読める |
| (3) アルファベット読みの規則 | 自作（A→えー、B→びー…） | 自作 | 極小 | — | そのまま |
| (4) ローマ字読み | 自作か既存のローマ字表 | — | 極小 | 英語には合わない（Kubernetes を「くべるねてす」と読むなど）。補助のみ | そのまま |
| (5) CMUdict の音素→カナ変換規則 | CMUdict（約 13.5 万行）＋自作の変換表 | BSD-2 型 | 約 3.6MB | 公開された精度は無い | そのまま |
| (6) 学習済みの小型モデル（英字→カナ） | kanalizer（VOICEVOX） | コード・モデル・データセットとも MIT | モデル約 4.4MB | 公開値は見つからなかった（未確認） | Rust crate あり（git 依存） |
| (6') 同上 | e2k の C2K / P2K（Patchethium） | コード Unlicense、学習データは CC BY-SA（Wiktionary、JMdict） | C2K 約 4.4MB、turbo 約 1.1MB | 下表 | Rust 版あり |
| (7) 発音可否の判定（A か C か） | e2k の NGram（線形 SVM） | 学習データは CMUdict（BSD-2） | 約 0.67MB（zip） | 再現率 98.9%、略語の却下率 90.5% | Rust 版あり |
| (8) 汎用 LLM の小型版 | pyon0024/tinyllama-katakana-converter | Apache-2.0 | 約 4.4GB | 未確認 | IME 用には大きすぎる |

出典:

- alkana: https://github.com/zomysan/alkana.py （README、`alkana/data.py` のサイズは GitHub API）、https://pypi.org/project/alkana/
- JMdict: https://www.edrdg.org/edrdg/licence.html
- Wikidata: https://www.wikidata.org/wiki/Wikidata:Licensing
- CMUdict: https://github.com/cmusphinx/cmudict （`cmudict.dict` 135,166 行、3,618,488 バイト）
- kanalizer: https://github.com/VOICEVOX/kanalizer 、https://huggingface.co/VOICEVOX/kanalizer-model 、https://huggingface.co/datasets/VOICEVOX/kanalizer-dataset
- e2k: https://github.com/Patchethium/e2k 、https://github.com/Patchethium/e2k/releases
- tinyllama-katakana-converter: https://huggingface.co/pyon0024/tinyllama-katakana-converter

### 2.2 e2k の公開精度

e2k の README による（学習に使っていない辞書の 1,566 語で評価。完全一致は、その語の参照表記のどれかに一致すれば正解）。

| モデル | 版 | BLEU | 完全一致 | CER |
|---|---|---|---|---|
| C2K（英字→カナ） | base | 0.843 | 67.1% | 12.8% |
| C2K | turbo | 0.846 | 67.9% | 12.7% |
| P2K（CMUdict 音素→カナ） | base | 0.776 | 56.2% | 17.9% |
| P2K | turbo | 0.778 | 55.8% | 17.6% |

- 出典: https://github.com/Patchethium/e2k#performance
- 読み取れること: 英字から直接変換する C2K の方が、音素を経由する P2K より良い。完全一致は 7 割弱なので、**モデルだけでは IME の第 1 候補として足りない**。辞書で上書きする前提が要る。
- 評価データは一般の辞書語で、技術用語ではない。技術用語での精度は未確認。

### 2.3 Rust から使う場合の具体

| ライブラリ | 入手方法 | モデルの扱い | 出典 |
|---|---|---|---|
| kanalizer（`infer/crates/kanalizer-rs`、パッケージ名 `kanalizer`） | crates.io に `kanalizer` という名前の crate は無い（2026-12-03 時点の API 検索）。git 依存で使う。最新リリースは 0.1.1（2025-05-21） | build.rs がビルド時に HF からモデル（タグ v5）を取得する。`compress_model` feature（既定）で brotli 圧縮して埋め込む。推論は ndarray | https://github.com/VOICEVOX/kanalizer/tree/main/infer/crates/kanalizer-rs |
| e2k（Patchethium の `e2k-rs` ディレクトリ） | crates.io には無い（モデルがサイズ上限を超えるため）。git 依存でタグを固定 | `embedded()` で約 11MB をバイナリに埋め込み。turbo は 1 モデルあたり約 1.1MB 追加。`from_path` で実行時読み込みも可 | https://github.com/Patchethium/e2k/blob/master/e2k-rs/README.md |
| e2k（sevenc-nanashi 版、crates.io `e2k` 0.2.3） | crates.io | e2k の旧版（0.2.0）のモデルを使用 | https://github.com/sevenc-nanashi/e2k-rs |

kanalizer の補足:

- 推論コードは e2k が元になっている（README の謝辞）。
- 学習データは e2k と違い、CMUdict の単語などを入力に LLM（設定ファイルでは deepseek/deepseek-r1）で読みを付けて作ったもので、MIT で公開されている。このため、CC BY-SA の学習データという e2k の問題を避けられる。LLM の出力を学習に使うことの、LLM 提供者の規約上の扱いは未確認。
- 出典: https://huggingface.co/datasets/VOICEVOX/kanalizer-dataset/blob/main/dataset/README.md 、https://github.com/VOICEVOX/kanalizer/blob/main/dataset/README.md

### 2.4 方式ごとの長所と短所（判断用）

| 方式 | 長所 | 短所 |
|---|---|---|
| 自作辞書 | 慣用読み（ONNX→おにきす）を確実に当てられる。ライセンスの問題が無い | 人手がかかる。網羅に限界 |
| 既存の英→カナ辞書 | 一般語の網羅 | 使える辞書は GPL（bep）か CC BY-SA（JMdict）。技術用語は少ないと見られる（未確認） |
| アルファベット読み | 略語（ML、SQL）に強い。決定的 | ONNX、RAG のような慣用読みは外す |
| CMUdict + 変換規則 | 決定的で説明しやすい | CMUdict に無い造語（Kubernetes など）は引けない。規則を作る手間 |
| kanalizer / e2k C2K | 未知語にも何かしら出せる。小さい（数 MB） | 完全一致は 7 割弱（e2k の公開値）。出力が揺れる |
| 汎用 LLM | 文脈で読み分けできる可能性 | 数 GB。IME の応答時間に合わない |

---

## 3. 漢字の読み付け（Rust の形態素解析）

### 3.1 辞書サイズとライセンス

| 解析器 | 辞書 | 配布サイズ | 辞書のライセンス | 出典 |
|---|---|---|---|---|
| lindera 7.3.0（MIT） | IPAdic 2.7.0 | zip 約 10.5MB | NAIST + ICOT 条項 | https://github.com/lindera/lindera/releases/tag/v7.3.0 |
| 同 | UniDic 2.1.2 | zip 約 46MB | BSD（三重ライセンスから選択） | 同上 |
| 同 | SudachiDict | zip 約 131MB | Apache-2.0（UniDic の BSD 表示を含む） | 同上 |
| 同 | ipadic-NEologd（2020-08-20 版） | zip 約 142MB | Apache-2.0（はてなキーワード等を使用） | 同上 |
| 同 | UniDic cwj / csj | zip 約 744MB / 758MB | GPL/LGPL/BSD | 同上 |
| vibrato 0.5.3（MIT OR Apache-2.0） | ipadic-mecab-2_7_0 | tar.xz 約 7.7MB | NAIST + ICOT | https://github.com/daac-tools/vibrato/releases/tag/v0.5.0 |
| 同 | unidic-mecab-2_1_2 | tar.xz 約 34MB | BSD | 同上 |
| 同 | unidic-cwj-3_1_1（compact） | tar.xz 約 23.5MB（完全版は約 402MB） | GPL/LGPL/BSD | 同上 |
| 同 | naist-jdic-mecab-0_6_3b | tar.xz 約 10MB | BSD-3 | 同上 |
| sudachi.rs（Apache-2.0） | SudachiDict small / core / full | PyPI の wheel で small 約 42MB、core 約 77MB | Apache-2.0 | https://pypi.org/project/SudachiDict-core/ 、https://github.com/WorksApplications/SudachiDict |
| jpreprocess（BSD-3） | naist-jdic（OpenJTalk 用） | — | BSD-3 | https://github.com/jpreprocess/jpreprocess 、https://github.com/jpreprocess/naist-jdic |

補足:

- lindera は `embed-ipadic`、`embed-unidic` などの feature で辞書をバイナリに埋め込める（https://github.com/lindera/lindera/blob/main/lindera/Cargo.toml）。
- IPAdic 系の素性には読み（カタカナ）と発音が入っている（vibrato の README の出力例「本 → ホン,ホン」 https://github.com/daac-tools/vibrato#2-tokenization）。カタカナをひらがなに変えれば IME の読みとして使える。発音形（「は」→「ワ」など）ではなく、読み形を使うこと。
- jpreprocess は OpenJTalk の Rust 書き直しで、数字の読み（NJD の数字処理）やアクセントも扱う。IME の読みとしては、数字や記号の読み上げ規則の参考になる。
- 漢字の読みは辞書の網羅でほぼ決まる。IME 本体がかな漢字変換の辞書（Mozc OSS 辞書など）を持つなら、その辞書の「表記→読み」を逆引きに使う方法もある。Mozc OSS 辞書は語彙が IPAdic とほぼ同じで、Web から集めたカタカナ語と複合語を足したもの（https://github.com/google/mozc/blob/master/src/data/dictionary_oss/README.txt）。

### 3.2 選び方の目安

| 重視する点 | 推奨 |
|---|---|
| 小さく、ライセンスが単純 | vibrato または lindera と IPAdic（7.7〜10.5MB） |
| 新語に強い | SudachiDict core（約 77MB）。Apache-2.0 で扱いやすい |
| 学術的に整った短単位 | UniDic（2.1.2 は BSD で約 34〜46MB。3.x は compact でも約 23.5MB、完全版は数百 MB） |
| NEologd | 2020-08 版で更新が止まっているので、既定にはしない |

---

## 4. 推奨するベースライン構成

```
入力（表記）
  │
  ├─ 0. 正規化: 全角→半角、前後の記号除去
  ├─ 1. 自作の技術用語辞書を完全一致で引く ──────── 当たれば確定（例: ONNX→おにきす, RAG→らぐ）
  ├─ 2. 分割: `.` `-` `_` 空白、CamelCase、英字と数字の境目、既知の接尾辞（SQL, ML, JS など）
  │      例: llama.cpp → [llama][.][cpp], PostgreSQL → [Postgre][SQL], GitHub → [Git][Hub]
  ├─ 3. 部分ごとに処理
  │      a. 自作辞書（部分語: Git→ぎっと, Hub→はぶ, Postgre→ぽすとぐれ）
  │      b. 記号表（. → どっと, + → ぷらす, # → しゃーぷ）
  │      c. 発音可否の判定（全大文字で短い語や母音の無い語は文字読み。
  │         必要なら e2k の NGram〔CMUdict 由来・BSD-2〕を使う）
  │           ├─ 文字読み → アルファベット読みの表（ML→えむえる, cpp→しーぴーぴー）
  │           └─ 発音する → kanalizer（MIT, 約 4.4MB）でカタカナ → ひらがな
  ├─ 4. 漢字かな混じりの部分 → vibrato / lindera + IPAdic の読み形 → ひらがな
  └─ 5. 候補を複数返す（辞書の読み > モデルの読み > 文字読み）。利用者の選択を学習して辞書に戻す
```

この構成を選ぶ理由:

- 既定で同梱するのは、自作辞書（本体と同じライセンス）、kanalizer（MIT）、IPAdic（NAIST）、CMUdict 由来の判定（BSD-2）だけで、GPL と CC BY-SA を含まない。
- 慣用読み（ONNX、RAG）はモデルでも規則でも当たらないので、自作辞書を最優先に置く。
- e2k の公開値（C2K の完全一致 67.1%）から、モデルは「辞書に無い語の候補を出す役」にとどめ、第 1 候補の確定には使わない。
- e2k の C2K/P2K の重みは CC BY-SA の学習データ由来なので、使うなら任意の実行時ダウンロードとし、kanalizer と精度を比べてから決める。

### 4.1 次にやること（実装者向け）

1. 技術用語の評価セットを作る（表記、期待する読み、許容する揺れ）。上の 7 語に加え、数百語規模を目安にする。読みの正解は KotoScope 側で決め、出典の無い外部データを写さない。
2. kanalizer と e2k C2K（base / turbo）を同じ評価セットで比べる（完全一致、CER）。kanalizer の精度は公開値が見つからなかったので、この比較が必要。
3. 分割規則と文字読み判定の単体テストを作る。
4. 漢字の読みは、まず vibrato または lindera と IPAdic で始め、未知語の率を見てから SudachiDict core に替えるかを決める。

---

## 5. 参考: 日本語→ローマ字や、逆方向の資源

| 資源 | 方向 | ライセンス | 使い道 |
|---|---|---|---|
| cutlet | 日本語→ローマ字。UniDic に外国語の綴りがあれば使う（カツカレー → Cutlet curry） | MIT | 逆引きの発想の参考。UniDic の「外国語の綴り」の項目は、英語表記→カタカナの対応表の材料になりうる（UniDic は BSD を選べる）。項目の網羅度は未確認 |
| KAKASI / pykakasi | 漢字→かな、ローマ字 | GPLv2 / GPL-3.0-or-later | 使わない |
| zenz（Zenzai） | かな→漢字（変換方向が逆） | CC BY-SA 4.0 | 読み生成ではなく、変換品質の向上に使う候補。実行時ダウンロード |

- 出典: https://github.com/polm/cutlet 、http://kakasi.namazu.org/index.html.ja 、https://github.com/miurahr/pykakasi 、https://huggingface.co/Miwa-Keita/zenz-v3.1-small
