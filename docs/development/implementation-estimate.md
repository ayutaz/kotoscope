# 実装の見積もり

- 最終更新: 2026-12-03
- この文書には、着手前の**事前見積もり**（実績に基づかない）と、実装規模の実測を踏まえた**改訂見積もり（2026-12-03）**の2つがある。どちらも**見積もりであって約束ではない**。内訳の数字は作業の大きさを比べるための目安である。
- 時間は、個人＋AI エージェントの開発で、人が手を動かす・確認する時間（h）。AI エージェントの計算時間は含めない。
- **人の作業時間は、これまで一度も計測していない。** 下の「実装規模の実績」は行数とファイル数であって、時間ではない。行数から時間を推定しない。
- 機能ごとの検証状態は [progress.md](progress.md)、既知の問題は [known-issues.md](known-issues.md)、着手順は [next-actions.md](next-actions.md) を見る。

## 全体

| 範囲 | 事前見積もり | 実績 |
|---|---|---|
| MVP（Phase 1: CLI で走査 → 用語抽出 → 読み → 辞書 → エクスポート） | 30〜60 h | コードはある（`kotoscope init` / `scan` / `dictionary` / `context` / `lookup` / `benchmark run` など。コミット 85d3ac1 ほか）。人の時間は未計測 |
| ネイティブ IME（Phase 4: C ABI、Windows TSF、macOS InputMethodKit、実機検証） | 165〜350 h | コードはある（macOS: 4a15dc5、Windows: 72895d9・2f01264・e4d5eb1、C ABI: 2f01264）。**どちらの OS も実機では未検証**。人の時間は未計測 |

## 実装規模の実績（コミット 6f0e0cc 時点）

### 測り方

- 対象はコミット `6f0e0cc` の追跡ファイル（`git ls-tree -r --name-only 6f0e0cc`）。各ファイルの行数は改行の数（`git show 6f0e0cc:<file> | wc -l` と同じ）。
- 種類の分け方（拡張子による機械的な分類）:
  - コード: `.rs` `.swift` `.ts` `.tsx` `.js` `.py` `.sh` `.ps1` `.toml` `.yml` `.yaml` `.css` `.html` など
  - 文書: `.md`
  - データ・その他: `.jsonl` `.json` `.tsv` `.csv` `.txt` `.plist`、画像など（辞書の元データ、データセット、fixture、設定 JSON を含む）
  - ロックファイル: `Cargo.lock` `package-lock.json` `uv.lock`（生成物）
- コードの行数には、テストのコードとコメント・空行を含む。

### 全体

| 種類 | ファイル数 | 行数 |
|---|---|---|
| コード | 465 | 77,220 |
| 文書（`.md`） | 66 | 9,433 |
| データ・その他 | 109 | 20,539 |
| ロックファイル（生成物） | 6 | 9,865 |

- コミット数: 36（初回コミット 0291267 から 6f0e0cc まで）。コミットの日時は 2026-12-03 17:55〜19:07（+0900）。コミットの日時は作業時間を表さない（まとめてコミットしているため）。
- 言語別（コードのうち主なもの）: Rust 55,704 行、Python 8,308 行、Swift 3,866 行、TypeScript 3,289 行。
- テストの数（ソース上の出現数）: Rust の `#[test]` 1,000、Swift の `@Test` / `func test` 114、Python の `def test_` 235、TypeScript の `it(` / `test(` 40。Rust の `proptest!` を使うファイルが 14、fuzz ターゲットが 5。いずれも「書かれている数」で、実行して通った数ではない（実行結果は [progress.md](progress.md)）。

### 領域別（コード / データ・その他。文書とロックファイルは除く）

