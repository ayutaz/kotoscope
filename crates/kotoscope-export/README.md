# kotoscope-export

KotoScope が抽出した辞書（`kotoscope_core::DictEntry`）を、既存 IME のユーザー辞書の取り込み形式と、KotoScope 独自の汎用形式で書き出す crate です。独自 IME が完成する前に、Mozc / Google 日本語入力、Microsoft IME、macOS、ATOK で KotoScope の辞書を試すための出口です。

- 仕様の一次情報は [`docs/research/ime-dictionary-formats.md`](../../docs/research/ime-dictionary-formats.md)（以下「調査文書」）。この README はその要約と、この crate が実際に適用している規則です。
- 書き出し先は呼び出し側が渡す `&mut dyn std::io::Write` だけです。ファイルを開くのは CLI の役目です。
- 出力は決定的です。同じ入力なら、入力の順序に関係なく同じバイト列になります。

## 公開 API

```rust
pub enum ExportFormat { Mozc, GoogleJapaneseInput, MicrosoftIme, MacosUserDictionaryPlist,
                        MacosTextDictionary, Atok, Csv, Json, Jsonl }
impl ExportFormat {
    pub fn parse(s: &str) -> Option<Self>;          // "mozc" "google" "microsoft-ime" "macos" "macos-text" "atok" "csv" "json" "jsonl"
    pub fn name(&self) -> &'static str;
    pub fn file_extension(&self) -> &'static str;
    pub fn all() -> &'static [ExportFormat];
    pub fn is_ime_format(&self) -> bool;
}                                                    // FromStr / Display も実装

pub struct ExportOptions { pub include_comment: bool, pub all_readings: bool, pub min_confidence: f32 }
pub struct ExportReport  { pub written: usize, pub disabled: usize, pub skipped: Vec<SkippedEntry> }
pub struct SkippedEntry  { pub surface: String, pub reading: String, pub reason: SkipReason }

pub fn export(entries: &[DictEntry], format: ExportFormat, opts: &ExportOptions, w: &mut dyn Write) -> Result<ExportReport>;
pub fn inspect(format: ExportFormat, bytes: &[u8]) -> ValidationReport;          // 問題をすべて列挙
pub fn validate(format: ExportFormat, bytes: &[u8]) -> Result<ValidationReport>; // エラーがあれば ErrorCode::Parse
pub fn guess_ime_type(first_line: &str) -> MozcImeType;                          // Mozc の GuessIMEType の再実装
pub fn pos_for(kind: TermKind, format: ExportFormat) -> &'static str;
pub fn accepted_pos(format: ExportFormat) -> Vec<&'static str>;
pub mod schema;                                      // ExportDocument / ExportRecord / ExportReading（汎用形式のスキーマ）
```

### 書き出しの共通規則

- `enabled == false` の語は書かない（`ExportReport::disabled` に数える）。
- 読みは、既定では第 1 候補だけを書く。`all_readings` のとき、第 2 候補以降も別の行（汎用形式では `readings[]`）に書く。
- 確信度が `min_confidence` 未満の読みは書かない。第 1 候補が下限未満のとき、第 2 候補を繰り上げることはしない。
- 並び順は **読み → 表記 → 品詞 → コメント**（Unicode のコードポイント順）。
- 重複は 1 行だけ書く。重複の判定は、IME 形式では「読み・表記・品詞」（Mozc が重複と見なす組。plist は品詞が無いので「読み・表記」）、汎用形式では「読み・表記・種類・層」。
- 書けなかった行は `skipped` に理由（`SkipReason`）付きで残す。主な理由:
  - 表記が空・空白だけ（`Empty`）
  - 制御文字（タブ・CR・LF・U+2028/2029 など）を含む（`ControlCharacter`）
  - 読みが行頭のコメント記号で始まる（`CommentMarkerAtLineStart`。Mozc 系は `#`、MS-IME と ATOK は `!`）
  - 読みに使えない文字（`InvalidCharacter`）
  - 読みが `ー` で始まる（`InvalidReadingStart`）
  - 長さの上限を超える（`TooLong`）
  - 確信度が範囲外・下限未満（`InvalidConfidence` / `BelowMinConfidence`）
  - 重複（`Duplicate`）
  - 語数の上限を超える（`TooManyEntries`。Mozc は 1 辞書 1,000,000 語）
- **IME 形式の読みは、ひらがな U+3041–U+3096 と `ー` だけ**（調査文書 §6 の既定方針。全形式で通る表現）。`ゝゞ` は KotoScope のひらがなには含まれますが、Mozc の読みの範囲外なので IME 形式では書きません。
- `include_comment` のとき、コメント欄に `<語のコメント> / KotoScope <層> <種類>`（例: `DB製品名 / KotoScope project:demo library`）を書く。制御文字は空白に置き換え、形式の上限で切り詰める（行は捨てない）。

