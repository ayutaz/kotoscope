# azooKey（anco）による変換評価ハーネス

既存のかな漢字変換エンジン AzooKeyKanaKanjiConverter（以下 AKKC）の CLI `anco evaluate` を、
コミットを固定して動かし、**同じエンジン・同じ設定・同じ入力で、ユーザー辞書だけを差し替えて**比べるための仕組み。

- 調査の経緯：[docs/research/benchmarks-and-datasets.md](../../docs/research/benchmarks-and-datasets.md) §4.1、
  [docs/research/competitors-direct-a.md](../../docs/research/competitors-direct-a.md) §8
- 評価指標の計算は Rust 側（`kotoscope-bench`）が行う。ここではケースごとの候補リストを忠実に出す。

## ファイル

| パス | 内容 |
|---|---|
| `PINNED_COMMIT` | 固定した AKKC のコミット（`gh api repos/azooKey/AzooKeyKanaKanjiConverter/commits/main` で 2026-12-03 に取得） |
| `build.sh` | 固定コミットを shallow clone（サブモジュールの辞書も含む）し、`swift build -c release` で `CliTool`（= anco）をビルド。sudo 不要 |
| `run.sh` | ビルド → 入力の変換 → 条件ごとに `anco evaluate` → 正規化 → 簡易集計。結果は `benchmarks/results/local/`（git 管理外） |
| `samples/` | **配線確認用**の小さなサンプル（後述。ベンチ結果ではない） |
| `.cache/` | クローンとビルド成果物（`.gitignore` で無視。約 450 MB） |
| `python/src/kotoscope_tools/anco/` | 変換アダプタ（`python -m kotoscope_tools.anco --help`） |
| `python/tests/anco/` | アダプタのユニットテストと、anco 本体を使う結合テスト（`integration/`） |

## 固定したバージョン

- AKKC：`6da817432df43103904332a237a424a1ff015d14`（2026-11-29、#385「feat(zenzai): Apple向けの依存先をZenzBackend v4に統一する」。取得時点の main の先頭）
- サブモジュール（親リポジトリの gitlink で固定）：
  - `azooKey_dictionary_storage` @ `b96b78357d5697eea1809850aad0a8032995aa65`
  - `azooKey_emoji_dictionary_storage` @ `67b822603391b01238d7b80b8b61b63f966cf357`
- SwiftPM の依存（swift-algorithms 等）は `from:` 指定のため、ビルド時に解決される版はコミット固定ではない。
  厳密に再現したい場合は `.cache/AzooKeyKanaKanjiConverter-*/Package.resolved` を結果と一緒に保存する（未対応）。
- AKKC は 0.x で、マイナー版でも破壊的変更がありうる（README）。`anco` は「デバッグ用ツール」の位置付け。
  コミットを上げるときは `PINNED_COMMIT` を書き換え、結合テスト（`pytest -m anco`）と下の実測を取り直す。

## ライセンス（出典）

| 対象 | ライセンス | 出典 |
|---|---|---|
| AKKC（コード、anco を含む） | MIT | <https://github.com/azooKey/AzooKeyKanaKanjiConverter/blob/6da817432df43103904332a237a424a1ff015d14/LICENSE>（`gh api repos/azooKey/AzooKeyKanaKanjiConverter/license`） |
| 既定辞書 azooKey_dictionary_storage | Apache-2.0 | <https://github.com/ensan-hcl/azooKey_dictionary_storage>（`gh api` の license と LICENSE ファイル本文で確認） |
| 絵文字辞書 azooKey_emoji_dictionary_storage | リポジトリ全体の LICENSE は無い。入力データごとに `data/README.md` に記載：Mozc の emoji_data.tsv（BSD-3-Clause）、Unicode emoji-*.txt と CLDR ja.xml（Unicode License）、独自の emoji_additional.tsv（MIT）。生成物のライセンスは**未確認** | <https://github.com/azooKey/azooKey_emoji_dictionary_storage> |
| zenz モデル（Zenzai を使う場合のみ） | CC-BY-SA 4.0 | Hugging Face のモデルカード（下記） |

