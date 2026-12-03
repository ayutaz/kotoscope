# ロードマップ

- 最終更新: 2026-12-03（コミット `8f1aaba` 時点）
- 日付は約束しない。各 Phase は「完了条件」がすべて満たされたときに完了とする。
- 完了条件は、第三者が手順を再実行して確かめられる形で書く。満たしたかどうかは [progress.md](progress.md) の検証状態（Tested / CI Verified / Real-device Verified）で示す。
- この文書の「現状」は、コードとテストがリポジトリにあるかどうかの要約である。検証の証拠（テスト名・CI の実行 URL・実機の記録）は progress.md、未解決の問題は [known-issues.md](known-issues.md)、次に着手する作業は [next-actions.md](next-actions.md) を見る。
- プロダクトの成功条件: 業務コンテキストの理解によって、既存 IME より専門用語を正確かつ少ない操作で入力できることを、再現可能な評価で証明する。Phase 2 はこの証明のための段階である。

## 優先度（P0 / P1 / P2）

この文書では、Phase を次の3つの優先度に分ける。AI 文章アクションを P2 とすることは [AGENTS.md](../../AGENTS.md) と [overview.md](../architecture/overview.md) §7 で決めてある。

| 優先度 | 対象 | 理由 |
|---|---|---|
| P0 | Phase 0〜2 | 成功条件（既存 IME より良いこと）を再現可能な評価で示すのに必要 |
| P1 | Phase 3〜5 | 日常的に使える製品にするのに必要（文脈切替、ネイティブ IME、GUI、配布） |
| P2 | Phase 6 | 価値の拡張。変換経路から切り離して後で足す |

## 一覧

| Phase | 優先度 | 目的 | 現状（2026-12-03） |
|---|---|---|---|
| 0 | P0 | 基盤・文書・CI | ほぼ完了。CI の初回実行が失敗しており、緑にするのが残り |
| 1 | P0 | CLI MVP（走査 → 用語抽出 → 読み → 辞書 → エクスポート） | 実装済み・ローカルでテストあり。既存 IME への取り込みの実機確認が残り |
| 2 | P0 | KotoScope-Bench と再現可能な評価、既存 IME との比較 | v0 の評価を実施済み（[results-v0.1.0.md](../benchmarks/results-v0.1.0.md)）。比較は azooKey（anco）だけ。gold の人手確認と業務文書が残り |
| 3 | P1 | 文脈切替・職種プロファイル・学習 | 実装済み・ローカルでテストあり。自動切替の効果の評価が残り |
| 4 | P1 | C ABI とネイティブ IME（Windows TSF / macOS InputMethodKit）の実機動作 | 実装済み（Implemented）。**両 OS とも実機の入力は未確認**。Windows は一般文の漢字変換ができない |
| 5 | P1 | 設定 GUI、VS Code / シェル連携、配布 | GUI と連携は実装済み。署名・公証・インストーラと公開リリースは未着手 |
| 6 | P2 | 音声入力、AI 文章アクション、商用モジュール | 未着手 |

## Phase 0: 基盤・文書・CI（P0）

目的: 個人＋AI エージェントで安全に開発を続けられる土台を作る。

完了条件:
- [x] Rust ワークスペースと全 crate があり、`cargo test --workspace` が通る（ローカル）。
- [x] core の共通型・構造化エラー・かな正規化に単体テストがあり、通る。
- [x] security の秘密ファイル判定・秘密トークン判定・ScanPolicy 既定値に単体テストがあり、通る。
- [x] `scripts/check.sh` が、fmt・clippy（`-D warnings`）・test・Python の pytest/ruff/mypy を一括で実行し、どれか1つでも失敗したら非 0 で終了する（使い方は [test-strategy.md](test-strategy.md)）。
- [ ] GitHub Actions で上記と同じチェックが Windows・macOS・Linux で走り、緑になる（実行 URL を progress.md に記録）。
  - ワークフローはある（ci、coverage、benchmark、security、scorecard、nightly、release）。
  - main での初回実行（6f0e0cc）は失敗した。
  - 失敗のうち CI の5件には、修正のコミット（2e070b0、8f1aaba）が入った。修正後の結果はまだ出ていない。
  - Security の3件は原因が未確認。詳しくは next-actions.md の優先 1。