| 領域 | コード（ファイル / 行） | データ・その他（ファイル / 行） |
|---|---|---|
| crates/kotoscope-core | 8 / 1,296 | — |
| crates/kotoscope-security | 12 / 2,082 | 1 / 13 |
| crates/kotoscope-indexer | 14 / 3,094 | 8 / 0（空の fixture） |
| crates/kotoscope-context | 24 / 6,047 | 5 / 2,075 |
| crates/kotoscope-reading | 20 / 4,131 | 4 / 6,282 |
| crates/kotoscope-dictionary | 27 / 4,334 | 1 / 9 |
| crates/kotoscope-ranking | 14 / 1,780 | 1 / 9 |
| crates/kotoscope-profiles | 6 / 1,177 | 3 / 2,122 |
| crates/kotoscope-export | 18 / 5,036 | 10 / 524 |
| crates/kotoscope-pipeline | 4 / 710 | 2 / 922 |
| crates/kotoscope-bench | 14 / 4,801 | — |
| crates/kotoscope-cli | 19 / 3,505 | — |
| crates/kotoscope-ime | 12 / 3,403 | 2 / 17 |
| crates/kotoscope-engine | 11 / 2,788 | — |
| crates/kotoscope-protocol | 2 / 575 | — |
| crates/kotoscope-ffi | 3 / 572 | — |
| platforms/macos | 36 / 4,052 | 3 / 186 |
| platforms/windows | 44 / 9,112 | 1 / 1 |
| apps/desktop | 63 / 5,778 | 40 / 750 |
| integrations | 18 / 2,047 | 9 / 412 |
| python | 63 / 8,284 | 1 / 0 |
| datasets | 0 / 0 | 9 / 6,921 |
| benchmarks | 2 / 160 | 5 / 40 |
| fuzz | 6 / 118 | 1 / 5 |
| scripts | 10 / 536 | — |
| .github | 12 / 1,676 | — |
| docs | 0 / 0 | — （文書 29 ファイル / 5,401 行） |

- `datasets` は KotoScope-Bench v0 と外部ベンチ（AJIMEE-Bench）の JSONL・manifest で、コードではない。
- `crates/kotoscope-reading` と `crates/kotoscope-profiles` の「データ・その他」は、読みの辞書・職種辞書などの元データである。
- 6f0e0cc の後に、ベンチ結果の文書（[results-v0.1.0.md](../benchmarks/results-v0.1.0.md)）のコミット 3a69f43 がある。上の表には含まない。

## MVP の内訳（事前見積もり）

| 作業 | 下限 h | 上限 h |
|---|---|---|
| 開発基盤（check.sh、GitHub Actions） | 2 | 4 |
| security の追加（redact、root 外防止） | 2 | 4 |
| indexer（走査、ignore、Git、DOCX/PDF、増分） | 6 | 12 |
| context（用語抽出・スコアリング） | 5 | 10 |
| reading（読み生成） | 5 | 10 |
| dictionary（SQLite WAL、差分更新、JSONL） | 4 | 8 |
| export（各 IME 形式） | 3 | 6 |
| cli（サブコマンド、`--json`、終了コード、E2E） | 3 | 6 |
| **合計** | **30** | **60** |

## ネイティブ IME の内訳（事前見積もり）

| 作業 | 下限 h | 上限 h |
|---|---|---|
| かな漢字エンジンの選定・組み込み | 25 | 60 |
| ranking（不変インデックス、p95 測定） | 10 | 20 |
| FFI（C ABI、安全性テスト） | 15 | 30 |
| Windows TSF | 50 | 110 |
| macOS InputMethodKit | 40 | 90 |
| 機密入力欄の検出と安全側の動作 | 10 | 15 |
| 実機検証（両 OS、主要アプリ） | 15 | 25 |
| **合計** | **165** | **350** |

上限と下限の差が大きいのは、エンジン未選定と、TSF・InputMethodKit の実機での不具合の量が読めないためである。

事前見積もりの各項目は、コードとしては揃ったものが多い。ただし人の時間を測っていないため、更新ルール 3 の「比」（実績 ÷ 見積もりの中央値）は計算できない。

## 改訂見積もり（2026-12-03）

**これは見積もりである。** 実績（上の実装規模）と、コードはあるが未検証の状態（[progress.md](progress.md)）を踏まえて、残作業だけを見積もった。コードが既にある部分は「作り直し」ではなく「検証と修正」の工数として扱う。実機や CI で初めて動かす部分は、見つかる不具合の量が読めないため幅が大きい。

