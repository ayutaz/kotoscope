# 次の作業

- 最終更新: 2026-12-03（コミット `8f1aaba` 時点）
- 上から優先順。着手したら担当（人または AI エージェント）を書き、終わったら [progress.md](progress.md) を更新してこの表から消す。
- 公開リリース・タグ付け・課金 API・証明書の購入・大規模 GPU の利用は、優先度に関係なく利用者の承認が要る。
- 各作業の工数の目安は [implementation-estimate.md](implementation-estimate.md) の「改訂見積もり」（見積もりであり、約束ではない）。全体の段階は [roadmap.md](roadmap.md)。

## 並べ方の考え方

1. **ほかの検証の前提になるもの**を先にする。CI が赤のままだと、どの機能も CI Verified にできない。
2. **測って分かった悪化**（[results-v0.1.0.md](../benchmarks/results-v0.1.0.md) §4.1）は、新機能より先に扱う。
3. **人の手（実機・判断・承認）が要るもの**は、AI エージェントだけでは終わらない。そのため、依存の無い AI の作業と並行して進める。
4. 費用がかかるもの、取り消せないもの（証明書、リリース）は最後にし、利用者の判断を仰ぐ。

## 一覧

| 優先 | 作業 | 根拠 | 完了条件 | 依存 | 人の作業 |
|---|---|---|---|---|---|
| 1 | GitHub Actions を緑にする | main での初回実行（6f0e0cc、CI の run 47085493900）は `CI OK` が failure だった。CI の失敗5件には、修正のコミット（2e070b0、8f1aaba）が入った。ただし、修正後の CI の結果はこの時点でまだ出ていない。Security の3件は、原因も未確認。CI が赤だと、どの項目も CI Verified にできない | `CI OK` と Security が main で緑になり、その実行 URL を progress.md に記録する | なし | 不要 |
| 2 | macOS IME を実機で検証する | macOS は汎用のかな漢字変換（AzooKey）を含む唯一の構成。`.app` のビルドと `--self-test` までしか確認していない（[platforms/macos/README.md](../../platforms/macos/README.md)）。[roadmap.md](roadmap.md) Phase 4 の残りの中心 | 次の3つを、OS のバージョン・アプリのバージョン・手順・結果とともに progress.md に記録する（Real-device Verified）。(1) 入力ソースとして登録できる。(2) テキストエディット・ブラウザ・VS Code・ターミナルで変換・確定できる。(3) パスワード欄（Secure Input）で文脈を取得せず、学習もしない | なし（1 と並行できる） | **要る**（実機での操作。署名なしのビルドを入力ソースに登録する手順を含む） |
| 3 | 書き出した辞書を既存 IME に実機で取り込む | 「既存 IME への辞書の書き出しで先に価値を出す」方針（ADR 0003）なのに、Phase 1 で残っている唯一の完了条件。書き出しの形式は、取り込み処理と同じ条件で検証しているが、実際の IME で取り込んだ記録は無い | Mozc / Google 日本語入力・Microsoft IME・macOS 標準 IME のうち、少なくとも1つで取り込みと変換を確認し、記録する | なし | **要る** |
| 4 | engineer 項目の悪化を対策する | test の Top-1 が 0.791 → 0.696（−9.5 ポイント、results-v0.1.0.md §4.1）。原因は外来語の英字表記（例：「レンダリング」が「Rendering」になる）が残ること | dev split だけで調整し、engineer の Top-1 を baseline 以上に戻す。ほかの項目（ja_en_mixed・code_mixed）の改善は保つ。test は 5〜7 がまとまった時点で1回だけ測る | なし | 不要 |
| 5 | 別プロジェクトの辞書による悪化に対し、プロジェクトの自動切替を評価する | 別プロジェクトの辞書では Top-1 の差が −0.015 [−0.027, −0.003]、p = 0.017（§4.1）。`context hint`・VS Code 拡張・シェル連携・エージェントのフックはあるが、悪化を防げるかは測っていない | 作業の切り替えを再現する評価条件（ヒントあり／なし、ヒントの遅れ）を bench に足し、dev split で結果を記録する | なし | 不要 |
| 6 | gold を人が確認する（100〜200 件） | gold の読みと用語は LLM の注釈と規則による抽出で、人が確認していない（§6、[datasets/README.md](../../datasets/README.md)）。公開した数値の信頼性に関わる | dev と test から層別に抜き取った 100〜200 件について、誤りの率と、誤りの種類を記録する。誤りの率が高ければ、gold の修正と再評価の要否を判断する | なし | **要る**（確認する人） |
| 7 | Windows の TSF を CI と実機で検証する | TIP・名前付きパイプ・サーバは実装済みだが、Windows の実機では一度も動かしていない（[platforms/windows/README.md](../../platforms/windows/README.md)）。CI では TIP の登録解除の確認で失敗している（優先 1） | まず CI の Windows IME ジョブを緑にする（優先 1 に含む）。次に Windows 11 の実機で、メモ帳・Edge・VS Code での入力・確定と、パスワード欄（InputScope）で文脈を取得しないことを記録する | 1 | **要る**（Windows の実機） |
| 8 | Windows の汎用かな漢字エンジンを選ぶ | Windows では一般文の漢字変換ができない。[ADR-0007](../adr/0007-kana-kanji-engine-selection.md) で Windows は Proposed。候補は karukan-engine（モデル重みのライセンスが未確認）、Mozc（BSD-3、Bazel）、AzooKeyKanaKanjiConverter の Windows 移植（第三者版は alpha） | 候補ごとに、ライセンス（重みを含む）・ビルド・組み込みの方法・変換品質を比べる。変換品質は AJIMEE-Bench と KotoScope-Bench の dev で測る。そのうえで ADR-0007 の Windows の項を Accepted にする。組み込みは別の作業にする | 7 で TSF の土台が動くこと（選定の調査は並行できる） | 判断が要る（ADR の承認） |
| 9 | 業務文書（非エンジニア）の評価データを作る | marketing / bizdev は合成テンプレートの文で、実文ではない（§4.1・§6）。業務コンテキストを理解するという成功条件を、エンジニア以外で示せていない | ライセンス上使える実文を集め、dev/test に分け、データカードを書く。dev で評価する | 6 の手順（人による確認の仕方）を流用 | **要る**（素材の選定と正解の確認） |
| 10 | CLI と engine の共通化 | 同じ処理が重複している（[kotoscope-engine の README](../../crates/kotoscope-engine/README.md)「共通化の提案」）。データディレクトリの解決・設定と状態の読み込み・`canonical_dir`、学習記録を直接読む SQL、Down キーを送って候補を選ぶ処理。食い違うと、CLI と IME でデータの場所や設定の解釈が変わる | 共通の crate に移し、CLI と engine の両方のテストが通る。`Composer::select_candidate` を足す。振る舞いを変えないことを、既存のテストで示す | 1（CI が緑の状態で行う） | 不要 |
| 11 | 配布物（署名・公証・インストーラ）を用意する | macOS は Developer ID の署名と公証が要る（Mac App Store では IME を配布できない）。Windows はコード署名が要る、または強く推奨される（ADR-0007「影響」）。release ワークフローには、署名と公証のステップがある。証明書が未設定のときは、署名せずに進む（`scripts/sign-macos.sh`、signtool）。IME のパッケージを作るジョブは、`platforms/macos/scripts/package.sh` と `platforms/windows/scripts/package.ps1` を呼ぶ。しかし、この2つのスクリプトはまだ無い。Windows にある install.ps1 / uninstall.ps1 は、開発用の登録手順である | IME のパッケージを作るスクリプトを作る。更新・アンインストールの手順を文書にする。release ワークフローの dry run で成果物を検証する | 2、7。証明書の取得 | **要る**（証明書の取得は費用がかかるので承認が要る） |
| 12 | リリース（タグ付け・公開） | まだ一度もリリースしていない（[CHANGELOG.md](../../CHANGELOG.md)）。タグと公開は利用者の承認が要る | 利用者がリリースする範囲（CLI だけ、または IME を含める）を決める。決めた範囲の検証を済ませてから、タグと下書きの GitHub Release を作る | 1。IME を含めるなら 2・7・11 | **要る**（承認） |

