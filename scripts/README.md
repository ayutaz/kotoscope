# scripts/

開発と CI で使うスクリプト。どれもリポジトリのどこから呼んでも動く（内部でルートへ移動する）。
Python の処理は `python/src/kotoscope_tools/` にあり、ここのシェルスクリプトは薄いラッパー。

| スクリプト | 用途 | CI での利用 |
| --- | --- | --- |
| `check.sh` | CI 相当のチェックをローカルで一括実行（fmt, clippy, test, doc, release build と CLI スモーク, Python の ruff/mypy/pytest, 辞書検証, リンク検査, shellcheck） | ― |
| `validate-dictionaries.sh` | `crates/*/data/**/*.tsv` の行形式を検証（列数、読みが ひらがな と ー のみ） | `ci.yml` |
| `check-links.sh` | Markdown の相対リンクとアンカーのリンク切れを検査（オフライン。外部 URL は見ない） | `ci.yml` |
| `bench-local.sh` | 固定ハードウェアでベンチマークを実行し、`benchmarks/results/local/` に保存して前回と比較 | ― |
| `ci-detect.sh` | `fuzz/` や `platforms/*` などの有無を判定し、ジョブの実行可否を出力 | 各ワークフローの `detect` |
| `ci-install-rust.sh` | `rust-toolchain.toml` の版を入れる（rustup が無いランナーでは rustup から） | 各ワークフロー |
| `sign-macos.sh` | Developer ID 証明書で macOS バイナリに署名。証明書が無ければ何もしない | `release.yml` |
| `nightly-oss-eval.sh` | `benchmarks/oss-repos.txt` の公開 OSS を取得し `kotoscope scan --json` で評価 | `nightly.yml` |

## よく使う例

```bash
scripts/check.sh                      # 全部（失敗した時点で止まる）
scripts/check.sh --keep-going         # 全部実行して、最後に失敗の一覧を出す
scripts/check.sh --rust-only --no-release
scripts/check.sh --python-only

# ほかのビルドと並行するときは target を分ける
CARGO_TARGET_DIR=target/local-check scripts/check.sh

scripts/validate-dictionaries.sh crates/kotoscope-dictionary/data/terms.tsv
scripts/check-links.sh docs/
scripts/bench-local.sh --threshold-pct 5
```

## 必要なもの

- Rust（`rust-toolchain.toml` の版。rustup が自動で入れる）
- [uv](https://docs.astral.sh/uv/)（Python ヘルパーの実行）
- 任意：`shellcheck`（無ければ `check.sh` は飛ばす）

## Python ヘルパー（`python -m kotoscope_tools.<name>`）

| モジュール | 用途 |
| --- | --- |
| `validate_dictionaries` | 辞書 TSV の検証 |
| `check_links` | Markdown のリンク検査 |
| `coverage_gate` | crate ごとのカバレッジ目標の検査と、base との比較（`coverage.yml`） |
| `check_version` | タグ・`Cargo.toml`・`CHANGELOG.md` の版の一致を検査（`release.yml`） |
| `bench_compare` | criterion の結果を比べ、大きな劣化だけを報告（`benchmark.yml`, `bench-local.sh`） |

いずれも `--help` で使い方を表示する。ルートから呼ぶときは
`uv run --project python python -m kotoscope_tools.<name> ...`。
