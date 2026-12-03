# kotoscope-indexer

登録済みのデータソース（ローカルディレクトリ / Git リポジトリ）を安全に走査し、`kotoscope_core::Document` の列に変換する crate です。用語抽出は `kotoscope-context` が担当し、この crate は「安全に、上限付きで、正しい `DocKind` とテキストを出す」ことだけを受け持ちます。

## 公開 API

```rust
pub fn scan(spec: &SourceSpec) -> Result<ScanReport>;
pub fn scan_incremental(spec: &SourceSpec, previous: &BTreeMap<String, FileFingerprint>) -> Result<IncrementalScan>;
pub fn detect_kind(rel_path: &Path) -> Option<(DocKind, Option<String>)>;
```

型: `SourceSpec { id, root, policy: ScanPolicy, git: GitOptions }`、`GitOptions { include_history, max_commits, include_working_diff }`、`ScanReport { documents, skipped, stats, fingerprints }`、`SkippedFile { rel_path, reason: SkipReason }`、`ScanStats`、`FileFingerprint { size, modified_unix_ms, sha256 }`、`IncrementalScan { changed, removed, report }`。

エラーとして返すのは、ソース自体の問題（root が無い、root がディレクトリでない、`exclude` パターンが不正）だけです。ファイル単位の問題はすべて `ScanReport::skipped` に理由付きで記録します。

## 走査の規則

| 対象 | 扱い |
|---|---|
| `.gitignore` / `.ignore` / `.kotoscopeignore` / `.git/info/exclude` | `policy.respect_ignore_files` が true のとき尊重する。git リポジトリでなくても効く。グローバル gitignore は読まない |
| `.git`, `node_modules`, `target`, `dist`, `build`, `out`, `.venv`, `venv`, `vendor`, `__pycache__`, `Pods`, `DerivedData`, `.gradle`, `.next`, `coverage`, Unity の `Library` / `Temp` / `Logs` / `obj` など | 既定で降りない（`Ignored`）。名前の完全一致で判定する |
| 隠しファイル・隠しディレクトリ | `policy.include_hidden` に従う（`Ignored`） |
| `is_secret_path` に該当するパス | 開かずに `SecretFile`。隠しファイルの設定や ignore とは無関係に常に除外する |
| シンボリックリンク | 既定では辿らない（`Symlink`）。`follow_symlinks` が true でも、root の外へ解決されるものは `OutsideRoot` |
| `max_file_bytes` を超えるファイル | `TooLarge`（stat の時点と、読み込み中の両方で確認する） |
| `max_files` / `max_total_bytes` | 到達した時点で `LimitReached` を記録して走査を止める |
| `max_depth` | walker の深さ上限（root 直下が深さ 1） |
| NUL を含む内容 | `Binary` |
| UTF-8 でも BOM 付き UTF-16 でもない内容 | 変換せずに `UnsupportedEncoding`（lossy 変換はしない） |
| 対応していない種類（画像、アーカイブ、lock ファイルなど） | `UnsupportedKind` |
| DOCX | `word/document.xml` の `w:t` を連結し、段落ごとに改行。解凍後のサイズが `max_decompressed_bytes` を超えたら `TooLarge`（zip bomb 対策。申告サイズと実際に読んだサイズの両方で確認） |
| PDF | `pdf-extract` で抽出する。panic は `catch_unwind` で捕まえ、`ParseError` として記録する |

文書のテキストに含まれる秘密らしいトークン（`looks_like_secret`）は `[REDACTED]` に置き換えてから返します。`rel_path` は常に `/` 区切りの相対パスで、絶対パスは文書に入りません。

### DocKind の判定（`detect_kind`）

- Manifest: `package.json`→`npm`、`Cargo.toml`→`cargo`、`pyproject.toml`→`pyproject`、`go.mod`→`gomod`、`Packages/manifest.json`→`unity`、`ProjectSettings/ProjectSettings.asset`→`unity-settings`、`requirements.txt`→`pip`、`Gemfile`→`gem`、`composer.json`→`composer`、`pubspec.yaml`→`pub`
- Code: 拡張子から言語名（`rust`, `python`, `typescript`, `javascript`, `go`, `java`, `kotlin`, `swift`, `c`, `cpp`, `csharp`, `ruby`, `php`, `scala`, `lua`, `shell`, `powershell`, `sql`, `dart`, `elixir`, `zig` など）。`Dockerfile` / `Makefile` も Code
- Markdown: `md`, `markdown`, `mdx`, `rst`, `adoc`, `asciidoc` と、拡張子の無い `README`
- Structured: `json`, `jsonc`, `json5`, `yaml`, `yml`, `toml`
- Csv: `csv` / `tsv`（`language` に `"csv"` / `"tsv"` を入れる）
- Text: `txt`、Pdf: `pdf`、Docx: `docx`
- lock ファイル（`Cargo.lock`, `package-lock.json`, `yarn.lock`, `pnpm-lock.yaml` など）と、上記以外の Unity `.asset` は対象外

拡張子は大文字小文字を区別しません。

### 合成文書