- [x] LICENSE・SECURITY・CONTRIBUTING・AGENTS.md・ADR 0001〜0006 が揃う（ADR は 0008 まである）。
- [x] ライセンス ADR（0006）が依存のライセンス調査を踏まえて Accepted になる。

次の段階: CI の失敗を直し、`CI OK` が緑になった実行の URL を progress.md に記録する。

## Phase 1: CLI MVP（P0）

目的: 独自 IME より先に、既存 IME への辞書エクスポートで価値を出す（ADR 0003）。

完了条件:
- [x] `kotoscope init` / `scan` / `dictionary list|search|export|import` / `doctor` が動き、`--json`・`--dry-run`・`--verbose` と構造化エラー・明確な終了コードを持つ。
  - ほかに `context`、`lookup`、`learning`、`benchmark`、`purge` もある。
- [x] 登録したディレクトリと Git リポジトリの走査を、統合テストで示す。示している内容は次のとおり。
  - `.gitignore`・`.kotoscopeignore` を尊重する
  - 秘密ファイルを読まない
  - ScanPolicy の上限を守る
- [x] 用語抽出・読み生成・SQLite 層構造辞書・差分更新が、固定の入力に対してゴールデンテストで安定した出力を出す。
- [x] 次の形式への書き出しが、各形式の仕様に沿うことを、insta のスナップショットと、取り込み処理と同じ条件の検証で示す。
  - Mozc / Google 日本語入力、Microsoft IME、macOS ユーザ辞書、ATOK、CSV / JSON / JSONL
- [ ] 書き出した辞書を、少なくとも1つの既存 IME に実機で取り込めたことを記録する（Real-device Verified）。
- [ ] CLI の E2E テストが CI で通る。テストはある（`crates/kotoscope-cli/tests/`）が、CI がまだ緑になっていない。
- [x] 通常の操作で外部と通信しないことをテストで示す。
  - `kotoscope-engine/tests/privacy.rs` が、依存とソースにネットワークの API が無いことを確かめる。
  - CLI の経路でも同じことを示すテストはまだ無い。これは次の段階に入れる。

次の段階:
1. 書き出した辞書を Mozc / Google 日本語入力・Microsoft IME・macOS 標準 IME に取り込み、結果を記録する。
2. CLI の経路でも、外部と通信しないことをテストで示す。
3. CLI と engine で重複している処理を共通化する（[kotoscope-engine の README](../../crates/kotoscope-engine/README.md)「共通化の提案」）。

## Phase 2: KotoScope-Bench と再現可能な評価（P0）

目的: 成功条件を数値で証明する土台を作る。

完了条件:
- [x] 評価データセット（入力読み・期待表記・文脈）の作り方と、学習用と評価用の分離（データリーク防止）が文書化されている。
  - 文書は [protocol.md](../benchmarks/protocol.md) と [datasets/README.md](../../datasets/README.md)。
  - split はプロジェクト単位の dev/test で、リーク検査は `kotoscope-bench` にある。
- [x] `kotoscope benchmark run` が、データセットの版（manifest の sha256）とエンジンの版を記録したうえで、同じ入力から同じ結果を再現する。
- [x] 指標（Top-1、Top-k、MRR、信頼区間、McNemar 検定）の定義が文書化されている。
  - 確定までの操作回数は、まだ指標に無い。
- [x] 既存 IME と比較した結果を、手順・環境とともに `docs/benchmarks/` に掲載する。
  - [results-v0.1.0.md](../benchmarks/results-v0.1.0.md) に、azooKey（anco）の辞書なし / KotoScope 辞書ありの比較を載せた。
  - test split の文単位の Top-1 は 0.489 → 0.529、差は +0.040 [95% CI +0.018, +0.064]、McNemar p = 0.0008（§4.1）。
  - Mozc・MS-IME・ATOK・macOS 標準 IME との比較はまだ無い。