| 作業 | 下限 h | 上限 h | 前提・幅の理由 |
|---|---|---|---|
| CI の初回失敗の修正 | 2 | 8 | ワークフローは c3de67a・b50deba で追加済み。初回実行（6f0e0cc）の失敗原因はログで特定済み：`cargo doc` の private リンク、`lexicon.tsv` の形式指定行、Windows でのパス比較のテスト 2 件、TIP の登録解除後に CLSID キーが残る件。この5件には、修正のコミット（2e070b0、8f1aaba）が入った（[next-actions.md](next-actions.md) の優先 1）。Security ワークフローの失敗（cargo-deny・cargo-audit・TruffleHog）の原因は未確認で、ここが増える可能性 |
| macOS IME の実機検証と修正 | 15 | 40 | 4a15dc5 は Implemented で、入力ソースへの登録が未確認。入力ソース登録、主要アプリでの変換・確定、パスワード欄（Secure Input）で文脈取得・学習をしないことの確認と、見つかった不具合の修正 |
| Windows TSF の実機 / CI 検証と修正 | 25 | 70 | TIP・名前付きパイプ・サーバは Implemented で、実機では未実行。TSF はアプリごとの差が大きく、不具合の量が読めない |
| Windows の汎用かな漢字エンジンの選定・組み込み | 35 | 110 | [ADR-0007](../adr/0007-kana-kanji-engine-selection.md) で Windows は Proposed。候補は karukan-engine（Rust、MIT OR Apache-2.0。モデル重みのライセンス未確認）、Mozc（BSD-3、Bazel ビルド、別プロセス連携）、AzooKeyKanaKanjiConverter の Windows 移植（第三者版は alpha）。選定 5〜10 h、組み込み 30〜100 h。どちらを選ぶかで大きく変わる |
| engineer 項目の悪化への対策（外来語の英字表記） | 6 | 20 | [results-v0.1.0.md §4.1](../benchmarks/results-v0.1.0.md) で engineer の Top-1 が 0.791 → 0.696（test）。対策の調整は dev split だけで行い、test は最後に1回だけ測る |
| 別プロジェクトの辞書による悪化に対する、プロジェクト自動切替の評価 | 6 | 16 | 同 §4.1 で別プロジェクトの辞書は Top-1 −0.015 [−0.027, −0.003]。`context hint`・エディタ連携による切替を評価条件として加える |
| gold の人手確認（100〜200 件） | 5 | 15 | 1 件 2〜4 分として 100〜200 件で約 3〜13 h ＋ 手順と記録の整備 |
| 業務文書（非エンジニア）の評価データ | 15 | 40 | 現在の marketing / bizdev は合成テンプレートの文（同 §4.1）。ライセンス上使える実文の収集と、正解付け |
| CLI と engine の共通化 | 8 | 20 | [kotoscope-engine の README](../../crates/kotoscope-engine/README.md)「共通化の提案」の3点：データディレクトリの解決・`config.toml`/`state.json` の読み込み・`canonical_dir` を小さな crate に移す、`Store` に学習記録の一括取得を足して engine の直接の SQL をやめる、`Composer` に `select_candidate` を足す |
| 配布物（署名・公証・インストーラ） | 20 | 50 | macOS の署名と公証、Windows のコード署名とインストーラ、更新・アンインストール手順。証明書の取得（費用が発生）は利用者の承認が要る |
| **合計** | **137** | **389** | |

- リリース（タグ付け・公開）は利用者の承認が要るため、上の表に工数として入れていない。
- 事前見積もりのネイティブ IME（165〜350 h）と比べて残りの幅が大きいのは、Windows のエンジン組み込みが未着手で、両 OS の実機検証もまだ始まっていないためである。

## 実績の記録と更新ルール

1. 作業の区切り（PR のマージ、または progress.md の状態を上げたとき）に、下の実績表へ1行追加する。
2. 実績は、その作業に使った人の時間をおおよそで書く（15 分単位で丸める）。測っていない場合は「未計測」と書き、推測で埋めない。
3. 内訳の1項目が終わったら、事前見積もりとの差（実績 ÷ 見積もりの中央値）を書く。差が 1.5 倍を超えた、または 0.5 倍を下回ったら、理由を一言書く。
4. 残りの見積もりを直すときは、事前見積もりの表を書き換えず、「改訂見積もり」として日付つきで別の表を追加する。最初の見積もりは比較のために残す。
5. Phase が終わったら、全体の表の「実績」列を更新する。

### 実績表

| 日付 | 作業 | 実績 h | 見積もり中央値 h | 比 | 注記 |
|---|---|---|---|---|---|
| 2026-12-03 | Phase 0: ワークスペース・core・security の骨組み、文書 | 未計測 | — | — | 見積もりの対象外（Phase 0） |
| 2026-12-03 | MVP（Phase 1）とネイティブ IME（Phase 4）のコード、KotoScope-Bench、設定 GUI、連携（0291267〜6f0e0cc の 36 コミット） | 未計測 | MVP 45 / ネイティブ IME 257.5 | — | 時間を測っていないため比は出せない。規模は上の「実装規模の実績」。ネイティブ IME は実機未検証のため、項目としては未完了 |