- `PathList`（`rel_path = "<paths>"`）: 対象になったファイルとディレクトリの相対パスを 1 行ずつ並べたもの（ディレクトリは末尾 `/`）。秘密ファイル、ignore されたもの、除外ディレクトリ、辿らなかったリンクは含みません。バイナリや非対応の種類でも、名前は含めます。
- `GitCommit`（`rel_path = "git:<12桁の短縮 SHA>"`）: `git log --no-merges -n max_commits -- .` のコミットメッセージ。作者名は入れません。
- `GitDiff`（`rel_path = "git-diff:<path>"`）: `git diff HEAD` の追加行。Code のときは `language` を付けます。秘密ファイルのパスと除外ディレクトリの差分は出しません。
- git が無い、またはリポジトリでない場合は、`rel_path = "<git>"` の `GitUnavailable` として記録し、ファイルの走査はそのまま成功させます。

## git を安全に呼ぶ

走査するリポジトリは信頼できない入力として扱います。`git` CLI を `std::process::Command` で呼び、毎回次を付けます。

- `--no-pager`、`-c core.fsmonitor=false`、`-c core.hooksPath=/dev/null`（Windows は `NUL`）、`-c diff.external=`、`-c core.pager=cat`、`-c log.showSignature=false`、`-c core.quotePath=false` ほか
- 有効な設定に現れるすべての `filter.<driver>` について `clean` / `smudge` / `process` を空にし、`required=false` にする（`.gitattributes` 経由の clean filter で任意のコマンドが動くのを防ぐ）。ドライバの一覧を取れないときは diff を実行しない
- `diff` には `--no-ext-diff --no-textconv`
- 環境変数: `GIT_CONFIG_NOSYSTEM=1`、`GIT_TERMINAL_PROMPT=0`、`GIT_OPTIONAL_LOCKS=0`。継承した `GIT_DIR`、`GIT_EXTERNAL_DIFF`、`GIT_CONFIG_PARAMETERS` などは外す
- 標準出力の読み込み量は `max_total_bytes` で打ち切る

`tests/git.rs` の `repository_config_cannot_execute_commands` は、fsmonitor・pager・external diff・textconv・clean/smudge/process filter・gpg を印を残すスクリプトに向けたリポジトリを作り、走査後に印が 1 つも無いことを確かめます。

## 増分スキャン

`FileFingerprint` は、ファイルなら（サイズ、更新時刻、生バイトの SHA-256）、合成文書なら（テキスト長、0、テキストの SHA-256）です。`scan_incremental` は、サイズと更新時刻が前回と同じファイルを読み直さず、前回の fingerprint を引き継ぎます。それ以外を読み直し、SHA-256 が変わったものだけを `changed` に入れます（`touch` しただけなら変更なし）。前回あって今回無いキー（削除されたもの、上限超過などで今回は除外されたもの）は `removed` に入ります。

## テストとベンチ

```sh
cargo test -p kotoscope-indexer
cargo bench -p kotoscope-indexer --bench scan   # 100 ディレクトリ × 100 ファイルの生成ツリーを走査
```

テスト用のフィクスチャは、すべてテストの中で一時ディレクトリに生成します（リポジトリに置いたフィクスチャファイルはありません）。

- PDF: `lopdf`（MIT、dev-dependency）で Helvetica の 1 ページ PDF をその場で生成する
- DOCX / zip bomb: `zip` crate で `word/document.xml` を持つ zip を生成する。zip bomb は 4〜8 MiB の空白を deflate で圧縮したもの
- Git: 一時ディレクトリで実際に `git init` してコミットを作る。git は必須（無ければテストは失敗する）
- `.env`、秘密鍵、シンボリックリンクでの root 脱出、巨大ファイル、バイナリ、`.gitignore` / `.kotoscopeignore`、非 UTF-8、UTF-16 は `tests/scan.rs` で生成する

## 依存のライセンス

| crate | 用途 | ライセンス（`cargo info` で確認） |
|---|---|---|
| `pdf-extract` 0.12 | PDF テキスト抽出 | MIT |
| `lopdf` 0.42 | `pdf-extract` の下層、テスト用 PDF の生成 | MIT |
| `ignore`, `zip`, `quick-xml`, `sha2`, `serde` | 走査、DOCX、fingerprint | ワークスペース共通の依存 |

PDF の候補は `pdf-extract` と `lopdf` 単体を比べました。`pdf-extract` は ToUnicode CMap やフォントのエンコーディングを解釈するため、日本語 PDF の抽出に向いています。一方で不正な入力で panic することがあるため、`catch_unwind` で囲んでいます。

## 既知の制約

- 秘密トークンの置き換えは `looks_like_secret` に当たるトークン単位です。`password=...` のような「キー名から秘密と分かる値」や PEM ブロックは、この crate の中では置き換えません（`kotoscope-security` の `redact_secrets` に置き換えれば対応できます）。
- `max_depth` より深いファイルや、ignore ファイルで除外されたファイルは walker が返さないため、`skipped` には記録されません。
- 除外ディレクトリは名前の完全一致で判定するため、Unity 以外のプロジェクトにある `Library/` や `Temp/` も除外されます。
- PDF のパースは時間の上限を持ちません（panic は捕まえますが、無限ループは止められません）。
- root の外にある祖先が git リポジトリのときは、その履歴のうち root 配下に関係するコミットだけを読みます（`-- .`）。
