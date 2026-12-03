# 既知の問題と制約

- 最終更新: 2026-12-03
- 事実だけを書く。確かめていないことは「未確認」と書く。
- 解消したら行を消さず、「解消済み」の表へ移して日付と根拠（コミット・PR・CI の実行）を書く。
- Blocked の項目は、阻害要因と解除条件を必ず書く。
- 機能ごとの検証状態は [progress.md](progress.md)、評価の数値は [results-v0.1.0.md](../benchmarks/results-v0.1.0.md)。

## 未解消

### A. 変換と評価の結果

| # | 区分 | 内容 | 影響 | 回避策 | 解除・解消の条件 |
|---|---|---|---|---|---|
| A1 | 機能（Windows） | Windows では一般文の漢字変換ができない。`kotoscope-server` の変換は `kotoscope-ime::DictionaryEngine` で、KotoScope 辞書の語・ひらがな・カタカナ・英数だけを出す（「きょうはいいてんき」は漢字にならない）。汎用かな漢字エンジンは [ADR-0007](../adr/0007-kana-kanji-engine-selection.md) の Windows 部分が Proposed のまま。`Status` 応答は `general_conversion: false` を返す | Windows 版は日常の文章入力に使えない | Windows では既存の IME を使い、`kotoscope dictionary export` で KotoScope の辞書を Microsoft IME / Google 日本語入力の形式に書き出して取り込む（取り込みは実機で未確認。A9） | ADR-0007 の Windows 部分を Accepted にし、選んだエンジンを `ConversionEngine` として実装して差し替える |
| A2 | 評価 | 文単位の評価で、**engineer の項目だけ悪化する**（test の Top-1 0.791 → 0.696、−9.5 ポイント。[results §4.1](../benchmarks/results-v0.1.0.md#41-プロジェクトの文project_terms--engineer--ja_en_mixed--code_mixed--marketing--bizdev)）。外来語の英字表記が片仮名より優先される（例：「レンダリング」が「Rendering」になる） | 技術文書の片仮名語を打つと、英字の候補が先に出ることがある | `kotoscope dictionary disable` で該当の語を隠す（再生成しても隠したまま） | dev split で原因の語を減らす規則を入れ、engineer の Top-1 が baseline 以上になること。test は [protocol.md](../benchmarks/protocol.md) に従い、公開する結果のときだけ評価する |
| A3 | 評価・設計 | **別プロジェクトの辞書を有効にすると悪化する**（test の Top-1 0.489 → 0.474、−0.015 [−0.027, −0.003]、McNemar p = 0.017。[results §4.1](../benchmarks/results-v0.1.0.md#41-プロジェクトの文project_terms--engineer--ja_en_mixed--code_mixed--marketing--bizdev)）。同じプロジェクトの辞書では +0.040 改善する | いま作業しているプロジェクトと違う辞書が有効なままだと、変換が悪くなる。プロジェクトの自動切替が効くかどうかが品質を左右する | エディタ・シェル・AI エージェント CLI の連携（`kotoscope context hint`）を入れる。手動では `kotoscope context activate` / `deactivate` | 自動切替（連携 → `context hint` → engine の `SetContext`）を実機で通しで確かめ、progress.md に記録する。切替の誤り（別プロジェクトの層が有効なまま）を検出する手段を用意する |
| A4 | 評価 | gold の読み・用語は LLM の注釈（silver）や規則による抽出を含み、**人による抜き取り確認をしていない**（[datasets/README.md](../../datasets/README.md)） | 評価の数値に gold の誤りが混ざりうる。読み生成の Top-1 などは過小・過大の両方がありうる | 数値は「人手確認なし」の条件付きで引用する | 調査文書 §5.3 の勧める 100〜200 件の抜き取り確認を行い、誤りの率を記録する |
| A5 | 評価 | 文単位の評価に使った azooKey の `anco` は、動的ユーザー辞書の**全語を同じスコア（固有名詞、−10）**で登録する。KotoScope の重み（confidence、層の優先度、学習）は反映されない（[benchmarks/azookey/README.md](../../benchmarks/azookey/README.md)） | 文単位の数値は「KotoScope の語が辞書にあるか」の効果で、順位付けの効果を含まない。実際の IME での効果とは違いうる | なし | KotoScope の重みを渡せる評価経路（macOS IME の候補統合を通した評価など）で測り直す |
| A6 | 評価 | 文単位の評価は anco だけ。Mozc、Microsoft IME、ATOK、macOS 標準 IME へ書き出した辞書での効果は測っていない。marketing / bizdev は合成テンプレートの文。素材は Web フロントエンド・インフラ系の OSS 文書に偏る | 業務文書や他の IME での効果は不明 | なし | 各 IME での評価手順を作って測る。実文の業務文書の評価データを作る |
| A7 | 評価 | 正解の表記は原文の 1 つだけで、表記ゆれ（「サーバ」と「サーバー」など）は不正解になる | Top-1 が低めに出る | なし | 許容する表記を `expected` に列挙する |
| A8 | 評価 | 文単位の評価スクリプト（`benchmarks/azookey/run-kotoscope-bench.sh`）に自動テストが無く、CI の Benchmark ワークフローは main でまだ一度も実行されていない | 評価の再現性は手順書に頼る | [results の「再現」](../benchmarks/results-v0.1.0.md#再現)の手順で手動実行 | スクリプトのテストを足すか、Benchmark ワークフローで dev split を定期実行する |
| A9 | 検証 | `kotoscope-export` の各形式（Mozc / Google 日本語入力、Microsoft IME、macOS、ATOK）は、取り込み側と同等の検証をテストで確かめただけで、**実際の IME に取り込んだことは無い** | 実際の IME が受け付けない書き出しがありうる | `kotoscope dictionary validate` で書き出したファイルを検証する | 各 IME の実機で取り込み、progress.md に記録する |

### B. 実機での検証

| # | 区分 | 内容 | 影響 | 回避策 | 解除・解消の条件 |
|---|---|---|---|---|---|
| B1 | 検証（Windows） | **Windows の実機で一度も動かしていない。** TSF のキー処理、変換中文字列、候補ウィンドウ、InputScope、AppContainer・低整合性のプロセスからのパイプ接続は未確認。CI の Windows IME ジョブ（`6f0e0cc`、[ジョブ](https://github.com/ayutaz/kotoscope/actions/runs/47085493900/job/144180386644)）では clippy・テスト（パイプの往復を含む）・release ビルド・DLL の export・`regsvr32` の登録までは通ったが、登録解除の確認で失敗した（B5） | Windows 版が実アプリで入力できるかは分からない | なし | [platforms/windows/README.md](../../platforms/windows/README.md) の「実機テストのチェックリスト」を Windows 11 の実機で実施し、OS の版・アプリ・結果を progress.md に記録する |
| B2 | 検証（macOS） | **macOS の IME を入力ソースとして登録して入力したことが無い。** 確かめたのは `swift test`（Rust エンジンのリンクあり）と、`build-app.sh` の `--self-test`（IMKServer を起動せず、同梱辞書で「kanji」を変換する）まで | IMK の入力処理（`InputController`、候補パネル、secure input の検出）が実アプリで動くかは分からない | なし | `~/Library/Input Methods` に入れて入力ソースに追加し、実アプリ（テキストエディット、ブラウザ、ターミナルなど）で入力した記録を progress.md に書く |
| B3 | 検証（Windows） | PowerShell のスクリプト `build.ps1`・`install.ps1`・`uninstall.ps1` を**一度も実行していない**（開発機に `pwsh` が無い。構文検査もしていない）。CI で実行しているのは `ci-check.ps1` だけ。シェル連携の `kotoscope.ps1` もローカルでは未実行（CI の Shell integration (ubuntu) では `pwsh` で実行され成功） | インストール手順が動くかは分からない | なし | Windows の実機か CI でスクリプトを実行する（少なくとも `build.ps1` を CI に入れる） |
| B4 | 検証（設定アプリ） | 設定アプリ（`apps/desktop`）は、**実 CLI を使った画面操作の確認をしていない**。CLI との結合は、実 CLI の出力を記録した fixture を返す偽の実行器でのテストだけ。Windows でのビルドと実行も未確認 | CLI の出力の形が変わると、画面が壊れても自動テストで気づけないことがある | なし | [apps/desktop/README.md](../../apps/desktop/README.md) の「実 CLI での確認手順」を macOS と Windows で実施して記録する |

### C. CI

| # | 区分 | 内容 | 影響 | 回避策 | 解除・解消の条件 |
|---|---|---|---|---|---|
| C1 | CI | main の CI ワークフローは、まだ一度も全体で成功していない。`6f0e0cc` の [CI の実行](https://github.com/ayutaz/kotoscope/actions/runs/47085493900)では、Rust (windows-latest / windows-11-arm)、Rust lint（`cargo doc`）、Dictionaries, docs, scripts、Windows IME、Desktop (windows-latest) が失敗した。原因と修正は [progress.md の「CI の状況」](progress.md#ci-の状況2026-12-03)。修正のコミット `2e070b0`・`8f1aaba` の CI の結果はまだ無い | Windows の Rust crate・Windows IME・設定アプリの Windows 版は CI Verified にできない | なし | 修正後の実行で各ジョブが成功し、progress.md に URL を記録する |
| C2 | セキュリティ | Security の [cargo audit](https://github.com/ayutaz/kotoscope/actions/runs/47085494109/job/144180315718) が 9 件の脆弱性（`zip` 6、`quick-xml` 2、`libsqlite3-sys` 1）を報告し、[cargo deny](https://github.com/ayutaz/kotoscope/actions/runs/47085494109/job/144180315523) も RustSec の勧告で失敗。`ttf-parser` は保守されていない警告。dependabot の更新 PR が出ている（未マージ） | 依存に既知の脆弱性がある。どの経路で実際に影響するかは未調査 | なし | 依存を修正版へ上げる（`libsqlite3-sys` は 0.39.0 以上が必要）か、影響しないことを確かめて `deny.toml` に理由つきで記録する |
| C3 | セキュリティ | Security の [TruffleHog](https://github.com/ayutaz/kotoscope/actions/runs/47085494109/job/144180315831) が、未検証の URI 2 件で失敗（検証済みの秘密は 0 件） | 秘密の検査ジョブが常に失敗し、本物の検出を見落としやすい | なし | 2 件の中身を確かめ、誤検出なら除外の設定、本物なら履歴からの除去と失効 |
| C4 | テスト | kotoscope-cli の行カバレッジが 64.43%（目標 80%）。Coverage ジョブは成功扱いで、目標未達でも失敗しない（[Coverage の実行](https://github.com/ayutaz/kotoscope/actions/runs/47085494144)） | CLI の分岐のテスト漏れがありうる | なし | CLI のテストを足して 80% 以上にする。Swift・TypeScript・Windows ワークスペースのカバレッジも計測する |

### D. 設計・実装の制約

| # | 区分 | 内容 | 影響 | 回避策 | 解除・解消の条件 |
|---|---|---|---|---|---|
| D1 | 設計 | CLI（`crates/kotoscope-cli`）と engine に、データディレクトリの処理が重複している（`DataPaths::resolve`、`config.toml` と `state.json` の読み込み、`canonical_dir` の `\\?\` の除去）。形式の正本は CLI 側（[engine の README「共通化の提案」](../../crates/kotoscope-engine/README.md#共通化の提案)） | 形式を変えるとき片方だけ直すと、CLI と IME で設定の解釈が食い違う。`6f0e0cc` の Windows の CI 失敗も、engine 側の写し（`canonical_hint_dir`）のテストだった | 変更時に両方を直し、両方のテストを走らせる | 小さな crate（例 `kotoscope-datadir`）に移し、CLI と engine の両方から使う |
| D2 | 設計 | engine の学習記録の読み取り（`crates/kotoscope-engine/src/history.rs`）が、`kotoscope-dictionary` の公開 API を経由せず、`selections` 表を読み取り専用の別接続で直接 SQL で読む | dictionary のスキーマを変えると engine が壊れうる | なし | `Store` に「スコープ（または全スコープ）の学習記録を一括で返す」メソッドを足し、直接の SQL をやめる |
| D3 | 設計 | engine の `SelectCandidate` は、`kotoscope-ime::Composer` に候補を直接選ぶ API が無いため、Down キーを必要な回数送って実現している（`crates/kotoscope-engine/src/session.rs`） | 候補の番号に比例した処理になる。候補窓の折り返しの振る舞いに依存する | なし | `Composer` に `select_candidate(index)` を足し、Down キーの送り込みをやめる |
| D4 | 設計 | engine の索引は DB の全層（全プロジェクト）を読み込み、文脈で見える層だけを使う。`Reload` は呼ばれたときだけ確認する（ファイルの監視はしない）。`Hello` の前の要求も受け付ける | プロジェクトが多いとメモリを使う。CLI で辞書を作り直しても、`Reload` まで IME に反映されない | `Reload` を送る | 有効な層だけを読む、または遅延読み込み。変更の通知の仕組み |
| D5 | 開発基盤 | macOS / Linux から Windows ワークスペースを型検査するには、`LIBSQLITE3_SYS_USE_PKG_CONFIG=1 SQLITE3_LIB_DIR=/nonexistent` が要る（`rusqlite` の同梱 SQLite を Windows SDK 無しでコンパイルしようとして失敗するため。[platforms/windows/README.md](../../platforms/windows/README.md)）。リンクはしないので型検査専用 | 環境変数を忘れると `cargo check --target x86_64-pc-windows-msvc` が失敗する。Windows 専用のコードはローカルでは実行できない | README の環境変数を付ける。実行の確認は Windows の CI に頼る | 型検査の手順を `scripts/check.sh` などに入れる。Windows の CI が安定して通ること |
| D6 | 機能（macOS） | 署名・公証・配布パッケージが無い。ad-hoc 署名の開発ビルドは、ビルドした Mac でのみ動く。App Sandbox は無効 | 他の Mac に配れない | 各自がビルドする | Developer ID での署名・公証・pkg 化 |
| D7 | 機能（Windows） | インストーラが無く（スクリプトで手動インストール）、成果物は未署名。ARM64X の DLL を作らないため、ARM64 版 Windows では x64 アプリか ARM64 アプリの一方でしか読み込まれない。LPAC（`S-1-15-2-2`）を許可していない。`GUID_TFCAT_TIPCAP_SECUREMODE` を登録していない。サーバは Run キーで起動するので、落ちると次のサインインまで起動しない（入力は止まらない） | 配布できない。一部のアプリ・画面で使えない見込み（いずれも実機で未確認） | なし | 署名と MSI、ARM64X の手順の確認、LPAC と secure mode の要件の確認（[platforms/windows/README.md](../../platforms/windows/README.md) の「既知の制限」） |
| D8 | 機能（設定アプリ） | CLI の呼び出しにタイムアウトと中止が無い。データディレクトリを選べない。職種（role）の選択と `dictionary import` の画面が無い。英語の UI が無い。読みが複数ある語で、先頭以外の読みを選んで無効化する UI が無い | 大きなリポジトリのスキャン中は結果を待つ（画面は固まらない） | CLI を直接使う | 各機能の追加 |
| D9 | 機能（ime） | 英単語の範囲が辞書に無いと、ローマ字と英字がつながった入力全体を英単語とみなす（`watashihakubernet` など）。入力の上限（既定 256 文字）を超えた文字は黙って無視する。入力中に Shift+英字を打つと確定まで英字入力になる（[crates/kotoscope-ime/README.md](../../crates/kotoscope-ime/README.md)） | Windows 版の入力で意図しない区切りになることがある | Shift+Left / Right で区切りを直す | 区切りの規則の改善 |
| D10 | 機能（context） | 定義の検出が行単位の正規表現で、複数行の宣言やマクロが生成する型を拾えない。日本語は形態素解析を使わず文字種で区切る。人名と製品名を区別できない。コミットの新しさを使わない。一般語リストは網羅的でない（[crates/kotoscope-context/README.md](../../crates/kotoscope-context/README.md)） | 用語の抽出漏れ・ノイズ（test の抽出の再現率 0.358） | `kotoscope dictionary add` / `disable` で補う | Tree-sitter への置き換えなど |
| D11 | 機能（reading） | 発音辞書（CMUdict）は米語の発音なので日本の慣用と合わないことがある（`read` → れっど など）。規則（`Rule`）の精度は低い。品詞で読みが変わる語は両方を候補にする。漢字を含む語は読みを生成しない（[crates/kotoscope-reading/README.md](../../crates/kotoscope-reading/README.md)） | 読みの誤りで候補に出ない語がある（test の Top-1 0.925） | `kotoscope dictionary correct` で読みを直す | 組み込み辞書の拡充、規則の改善 |
| D12 | 機能（indexer・security） | indexer: `max_depth` より深いファイルや ignore で除外したファイルは `skipped` に記録されない。除外ディレクトリは名前の完全一致（Unity 以外の `Library/`・`Temp/` も除外）。PDF のパースに時間の上限が無い（無限ループは止められない）。security: `/`・`+` を含む base64 の秘密は単独では検出できない。`--password value` のような空白区切りの引数は対象外。`resolve_within_root` は TOCTOU を防げない（[indexer](../../crates/kotoscope-indexer/README.md)・[security](../../crates/kotoscope-security/README.md) の README） | 秘密の取りこぼし・走査の停止がありうる | 秘密を含むファイルを ignore に入れる | 各 README の制約の解消。PDF のパースを別プロセスや時間制限つきにする |
| D13 | 機能（bench） | レイテンシは `convert` の壁時計時間で、ウォームアップや繰り返しをしない。KSR は予測候補の有無に依存する。anco の SwiftPM の外部依存はコミット固定ではない（[bench](../../crates/kotoscope-bench/README.md)・[azookey](../../benchmarks/azookey/README.md) の README） | 数値の比較条件がそろわないことがある | 掲載に使う値は release ビルドで、[protocol.md](../benchmarks/protocol.md) の手順で測る | anco の依存をコミットで固定する。レイテンシの測定にウォームアップと繰り返しを入れる |
| D14 | プラットフォーム | 機密入力欄の検出能力は OS ごとに違う（macOS の Secure Input、Windows の InputScope）。アプリによっては判定できない。パスワード欄で OS やアプリが `KEYBOARD_DISABLED` を立てるかは未確認 | 判定できないときは安全側（文脈取得・学習をしない）に倒すため、その欄では文脈による改善が効かない | なし | 仕様上の制約。詳細は [threat-model.md](../architecture/threat-model.md)。判定は実機で未確認（B1・B2） |

### E. 文書

| # | 区分 | 内容 | 影響 | 回避策 | 解除・解消の条件 |
|---|---|---|---|---|---|
| E1 | 文書 | [AGENTS.md](../../AGENTS.md) の「9. 現時点の未確定事項」が古い（CI と `scripts/check.sh` は未作成、ADR-0006 は Proposed、設定 GUI は調査中、などと書いてある。実際は CI と check.sh はあり、ADR-0006・ADR-0008 は Accepted） | エージェントや貢献者が古い前提で作業する | この文書と progress.md を優先する | AGENTS.md の更新（方針の文書なので統合担当が行う） |

## 解消済み

| 内容（以前の記述） | 解消日 | 根拠 |
|---|---|---|
| CLI はバージョン表示のみで、サブコマンドが未実装 | 2026-12-03 | `85d3ac1` ほか。init / scan / dictionary / context / lookup / learning / benchmark / doctor / purge を実装（progress.md） |
| core と security 以外の crate は骨組みのみで、テストが 0 件 | 2026-12-03 | 各 crate の実装コミット。ルートのワークスペースで 818 件のテストが成功（progress.md） |
| security の redact、root 外アクセス防止、プラグイン権限が未実装 | 2026-12-03 | `5ba15c4` |
| `scripts/check.sh` が無い | 2026-12-03 | `c3de67a`（ファイルあり） |
| CI（GitHub Actions）が無く、remote も未設定 | 2026-12-03 | `c3de67a` でワークフロー追加。`ayutaz/kotoscope` に push 済みで実行あり（ただし全体の成功はまだ。C1） |
| `cargo clippy`・`cargo fmt --check`・`ruff`・`mypy` の結果が記録されていない | 2026-12-03 | ローカルで fmt・clippy が成功（progress.md）。CI の Rust lint で fmt・clippy、Python tooling で ruff・mypy が成功（`6f0e0cc`） |
| かな漢字変換エンジンが未選定 | 2026-12-03（macOS のみ） | ADR-0007 で macOS は AzooKeyKanaKanjiConverter に決定（Accepted）。Windows は未決定のまま（A1） |
| 設定 GUI の技術が未選定 | 2026-12-03 | ADR-0008（Tauri v2、Accepted） |
| ADR-0006（`MIT OR Apache-2.0`）が Proposed | 2026-12-03 | ADR-0006 が Accepted（`docs/research/license-analysis.md` の完成を受けて） |
| CMUdict などのライセンスが確認中 | 2026-12-03 | CMUdict は BSD-2-Clause 相当として同梱（`THIRD_PARTY_NOTICES.md`、`crates/kotoscope-reading/NOTICE`） |
| KotoScope-Bench が未実装で、測定結果が無い | 2026-12-03 | `aeb47d4`・`e8bc531` ほか。結果は [results-v0.1.0.md](../benchmarks/results-v0.1.0.md) |
| ranking の p95 < 1ms が未測定 | 2026-12-03 | 索引の Lookup p95 2.5〜2.6 µs（results §3）、engine の lookup prefix p95 53.6 µs（engine の README）。いずれも実機の IME の中での測定ではない |
| カバレッジが未計測 | 2026-12-03 | Coverage ワークフロー（`6f0e0cc`、成功）。kotoscope-cli は目標未達（C4） |
