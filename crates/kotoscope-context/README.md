# kotoscope-context

KotoScope の「プロジェクトコンテキストエンジン」のうち、**用語抽出とスコアリング**を担う crate です。
indexer が作った `Document` の列を受け取り、日本語 IME の変換候補として有用な用語（`Term`）を、
有用さのスコア順に返します。読みの生成（kotoscope-reading）と辞書への保存（kotoscope-dictionary）はしません。

```rust
use kotoscope_context::{extract_terms, ExtractOptions};

let result = extract_terms(&documents, &ExtractOptions::default());
for term in &result.terms {
    println!("{} {:?} {:.3}", term.surface, term.kind, term.score);
}
```

## 公開 API

| 名前 | 説明 |
|---|---|
| `extract_terms(&[Document], &ExtractOptions) -> Extraction` | 用語抽出の本体 |
| `ExtractOptions { max_terms, min_score, role }` | 既定値は 3000 件、0.2、role なし。`max_terms` は異なり語の数で、用語の第2表記（後述）は数えない |
| `Extraction { terms, stats }` | `terms` はスコアの降順。同点なら surface の昇順（決定的） |
| `ExtractionStats { documents, raw_candidates, after_filter, duration_ms, warnings }` | `warnings` には解析できなかった文書を1件1行で入れる |
| `split_identifier(&str) -> Vec<String>` | camelCase / PascalCase / snake_case / kebab-case / 数字境界 / 頭字語（`HTTPServer` → `HTTP`, `Server`）/ 英字と日本語の境界で分割 |
| `is_generic(&str) -> bool` | 語が内蔵の一般語リストの語だけでできているか |

## 方針：「頻出語」ではなく「IME で打つ語」

KotoScope が辞書に足したいのは、Issue・議事録・Slack・ドキュメントといった日本語の文章で、人が実際に打つ語です。
たとえば PostgreSQL、Kubernetes、ONNX、llama.cpp、piper-plus、Claude Code、GitHub Actions、RAG、
プロジェクト名、主要な型名、社名・商品名、カタカナや漢字の業務用語（受注管理、与信枠）がこれに当たります。
システム辞書にすでにある一般語（value、data、場合、確認）や、打つことのない文字列
（ハッシュ、UUID、URL、長すぎる識別子、秘密情報）は入れません。

## 処理の流れ

```
Document ─▶ 抽出器（DocKind ごと） ─▶ Candidate（surface, kind, 証拠, 日本語文中か, 行）
        ─▶ ノイズフィルタ ─▶ 表記ゆれの統合（variant_key） ─▶ kind の決定 ─▶ スコア ─▶ 並べ替え
```

### 1. 抽出器（`src/extract/`）

| DocKind | 抽出するもの |
|---|---|
| Manifest | npm（name→Project、dependencies/devDependencies→Library、scripts→`npm run x`、ツール名、ツール名＋サブコマンド（`"dev": "astro dev"` → `astro dev`）→Command、author→Person）、cargo（package.name、依存。path 依存は Module）、pyproject（project.name、PEP 508 の依存名、authors[].name、scripts、poetry）、go.mod（module パスの末尾、require。`/v2` や `.v3` は除く）、Unity の manifest.json（`com.unity.xxx`→`xxx`、組み込みの `com.unity.modules.*` は除く）、unity-settings（productName→Product、companyName→Organization） |
| Code | 言語ごとの定義サイト（Rust: struct/enum/trait/type/fn/mod/impl/macro_rules、Python: class/def、TS/JS: class/function/interface/type/enum/namespace/アロー関数の const、Go: package/type/func、C#/Java/Kotlin/Swift/C/C++/PHP: class/struct/interface/protocol/enum/record/object、fun/func/function、修飾子付きのメソッド、namespace/package、Ruby、shell）→ Type / Function / Module。コメント（`//`、`/* */`、`#`、docstring）と文字列リテラル（日本語を含むもの、または3語以上のもの）はプロース抽出にかける。PascalCase の型参照は弱い証拠として数える |
| Markdown | 見出し、`**強調**`、インラインコード、コードブロック（shell 系はコマンド、言語指定ありは Code 抽出）、本文。HTML コメントとリンク参照定義は読まない。既知でないツールのコマンド（`astro dev`）は、`bash` や `sh` などと明示されたブロックからだけ拾う |
| GitCommit | 本文をプロース抽出する。`Co-authored-by:` などのトレーラー（人名が入る）は読まず、`feat(x):` の接頭辞は外す |
| GitDiff | 追加行だけを、`+++ b/<path>` から決めた言語で Code 抽出する |
| PathList | ディレクトリ名とファイル名（拡張子を除く）→ FilePath。分割した語 → Identifier。隠しパスは除く |
| Csv | ヘッダ名。社名・取引先・会社の列 → Organization、商品・製品の列 → Product、ブランドの列 → Brand。氏名・担当・連絡先・メール・電話などの列は丸ごと読まない |
| Structured / Text / Pdf / Docx | 行ごとにプロース抽出する |

