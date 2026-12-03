# IME ユーザー辞書の取り込み形式 調査メモ

- 調査日: 2026-12-03
- 目的: KotoScope の辞書エクスポート（表記・読み・品詞・コメント）を、既存 IME のユーザー辞書の取り込み形式で書き出すための仕様確定
- Mozc ソースの参照版: google/mozc `26a0f5ee9fafebf8524598194390d5510a51000c`（2026-12-01 のコミット）。以下、`MOZC/` は
  `https://github.com/google/mozc/blob/26a0f5ee9fafebf8524598194390d5510a51000c/` の略。
- 確度の表記: **確定（ソース）** = Mozc ソースの行で確認。**確定（公式）** = ベンダーの公式文書で確認。**準公式/実例** = 公式でないが実ファイルや複数の二次資料で一致。**未確認** = 一次情報で確かめられなかった。

---

## 0. まとめ表

| 形式 | 文字コード | ヘッダ | 列（区切り） | 名詞系の品詞名（正確な文字列） |
|---|---|---|---|---|
| Mozc / Google日本語入力 | UTF-8（BOM 任意）。取り込み側は UTF-16 / Shift_JIS も受け付ける | 不要。`#` 始まりの行はコメント | `読み\t単語\t品詞\tコメント`（タブ） | `名詞` `固有名詞` `人名` `姓` `名` `組織` `地名` `短縮よみ` `品詞なし` `サジェストのみ` |
| Microsoft IME | UTF-16LE（BOM 付き）推奨。Shift_JIS も可（二次資料）。UTF-8 は不可（二次資料） | `!Microsoft IME Dictionary Tool` ほか `!` 始まりの行（書き出しの実例） | `読み\t語句\t品詞\tコメント`（タブ） | `名詞` `固有名詞` `人名` `姓` `名` `地名その他` `短縮よみ` `顔文字`（`組織` は未確認） |
| macOS ユーザ辞書（plist） | UTF-8（XML plist） | XML 宣言＋plist DOCTYPE | `<array>` の中に `<dict>`：`phrase`=単語、`shortcut`=読み | 品詞の項目なし |
| macOS 追加辞書（テキスト） | 未確認（公式に記載なし） | なし | `読み,単語,品詞[,,メモ]`（ASCII カンマ） | `普通名詞` `サ変名詞` `人名` `地名` `その他すべての品詞` |
| ATOK 単語ファイル | Unicode（UTF-16、BOM 付き）推奨。Shift_JIS も可 | 1 行目に `!!ATOK_TANGO_TEXT_HEADER_1`（`!` は 2 つ） | `読み\t単語\t品詞[\tコメント...]`（タブ） | `名詞` `固有人姓` `固有人名` `固有人他` `固有地名` `固有組織` `固有商品` `固有一般`（短縮読みは未確認） |

---

## 1. Mozc / Google日本語入力

### 1.1 確定した仕様

**取り込みの経路**: 辞書ツール（GUI）の「インポート」が公式の経路。ダイアログで「IME の種類」（自動判定 / Google / Microsoft IME / ATOK / Kotoeri）と「文字コード」（自動判定 / Unicode / Shift JIS / UTF-8）を選ぶ。**確定（ソース）** `MOZC/src/gui/dictionary_tool/import_dialog.cc#L53-L79`

**行の解釈**（`TextInputIterator::Next`）**確定（ソース）** `MOZC/src/client/user_dictionary/user_dictionary_importer.cc#L268-L341`
- 空行は読み飛ばす。
- コメント行:
  - Mozc 形式では、**行頭が `#`** の行を読み飛ばす。
  - MS-IME 形式と ATOK 形式では、行頭が `!` の行を読み飛ばす。
  - Kotoeri 形式では、行頭が `//` の行を読み飛ばす。（L291-L293）
- 区切りは**タブ**。`absl::StrSplit(line, '\t', AllowEmpty())` で分ける。
  - 列が 3 未満の行は、**エラーにならず黙って無視**される（L305-L308）。
  - 列の順は `[0]=読み, [1]=単語, [2]=品詞, [3]=コメント（任意）`。5 列目以降は無視する。
- 引用符によるエスケープは**無い**。`"` はそのままの文字として扱う。
- 改行（`MOZC/src/gui/dictionary_tool/dictionary_tool.cc#L225-L257`）:
  - LF、CRLF、CR だけ、のどれでも 1 行として扱う。
  - 行末の CR/LF は `ChopReturns` で取り除く。

**形式の自動判別**（`GuessIMEType`。先頭 1 行だけを見る）**確定（ソース）** `user_dictionary_importer.cc#L343-L384`
1. 小文字にした行が `!microsoft ime` で始まる → MS-IME
2. `!!dicut` に続く数値が 11 以上 → ATOK。10 以下 → 非対応（ATOK11 以前の形式は非対応）
3. `!!atok_tango_text_header` で始まる → ATOK
4. 行頭と行末が `"` で、タブを含まない → Kotoeri
5. `# gboard dictionary version:1` で始まる → Gboard 形式（3 列目は品詞ではなくロケール）
6. 行頭が `#`、または行がタブを含む → Mozc
7. それ以外 → 判別できない（`IMPORT_NOT_SUPPORTED`）

ユーザーが「Google」を選んだ場合は、判別結果が Kotoeri でない限り Mozc 形式として読む。MS-IME・ATOK・Kotoeri を明示的に選んだ場合は、判別結果と一致したときだけ読む（`DetermineFinalIMEType` L386-L406）。

