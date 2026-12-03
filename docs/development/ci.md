# CI（GitHub Actions）

KotoScope の CI の構成、各ワークフローの役割、運用ルール、そして GitHub-hosted runner では検証できないことをまとめる。
ローカルで CI 相当を回すには `scripts/check.sh` を使う（[scripts/README.md](../../scripts/README.md)）。

## ワークフロー一覧

| ファイル | きっかけ | 役割 |
| --- | --- | --- |
| [`ci.yml`](../../.github/workflows/ci.yml) | push(main), PR, 手動 | 基本の品質ゲート。必須チェックは `CI OK` の1つ |
| [`coverage.yml`](../../.github/workflows/coverage.yml) | push(main), PR, 手動 | Rust と Python のカバレッジ、crate ごとの目標検査、base との比較 |
| [`benchmark.yml`](../../.github/workflows/benchmark.yml) | 週1, 手動, PR（`benchmark` ラベル時のみ） | criterion と CLI ベンチマーク。+30% 超の劣化だけ検出 |
| [`security.yml`](../../.github/workflows/security.yml) | push(main), PR, 毎日, 手動 | 依存の脆弱性、ライセンス、CodeQL、秘密情報、SBOM、ワークフロー解析、短時間 fuzz |
| [`scorecard.yml`](../../.github/workflows/scorecard.yml) | push(main), 週1, ブランチ保護の変更 | OpenSSF Scorecard（制約のため独立したファイル） |
| [`nightly.yml`](../../.github/workflows/nightly.yml) | 毎日, 手動 | 長時間 fuzz、大規模テスト、公開 OSS の評価、依存の最新版互換、ASan |
| [`release.yml`](../../.github/workflows/release.yml) | タグ `v*`, 手動 | CLI の6ターゲットのビルド、SHA256SUMS、SBOM、来歴証明、draft Release |

### ci.yml

- `detect`：`scripts/ci-detect.sh` で `fuzz/`・`platforms/*`・`integrations/*`・`apps/desktop` の有無を判定する。
  `hashFiles()` はジョブ単位の `if:` で使えないため、この出力でジョブを飛ばす。
- `rust-lint`（Ubuntu）：`cargo fmt --check`、`cargo clippy -D warnings`、`cargo doc`（`-D warnings`）。
- `rust`（マトリクス）：`ubuntu-latest`、`ubuntu-24.04-arm`、`windows-latest`、`macos-latest`（Apple Silicon）、`windows-11-arm`。
  - 各 OS で clippy、`cargo test --workspace --all-targets`、doc テスト、`cargo build --release -p kotoscope-cli`、CLI のスモークテスト（`--version`, `--help`）。
  - `windows-11-arm` は最も新しいイメージなので、当面は `continue-on-error`（失敗しても全体は落ちない）。安定を確認したら外す。
- `python`：`uv sync --locked`、ruff check、ruff format --check、mypy（strict）、pytest。
- `data-and-docs`：辞書 TSV の検証、Markdown のリンク検査（オフライン）、`scripts/*.sh` の shellcheck。
- ガード付き（対象が入るまで skip）：`macos-ime`（`swift build`/`swift test`）、`windows-ime`（`platforms/windows` の clippy/test/release build）、
  `vscode`（`npm ci`/`npm run compile`/`xvfb-run npm test`）、`shell-integration`（shellcheck と `tests/run.sh`）、
  `desktop`（技術未定のため警告だけの枠）、`installers`（未署名インストーラーのビルド検証）。
- `CI OK`：上記すべての結果をまとめる。ブランチ保護の必須チェックにはこれだけを登録する（skip は成功扱い、失敗とキャンセルは失敗）。

### coverage.yml

- Rust：`cargo llvm-cov` で `coverage/lcov.info` と要約、Python：pytest-cov で `coverage/python.json`・`python.xml`。
- `kotoscope_tools.coverage_gate` が crate ごとの目標を検査し、未達を一覧にして job summary に出す。

  | 対象 | 目標（行） |
  | --- | --- |
  | kotoscope-core | 90% |
  | kotoscope-dictionary | 95% |
  | kotoscope-reading | 90% |
  | kotoscope-security | 95% |
  | その他の crate | 80% |
  | Python（kotoscope_tools） | 80% |