## 形式ごとの仕様

| 形式 (`parse` 名) | 拡張子 | 文字コード | 改行 | 先頭 | 列 |
|---|---|---|---|---|---|
| Mozc (`mozc`) | `.txt` | UTF-8（BOM なし） | LF | `# KotoScope export (Mozc)` ほか `#` 行 | `読み\t単語\t品詞[\tコメント]` |
| Google 日本語入力 (`google`) | `.txt` | UTF-8（BOM なし） | LF | `# KotoScope export (Google日本語入力)` ほか | Mozc と同じ |
| Microsoft IME (`microsoft-ime`) | `.txt` | UTF-16LE + BOM (`FF FE`) | CRLF | `!Microsoft IME Dictionary Tool` `!Version:` `!Format:WORDLIST` `!User Dictionary Name: KotoScope` と空行 | `読み\t語句\t品詞[\tコメント]` |
| ATOK (`atok`) | `.txt` | UTF-16LE + BOM (`FF FE`) | CRLF | `!!ATOK_TANGO_TEXT_HEADER_1`（`!` は 2 つ）と `!!KotoScope export` | `読み\t単語\t品詞[\tコメント]` |
| macOS ユーザ辞書 (`macos`) | `.plist` | UTF-8 | LF | XML 宣言 + plist DOCTYPE | `<array>` の中に `<dict>`（`phrase`=単語、`shortcut`=読み） |
| macOS 追加辞書 (`macos-text`) | `.txt` | UTF-8（BOM なし） | LF | なし | `読み,単語,品詞[,,メモ]` |
| CSV (`csv`) | `.csv` | UTF-8（BOM なし） | CRLF（RFC 4180） | 見出し行 | 下の「汎用形式」 |
| JSON (`json`) | `.json` | UTF-8 | LF | — | `{"format":"kotoscope-export","version":1,"entries":[...]}` |
| JSONL (`jsonl`) | `.jsonl` | UTF-8 | LF | — | 1 行 1 レコード |

### 長さの上限

| 形式 | 読み | 単語（表記） | コメント | 根拠 |
|---|---|---|---|---|
| Mozc / Google | 300 バイト（UTF-8） | 300 バイト | 300 バイト（切り詰め） | Mozc `kMaxStringSize`（確定・ソース） |
| Microsoft IME | 32 文字 | 60 文字 | 60 文字（切り詰め） | **未確認**。既知の最も厳しい値を採用（安全側） |
| ATOK | 32 文字 | 100 文字 | 100 文字（切り詰め） | ATOK 公式ヘルプ |
| macOS 追加辞書 | 32 文字 | 64 文字 | 1 行 127 文字に収まらなければメモを外す。外しても超えるなら行を書かない | Apple 公式ガイド |
| macOS plist | 32 文字 | 64 文字 | （項目なし） | **未確認**。追加辞書の値で代用（安全側） |
| 汎用形式 | 64 文字（core の上限） | 128 文字（core の上限） | 制限なし | kotoscope-core |

### Mozc / Google 日本語入力

- 1 行目は `#` で始まるコメントにしてあり、Mozc の自動判別（`GuessIMEType`）で必ず Mozc 形式になります。`# gboard dictionary version:1` で始めると Gboard 形式と誤判定されるので使いません。テストで `guess_ime_type(1 行目) == Mozc` を確かめています。
- 品詞列は必ず書きます（空だと Mozc はその行を捨てる）。
- Mozc は MS-IME / ATOK の品詞名も同じ表で解釈できます（調査文書 §1.1）。
- 取り込み手順: Google 日本語入力 / Mozc の「辞書ツール」で「インポート」を選び、ファイルを指定する。ダイアログの「IME の種類」は「自動判定」または「Google」、「文字コード」は「自動判定」または「UTF-8」（調査文書 §1.1。メニューの細かな位置は版によって違うことがある）。

### Microsoft IME

- UTF-8 では取り込めない（二次資料）ため、UTF-16LE + BOM、CRLF で書きます。ヘッダは Microsoft IME 自身の書き出しファイルに合わせています。`!` で始まる行は Mozc でもコメントとして扱われ、Mozc はこのヘッダで MS-IME 形式と判定します。
- 取り込み手順: IME のアイコン（または Windows の設定の「学習と辞書」）から「ユーザー辞書ツール」を開き、［ツール］→［テキスト ファイルからの登録］でファイルを選ぶ（調査文書 §2.1）。

### ATOK

- 1 行目に `!!ATOK_TANGO_TEXT_HEADER_1`。UTF-16LE + BOM、CRLF（UTF-8 を受け付けるかは未確認なので使いません）。
- 品詞は ATOK の品詞名。人名（フルネーム）は `固有人他` です（ATOK の `固有人名` は「名」の意味）。
- 取り込み手順: ATOK の辞書ユーティリティの「ファイルから登録・削除」で、このファイルを指定して登録する（ATOK 公式ヘルプ。メニューの位置は版によって違う）。