**文字コード** **確定（ソース）**
- 取り込みの自動判定は、ファイル先頭の 1024 バイトで行う（`GuessFileEncodingType` L452-L462）。
  1. `FF FE` / `FE FF` → UTF-16
  2. `EF BB BF` → UTF-8
  3. 有効な UTF-8 が 90% 以上で、改行・タブ・空白・文字種の分かる文字が 50% 以上 → UTF-8
  4. それ以外 → Shift_JIS（L408-L450）
- UTF-8 の BOM は、1 行目から取り除かれる（`dictionary_tool.cc#L250-L253`）。
- 判定できなかったときの既定値は、Windows では Shift_JIS、それ以外では UTF-16（`dictionary_tool.cc#L282-L287`）。
- Mozc 自身の書き出しは、BOM 無しの UTF-8 で `key\tvalue\tPOS名\tcomment` を 1 行ずつ出す（`std::endl` なので LF）。`MOZC/src/client/user_dictionary/user_dictionary_storage.cc#L217-L236`
- **KotoScope の出力方針**: UTF-8 で LF。BOM は任意。付けると判定が確実になり、付けても取り除かれる。

**品詞の照合**（`ConvertEntry`）**確定（ソース）** `user_dictionary_importer.cc#L100-L150`
- 品詞文字列の前処理:
  - 全角英数を半角にする。
  - 半角カナを全角にする（L77-L80）。
  - `:` より後ろはロケールとして切り離す（L82-L85）。
  - 末尾の `$` と `*` を 1 つずつ取り除く（ATOK の自動登録印への対応。L119-L120）。
- 照合する表は 1 つにまとまっている。`third_party_pos_map.def`（MS-IME / ATOK / Kotoeri の品詞名）と `user_pos.def`（Mozc 自身の品詞名）を合わせたもので、**IME の種類に関係なく同じ表を引く**（`MOZC/src/dictionary/gen_pos_map.py#L79-L103`）。このため Mozc 形式のファイルに `固有人名`（ATOK）や `地名その他`（MS-IME）と書いても、Mozc は解釈できる。
- 表に無い品詞は、その行を捨てる。取り込み全体は続き、最後に「一部の単語を認識できなかった」（`IMPORT_INVALID_ENTRIES`）と表示される（L123-L126, L181-L185）。
- 品詞が空の行も捨てられる（L110-L112）。**品詞列は必須**。品詞を付けたくない場合は `品詞なし` と明示する。

**読み・単語・コメントの検証**（`ValidateEntry`）**確定（ソース）** `MOZC/src/dictionary/user_dictionary_util.cc#L102-L152`
- 読みと単語は空にできない。
- 読み・単語・コメントは、それぞれ **300 バイト以下**（`kMaxStringSize = 300`。`str.size()` で数えるので UTF-8 のバイト数。日本語なら約 100 文字）。L53, L77-L79
- `\n` `\r` `\t` を含めない。UTF-8 として正しいこと（L54, L81-L84）。
- 読みは、取り込み時に次のように正規化される（`NormalizeReading` L96-L100）。
  - 全角英数 → 半角
  - 半角カナ → 全角
  - カタカナ → ひらがな
  - 濁点を正規化する
- **取り込み時は、読みの文字種を検査しない**。文字種の検査（`IsValidReading`）が使われるのは、GUI の単語登録ダイアログと、辞書ツールでセルを手で編集したときだけ（`MOZC/src/gui/word_register_dialog/word_register_dialog.cc#L278`, `dictionary_tool.cc#L1225`）。ただし、入力できない読み（漢字など）を登録しても変換には出ない。そのため KotoScope は、GUI と同じ規則で事前に検査する。
- GUI が読みとして許す文字（正規化した後。`InternalValidateNormalizedReading` L57-L75）:
  - ASCII `0x21`–`0x7E`（英数字と記号。**空白 0x20 は不可**）
  - ひらがな `ぁ`–`ゖ`（U+3041–3096）
  - `゛゜`（U+309B–309C）
  - `・ー`（U+30FB–30FC）
  - `、。`（U+3001–3002）
  - `「」『』`（U+300C–300F）
  - `〜`（U+301C）
  - カタカナは許されるが、正規化でひらがなになる。

**重複**: 既に辞書にある「読み＋単語＋品詞」の組は、黙って読み飛ばす（`user_dictionary_importer.cc#L161-L190`）。

**上限** **確定（ソース）** `user_dictionary_storage.cc#L69-L70`
- 辞書の数は最大 100（`kMaxDictionarySize = 100`）。
- 1 辞書の語数は最大 1,000,000（`kMaxEntrySize = 1000000`）。超えると `IMPORT_TOO_MANY_WORDS` になり、そこまでの語だけが入る。
- 保存ファイル全体には 512 MiB の上限があり、256 MiB を超えると警告が出る（L60-L66）。

### 1.2 サンプル（UTF-8, LF。そのまま `.txt` にできる）

```
# KotoScope export (Mozc/Google日本語入力)
ぽすとぐれすきゅーえる	PostgreSQL	固有名詞	DB製品名
ぽすぐれ	PostgreSQL	短縮よみ
しーしゃーぷ	C#	固有名詞
しーぷらすぷらす	C++	固有名詞
のーどじぇいえす	Node.js	固有名詞
やまだたろう	山田太郎	人名	社内
ことすこーぷしゃ	コトスコープ社	組織
しぶや	渋谷	地名
ようけんていぎ	要件定義	名詞
```