**プロース抽出**（`src/extract/prose.rs`）は、次のものを拾います。

- 英語：頭字語（RAG、ONNX）、内部に大文字を持つ語（PostgreSQL、GitHub）、ドットやハイフンで繋いだ製品名（llama.cpp、piper-plus、Next.js、Zero-Shot）、`C++`・`C#`、大文字始まりで一般語でない語、大文字始まりの語の連続（Claude Code、GitHub Actions。先頭の The / We などは外す）
  - 英文の文頭にある大文字始まりの単語は、文法上の大文字かもしれないので拾わない。
  - 小文字の単語は、日本語の文の中にある場合だけ拾う（「serde を使う」）。ただし英語の規則的な語尾（-tion、-ence、-ing、-ed など）を持つ一般語は除く。
- 日本語：カタカナ語（3文字以上）、漢字の複合語（2〜8文字）、カタカナと漢字の混在語。
  - 送り仮名を取る字（社内向け → 社内）、句を作る接尾字（検証中 → 検証）、両端の一般語（ノード追加 → ノード）は外す。
- 前処理：URL、メールアドレス、@メンション、HTML タグ、Markdown リンクの URL、著作権表示やクレジットの行を取り除く。
- 人名の回避：「さん・様・氏・先生・部長」などの敬称が付いた語は拾わない。

### 2. ノイズフィルタ（`src/filter.rs`）

次の場合は語として扱いません。

