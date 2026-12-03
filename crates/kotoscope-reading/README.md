# kotoscope-reading

英単語・技術用語・固有名詞に、日本語の読み（ひらがな）を自動で付けるエンジンです。
`PostgreSQL` → ぽすとぐれすきゅーえる、`llama.cpp` → らましーぴーぴー、`GPT-4o` → じーぴーてぃーふぉーおー のように、IME 辞書の「読み」を作るために使います。

```rust
use kotoscope_reading::ReadingGenerator;

let g = ReadingGenerator::new()
    .with_overrides([("Kubernetes".to_string(), vec!["けーはちえす".to_string()])]);
for r in g.generate("GitHub Actions") {
    println!("{} {:?} {:.2}", r.kana, r.source, r.confidence);
}
// どの方式・分割で作ったか
for (r, trace) in g.generate_with_trace("llama.cpp") {
    println!("{} <- {:?}", r.kana, trace.parts);
}
```

- 返り値は信頼度の降順、読みの重複なし、最大 `max_candidates` 件（既定 4、`with_max_candidates` で変更）。
- 読めない入力（漢字を含む、絵文字など）は空を返します。
- ネットワークは使いません。辞書はバイナリに埋め込み、初回使用時に展開します（`warm_up()` で先に展開できます）。

## 方式

表記をトークンに分け（camelCase / PascalCase / snake / kebab / ドット / 空白 / 数字の境界 / 記号 / かな）、
トークンの範囲ごとに読みの候補を作り、ビームサーチ（幅 8）で連結します。全体の信頼度は部分の信頼度の積です。
辞書の語は複数トークンにまたがって照合するので、`GitHub`（Git + Hub）や `KotoScope` も 1 語として引けます。

| 方式 | `ReadingSource` | 内容 | 信頼度の目安 |
| --- | --- | --- | --- |
| 利用者の修正 | `User` | `with_overrides` で渡した読み。複合語の中でも使う | 1.0 |
| 組み込み読み辞書 | `Lexicon` | `data/lexicon.tsv`。大文字小文字と区切りの違いは同じ語とみなす（低めの信頼度） | 0.95 / 0.9 |
| 発音辞書 | `Phoneme` | CMUdict の ARPAbet をカナ規則で変換。綴りを母音の手がかりに使う（`computer` → こんぴゅーたー） | 0.6 |
| 派生語 | `Phoneme` | 発音辞書に無い語を、語形変化（sharding = shard + -ing）、接頭辞（debounce = de- + bounce）、2 語の複合（lockfile）として読む | 0.4〜0.6 |
| ローマ字 | `Romaji` | ヘボン式・訓令式として全体が解析でき、英語らしくない語（sushi, omotenashi） | 0.2〜0.7 |
| 綴り読み | `Spelling` | 全大文字 2〜6 文字、母音の無い短い語、1 文字。A→えー … Z→ぜっと（ずぃー は第 2 候補） | 0.7〜0.8 |
| 規則 | `Rule` | 英語の綴り→発音の規則（接尾辞 -tion, -ing, -er, -ment, -ware, -ity…、母音の綴り、magic e、子音の綴り） | 0.3 |
| かな | （`Rule`） | カタカナ→ひらがな、ひらがなはそのまま | 1.0 |
| 数字 | （`Rule`） | 英字の直後（v2, GPT-4, Python3）は英語読み優先、それ以外は日本語読み優先。両方を候補にする | 0.9 / 0.6 |
| 記号 | （`Rule`） | `+` ぷらす、`#` しゃーぷ、`&` あんど、`@` あっと、`%` ぱーせんと。`.` は読まない（どっと は低い候補）。数字の間の `.` は てん | |

読み全体の `ReadingSource` は、読み方を持つ部分のうち信頼度が最も低い部分の方式です（かな・数字・記号だけのときは `Rule`）。
部分ごとの方式は `generate_with_trace` の `Trace` で確認できます。

方式ごとの精度を測るために `with_methods(Methods { .. })` で方式を個別に切れます。

## データの出典とライセンス