注意:
- 1 行目は `#` で始まるコメントにしておく。こうすると自動判別が確実に Mozc 形式になる。
- ただし `# gboard dictionary version:1` で始めてはいけない（Gboard 形式と判別される）。

### 1.3 品詞名一覧（Mozc が受け付ける正式名。`user_pos.def` の 1 列目）

**確定（ソース）** `MOZC/src/data/rules/user_pos.def#L30-L74`。内部の enum は `MOZC/src/protocol/user_dictionary_storage.proto#L39-L91`。

KotoScope の区分との対応:

| KotoScope の区分 | Mozc 品詞名 | enum |
|---|---|---|
| 名詞（一般） | `名詞` | NOUN |
| 固有名詞 | `固有名詞` | PROPER_NOUN |
| 人名（フルネーム） | `人名` | PERSONAL_NAME |
| 姓 | `姓` | FAMILY_NAME |
| 名 | `名` | FIRST_NAME |
| 組織 | `組織` | ORGANIZATION_NAME |
| 地名 | `地名` | PLACE_NAME |
| 短縮よみ | `短縮よみ`（「よみ」はひらがな） | ABBREVIATION |
| サ変名詞（〜する） | `名詞サ変` | SA_IRREGULAR_CONJUGATION_NOUN |
| 形容動詞語幹 | `名詞形動` | ADJECTIVE_VERBAL_NOUN |
| 品詞を問わない | `品詞なし` | NO_POS |
| サジェスト専用 | `サジェストのみ` | SUGGESTION_ONLY |
| 英字 | `アルファベット` | ALPHABET |
| 記号 | `記号` | SYMBOL |
| 顔文字 | `顔文字` | EMOTICON |

`user_pos.def` に並ぶ品詞名（この順）:
- 名詞系・特殊: `品詞なし` `名詞` `短縮よみ` `サジェストのみ` `固有名詞` `人名` `姓` `名` `組織` `地名` `名詞サ変` `名詞形動` `数` `アルファベット` `記号` `顔文字`
- 副詞・接続など: `副詞` `連体詞` `接続詞` `感動詞` `接頭語` `助数詞` `接尾一般` `接尾人名` `接尾地名`
- 動詞: `動詞ワ行五段` `動詞カ行五段` `動詞サ行五段` `動詞タ行五段` `動詞ナ行五段` `動詞マ行五段` `動詞ラ行五段` `動詞ガ行五段` `動詞バ行五段` `動詞ハ行四段` `動詞一段` `動詞カ変` `動詞サ変` `動詞ザ変` `動詞ラ変`
- その他: `形容詞` `終助詞` `句読点` `独立語` `抑制単語`

### 1.4 制約（実装時の検査項目）
- 読み・単語・コメントに TAB / CR / LF を含めない。含む語は出力の前に弾くか、置き換える。
- 各列は UTF-8 で 300 バイト以下。
- 読みの文字種は §1.1 の許可リストの中に収める。空白は不可。漢字は登録はできるが、入力できない。
- 行頭が `#` の読みは、コメント行と見なされて**消える**。そのような読みは出力しない。
- 品詞は必ず書く。空欄の行は捨てられる。
- 1 辞書あたり 1,000,000 語まで。

### 1.5 出典
- importer: `MOZC/src/client/user_dictionary/user_dictionary_importer.cc#L268-L384`（行の解釈・形式判別）、`#L100-L150`（品詞の変換）、`#L408-L450`（文字コード判定）
- テスト（判別の期待値）: `MOZC/src/client/user_dictionary/user_dictionary_importer_test.cc#L461-L477`
- 検証・正規化: `MOZC/src/dictionary/user_dictionary_util.cc#L53-L152`
- 上限: `MOZC/src/client/user_dictionary/user_dictionary_storage.cc#L60-L70`
- 書き出し: `MOZC/src/client/user_dictionary/user_dictionary_storage.cc#L217-L236`
- 品詞: `MOZC/src/data/rules/user_pos.def#L30-L74`、`MOZC/src/data/rules/third_party_pos_map.def`、`MOZC/src/dictionary/gen_pos_map.py#L79-L103`
- GUI: `MOZC/src/gui/dictionary_tool/import_dialog.cc#L53-L79`、`MOZC/src/gui/dictionary_tool/dictionary_tool.cc#L127-L300`
- Google日本語入力の公式ヘルプで、取り込み形式を説明したページは見つからなかった（**未確認**）。Google日本語入力は Mozc と同じ辞書ツールを使うので、上のソースの記述がそのまま当てはまると判断した。

---

## 2. Microsoft IME（Windows 10/11）

### 2.1 確定した仕様
- **取り込みの経路**: ユーザー辞書ツール →［ツール］→［テキスト ファイルからの登録］。書き出しは［ツール］→［一覧の出力］。
  - Windows 10/11 で、IME のアイコンや「設定 > ラーニングと辞書」からユーザー辞書ツールを開けることは、Microsoft の公式サポートページに書かれている。
  - 一方、テキストファイルの形式について、Microsoft の公式文書は**見つからなかった**。以下は、実際の書き出しファイル、Mozc の importer、二次資料（@IT、NTT東日本、HP）を突き合わせた結果である。
