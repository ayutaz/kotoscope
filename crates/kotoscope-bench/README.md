# kotoscope-bench

KotoScope-Bench の評価ライブラリ。指標の計算、データセットの読み込みと検証、リーク検査、汎用の評価器、レポート出力を持つ。

- ほかの KotoScope の crate（context / reading / ranking / dictionary）には依存しない。評価する対象は、クロージャか `eval::ConversionEngine` トレイトで受け取る。実エンジンとのつなぎ込みは CLI（`kotoscope benchmark run`、**未実装**）で行う予定。
- 評価の手順・データ分割・比較条件・掲載ルールは [`docs/benchmarks/protocol.md`](../../docs/benchmarks/protocol.md)。この README は指標の式と出典を定める。
- 背景の調査は [`docs/research/benchmarks-and-datasets.md`](../../docs/research/benchmarks-and-datasets.md)（以下「調査文書」）。
- この README に実測値は書かない。数値は実行したレポートからだけ出す。

## 使い方の流れ

```rust,ignore
use kotoscope_bench::{dataset, eval, leak, report};

let ds = dataset::load_dataset(dir)?;                         // sha256 照合 + スキーマ検証
leak::check_split_leaks(&ds.terms, &ds.conversion, Some(&ds.manifest)).into_result()?;
let prov = leak::DictionaryProvenance::new(leak::EvalSetting::UnseenProject, "label", &dict_projects, &cases);
leak::check_dictionary_provenance(&prov, &ds.manifest.project_splits()).into_result()?;
let (reports, cmp) = eval::run_conversion_comparison(&cases, &mut [&mut a, &mut b], &config, "a")?;
let mut r = report::BenchReport::new(report::Environment::detect(), run_info);
// r.leak_check / r.provenance / r.conversion / r.comparison を埋めて
let json = r.to_json()?;  let md = r.to_markdown();  let csv = report::conversion_cases_csv(&r.conversion[0])?;
```

## 指標の定義と出典

比率の指標は、分母が 0 のとき `None`（「データなし」）を返し、`0.0` で代用しない。

### かな漢字変換

| 指標 | 定義 | 出典 |
|---|---|---|
| 正解順位 | 候補列のうち、許容解（`expected`）のどれかと**完全一致**する最初の候補の順位（1 始まり）。正規化はしない | 三輪・高橋 NLP2025 P1-19「複数の正解が存在することがあるため，そのうちの一つに一致すれば正解とみなす」（調査文書 §3.2） |
| Acc@1 / Top-k | 正解順位が k 以下のケースの割合。候補は `max_rank`（既定 10）位で打ち切る | Acc@1 は P1-19。k>1 は一次文献が見つからず、Acc@1 の自然な拡張として定義（調査文書 §3.2） |
| MRR@N | 各ケースの 1/正解順位（N 位より下や不在は 0）の平均。N = `max_rank` | Voorhees, TREC-8 QA Track Report（NIST SP 500-246）（調査文書 §3.3） |
| MinCER | ケースごとに `Levenshtein(1 位の候補, 正解) / 正解の文字数` を許容解ぶん計算し、最小のものを採る。候補が無いときは空文字列と比べる（CER = 1）。編集距離は Unicode スカラー値単位、挿入・削除・置換とも 1 | AJIMEE-Bench `utils.py` の `calculate_CER` / `calculate_MinCER`、P1-19 |
| MinCER (micro) | `Σ 編集距離 / Σ 正解の文字数`（全体で合計してから割る） | P1-19 の式 CER = Σ EditDistance / Σ Length |
| MinCER (macro) | ケースごとの MinCER の平均 | AJIMEE-Bench はケースごとの値までで、平均の取り方は利用者任せ。主に micro を使い、macro は参考 |
| 誤変換率 | 1 位の候補が**ある**のに許容解でないケースの割合（分母は全ケース） | KotoScope の定義。候補が 1 つも無いケースは「候補なし率」として別に出す |
| 候補なし率 | 候補を 1 つも返さなかったケースの割合 | KotoScope の定義 |
| 誤爆（件）・誤爆率 | 比較で、基準エンジンが Acc@1 で正解し、対象エンジンが不正解のケースの数と、その全ケースに対する割合 | 調査文書 §3.6「辞書なしでは正解だったのに辞書ありで不正解になった項目の割合」 |
| McNemar p | 基準と対象の Acc@1 の対応のある比較。不一致ペア b（基準だけ正解）、c（対象だけ正解）について `min(1, 2·P[X ≤ min(b,c)])`、X ~ Bin(b+c, 1/2) の正確検定 | McNemar (1947) Psychometrika 12(2)。調査文書 §5.6 |
| ブートストラップ信頼区間 | Acc@1・MRR（ケースごとの 0/1 と 1/順位）の平均、および比較での ΔAcc@1（ケースごとの差）について、復元抽出の平均を `resamples` 回（既定 1000）作り、最近順位法で `(1−信頼度)/2` と `(1+信頼度)/2` の分位を取るパーセンタイル法。乱数は SplitMix64、シードはレポートに記録（既定 `0x6B6F746F73636F70`） | Efron & Tibshirani, *An Introduction to the Bootstrap* (1993) 13 章。SplitMix64 は Steele, Lea & Flood (OOPSLA 2014) |
| レイテンシ p50/p95/p99 | 全入力の `convert` 1 回の経過時間（ナノ秒、`std::time::Instant`）の最近順位法パーセンタイル：昇順に並べた n 件の `ceil(p/100 × n)` 番目 | Hyndman & Fan (1996) The American Statistician 50(4) の定義 1（経験分布関数の逆関数） |