| ファイル | 出典 | ライセンス |
| --- | --- | --- |
| `data/lexicon.tsv` | KotoScope contributors が自分たちの知識で作成（外部の辞書ファイルは複製していない） | プロジェクトと同じ（MIT OR Apache-2.0） |
| `data/cmudict.tsv.gz` | [CMUdict](https://github.com/cmusphinx/cmudict)（commit `74790861f652b15e4ac49015a90074ad62a27690`）を `scripts/build_cmudict.py` で整形（`[a-z]+` の語のみ、1 語 2 発音まで、約 11.7 万語、gzip 約 0.85MB） | BSD-2-Clause 型。著作権表示は `NOTICE` |
| `tests/fixtures/dev_unseen.tsv` | KotoScope contributors が作成した開発用セット | プロジェクトと同じ |

- CMUdict の LICENSE（BSD-2-Clause 型）はソース・バイナリでの再配布を、著作権表示と免責の再掲を条件に認めています。
  バイナリに埋め込むため、配布物には `NOTICE` を同梱してください。
- 埋め込みを外したい場合は `default-features = false` にし、利用者が用意した `cmudict.dict` を
  `PhonemeDict::from_path` で読み込んで `with_phoneme_dict` に渡します（原本の形式・整形後の形式のどちらも読めます）。
- GPL 系の資源（alkana、bep-eng.dic、SKK 辞書、KAKASI）は使っていません。

CMUdict の再生成:

```sh
curl -sSL -o /tmp/cmudict.dict \
  https://raw.githubusercontent.com/cmusphinx/cmudict/74790861f652b15e4ac49015a90074ad62a27690/cmudict.dict
python3 -I scripts/build_cmudict.py /tmp/cmudict.dict data/cmudict.tsv.gz
```

### 組み込み読み辞書の形式

```
# コメント
表記<TAB>読み1[,読み2...]<TAB>備考
SQL	えすきゅーえる,しーくぇる	acronym
```

読みはひらがな（カタカナも可、読み込み時にひらがなへ正規化）。先頭の読みが第 1 候補です。

## 評価

- `tests/spec_examples.rs`: 仕様書の例（PostgreSQL, Kubernetes, ONNX, llama.cpp, piper-plus, Claude Code, GitHub Actions, RAG, Zero-Shot, CoreML）の第 1 候補。
  llama.cpp などの複合語は辞書に行として入れず、部品の組み合わせで読めることを確かめています。
- `tests/fixtures/dev_unseen.tsv`: 組み込み辞書に**入っていない**語の開発用セット（英単語、頭字語、ローマ字、複合語、数字、かな）。
  `tests/dev_set.rs` で辞書と重複しないこと（表記ゆれのキーで比較）を検証します。
  ゴールドデータ（`datasets/`）は別に作られるもので、この crate は参照しません。
- 方式別の Top-1 / Top-3 一致率:

  ```sh
  cargo run -p kotoscope-reading --example eval_dev --release -- --misses
  ```

- 性能: `cargo bench -p kotoscope-reading`（初期化、`generate` 1 回）。
- `tests/properties.rs`（proptest）: 任意の文字列で panic しない、返る読みはすべて `kana::is_valid_reading` を満たす、決定的。

## 既知の制約

- 発音辞書の読みは米語の発音に基づくため、日本の慣用（とくに綴りに引かれた読み）と合わないことがあります（`read` → れっど、`bottle` → ぼっとる など）。慣用読みは組み込み辞書か利用者の修正で補います。
- 規則（`Rule`）の精度は低いので、信頼度を低くしています。
- 促音（っ）や撥音（ん）の挿入は、綴りの二重子音などを手がかりにした近似です。
- 同じ綴りで品詞により読みが変わる語（`use` ゆーす / ゆーず）は文脈を見ずに両方を候補にします。
- 漢字を含む語は読みを生成しません（空を返します）。

## 検討中の拡張

### 漢字（feature `morphology`、未実装）

漢字を含む語は、形態素解析器の辞書の読みで補う案です。既定では off にします。

- [lindera](https://github.com/lindera/lindera)（MIT）＋ IPAdic（NAIST + ICOT 条項、zip 約 10.5MB）が小さく扱いやすい。
  UniDic 2.1.2（BSD、約 46MB）、SudachiDict（Apache-2.0、約 131MB）は大きい。
- IPAdic 系の素性の「読み形」（発音形ではない）をひらがなにして使う。
- 辞書の埋め込みでバイナリが 10MB 以上増えるため、IME 本体のかな漢字変換辞書の逆引きで足りるかを先に確かめる。

### 学習済みモデル（kanalizer）

[kanalizer](https://github.com/VOICEVOX/kanalizer)（MIT、モデル約 4.4MB）は辞書に無い英単語にも読みを出せますが、
crates.io に無く（git 依存）、ビルド時に Hugging Face からモデルを取得するため、オフラインでビルドできる要件と合わず今回は組み込んでいません。
入れる場合は optional feature とし、`eval_dev` で CMUdict + 規則と精度を比べてから既定にするかを決めます。