- **書き出しファイルの実例**（Microsoft IME の辞書ツールで出力されたもの。`lib.uiowa.edu` で公開）をバイト単位で確認した。**準公式/実例**
  - 先頭が `FF FE`、つまり **BOM 付き UTF-16LE**。
  - 改行は **CRLF**。
  - ヘッダは次の行で、各行が `!` で始まる。
    ```
    !Microsoft IME Dictionary Tool
    !Version:
    !Format:WORDLIST
    !User Dictionary Name: C:\...\imjp81u.dic
    !Output File Name: H:\...\output1.txt
    !DateTime: 2008年9月7日 15:45
    （空行）
    ```
  - データ行は `えど\t江戶\t地名その他\tMARC` の形で、**4 列目がコメント**。コメントの無い行は 3 列で終わる。
  - なお、この実例は IME 2002 世代（`IMJP8_1`）のもの。Windows 10/11 の新しい IME で書き出したファイルの原本は、手元で確認できなかった（**未確認**）。
- **文字コード**: 二次資料（@IT, 2019, Windows 10）は「Shift-JIS か UTF-16LE を選ぶ。UTF-8 ではエラーになる」としている。**準公式**
- **列の順**: `読み → 語句 → 品詞`、タブ区切り。品詞は「ユーザー辞書ツールの正式名称」を使う必要がある（@IT、NTT東日本）。**準公式**
- **ヘッダが必須かどうか**: **未確認**。二次資料はヘッダ無しで説明しているが、書き出しファイルにはヘッダが付く。
  - KotoScope は書き出しと同じヘッダを付ける。
  - `!` で始まる行は、Mozc でもコメントとして読み飛ばされる（§1.1）。そのため、付けても他の IME への取り込みを妨げない。
  - Mozc はこのヘッダを見て、形式を MS-IME と判別する。
- **重複**: 既に登録済みの語は追加されない（読み込みエラーとして数えられる。@IT）。
- **コメント列**: 新しい IME の「テキスト ファイルからの登録」が 4 列目をコメントとして取り込むかどうかは**未確認**。Mozc は MS-IME 形式でも 4 列目をコメントとして読む。

### 2.2 サンプル（**UTF-16LE + BOM、CRLF** で保存する。下は内容を UTF-8 で表示したもの）

```
!Microsoft IME Dictionary Tool
!Version:
!Format:WORDLIST
!User Dictionary Name: KotoScope
!Output File Name: kotoscope-msime.txt
!DateTime: 2026/12/03 10:00

ぽすとぐれすきゅーえる	PostgreSQL	固有名詞	DB製品名
ぽすぐれ	PostgreSQL	短縮よみ
やまだ	山田	姓
たろう	太郎	名
やまだたろう	山田太郎	人名
しぶや	渋谷	地名その他
ようけんていぎ	要件定義	名詞
```

### 2.3 品詞名一覧（名詞系）
- 一次情報について:
  - Windows 公式ブログ（Microsoft Japan, 2017）は、単語登録の品詞の選択肢として【名詞】【短縮よみ】【人名】【地名】【顔文字】【その他】を説明している。
  - ただし、テキストファイルに書く品詞名は、画面の表示名とは一致しない場合がある（例：画面の「地名」は、ファイルでは `地名その他`）。
- Mozc が「MS-IME の品詞名」として持つ対応表（`MOZC/src/data/rules/third_party_pos_map.def#L48-L89`）:
  - MS-IME の公開品詞表（`IFEDictionary::GetPosTable`）の名前に合わせたもの。
  - 書き出しの実例とも一致する。

| KotoScope の区分 | MS-IME 品詞名 | 根拠 |
|---|---|---|
| 名詞 | `名詞` | 実例・Mozc 表 |
| 固有名詞 | `固有名詞` | Mozc 表 L68 |
| 人名（フルネーム） | `人名` | Mozc 表 L64 |
| 姓 | `姓` | Mozc 表 L65 |
| 名 | `名` | 実例・Mozc 表 L66 |
| 地名 | `地名その他` | 実例・Mozc 表 L67 |
| 短縮よみ | `短縮よみ` | Mozc 表 L88、公式ブログ |
| 顔文字 | `顔文字` | Mozc 表 L84、公式ブログ |
| サ変名詞 | `さ変名詞` | Mozc 表 L59 |
| 形容動詞 | `形容動詞` / `形動名詞` | Mozc 表 L52, L61 |
| 組織 | **未確認**。`組織`・`社名` は Mozc 表の「msime.h 内部品詞」の節（L91-L104）にしかない。ユーザー辞書ツールの品詞表に含まれるかどうかは確認できなかった。確実に通る `固有名詞` で代用することを推奨する。 | — |

### 2.4 制約
- 読みの文字種と最大長について、公式の記述は**未確認**。
  - 英字の読みが許されるかは未確認。
  - Microsoft Q&A（コミュニティ）には「単語は 60 文字まで」「読み 3 文字以下は短縮よみ扱いになりやすい」という報告があるが、これも未確認。
  - 安全側の方針として、読みは**ひらがな（長音 `ー` を含む）だけ**で出力する。
- 列に TAB / CR / LF を含めない。
- UTF-8 では取り込めない（二次資料）。UTF-16LE で BOM を付ける。