- 短すぎる：ASCII で1文字、2文字の小文字語（AI、UI、C# は可）
- 長すぎる：ASCII で40文字超、日本語で24文字超、7語以上
- 数値・バージョン・16進・色コード
- git ハッシュ、UUID
- URL・ドメイン、メールアドレス・@ 付きの語
- パス（`/`・`~`・`\` を含むもの。CI/CD のような頭字語の組は可）
- 秘密情報らしいトークン（`kotoscope_security::looks_like_secret`）
- 一般語：単語1語が一般語リストにある場合と、小文字始まりの複合語の全語が一般語の場合（user_id、getValue）。TextServiceFramework や Zero-Shot のように大文字で書いた複合語は名前として残し、スコアで減点する

一般語リストは自作で、`data/` にあります。外部のリストは使っていません。

- `stopwords_en.txt`：一般英単語
- `programming_words.txt`：予約語とプログラミングの一般語
- `stopwords_ja.txt`：日本語の一般語
- `command_heads.txt`：コマンド名

規則的な複数形（readings、categories）も一般語として扱います。

一般語の判定には、次の例外があります。

- すべて大文字の短い語（2〜5文字）は頭字語として扱う。
  - 数字を含むもの（E2E、S3、I18N）は、数字で分割せず1語として扱う。
  - `programming_words.txt` の「generic programming nouns」の節にあり、一般英単語のリストにない語を大文字で書いたもの（JSON、YAML、TOML、URI、POST、UI）は、形式名やプロトコル名なので一般語にしない。スコアでは一般語として減点する。
  - キーワード・仮の名前（NULL、TRUE、TODO）と、一般英単語を大文字で書いたもの（NOT、NOTE）は一般語のまま。
- 小文字の語＋数字（base64、utf16）は、全体で判定する。一般語に2桁以上の数字が付いたものは形式名とみなし、1桁のもの（test1）は一般語とする。
- 一般語だけでできた識別子（`useState`、`getStaticPaths`、`client:load`、`import.meta.env`、`node_modules`）は、いったん保留する。人が書いた文書（本文・見出し・インラインコード・コミットなど）の **2文書以上** に出た場合だけ、API 名として残す。定義があるだけの `getValue` は残さない。

### 3. 表記ゆれの統合と kind の決定（`src/aggregate.rs`）

- `kotoscope_core::kana::variant_key`（NFKC、小文字化、空白・`-`・`_`・`.`・`・` の除去）が同じ語を、1つの用語にまとめます。
- **surface**：文の中（本文・見出し・強調・コミット・コードのコメント）で最も多く書かれた表記を使います。人は名前を文章で書くとおりに打つからです（package 名の `svelte` より、文中の `Svelte`）。文の中の出現が同数なら、重み付きの出現回数（人が書いた文章と manifest での出現は2倍）、大小文字が混在した表記・すべて大文字の表記・小文字の表記の順、辞書順で決めます。残りの表記は `variants` に入れます。
- **第2表記**：2番目の表記が3回以上出ていて、重み付きの回数が最多の表記の20%以上なら、その表記も別の用語として返します（`Svelte` と `svelte`、`React DOM` と `react-dom`）。スコアは主表記の0.9倍なので、候補では主表記が先に出ます。`max_terms` の数には入りません。
- **関数呼び出しの表記**：インラインコードで `getCollection('blog')` のように呼び出しの形で書かれた名前は、`getCollection()` という表記として同じ用語に数えます。条件を満たせば第2表記になります。
- **CLI のサブコマンド**：インラインコードや shell ブロックの `astro add react` のように、既知のコマンド名でないツールのコマンドは `astro add` として拾い、ツール名（`astro`）がコーパスの package 名・library 依存・scripts のツールとして出てくる場合だけ残します（Cargo の path 依存のような内部モジュールは数えない）。`npx @biomejs/biome check`・`npm run tauri dev` のようにパッケージランナー経由のものは、中のツール（`biome check`、`tauri dev`）も拾います。
- **kind**：
  1. manifest・author・CSV の名前列のように、種類を明示している証拠を最優先する。
  2. 次に、選ばれた表記で観測された kind のうち、最も具体的なものを使う。そのため `fn mozc` があっても、文章中の「Mozc」は TechTerm になる。
  3. パスと型参照は最後の手段にする。型参照だけしかない語は捨てる。
- **Provenance**：（証拠の強さ、source_id、path、行、抽出器）の順で小さいものから最大5件を保持します。

すべての集計は可換な操作（和、和集合、最大）で、構造は BTree なので、文書の順序やスレッド数によらず結果は同じです。
抽出は文書ごとに独立しているので、`std::thread::scope` で並列化し、部分的な集計を最後にマージしています。

### 4. スコア（`src/score.rs`、0〜1）

```
v = 0.25·prior(kind)·role + 0.30·evidence + 0.15·spread + 0.05·freq + 0.25·human
v ×= 減点（一般語の比率、長さ、ほぼ全ファイルに出る、一度だけの言及、短い一般的な日本語、弱い証拠だけ）
v += (1 − v)·0.35   … 英字の語が日本語の文の中に出た場合
```

- **prior**：Project 1.0 > Product・Organization 0.95 > Brand 0.9 > Library 0.85 > TechTerm・Abbreviation・BusinessTerm 0.8 > Type 0.7 > Command 0.65 > Person 0.6 > Module 0.5 > Function 0.4 > Other 0.3 > Identifier 0.25 > FilePath 0.2。
- **role**（係数）：
  - Engineer：Library・技術語・コード系を ×1.15
  - Marketing：Product・Brand・Organization・業務用語を ×1.2、コード系を ×0.6
  - BizDev：Organization・Product・業務用語を ×1.2、コード系を ×0.6
- **evidence**：最も強い証拠の重みに、証拠の種類の多さを少し足します。重みは次のとおりです。
  - manifest の名前 1.0
  - author 0.9
  - 依存・見出し 0.8
  - 定義サイト 0.75
  - 強調 0.75
  - 本文・コミット・CSV の名前列 0.7
  - ドキュメント中のコマンド 0.7
  - インラインコード 0.6
  - script 0.5
  - コメント 0.45
  - 設定値 0.3
  - パス 0.25
  - 型参照 0.15
- **spread**：文書頻度です。コーパスの約10%（5〜100文書）に出ると満点になります。
- **freq**：出現頻度です。対数で、500回で満点になります。
- **human**：人が文章で書いた証拠（本文・見出し・強調・インラインコード・ドキュメント中のコマンド・コミット）がなければ 0。あれば 0.3 に、そうした文書の数に応じた値（対数で、10文書で満点）を足して最大 1 にします。コードの中にしか出ない内部の型名より、文書で説明されている名前を上に置くためです。
- **減点**：
  - 一般語の比率 r に応じて ×(1 − 0.35·r)。Command は対象外
  - 24文字超は ×0.8、32文字超は ×0.65
  - 8文書以上のコーパスで90%以上の文書に出る語は ×0.7。Project と Library は対象外
  - 一度しか出ない付随的な言及は ×0.85。複数語の句なら ×0.7
  - 2文字の漢語は ×0.75、4文字以下のカタカナ語は ×0.85。どちらもシステム辞書にある可能性が高い
  - パスと型参照しか証拠がない語は ×0.6

## 安全とプライバシー

- 秘密情報らしいトークン、メールアドレス、URL、絶対パスは語にしません。
- 人名は、明示的な author フィールド（package.json の `author`、pyproject の `authors[].name`、Cargo の `authors`）からだけ抽出します。
  - コミットのトレーラーと、CSV の個人情報らしい列は読みません。
  - 敬称付きの語は拾いません。
- テストコード（`tests/`、`__tests__/`、`*_test.go`、`test_*.py`、`*.spec.ts`、`#[cfg(test)]` 以降、`#[test]`・`@Test` の関数）からは、定義と文字列リテラルを拾いません。fixture の語が辞書に漏れるのを防ぐためです。
- Provenance の path は常に source root からの相対パスです。