- 判定の強さはリポジトリ変数 `KOTOSCOPE_COVERAGE_MODE` で切り替える。未設定なら `warn`（未達でも落とさない）。`fail` にすると未達で落ちる。
- PR では、main の push 時に保存したカバレッジ（キャッシュ `coverage-baseline-<sha>`）と比べ、低下した crate を summary に出す（低下は警告のみ）。
- レポート一式は Artifact `coverage` に30日保存。

### benchmark.yml

- `cargo bench --workspace` の criterion 結果と、`kotoscope benchmark run --json`（サブコマンドが無い間は skip）を Artifact に保存（90日）。
- main での実行（週1・手動）の結果をキャッシュに保存し、次の実行で `kotoscope_tools.bench_compare` が比べる。
  GitHub-hosted runner はばらつきが大きいので、+30% を超える劣化だけを報告する（失敗にはしない）。
- 正確な数値は固定ハードウェアで `scripts/bench-local.sh` を使う。

### security.yml

| ジョブ | 内容 |
| --- | --- |
| `cargo-audit` | RustSec の脆弱性（`cargo-audit` を install-action で導入） |
| `cargo-deny` | [`deny.toml`](../../deny.toml)：ライセンス許可リスト、crates.io 以外の取得元を拒否、yanked を拒否、重複版は警告。MPL-2.0 の crate は警告を出す |
| `pip-audit` | `uv export` したハッシュ付き requirements を `uvx pip-audit` で検査 |
| `codeql` | actions・rust・python（ある時）・javascript-typescript（`integrations/vscode` がある時）。build-mode は none |
| `codeql-swift` | `platforms/macos` がある時だけ macOS runner で `swift build` して解析 |
| `secrets` | TruffleHog OSS（AGPL-3.0）。gitleaks-action は組織リポジトリでライセンスキーが要るため採用しない。検証済み・不明の結果で失敗 |
| `sbom` | `cargo cyclonedx` で crate ごとの CycloneDX JSON を Artifact に |
| `zizmor` | ワークフローの静的解析（オフライン監査のみ。トークン不要） |
| `fuzz-smoke` | `fuzz/` がある時だけ、nightly で各ターゲットを60秒 |

### nightly.yml

- `fuzz`：各ターゲットを既定900秒（手動実行の入力で変更可）。クラッシュとコーパスを Artifact に。
- `large-tests`：`KOTOSCOPE_LARGE_TESTS=1` を付けて release ビルドでテスト。大規模テストはこの環境変数を見て有効にする（`#[ignore]` は使わない）。
- `oss-eval`：`benchmarks/oss-repos.txt`（1行に `URL [REF]`）がある時、各リポジトリを浅く clone して `kotoscope scan --json`。サブコマンドが無い間は skip。
- `latest-deps`：`cargo update` と `uv lock --upgrade` をしてテスト。lock は commit しない（互換性の早期警告だけ）。
- `sanitizers`：nightly Rust の AddressSanitizer（LeakSanitizer 込み）で `--lib --tests --bins` を実行。

### release.yml

1. `verify`：`kotoscope_tools.check_version` で、タグ・ルート `Cargo.toml` の `workspace.package.version`・各 crate・`CHANGELOG.md` の見出し（`## [X.Y.Z]`）の一致を検査。
2. `build`：CLI を6ターゲットでビルド。
   `x86_64`/`aarch64` × Linux（`ubuntu-latest`/`ubuntu-24.04-arm`）、macOS（`macos-latest` で両方。x86_64 はクロスコンパイルでスモークテストなし）、Windows（`windows-latest`/`windows-11-arm`）。
   署名用シークレットがあれば署名し、無ければ未署名の開発用成果物として Artifact 名に `-unsigned` を付ける。
3. `sbom`：`kotoscope-cli` の CycloneDX SBOM。
4. `checksums`：全成果物の `SHA256SUMS` を作り、タグの時は `actions/attest-build-provenance` で来歴証明を付ける。
5. `github-release`：**手動実行でタグを選び、`dry_run` を外した時だけ** draft Release を作る。タグの push だけでは Release は作らない。

リリースの手順：

1. `CHANGELOG.md` に `## [X.Y.Z] - YYYY-MM-DD` を書き、`Cargo.toml` の版を上げて main にマージする。
2. `git tag vX.Y.Z && git push origin vX.Y.Z`。ビルドと検証が走る。
3. Actions の Release ワークフローを「Use workflow from: vX.Y.Z」、`dry_run` を外して実行する。
4. draft Release の内容と添付物を確認し、公開する。利用者は `gh attestation verify <file> --repo kotoscope/kotoscope` で来歴を確認できる。

