# サードパーティのデータとソフトウェア

KotoScope のソースツリーに同梱している第三者のデータと、配布物に組み込むものの一覧です。
ライセンス本文は各行の「表記」にあります。Rust の crate 依存のライセンスは `deny.toml`（cargo-deny）で検査しています。

## 同梱しているデータ

| データ | 置き場所 | 出典 | ライセンス | 表記 |
|---|---|---|---|---|
| CMUdict（英語の発音辞書。絞り込み・整形済み） | `crates/kotoscope-reading/data/cmudict.tsv.gz` | cmusphinx/cmudict `7479086` | BSD-2-Clause 相当 | `crates/kotoscope-reading/NOTICE` |
| よく使う片仮名語の一覧（語だけ。約 5.1 万語） | `crates/kotoscope-pipeline/data/common-katakana.txt.gz` | google/mozc `26a0f5e` の `dictionary_oss` | BSD-3-Clause（Mozc）、IPAdic / ICOT の表記、沖縄辞書（パブリックドメイン） | `crates/kotoscope-pipeline/data/NOTICE` |
| KotoScope-Bench v0 の評価データ | `datasets/kotoscope-bench/v0/` | 固定コミットの公開リポジトリ（MIT / CC BY 4.0 / BSD-3-Clause など） | 出典ごと | `datasets/kotoscope-bench/v0/ATTRIBUTION.md` |
| AJIMEE-Bench（比較用。v0 には混ぜない） | `datasets/external/ajimee-bench/` | azooKey/AJIMEE-Bench `401666c` | CC BY-SA 3.0 | `datasets/external/ajimee-bench/README.md` |

組み込み読み辞書（`crates/kotoscope-reading/data/lexicon.tsv`）と職種辞書（`crates/kotoscope-profiles/data/`）は
KotoScope の貢献者が作成したもので、プロジェクトと同じ MIT OR Apache-2.0 です。

## 配布物に組み込むもの

| 対象 | 内容 | 表記 |
|---|---|---|
| macOS IME（KotoScope.app） | AzooKeyKanaKanjiConverter（MIT）、azooKey 既定辞書（Apache-2.0）ほか | `platforms/macos/THIRD_PARTY_NOTICES.md` |
| Windows IME | `windows` crate ほか Rust の依存 | `deny.toml` の許可リスト |
| 設定アプリ（apps/desktop） | Tauri v2 ほか | `apps/desktop/package-lock.json`、`apps/desktop/src-tauri/Cargo.lock` |

## 取得して使うだけのもの（同梱しない）

- 評価用のコードリポジトリ（`scripts/fetch-bench-sources.sh`、`datasets/cache/code/`）
- 評価ハーネスの AzooKeyKanaKanjiConverter（`benchmarks/azookey/`、`.cache/`）
- Mozc の辞書ファイル（上の一覧を作るときだけ `datasets/cache/mozc-dictionary/` に取得）