- [ ] ベンチの結果を出力するコードに、期待値のハードコードが無いことをレビューで確認する（記録が無い）。

分かった課題（results-v0.1.0.md §4.1・§6）:
- engineer の項目では悪化する（test の Top-1 が 0.791 → 0.696）。外来語の英字表記が残るため。
- 別プロジェクトの辞書を有効にすると悪化する（Top-1 の差 −0.015 [−0.027, −0.003]）。
- gold の読みと用語は人が確認していない。業務文書（非エンジニア）の実文が無い（marketing / bizdev は合成テンプレート）。

次の段階:
1. engineer 項目の悪化を、dev split だけで対策する。
2. gold を 100〜200 件、人が確認する。
3. 業務文書の評価データを作る。
4. 既存の他の IME との比較を加える。
5. 上の 1〜4 を終えたら、test split で再評価する。test を測るのは、公開する結果のためだけにする（[protocol.md](../benchmarks/protocol.md)）。

## Phase 3: 文脈切替・職種プロファイル・学習（P1）

完了条件:
- [x] `kotoscope context list|activate|status|hint` が動き、プロジェクト・職種・アプリに応じて有効な層が切り替わることを統合テストで示す。
- [x] engineer / marketing / bizdev の職種辞書があり、出典とライセンスが明記されている。
  - `kotoscope-profiles` の README に、外部辞書の複製ではなく KotoScope のために独自に作成したデータだと書いてある。
  - 語数は engineer 771、marketing 577、bizdev 679。
- [x] 学習（ユーザー修正の反映）がプロジェクトごとに分離され、別プロジェクトの候補に漏れないことをテストで示す（`kotoscope-dictionary/tests/isolation.rs`）。
- [x] 入力欄の機密度が Sensitive または Unknown のとき、学習しないことをテストで示す（`kotoscope-engine/tests/privacy.rs` ほか）。
  - これは自動テストでの確認。実機での確認は Phase 4 で行う。
- [ ] ranking の候補取得が p95 < 1ms であることを criterion で測定し、測定環境とともに記録する。
  - criterion のベンチはある（`kotoscope-ranking/benches/lookup.rs`）。
  - 参考値として、評価時の索引検索の p95 は 0.6〜2.6 µs（Apple M4 Max、results-v0.1.0.md §3。IPC とかな漢字変換は含まない）。
  - criterion の結果としての記録はまだ無い。
- [x] Phase 2 のベンチで、文脈ありが文脈なしより良いか悪いかを数値で記録する（results-v0.1.0.md §3・§4）。

次の段階:
- プロジェクトの自動切替（`context hint`、VS Code 拡張、シェル連携、エージェントのフック）が、別プロジェクトの辞書による悪化を防げるかを評価する。
- 評価には、作業の切り替えを再現する条件を足す。

## Phase 4: C ABI とネイティブ IME（P1）

前提: かな漢字変換エンジンの選定 ADR（ADR-0007）。macOS は Accepted、Windows の汎用エンジンは Proposed。

完了条件:
- [x] `crates/kotoscope-ffi` の C ABI があり、メモリ安全性（所有権の受け渡し、panic を境界の外に出さない）をテストで示す（`crates/kotoscope-ffi/tests/c_abi.rs`）。
- [ ] Windows（TSF）の IME が、実機の Windows で主要アプリ（メモ帳・ブラウザ・VS Code など）で変換・確定できる（Real-device Verified、OS バージョンとアプリを記録）。
  - TIP・名前付きパイプ・サーバは実装済みで、Windows の実機では未実行。
  - CI では、TIP の登録解除の確認で失敗した。2e070b0 で修正したが、CI の結果はまだ出ていない。
  - 汎用のかな漢字エンジンが無いので、変換できるのは辞書の語・かな・英数だけ。