署名のシークレットは Environment `release-signing` に置く（リポジトリ全体のシークレットにしない）。

| シークレット | 用途 |
| --- | --- |
| `MACOS_CERTIFICATE_P12_BASE64`, `MACOS_CERTIFICATE_PASSWORD`, `MACOS_SIGNING_IDENTITY` | Developer ID Application 署名 |
| `MACOS_INSTALLER_IDENTITY`, `APPLE_NOTARY_KEY_ID`, `APPLE_NOTARY_ISSUER_ID`, `APPLE_NOTARY_KEY_P8_BASE64` | IME パッケージの署名と公証（`platforms/macos/scripts/package.sh` が使う） |
| `WINDOWS_CERTIFICATE_PFX_BASE64`, `WINDOWS_CERTIFICATE_PASSWORD` | Authenticode 署名 |

### プラットフォーム用パッケージの約束事

`platforms/*` が入ったら、次のスクリプトを置くと CI と Release のジョブが自動で有効になる。

- `platforms/macos/Package.swift`：`ci.yml` の `macos-ime` と CodeQL（swift）。
- `platforms/macos/scripts/package.sh --output DIR [--unsigned]`：IME の `.pkg` を作る。署名用の環境変数（上表）が無ければ未署名で作る。
- `platforms/windows/Cargo.toml`：`ci.yml` の `windows-ime`。
- `platforms/windows/scripts/package.ps1 -Output DIR [-Unsigned]`：IME のインストーラー（MSI など）を作る。

## 運用ルール

- 権限：ワークフロー先頭は `permissions: {}`。ジョブごとに必要な分だけ付け、書き込み権限には理由をコメントで書く。
- 第三者の Action はコミット SHA で固定し、`# vX.Y.Z` を付ける。更新は Dependabot（github-actions）に任せる。SHA は `gh api repos/OWNER/REPO/commits/vX.Y.Z --jq .sha` で実在を確認してから書く。
- `actions/checkout` は必ず `persist-credentials: false`。
- `pull_request_target` は使わない。PR から動くジョブにシークレットを渡さない。外部 API の認証情報が無くても基本 CI は成功する。
- すべてのジョブに `timeout-minutes` を付ける。`concurrency` で同じ PR の古い実行を取り消す。
- キャッシュは `Swatinem/rust-cache`（保存は main のみ）と `astral-sh/setup-uv`。リリースのビルドではキャッシュを使わない（キャッシュ汚染の対策）。
- ワークフローを変えたら、ローカルで次を通す。

  ```bash
  actionlint
  uvx zizmor .github/workflows
  ```

## GitHub-hosted runner で検証できないこと

CI が緑でも、次は保証されない。PR テンプレートの「Real-device Verified」は、実機で確かめた時だけ付ける。

- **IME の実操作**：macOS の InputMethodKit や Windows の TSF に IME を登録し、実際のアプリで変換する操作。ランナーには対話セッションも入力ソースの登録権限もない。
- **候補ウィンドウの表示**：実機での候補ウィンドウの位置・描画・フォーカス、高 DPI や複数ディスプレイでの見え方。
- **署名と公証**：本物の証明書での署名、Apple の公証（notarization）とステープル、Windows SmartScreen の評価。CI は証明書が無い限り未署名で作り、証明書があっても公証の結果は Apple 側に依存する。
- **インストーラーの実インストール**：`.pkg`/MSI を実機に入れ、IME として有効化・更新・削除する流れ。
- **OS の版とキーボード配列の違い**：JIS/US 配列、かな入力、他の IME との共存。
- **性能の絶対値**：共有ランナーはばらつくため、ベンチマークは大きな劣化の検出だけに使う。正確な値は `scripts/bench-local.sh` を固定ハードウェアで。
- **Apple Silicon 以外の macOS**：`macos-latest` は arm64。x86_64 の macOS 版はクロスコンパイルのみで、実行はしていない。

## 初回に GitHub 上で行う設定

- ブランチ保護：main の必須チェックに `CI OK` を登録する。
- Code scanning（CodeQL, Scorecard, SARIF）と Dependabot security updates を有効にする（公開リポジトリは無料）。
- Environment `release-signing` を作り、署名シークレットを置く。必要なら承認者を設定する。
- 必要に応じてリポジトリ変数 `KOTOSCOPE_COVERAGE_MODE=fail` を設定する。
- ラベル `benchmark` を作る（PR でベンチマークを回す時に付ける）。