### macOS ユーザ辞書（plist）

- macOS 自身の書き出し（`ユーザ辞書.plist`）と同じ構造・字下げで書きます。`&` `<` `>` は quick-xml で XML エスケープします（Apple と同じく `"` はエスケープしない）。品詞とコメントの項目は無いので捨てます。
- 取り込み手順: 「キーボード」設定の「ユーザ辞書」（テキスト置換）の画面に、このファイルをドラッグする（Apple 公式ガイド）。

### macOS 追加辞書（テキスト）

- ASCII カンマ区切り。単語・メモにカンマ・空白・`"` を含むときは `"` で囲み、`"` は `""` に重ねます（Apple の規則）。
- 取り込み手順: 入力ソース「日本語 - ローマ字入力」（または「かな入力」）の設定にある「追加辞書」欄へファイルをドラッグする。または、その欄を Control キーを押しながらクリックして「辞書をインストール」を選ぶ（Apple 公式ガイド）。ユーザ辞書ではなく別の辞書として入ります。

### 品詞の対応表（`pos_for`）

| KotoScope `TermKind` | Mozc / Google | Microsoft IME | ATOK | macOS 追加辞書 | macOS plist | CSV/JSON/JSONL |
|---|---|---|---|---|---|---|
| `Person` | 人名 | 人名 | 固有人他 | 人名 | （なし） | `person` |
| `Organization` | 組織 | 固有名詞 ※1 | 固有組織 | 普通名詞 ※2 | （なし） | `organization` |
| `Product`, `Brand` | 固有名詞 | 固有名詞 | 固有商品 | 普通名詞 ※2 | （なし） | `product`, `brand` |
| `Library`, `Project` | 固有名詞 | 固有名詞 | 固有一般 | 普通名詞 ※2 | （なし） | `library`, `project` |
| それ以外 | 名詞 | 名詞 | 名詞 | 普通名詞 | （なし） | `TermKind::as_str()` |

- ※1 MS-IME で `組織` が通るかは未確認。確実に通る `固有名詞` を使う（調査文書 §2.3 の推奨）。
- ※2 追加辞書には固有名詞・組織の品詞が無い（調査文書 §3.2 の推奨）。

## 汎用形式（CSV / JSON / JSONL）

KotoScope 独自スキーマ（`schema` モジュール）。1 レコード = 1 語（読みは `readings[]` にまとめる）。

| 項目 | 型 | 内容 |
|---|---|---|
| `surface` | 文字列 | 表記 |
| `reading` | 文字列 | 第 1 候補の読み（`readings[0].kana` と同じ） |
| `readings` | 配列 | `{"kana","source","confidence"}`。`all_readings` のときは下限を満たす全候補 |
| `kind` | 文字列 | `TermKind`（snake_case） |
| `layer` | 文字列 | `global` / `user` / `project:<id>` など（`Layer` の表示形式） |
| `weight` | 数 | 0〜1 |
| `provenance` | 配列 | `{"source_id","path","line","extractor"}` |
| `comment` | 文字列 | `include_comment` のときだけ（JSON では項目ごと省略、CSV では空欄） |

- CSV は csv crate で RFC 4180 に従って書きます（見出し行あり、CRLF、必要な欄だけ `"` で囲む）。`readings` と `provenance` の欄には JSON 配列の文字列を入れます。BOM は付けません（Excel で開くときは「データ > テキストまたは CSV から」で UTF-8 を指定）。
- 層の種類とスコープが合わない語（`project` なのにスコープが無い等）と、重みが 0〜1 でない語は書きません。

## 検証（`validate` / `inspect`）

自分で書き出したファイルを、各形式の取り込み規則で検査します。CI の「辞書形式の検証」で使う想定です。問題はコード（`ValidationIssue::code`）付きで返ります。