集計は全体に加えて、カテゴリ別（`by_category`）、プロジェクト別（`by_project`、project が null のケースは `(none)`）、annotation 別（`by_annotation`、合成データを分けて読むため）に出す。

### キーストローク節約率（KSR）と必要キー操作数

Trnka & McCoy (2008, ACL 短報 P08-2066) の定義 `KS = (keys_normal − keys_with_prediction) / keys_normal` を使う。同論文が「打鍵の数え方を正確に決めないと計算できない」と書いているとおり、ここで数え方を固定する（調査文書 §3.4）。

**入力の打鍵（`TypingModel`）**

- `Kana`：かな 1 文字 = 1 打鍵。
- `Romaji`（既定）：よく使われる最短のローマ字綴りで数える。
  - 清音・濁音・半濁音は表のとおり（`し`=si、`ち`=ti、`つ`=tu、`ふ`=hu、`じ`=zi：各 2 打鍵、母音は 1 打鍵）。
  - 拗音などの 2 文字単位：い段 + `ゃゅょぇ` は子音 + y + 母音（`きょ`=kyo 3）、`じゃ`=ja（2）。`ふぁ`=fa、`てぃ`=thi、`でぃ`=dhi、`うぃ`=wi、`つぁ`=tsa など。
  - `ん`：次の単位が n・y 以外の子音で始まるとき `n`（1）、それ以外（母音・y・n の前、語末）は `nn`（2）。
  - `っ`：次の単位が n 以外の子音で始まるとき子音の重ね（1）、それ以外は `xtu`（3）。
  - `ー` は 1、小書き単独は x + 綴り（`ぁ`=xa）。かな以外（英数字・記号）は 1 文字 1 打鍵。
- 実装：`keystroke::typing_keystrokes`。

**操作のモデル（予測候補の選択）**