このハーネスはこれらを**取得してローカルでビルドするだけで、KotoScope のリポジトリには同梱・再配布しない**。

## ビルド（実測）

```bash
benchmarks/azookey/build.sh          # 最後の行に anco のパスを出す。.cache/anco にもリンクを張る
benchmarks/azookey/build.sh --force  # ビルドのやり直し
```

実行するコマンドは `swift build -c release -Xcxx -xobjective-c++ --product CliTool`（公式の `install_cli.sh` と同じフラグ。
`sudo cp` で `/usr/local/bin` に入れる部分だけを省いた）。

実測（2026-12-03、Apple Silicon の macOS 26、Apple Swift 6.2（swiftlang-6.2.0.19.9）、キャッシュなしの初回）：

| 段階 | 時間 |
|---|---|
| `build.sh` 全体（shallow clone + サブモジュール + 依存解決 + ビルド） | 1 分 46 秒（wall） |
| うち `swift build`（依存の取得・解決を含む） | 83 秒 |
| うち SwiftPM が報告したコンパイル時間 | 62.09 秒 |
| 2 回目以降（ビルド済み） | ビルドを省略（数秒） |

警告（deprecated など）は出るが、エラーなくビルドできた。

## 使い方

```bash
# 配線確認用サンプルで全条件を実行
benchmarks/azookey/run.sh

# 本番データ（KotoScope-Bench の conversion.jsonl と、プロジェクトごとの KotoScope 辞書）
benchmarks/azookey/run.sh --cases datasets/.../conversion.jsonl --split test \
  --dict alpha=path/alpha.jsonl --dict beta=path/beta.jsonl \
  --cross-project alpha=beta --cross-project beta=alpha --n-best 10
```

出力（`benchmarks/results/local/azookey-<UTC時刻>/`）：

- `inputs/<condition>.anco-input.json`：anco に渡した入力そのもの
- `inputs/<condition>.manifest.json`：i 番目の項目のケース ID・読み・付けた辞書のプロジェクトと件数
- `raw/<condition>.anco-output.json`：anco の出力そのもの（`--stable`）
- `<condition>.json`：正規化した結果 `{"engine":"anco@<commit>","condition":..., "results":[{"id","candidates":[...]}]}`
- `run.json`：エンジン、オプション、Swift の版、作成時刻

### 条件

全条件で `anco evaluate --config_n_best <N> --stable`（既定 N=10）を使い、`user_dictionary` だけを変える。

| 条件 | 付ける辞書 |
|---|---|
| `baseline` | なし（azooKey の標準辞書のみ） |
| `kotoscope` | ケースの `project` と同じプロジェクトの KotoScope 辞書（`--dict PROJECT=PATH`）。無ければエラー |
| `oracle` | そのケースの正解表記（`expected`）を、ケースの読み（`input`）で登録した辞書 |
| `cross-project` | `--cross-project CASE_PROJECT=DICT_PROJECT` で明示した別プロジェクトの辞書。対応が無い・同じプロジェクトを指すとエラー |

プロジェクト間の情報分離のため、ケースと異なるプロジェクトの辞書を付けられるのは `cross-project` だけにしている（アダプタで強制）。

### 形式の対応（固定コミットのソースで確認）

- 入力は **JSON 配列**（`Docs/cli.md` は TSV と書くが、`Sources/CliTool/Subcommands/EvaluateCommand.swift` は `JSONDecoder` で JSON を読む）。
  各項目：`query`（ひらがな）、`answer`（正解のリスト）、`tag`、`left_context`?、`right_context`?、`user_dictionary`?。
- **`tag` は省略できない**。Swift 側に既定値はあるが、合成された Codable はキーを必須にするため、省くと `keyNotFound` で落ちる（実測）。アダプタはケース ID を入れる。
- `user_dictionary` の項目は `{"word", "reading", "hint"?}`。`reading` は anco 内で `toKatakana()` されるので、ひらがな・カタカナどちらでもよい（アダプタはカタカナにそろえる）。
  `hint` は変換に使われない。**品詞は指定できず、固有名詞・スコア `-10` 固定**で登録される。