| 形式 | 検査内容 |
|---|---|
| Mozc / Google | Mozc の importer と同じ規則: 文字コードの判定（UTF-16 BOM / UTF-8 BOM / BOM なし UTF-8。Shift_JIS は検証対象外）、改行は LF・CRLF・CR のどれでも可、**1 行目を `GuessIMEType` で判定して Mozc になること**（Gboard 誤判定は `gboard`）、`#` 行はコメント（ただし品詞付きのデータ行に見えるものは `comment_row`）、列数 3 未満は `columns`（Mozc は黙って捨てる）、5 列目以降は警告、品詞は前処理（全角英数→半角、半角カナ→全角、`:` 以降を削除、末尾の `$` `*` を削除）の後に許可リスト（`user_pos.def` 全部 + 調査文書で確認した `third_party_pos_map.def` の名詞系）にあること、各列 300 バイト以下、読みは Mozc の正規化の後に GUI の許可文字（ASCII 0x21–0x7E、ひらがな、`゛゜・ー、。「」『』〜`）だけ、重複は警告、1,000,000 語以下 |
| Microsoft IME | 先頭が `FF FE`、UTF-16LE として正しい、改行がすべて CRLF、1 行目が `!Microsoft IME Dictionary Tool`、列は 3〜4、品詞は MS-IME の品詞名、読みはひらがなと `ー`（安全側）、長さ（上表） |
| ATOK | 先頭が `FF FE`、改行が CRLF、1 行目が `!!ATOK_TANGO_TEXT_HEADER_1`（大文字小文字は問わない）、`!!` 行は注釈、`!` が 1 つの行はエラー（ATOK と Mozc で解釈が分かれる）、列は 3〜10、品詞は ATOK の品詞名、読みは 32 文字以内・漢字と空白と記号なし・先頭が `ー゛゜` でない |
| macOS 追加辞書 | UTF-8、欄の数（3、または 4 番目が空の 5）、引用符の規則、1 行 127 文字以内、読みはひらがなと `ー` で 32 文字以内、単語 64 文字以内、品詞は追加辞書の 9 種 |
| macOS plist | XML として正しい、XML 宣言の encoding が UTF-8、plist の DOCTYPE、`<plist version="1.0">` 直下が `<array>`、各 `<dict>` が `phrase` と `shortcut` の `<string>` を 1 つずつ持つ、読みと単語の規則（上表） |
| CSV / JSON / JSONL | 見出し行（CSV）または `format`/`version`（JSON）、未知の項目なし、`reading == readings[0].kana`、読みが core の規則を満たす、確信度と重みが 0〜1、層が解釈できる |

テストでは、(1) 全形式の出力全体を insta のスナップショットで固定（`tests/snapshots/`）、(2) 任意の `DictEntry` 集合を書き出すと必ず検証に通り、警告も出ないこと（proptest）、(3) 入力の順序を変えても出力が同じこと（proptest）、(4) わざと壊したファイルを検証が拒否すること、を確かめています。

## 実機確認が必要な点

調査文書で「未確認」とされている点は推測で埋めず、全形式で通る安全側の表現にしています。実機で次を確かめるまでは、Real-device Verified ではありません。

- Microsoft IME
  - Windows 10/11 の新しい IME が、このヘッダ（`!Version:` が空、`!Output File Name` と `!DateTime` なし）を受け付けるか。ヘッダ無しでも通るか。
  - 4 列目のコメントを取り込むか。
  - `組織` が通るか（現在は `固有名詞` で代用）。
  - 読みの文字種と最大長、単語の最大長（現在は読み 32 文字・単語 60 文字・コメント 60 文字で安全側に制限）。
- macOS
  - 追加辞書テキストの文字コード・改行・拡張子（現在は UTF-8・LF・`.txt`）。読みに `ー` を使えるか。
  - plist の `shortcut` の文字種と長さ、`phrase` の長さ（現在は追加辞書の上限で代用）。
  - plist の構造は Apple の文書に記載が無く、実例による確認だけ。
- ATOK
  - UTF-8 を受け付けるか（現在は UTF-16LE + BOM）。
  - 読みに使える「一部の記号」の範囲（現在の検証は英数字とかなだけを許可）。
  - 短縮読みの品詞名（使っていない）。
- Google 日本語入力
  - 公式ヘルプに形式の説明が無い（Mozc のソースで確認した規則で代用）。

## 出典

- 調査文書: `docs/research/ime-dictionary-formats.md`（Mozc ソースの参照版 `google/mozc@26a0f5ee9fafebf8524598194390d5510a51000c`）
- Mozc importer: `src/client/user_dictionary/user_dictionary_importer.cc`（行の解釈・形式判別・品詞の変換・文字コード判定）、`src/dictionary/user_dictionary_util.cc`（長さ・正規化・GUI の読みの規則）、`src/client/user_dictionary/user_dictionary_storage.cc`（上限・書き出し）、`src/data/rules/user_pos.def`、`src/data/rules/third_party_pos_map.def`
- Microsoft IME: 書き出しファイルの実例 https://www.lib.uiowa.edu/libraryfiles/eac/japan/cs_dictionary.txt 、@IT https://atmarkit.itmedia.co.jp/ait/articles/1911/15/news013.html
- macOS: https://support.apple.com/ja-jp/guide/japanese-input-method/jpim10228/6.3/mac/26 （ユーザ辞書の書き出しと読み込み）、https://support.apple.com/ja-jp/guide/japanese-input-method/jpim10226/6.3/mac/26 （追加辞書のテキストファイル）
- ATOK: https://atok.com/other/support/howtouse/mac/dc/pgs/dc_word_file.htm 、JustSystems FAQ 055942 / 033057 / 055196