- 読み（またはその先頭 p 文字）を打ったあと、変換キーを 1 回押すと 1 位の候補が出て、1 回押すごとに 1 つ下へ移る。r 位を選ぶのに r 打鍵、確定に 1 打鍵。
- 基準 `keys_normal` = `typing(読み全体) + 2`（読みを全部打ち、変換 1 回で 1 位が正解、確定）。
- エンジンあり `keys_with` = すべての p（1 ≤ p ≤ 読みの長さ。p = 全体を含む）について、エンジンに先頭 p 文字を渡したときの最初の正解の順位 r_p（`max_rank` 以内のものだけ）で `typing(先頭 p 文字) + r_p + 1` を計算し、その最小値。これが**必要キー操作数**。
- 正解がどの p でも `max_rank` 以内に出ないケースは**到達不能**として KSR から除き、件数を別に出す。KSR は必ず到達不能の件数と並べて読む。
- 集計：`KSR = 1 − Σ keys_with / Σ keys_normal`（到達可能なケースについて合計してから割る）。エンジンのほうが打鍵が多ければ負になる。
- 先頭 p 文字の変換には、エンジンの `convert` を追加で呼ぶ（下限 `typing(先頭) + 2` が現在の最小値以上の p は呼ばない。結果は変わらない）。このため KSR を有効にするとエンジンが予測（前方一致）の候補を返すかどうかで値が変わる。予測をしないエンジンでは全体変換だけが効く。
- 実装：`keystroke::{baseline_keystrokes, selection_keystrokes, keystroke_saving_rate}`、ケースごとの詳細は `KsrCaseResult`。

### 読み生成

| 指標 | 定義 | 出典 |
|---|---|---|
| 読み正解率（Top-1）/ Top-k | 生成した読みを `kotoscope_core::kana::normalize_reading` で正規化し（カタカナ出力も受け付ける）、`readings` のどれかと一致する最初の順位が k 以下の用語の割合。正規化できない候補は順位を占めるが一致しない（`invalid_candidates` に数える） | YOMI-Bench（NLP2026 Q4-12）の「抽出した読みが正解の読みと完全に一致する場合にのみスコアを 1 点とし，データ数で割る」を複数正解・k 位に広げたもの（調査文書 §1.4） |
| MRR | 上と同じ順位の逆数の平均（打ち切りなし） | Voorhees（上と同じ） |

集計は全体、`kind` 別（null は `unknown`）、`is_in_lexicon` を渡したときは `in_lexicon` / `out_of_lexicon` 別。方式別は `evaluate_reading_methods` で同じ用語集に対して並べる。

### 用語抽出

| 指標 | 定義 | 出典 |
|---|---|---|
| 正規化キー | `kotoscope_core::kana::variant_key`（NFKC、小文字化、空白・`-`・`_`・`.`・`・` を除く）。`PostgreSQL` と `Postgre SQL` は同じ語 | KotoScope の表記ゆれの定義（core） |
| Precision / Recall / F1 | 正解と予測をそれぞれ正規化キーの集合にして、`P = TP/(TP+FP)`、`R = TP/(TP+FN)`、`F1 = 2PR/(P+R)`（P と R がともに 0 なら 0） | Manning, Raghavan & Schütze, *Introduction to Information Retrieval* (2008) §8.3 |
| P@k | 予測を順位つきの列として受け取り、正規化キーで重複を除いた上位 k 件のうち正解の割合。分母は常に k（予測が k 件未満でも） | 同 §8.4 |
| kind 別リコール | 正解の kind ごとの `見つかった数 / 正解数`（同じキーは最初の kind で 1 回だけ数える） | KotoScope の定義 |

呼び出し側は、予測を作ったプロジェクトの正解だけを渡す（ほかのプロジェクトの正解を混ぜると Recall が下がる）。

## 未実装の指標と理由

| 指標 | 状態 | 理由 |
|---|---|---|
| 意図しない確定率 | **未実装** | 「確定したあとに取り消した・打ち直した」という実際の操作の記録が要る。オフラインのケース評価では、1 位をそのまま確定したときの誤りは誤変換率と同じになり、区別できない。実入力ログは使わない方針（AGENTS.md §6） |
| 用語命中率（T2） | **未実装** | 「出力の中に対象の用語が正しい表記で入っているか」を見るには、ケースごとに対象の用語が要るが、`conversion.jsonl` にその欄がない。欄を足すなら形式の変更として扱う |
| LCS に基づく適合率・再現率（森 2007 ほか） | 未実装 | 主指標は P1-19 系（Acc@1・MinCER）にそろえた。必要になれば `metrics` に追加する |