## 検証

```sh
cargo test -p kotoscope-context                  # ユニット、ゴールデン、doctest
cargo bench -p kotoscope-context --bench extract # 合成した1万文書
cargo run --release -p kotoscope-context --example extract_dir -- <dir> --top 50 \
    [--role engineer|marketing|bizdev] [--exclude <相対パス>]...
```

- ゴールデンテスト（`tests/golden.rs`）は、架空のプロジェクト `tests/fixtures/hanamaru-ledger` を使います。上位40件に期待する語が入ること、ノイズが一切入らないこと、文書の順序によらず結果が同じことを確かめます。
- 決定性は、proptest で文書をシャッフルしたときと、スレッド数を1と4で比べたときに、結果が一致することで確かめています。

## 既知の制約と今後

- **正規表現ベース**：定義サイトの検出は行単位の正規表現と簡単な字句解析です。複数行にまたがる宣言や、マクロが生成する型は拾えません。将来は **Tree-sitter** の文法（tree-sitter-rust / python / typescript / go / c-sharp / java / kotlin / swift）に置き換えて、構文木から定義・参照・コメントを正確に取る予定です。抽出器は `Candidate` を返す形に揃えてあるので、置き換えは `src/extract/code.rs` の中で閉じます。
- **日本語の分割**：形態素解析を使わず、文字種の連続で区切っています。送り仮名を含む語（引き当て）は分断され、長い漢字列（9文字以上）は捨てます。
- **人名**：大文字始まりの2語（例：John Smith）は、製品名（Claude Code）と区別できません。著作権表示やトレーラーの行を除き、2語の句で一度しか出ないものを減点することで、影響を抑えています。
- **コミットの新しさ**：`Document` に日時がないため、直近のコミットを重く扱う処理はしていません。
- **一般語リスト**：自作で網羅的ではありません。実リポジトリで見つかったノイズを足していく運用を前提にしています。