- 動的ユーザー辞書は項目ごとに `importDynamicUserDictionary` で**置き換え**られ、項目ごとに `stopComposition()` される。前の項目の辞書は残らない（ソースと結合テストで確認）。
- 出力の `items` は入力と同じ順。`tag` は出力に残らないので、ケース ID との対応は manifest で順番に取り、`query` の一致を検査する。
- `outputs` は、読みが入力全体に一致する候補（`requestQuery = .完全一致`）だけを、エンジンの順位のまま最大 `config_n_best` 件。学習なし、予測なし。

### KotoScope 辞書からの変換

- 先頭行のヘッダ `{"format":"kotoscope-dictionary","version":1}` を検査し、以降は `surface` と `readings[].kana` だけを使う（ほかの項目は実装中のため無視）。
- 読みごとに 1 項目。NFKC → 前後の空白除去 → カタカナ化。**かな以外を含む読み（例：`github`）は捨てて理由を表示する**（anco evaluate の入力はひらがななので一致しえない）。
- `(word, reading)` の重複は最初の 1 件だけ残す。

## 動作確認（配線確認用サンプル）

> **`samples/` は配線確認用であり、ベンチ結果ではない。** 20 件のケースと 2 つの辞書は、担当者が手で書いた
> 架空の 2 プロジェクト（`alpha`：インフラ系、`beta`：経理系。`HoshizoraGateway`、`Kotone経費`、`KotonePay` は架空の造語）。
> 辞書はケースの正解語をそのまま登録しているので、`kotoscope` 条件の値は「辞書が効く配線になっているか」以上の意味を持たない。

実測（2026-12-03、上記のビルド、`--config_n_best 10`、完全一致）：

| 条件 | Top-1 | Top-5 | Top-10 |
|---|---|---|---|
| baseline | 2/20 | 5/20 | 5/20 |
| kotoscope | 20/20 | 20/20 | 20/20 |
| oracle | 19/20 | 19/20 | 19/20 |
| cross-project | 2/20 | 5/20 | 5/20 |

- 例：`くばねてぃす` は辞書なしで `配ねティス`、辞書ありで `Kubernetes`。`てきかくせいきゅうしょ` は辞書なしで `的確請求書`（2 位に `適格請求書`）。
- cross-project は baseline と同じ値（他プロジェクトの用語は読みが重ならないため、当然の結果）。
- oracle の 1 件（b03、`ことねけいひでてきかくせいきゅうしょをはっこうする`、読み 25 文字）は、文全体を 1 語として登録しても候補に出なかった。
  長い読みの動的辞書エントリが候補にならない挙動とみられる（原因は**未確認**）。本番の oracle は、文全体ではなく
  用語単位（正解の用語と確認済みの読み）で作るべき。今のアダプタはケースの `expected` 全体を登録する。
- 4 条件 × 20 件の `run.sh` 全体は約 2.7 秒（ビルド済み）。

## テスト

```bash
cd python
uv run pytest                 # ユニットテスト（anco 不要）。integration/ は収集しない
uv run pytest -m anco         # anco 本体を使う結合テスト（build.sh を先に実行。未ビルドなら使い方エラーで止まる）
```

結合テストは、辞書で 1 位が変わること、項目間で辞書が漏れないこと、同じ入力で出力が同一（決定的）であることを確かめる。

## Zenzai（ニューラル）を有効にする条件（今回は未実施）

可能。ただし未実測。手順（固定コミットの `Package.swift`、`install_cli.sh`、`Docs/zenzai.md`、`SharedConversionOptions.swift` から）：