### 2.5 出典
- 書き出しの実例（UTF-16LE BOM, CRLF をバイトで確認）: https://www.lib.uiowa.edu/libraryfiles/eac/japan/cs_dictionary.txt
- Mozc の判別・コメント処理: `MOZC/src/client/user_dictionary/user_dictionary_importer.cc#L291` `#L351-L353`
- Mozc の MS-IME 品詞表: `MOZC/src/data/rules/third_party_pos_map.def#L48-L123`
- @IT「Microsoft IMEに単語を一括登録する」(2019): https://atmarkit.itmedia.co.jp/ait/articles/1911/15/news013.html
- NTT東日本 BizDrive（品詞は正式名称で）: https://business.ntt-east.co.jp/column/bizdrive/user-dictionary-efficiency.html
- HP（Windows 10/11 での一覧の出力と、テキスト ファイルからの登録）: https://jp.ext.hp.com/v-ivr/common/os-howto/faq/123/
- Windows 公式ブログ（品詞の説明）: https://blogs.windows.com/japan/2017/02/17/imejptips4/
- Microsoft サポート「Microsoft 日本語 IME」（ユーザー辞書ツールへの入口）: https://support.microsoft.com/ja-jp/windows/microsoft-日本語-ime-da40471d-6b91-4042-ae8b-713a96476916

---

## 3. macOS 標準（日本語入力プログラム。旧ことえり）

macOS には、Apple が公式に案内している取り込み経路が **2 つ** ある。

### 3.1 ユーザ辞書（plist）— 公式にサポートされている

**確定（公式）**
- Apple の日本語入力プログラムのガイドに、次の手順が書かれている。
  - 入力メニューの「ユーザ辞書を編集」で単語を選び、「書き出す」と `ユーザ辞書.plist` ができる。
  - 戻すときは、`ユーザ辞書.plist` を「キーボード」設定の「ユーザ辞書」ダイアログにドラッグする。
- macOS ユーザガイドの「テキスト置換」にも同じ仕組みが書かれている。
  - システム設定 > キーボード > テキスト置換 から書き出すと `property list.plist` になる。
  - 同じ画面にドラッグすると取り込める。
  - Apple のガイドによれば、日本語入力ソースを使うとき、テキスト置換はユーザ辞書に含まれる。
- 書き出したファイルは「テキストエディットで編集できる」と公式ガイドに書かれている（つまり XML plist である）。
- **ファイル内部の構造**（キー名など）は、Apple の文書に**記載が無い**。下記は実際の書き出し内容と第三者記事（Classmethod, macOS 26.5 で検証）から確認した構造である（**準公式/実例**）。
  - `<array>` の中に `<dict>` が並ぶ。
  - `<dict>` のキーは `phrase`（変換後＝単語）と `shortcut`（入力＝読み）の 2 つ。
- **品詞とコメントの項目は無い**。KotoScope の品詞とコメントは、この形式では捨てる。
- 文字コードは UTF-8。XML 宣言の `encoding="UTF-8"` と一致させる。

サンプル（`ユーザ辞書.plist`、UTF-8）:

```xml
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<array>
	<dict>
		<key>phrase</key>
		<string>PostgreSQL</string>
		<key>shortcut</key>
		<string>ぽすとぐれすきゅーえる</string>
	</dict>
	<dict>
		<key>phrase</key>
		<string>C++</string>
		<key>shortcut</key>
		<string>しーぷらすぷらす</string>
	</dict>
</array>
</plist>
```

実装の注意:
- `&` `<` `>` は XML エスケープする（例：`AT&amp;T`）。
- 実装では、plist の標準ライブラリ（Python なら `plistlib`）で生成する。手書きの文字列連結は避ける。
- 読み（shortcut）の文字種や長さの制限は**未確認**。テキスト置換は ASCII の短縮語も受け付ける。

### 3.2 追加辞書（テキストファイル）— 公式にサポートされている

**確定（公式）** Apple「Macの追加辞書に読み込むためのテキストファイルを作成する」
- 書式:
  - 1 行に 1 語。
  - **ASCII カンマ区切り**で `読み,単語,品詞`。
  - メモは任意で、`,,` の後に書く（メモは辞書に登録されない）。
- 読みは**ひらがな**で 32 文字以下。単語は 64 文字以下で、Unicode の文字と記号を使える。
- 1 行は 127 文字以下。
- 同音異義語や、品詞の違う語は、別の行に書く。
- 引用符:
  - 単語に ASCII カンマや空白を含めるときは、引用符で囲む。
  - 単語に `"` を含めるときは、`"` を 2 つ重ね、全体を `"` で囲む（CSV と同じ規則）。
- 品詞として指定できる名前（日本語版の表記そのまま）: `普通名詞` `サ変名詞` `人名` `地名` `形容詞` `副詞` `接尾語` `動詞` `その他すべての品詞`
  - 英語版では 3 つ目が "proper noun" と訳されている。日本語の文字列としては `人名` が正しい。
- 取り込み: 「日本語 - ローマ字入力」（または「かな入力」）の設定にある「追加辞書」欄へファイルをドラッグする。または、その欄を Control キーを押しながらクリックして「辞書をインストール」を選ぶ。
- 文字コード・改行・拡張子: 公式に記載が無い（**未確認**）。UTF-8・LF の `.txt` を第一候補とし、実機で確かめる。
- これは「ユーザ辞書」ではなく、**別の辞書（追加辞書）として**入る点に注意する。

サンプル（`.txt`）:

```
ぽすとぐれすきゅーえる,PostgreSQL,普通名詞,,DB製品名
やまだたろう,山田太郎,人名
しぶや,渋谷,地名
こーどれびゅー,"Code Review, v2",普通名詞
```

品詞の対応（KotoScope → 追加辞書）:

| KotoScope の区分 | 追加辞書の品詞名 |
|---|---|
| 名詞 | `普通名詞` |
| 固有名詞 | 該当なし → `普通名詞`（推奨） |
| 組織 | 該当なし → `普通名詞`（推奨） |
| 人名・姓・名 | `人名` |
| 地名 | `地名` |
| サ変名詞 | `サ変名詞` |
| 短縮よみ | 該当なし |

### 3.3 旧ことえり CSV（Mozc が読む Kotoeri 形式）
- Mozc の Kotoeri 形式は次のとおり（**確定（ソース）**）。
  - `"読み","単語","品詞"` の CSV。
  - 行頭が `//` の行はコメント。
  - 先頭行が `"` で始まって `"` で終わり、タブを含まない場合に Kotoeri と判別する（`user_dictionary_importer.cc#L324-L333` `#L370-L373`）。
- 品詞の対応は `third_party_pos_map.def#L329-L365`。例：`普通名詞` `人名` `地名` `固有名詞` `その他の固有名詞` `サ変名詞`
- 現在の macOS が、この形式を書き出したり読み込んだりするかは**未確認**。KotoScope の出力対象にはしない。

### 3.4 出典
- Apple: ユーザ辞書の書き出しと読み込み（ja）: https://support.apple.com/ja-jp/guide/japanese-input-method/jpim10228/6.3/mac/26
- Apple: 追加辞書のテキストファイル（ja）: https://support.apple.com/ja-jp/guide/japanese-input-method/jpim10226/6.3/mac/26
- Apple: 同（en）: https://support.apple.com/en-us/guide/japanese-input-method/jpim10226/6.3/mac/26
- Apple: テキスト置換の書き出しと取り込み（`property list.plist`）: https://support.apple.com/en-us/guide/mac-help/mchl2a7bd795/mac
- plist の構造（第三者・実機検証）: https://dev.classmethod.jp/articles/mac-user-dictionary-plist-bulk-registration/

---

## 4. ATOK 単語ファイル（テキスト形式）

### 4.1 確定した仕様
**確定（公式）**（ATOK 公式ヘルプ、JustSystems FAQ 055942 / 033057）
- 1 行目に半角で `!!ATOK_TANGO_TEXT_HEADER_1` と書き、改行する。
  - **`!` は 2 つ**。`!` が 1 つと書いた二次資料もあるが、誤り。
  - `ATOK_TANGO_TEXT_HEADER` の部分は、大文字でも小文字でもよい。
  - このヘッダは「品詞が ATOK の品詞体系である」ことを示す。
- データ行は `読み\t単語\t品詞` をタブで区切り、1 行に 1 語。
  - 続けて `\t単語コメント\t自動置換\t置換候補1..5` を書ける（単語コメント一括処理用）。
  - 品詞・コメント・自動置換・置換候補は省略できる。
  - ただし Mozc は 3 列未満の行を無視するので、品詞は必ず書く。
- 品詞は「品詞名」でも「品詞番号」でも指定できる。
- 行頭が `!!` の行は注釈行。変換の対象にならない。
  - ATOK 自身の一覧出力も `!!一覧出力` `!!単語種類;...` `!!出力日時;...` のような行を含む。
  - Mozc は、ATOK 形式では行頭 `!` の行を読み飛ばす。
- 制約:
  - 読みは全角・半角を問わず **32 文字以内**。使える文字はひらがな、カタカナ、英字、数字、一部の記号。
  - 読みに**空白と漢字は使えない**。**先頭に `ー` `゛` `゜` は置けない**。
  - 単語は **100 文字以内**。漢字、かな、英数字、記号を使える。Unicode に対応の無い文字は登録できない。
  - コメントは 100 文字以内。
- 保存はプレーンテキスト（`.txt`）。リッチテキストは不可。
- **文字コード**:
  - 公式ヘルプにあるのは、辞書ユーティリティの出力についての記述だけ：「Unicode で出力する」がオンなら Unicode、オフなら Shift_JIS。範囲外の文字は `？` に置き換わる。
  - 取り込み側が受け付ける文字コードについては、明記が無い。
  - 第三者記事（Qiita）は、「Google日本語入力の書き出しにヘッダを足し、`nkf -w16`（UTF-16、BOM 付き）に変換すれば取り込める」としている。
  - KotoScope は **UTF-16LE + BOM、CRLF** で出力する。Windows の慣例どおりで、Mozc も自動で判定できる。UTF-8 を受け付けるかは**未確認**。

### 4.2 サンプル（UTF-16LE + BOM、CRLF で保存する）

```
!!ATOK_TANGO_TEXT_HEADER_1
!!KotoScope export
ぽすとぐれすきゅーえる	PostgreSQL	固有商品	DB製品名
やまだ	山田	固有人姓
たろう	太郎	固有人名
じょんすみす	ジョン・スミス	固有人他
ことすこーぷしゃ	コトスコープ社	固有組織
しぶや	渋谷	固有地名
ようけんていぎ	要件定義	名詞
```

### 4.3 品詞名一覧（名詞系）
- 一次情報は JustSystems FAQ 055196 の「品詞名と品詞番号」の表。
- Mozc の ATOK 対応表（`third_party_pos_map.def#L171-L327`）でも、同じ名前と番号を確認した。