## 優先 1 の内訳（初回の CI 実行の失敗）

初回の実行（6f0e0cc）のログで確かめた原因と、その後の対応（2026-12-03）。対応の欄の「修正済み」は、修正がコミットされたという意味である。CI で緑になったかは、まだ確かめていない。

| ワークフロー / ジョブ | 原因（ログの要点） | 対応 |
|---|---|---|
| CI / Rust lint（fmt, clippy, doc） | `cargo doc` が失敗した。`crates/kotoscope-bench/src/eval/conversion.rs:225` の公開文書が、private の `NO_PROJECT` にリンクしている | 修正済み（2e070b0、8f1aaba） |
| CI / Dictionaries, docs, scripts | `crates/kotoscope-reading/data/lexicon.tsv:4`: format directive has no 'reading' or 'readings' column | 修正済み（2e070b0） |
| CI / Rust（windows-latest, windows-11-arm） | `kotoscope-engine` の `files::tests::hint_dirs_are_canonical_and_missing_ones_are_none` が失敗した（`files.rs:275` の assert_eq）。Windows のパスの正規化の違いと思われるが、未確認 | 修正済み（2e070b0） |
| CI / Desktop settings app（windows-latest） | `backend::tests::scan_validates_before_running` が失敗した（`src/backend.rs:356`、ErrorKind が一致しない） | 修正済み（2e070b0） |
| CI / Windows IME（TSF DLL） | `scripts/ci-check.ps1:120`: 登録を解除したあとも `HKLM:\SOFTWARE\Classes\CLSID\{C9C9590E-…}` が残る | 修正済み（2e070b0：登録解除で CLSID のキー自体を消す） |
| Security / cargo deny、cargo audit | ローカルの `cargo audit` で再現した。依存に既知の脆弱性がある：libsqlite3-sys 0.30.1（rusqlite 0.32 経由、RUSTSEC-2026-0459）、quick-xml 0.36.2（RUSTSEC-2026-0194/0195）、zip 2.6.1（RUSTSEC-2026-0367 ほか計6件）。ほかに ttf-parser 0.25.1 の unmaintained 警告がある | 対応中（依存の更新） |
| Security / Secret scanning（TruffleHog） | 実行がまだ終わっておらずログを取れないため、原因は未確認 | 未着手 |

- 残っているのは、修正後の CI の結果を確かめることと、Security の3件の原因を調べることである。
- dependabot の PR（zip、sha2、criterion など）も出ている。sha2 0.11 の PR は Coverage が失敗した。依存の更新は、CI が緑になってから1つずつ扱う。

## 上位5件を選んだ理由（要約）

- 1 は、ほかのすべての検証の前提になる。CI の失敗には修正のコミットが入っており、残りの工数は小さい。
- 2 と 3 は、Real-device Verified が 0 件の現状を変える。人が実機を使えば短時間で進む。
- 4 と 5 は、v0.1.0 の評価で実測した悪化への対応。どちらも dev split だけで進められる。