1. trait 付きでビルド：`swift build -c release -Xcxx -xobjective-c++ --product CliTool --traits Zenzai`（GPU / Metal）
   か `--traits ZenzaiCPU`（CPU のみ。コード上は `cpuOnly=true` でモデルを読むが、実機では未確認）。
   - llama.cpp を含む `ZenzBackend.xcframework` は SwiftPM が binaryTarget として自動で取得する
     （<https://github.com/azooKey/AzooKeyKanaKanjiConverter/releases/download/zenz-backend-v4/ZenzBackend.xcframework.zip>、9,839,785 bytes、
     checksum `cb0b60fa6dd2ea8f8284dee3ece874a518691fe4adcb18af94f488e891a1d26a`）。
   - `install_cli.sh` は framework を `sudo cp` で `/usr/local/lib` に入れるが、SwiftPM は実行ファイルに `@loader_path` の rpath を付けるので、
     `.build/release/CliTool` を直接実行すれば sudo なしで読めるはず（**未確認**。`otool -l .build/release/CliTool | grep -A2 LC_RPATH` で確かめる）。
   - Issue #302（SwiftPM 6.2.0 で複数 trait のパッケージが `no such module 'llama'`）は open。Swift 6.2.1 以上で解消と報告されている。手元の 6.2.0 では trait 付きビルドが通るか**未確認**。
2. モデル（gguf、**CC-BY-SA 4.0**）を取得：
   - <https://huggingface.co/Miwa-Keita/zenz-v3.2-small-gguf>（`ggml-model-Q5_K_M.gguf`、73,871,936 bytes）
   - <https://huggingface.co/Miwa-Keita/zenz-v3.2-xsmall-gguf>（同名、20,970,304 bytes）
   - 固定コミットの `Docs/zenzai.md` がリンクしているのは旧版 zenz-v3-small-gguf。モデルは結果に含めて固定・記録する（ファイルの SHA-256 を `run.json` に残すのが望ましい）。
3. 評価：`anco evaluate items.json --zenz <gguf> --config_zenzai_inference_limit 1 --config_n_best 10 --stable`。
   - `--config_zenzai_inference_limit` の CLI 既定値は `Int.max` なので、**必ず明示する**（文書の推奨は 1、精度重視なら 5 程度）。
   - `left_context` / `right_context` は Zenzai のときだけ使われる（`makeEvaluateRequestOptions` で zenzaiMode にだけ渡る）。Zenzai なしの条件では文脈は効かない。
   - 文書上の要件：M1 以上の macOS で GPU を使う、メモリ約 150 MB。Linux / Windows は CUDA。
4. run.sh への組み込みは、`build.sh --traits` と `run.sh --zenz <gguf>` を足す形が自然（未実装）。条件名は `baseline+zenzai` のように分ける。

## CI（GitHub-hosted macOS runner）での扱い

CI ワークフローは別担当が作る。ここでは要件だけを記録する（runner-images の `images/macos/*-Readme.md` を 2026-12-03 に確認）。

- AKKC は `swift-tools-version: 6.1`、README も「Swift 6.1 以上」。
- `macos-latest` / `macos-26`（arm64）：既定 Xcode 26.6。Swift は 6.3.3 → **切替なしで要件を満たす**。
- `macos-15`（arm64）：既定 Xcode 16.4（Swift 6.1.2）で要件は満たす。Xcode 26.x も同梱されている。
- `macos-14` は 2026-11 に退役済み。
- Swift と Xcode の版の対応は runner の Readme に書かれておらず、第三者の xcodereleases.com のデータによる（一次情報ではない）。
- AKKC 自身の CI は `macos-26` で `swift-actions/setup-swift@v3` により Swift 6.4.1 を入れてビルドしている（trait なし）。
- 手元で確認したのは Swift 6.2.0（macOS 26）だけ。**runner 上での `build.sh` の実行は未確認**。
- 所要時間の目安：手元で clone 込み約 1 分 46 秒。runner でも数分の見込みだが未実測。`.cache/` を `actions/cache` で
  `PINNED_COMMIT` と Swift の版をキーにして保存すれば、2 回目以降のビルドを省ける。

## 既知の制約

- 「辞書なし」は「azooKey の標準辞書のみ」の意味（`withDefaultDictionary()`）。標準辞書を外した比較はできない。
- 動的ユーザー辞書は品詞が固有名詞・スコア -10 固定。KotoScope 側の重み（confidence 等）は anco evaluate では渡せない。
- かな以外の読み（英字読み）のエントリは使えない（入力がひらがなのため）。
- 長い読みを 1 語にしたエントリは候補にならない場合がある（サンプルの b03）。
- 候補は完全一致変換のみ。予測変換・学習は無効。
- SwiftPM の外部依存はコミット固定ではない（上記）。