| KotoScope の区分 | ATOK 品詞名 | 番号 |
|---|---|---|
| 名詞 | `名詞` | 1 |
| 姓 | `固有人姓` | 2 |
| 名 | `固有人名` | 3 |
| 人名（姓名の区別なし・外国人名など） | `固有人他` | 4 |
| 地名 | `固有地名` | 5 |
| 組織 | `固有組織` | 6 |
| 商品名（製品・サービス名） | `固有商品` | 7 |
| 固有名詞（その他） | `固有一般` | 8 |
| サ変名詞 | `名詞サ変` | 9 |
| 形容動詞語幹 | `名詞形動` | 11 |
| 短縮よみ | `短縮読み`（番号 74） | 下の注意を参照 |

短縮よみの注意:
- `短縮読み`（74）は、FAQ ページの文字化けを解読して読み取ったもの。表記は**未確認**。
- Mozc の ATOK 対応表には入っていない。そのため、この品詞で書いた行は Mozc に取り込まれない。
- 実機で確かめるまで、既定の出力には使わない。

注意:
- ATOK の「人名」は、Mozc の `人名` と違って `固有人名` が「名（下の名前）」を指す。フルネームには `固有人他` を使う（Mozc の対応も `固有人他`→`人名`, `固有人名`→`名`）。
- 書き出しの品詞に付く末尾の `*` / `$`（自動登録の印）は、取り込みの際に Mozc が取り除く。KotoScope は付けない。

### 4.4 出典
- ATOK 公式ヘルプ「単語ファイルを作成する」: https://atok.com/other/support/howtouse/mac/dc/pgs/dc_word_file.htm
- ATOK 公式ヘルプ「ファイルから登録・削除」（Unicode で出力する）: https://atok.com/other/support/howtouse/mac/mn/pgs/mn_tool_ut_syori_word_d.htm
- JustSystems FAQ 055942（ATOK 2016 単語ファイル）: https://support.justsystems.com/faq/1032/app/servlet/qadoc?QID=055942
- JustSystems FAQ 033057（単語コメント付き）: https://support.justsystems.com/faq/1032/app/servlet/qadoc?QID=033057
- JustSystems FAQ 055196（品詞名と品詞番号）: https://support.justsystems.com/faq/1032/app/servlet/qadoc?QID=055196
- Mozc の ATOK 判別: `MOZC/src/client/user_dictionary/user_dictionary_importer.cc#L355-L368`。テストに `GuessIMEType("!!ATOK_TANGO_TEXT_HEADER_1") == ATOK` がある（`user_dictionary_importer_test.cc#L463`）
- 実例（ATOK の一覧出力の先頭）: https://gist.github.com/tkamishima/45a1ce20ea0ebd03515c7395a75e58e5
- 文字コードの実例（Qiita）: https://qiita.com/peaceiris/items/01d004936400215223b3

---

## 5. 公開 API による自動登録

| 環境 | API | 存在 | 公式性 | 安定性・判断 |
|---|---|---|---|---|
| Windows（Microsoft IME） | `IFEDictionary`（`msime.h`, COM, ProgID `MSIME.Japan`）の `RegisterWord(IFED_REG_HEAD/TAIL/DEL, IMEWRD*)` | あり | **公開・文書化済み**（Microsoft Learn。最小クライアント Windows 8） | 下の注記を参照 |
| Windows | `IFELanguage` | あり | 公開 | 形態素解析と読みの取得のための API。**辞書登録の機能は無い**。対象外 |
| Google日本語入力 / Mozc | なし | — | — | 下の注記を参照 |
| macOS | `NSSpellChecker.userReplacementsDictionary` | あり | 公開（macOS 10.6+） | 宣言は `var userReplacementsDictionary: [String : String] { get }`。**読み取り専用**で、登録には使えない |
| iOS / iPadOS | `UILexicon` | あり | 公開 | 「カスタムキーボード向けの、読み取り専用の語の組」。登録には使えない |
| macOS（日本語入力） | ユーザ辞書へ書き込む公開 API | **見つからない** | — | 内部の保存先を直接書き換える方法は、非公開で、iCloud 同期とも衝突しうる。**標準機能にしない** |
| ATOK | 公開の登録 API | **見つからない（未確認）** | — | 単語ファイルの取り込みだけを対象にする |

IFEDictionary の判断材料:
- 利用規約上の条件がある。文書には「Microsoft IME を既に持つ利用者向けのアプリの開発に限って使う」「辞書データをダンプ・複製・配布しない」と書かれている。
- `DisplayProperty` は Windows 8 以降、廃止扱いになっている。
- Mozc は今もこの API で MS-IME の辞書を**読み出している**（`MOZC/src/gui/base/msime_user_dictionary_importer.cc#L56-L150`）。ただし、UAC で昇格したプロセスでは動かない（`dictionary_tool.cc` の注記）。
- 新しい Microsoft IME（Windows 10 2004 以降）に `RegisterWord` で書き込めるかは**未確認**。
- 結論：公開 API ではあるが、新しい IME での動作保証が無く、Windows 専用で COM が必要になる。**標準機能にせず、将来の任意機能の候補**にとどめる。標準の経路はテキストファイルの書き出しにする。