## データ形式と検証

`dataset` モジュールが `terms.jsonl` / `conversion.jsonl` / `manifest.json` を読む。形式は protocol.md §2。

- 未知の項目は拒否する（契約の変更に気づくため）。空行は読み飛ばす。
- 誤りは行番号つきで全部集める（`validate_*_jsonl`）。`parse_*_jsonl` は 1 行でも誤りがあれば `ErrorCode::Parse` で失敗する。
- `terms.jsonl`：`id` が空でなく一意、`project` が空でない、`surface` が `normalize_surface` 済み、`readings` が 1 つ以上で、どれも正規化済みのひらがな（`is_valid_reading`）で重複なし、`kind` は null か空でない文字列。
- `conversion.jsonl`：`id` 一意、`input` が空でなく制御文字と**漢字を含まない**（読みに答えが混ざらないように）、`expected` が 1 つ以上で空文字列・重複なし、`category` が `project_terms` なら `project` が必要、`annotation`・`source` が空でない。
- `manifest.json`：`sha256` のキーは `..` や絶対パスを含まない相対パス、値は 64 桁の小文字 16 進。`project` の重複は不可。
- `load_dataset` は `terms.jsonl` と `conversion.jsonl` が `sha256` に載っていなければ読まない。載っていれば全ファイルを照合してから読む。

## リーク検査

| 関数 | 検出するもの |
|---|---|
| `leak::check_split_leaks` | 同じ project が dev と test の両方にある／同じファイル内の id の重複／test のケースの内容（`input`・`left_context`・`expected` の集合）が dev のケースと同じ／manifest に無い project／manifest と split が違う |
| `leak::check_dictionary_provenance` | `UnseenProject`：辞書の project が評価対象の project を含む、または test split の project を含む。`CrossProject`：辞書が評価対象の project を含む。`SameProject`：辞書の project と評価対象の project の集合が違う |

`SameProject` では、同じ project の中で辞書作成用と評価用の文書が分かれているかまでは検査できない（文書の単位の情報を持たないため）。

## 同一条件の担保

- `eval::case_set_hash`：ケースを 1 行ずつ JSON にして改行でつないだものの sha256。**順序にも依存する**。
- `ConversionConfig::fingerprint`：評価設定（`k_values`、`max_rank`、打鍵モデル、ブートストラップの設定）の JSON の sha256。
- `compare_conversion_reports` は、ケース集合のハッシュ・設定の指紋・ケース id の並びのどれかが違うレポートを拒否する。エンジン名の重複も拒否する。
- エンジン側のコミットやオプションはこの crate からは見えないので、エンジン名（例 `azookey@6da8174+kotoscope`）と `RunInfo` に記録する。

## レポート

- JSON：`report::BenchReport`。`schema_version` は `kotoscope-bench.report.v1`。読み込み時に違う版は拒否する。環境情報は OS・アーキテクチャ・論理 CPU 数（実行時）、rustc の版（`build.rs` がビルド時に `rustc -V` を取る。取れなければ `null`）、ビルドの種類（debug / release）。CPU の機種名は移植できる取得方法が無いので呼び出し側が入れる。git commit も呼び出し側から受け取る。
- CSV：`report::conversion_cases_csv`（ケースごと）、`report::reading_cases_csv`（用語ごと）。
- Markdown：`BenchReport::to_markdown`。リーク検査が未実施か問題ありなら「掲載不可」と出す。`BenchReport::is_publishable` も同じ判定。
- どの出力も、渡された評価結果からだけ数値を作る。

## 既知の制約

- レイテンシはエンジンの `convert` 呼び出しの壁時計時間で、ウォームアップや繰り返しはしない。掲載に使うときは protocol.md §8 の手順で、release ビルドで測る。
- KSR はエンジンが前方一致の予測候補を返すかどうかに強く依存する。エンジン間で比べるときは、予測の有無をそろえる。
- 正解順位は完全一致で、全角・半角や空白の違いは不正解になる。許容したい表記は `expected` に列挙する。