- [ ] macOS（InputMethodKit）の IME が、実機の macOS で同様に動く（Real-device Verified）。
  - `.app` のビルドと `--self-test` までは確認した。
  - 入力ソースとしての登録と、実アプリでの入力は未確認。
- [ ] パスワード欄（macOS の Secure Input、Windows の InputScope）で文脈取得と学習を行わないことを実機で確認する。判定できない場合は安全側（取得・学習しない）になることを確認する。
  - コードと自動テストはある。実機での確認はまだ。
- [ ] IME プロセスは重い処理を行わず、コアのメモリ上インデックスの参照だけを行う（ADR 0005）。IME プロセスから外部通信が発生しないことを確認する（ADR 0004）。
  - engine の依存とソースにネットワークの API が無いことはテストで示した。
  - IME プロセスとしての確認はまだ。

次の段階:
1. macOS の実機で確認する（入力ソースの登録、主要アプリ、パスワード欄）。
2. Windows の CI を直し、実機で確認する。
3. Windows の汎用かな漢字エンジンを選定し、ADR-0007 を Accepted にする。候補は karukan-engine、Mozc、AzooKeyKanaKanjiConverter の Windows 移植。

## Phase 5: 設定 GUI・連携・配布（P1）

完了条件:
- [x] 設定 GUI で、ソースの登録・削除、辞書の確認・修正、学習履歴の削除ができる。
  - 実装は `apps/desktop`、Tauri v2、ADR-0008。
  - 自動テスト（vitest と Rust）はある。
  - 実 CLI を使った GUI 上での操作の確認はまだ。
- [x] VS Code 拡張（`integrations/vscode`）とシェル連携（`integrations/shell`）が、現在のプロジェクトを KotoScope に伝えられる。外部通信は行わない。
  - コーディングエージェントのフック（`integrations/agents`）もある。
- [ ] Windows・macOS 向けの署名付きインストーラーと、更新手順・アンインストール手順がある。
  - release ワークフローには、署名・公証のステップがある。IME のパッケージを作るスクリプト（`package.sh` / `package.ps1`）は、まだ無い。
  - 署名・公証には Developer ID とコード署名の証明書が要る。取得には費用がかかるので、利用者の承認が要る。
- [ ] 同梱する第三者の辞書・モデルのライセンス表示（THIRD_PARTY）が配布物に含まれる。
  - 表示の文書はある（`THIRD_PARTY_NOTICES.md`、`platforms/macos/THIRD_PARTY_NOTICES.md`）。
  - 配布物に含めることの確認はまだ。
- [ ] 公開リリースとタグ付けは、利用者（プロジェクトの所有者）の承認を得てから行う。
  - release ワークフローは、タグではビルドと検証だけを行い、GitHub Release は下書きとして手動で作る。

次の段階:
1. GUI を実 CLI で操作して確認する。
2. 署名・公証・インストーラの手順を決める（証明書の取得は利用者の承認が要る）。
3. リリースの判断を利用者に仰ぐ。

## Phase 6: 音声入力・AI 文章アクション・商用モジュール（P2）

完了条件:
- [ ] 音声入力（ASR）が、コアの辞書・読み・学習を再利用して専門用語を認識できることを、評価データで示す。
- [ ] AI 文章アクションは利用者の明示操作でのみ動き、変換経路（ホットパス）と完全に分離されていることをテストで示す。外部 API を使う場合は、送信内容の確認と既定オフを守る。
- [ ] 商用モジュールが Community 版を不当に制限しないこと、モジュール境界とライセンスの扱いが [business-model.md](../business/business-model.md) と整合していることを確認する。
- [ ] 価格などの事業仮説を、business-model.md に書いた検証方法と撤退条件に沿って評価し、結果を記録する。

次の段階: Phase 4 の実機検証と Phase 2 の課題（engineer 項目・業務文書）が片付くまで着手しない。