Google日本語入力 / Mozc の判断材料:
- 辞書ツールは、`user_dictionary.db`（protobuf）をプロセス間ロックのもとで直接書き換えている。
- この protobuf は内部形式で、外部向けの安定した API ではない。
- 辞書操作用のセッションコマンドの proto も、現在のソースには無い。
- 結論：**標準機能にしない**。テキストファイルの取り込みが唯一の公式経路である。

出典:
- https://learn.microsoft.com/en-us/windows/win32/api/msime/nn-msime-ifedictionary
- https://learn.microsoft.com/en-us/windows/win32/api/msime/nf-msime-ifedictionary-registerword
- https://learn.microsoft.com/en-us/windows/win32/api/msime/ns-msime-imewrd
- https://developer.apple.com/documentation/appkit/nsspellchecker/userreplacementsdictionary
- https://developer.apple.com/documentation/uikit/uilexicon

---

## 6. 英字の単語・記号を含む語

| 項目 | Mozc / Google | MS-IME | macOS plist | macOS 追加辞書 | ATOK |
|---|---|---|---|---|---|
| 単語に英字（`PostgreSQL`） | 可（確定・ソース。単語の文字種は検査しない） | 可と思われる（未確認） | 可（phrase は任意の文字列。実例） | 可（公式「Unicode の文字・記号を使える」） | 可（公式「英字・数字・記号」） |
| 読みにひらがな（`ぽすとぐれすきゅーえる`） | 可 | 可 | 可 | 可（ひらがな必須） | 可 |
| 単語に `. - + #`（`Node.js` `C++` `C#` `x-y`） | 可（TAB/CR/LF 以外は可。確定・ソース） | 未確認 | 可（XML エスケープは不要な文字） | 可。ただし `,` と空白を含むときは引用符で囲む。`"` は重ねる | 可（公式「記号」。どの記号が可かは未確認） |
| 読みに英字・記号（`c++` `postgresql`） | GUI の規則では ASCII 0x21–0x7E を許す（確定・ソース）。全角英数は半角に正規化される | 未確認 | 未確認 | **不可**（ひらがなのみ） | 英字・数字・一部の記号は可。空白は不可。どの記号が可かは未確認 |
| 読みに長音 `ー` | 可（U+30FC） | 可（実用上） | 可 | 未確認（公式は「ひらがな」とだけ書く） | 可。ただし**先頭には置けない** |

KotoScope の既定方針:
- 読みは**ひらがな＋長音 `ー`** だけで生成する（全形式で通る）。
- 英字の読みは、Mozc 形式でだけ、任意の追加行として出す。

---

## 7. 実装者向けテスト観点（仕様から直接導けるもの）

1. Mozc
   - 出力が UTF-8 である。
   - 各行の列数が 3 または 4 で、タブが 2 個か 3 個である。
   - 1 行目が `#` で始まり、`# gboard dictionary version:1` ではない。
   - 品詞は `user_pos.def` の名前の集合に含まれる。
   - 各列は 300 バイト以下。
   - TAB / CR / LF を含む語は拒否する。
   - 行頭が `#` の読みは拒否する。
2. MS-IME
   - 先頭のバイトが `FF FE` である。
   - 1 行目が `!Microsoft IME Dictionary Tool` である。
   - 改行は CRLF。
   - 品詞は `{名詞, 固有名詞, 人名, 姓, 名, 地名その他, 短縮よみ, 顔文字, さ変名詞, 形容動詞}` のいずれか。
3. macOS plist
   - `plistlib` で読み戻すと、`list[dict{phrase, shortcut}]` になる。
   - `&` を含む語で、XML が壊れない。
4. macOS 追加辞書
   - 各行が 127 文字以下。
   - 読みはひらがなで 32 文字以下、単語は 64 文字以下。
   - `,` または空白を含む単語は `"` で囲まれる。
   - `"` は `""` に重ねられる。
5. ATOK
   - 先頭のバイトが `FF FE` である。
   - BOM の直後の 1 行目が `!!ATOK_TANGO_TEXT_HEADER_1` である。
   - 読みは 32 文字以内で、先頭が `ー゛゜` でなく、漢字と空白を含まない。
   - 単語は 100 文字以内。
   - 品詞は `{名詞, 固有人姓, 固有人名, 固有人他, 固有地名, 固有組織, 固有商品, 固有一般, 名詞サ変, 名詞形動}` のいずれか。
6. 相互運用（任意）
   - KotoScope が出力した MS-IME 形式と ATOK 形式を Mozc の `GuessIMEType` 相当で判別すると、それぞれ MSIME と ATOK になる。

## 8. 未確認事項（実機での確認が必要）
- MS-IME:
  - Windows 10/11 の新しい IME での書き出しファイルの原本（ヘッダの細部）。
  - ヘッダ無しのファイルを受け付けるか。
  - 4 列目のコメントを取り込むか。
  - `組織` という品詞名が通るか。
  - 読みの文字種と最大長。
  - `IFEDictionary::RegisterWord` が新しい IME で動くか。
- macOS:
  - 追加辞書テキストの文字コード、改行、拡張子。
  - plist の shortcut の文字種と長さの制限。
  - plist の構造が Apple 公式に文書化されていないこと（実例による確認のみ）。
- ATOK:
  - 取り込みで UTF-8 を受け付けるか。
  - 短縮読みの品詞名（`短縮読み` / 74）。
  - 読みに使える「一部の記号」の範囲。
- Google日本語入力:
  - 公式ヘルプでの形式の説明（ソースで代替して確認済み）。
