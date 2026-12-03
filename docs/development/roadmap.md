# ロードマップ

- 最終更新: 2026-12-03
- 日付は約束しない。各 Phase は「完了条件」がすべて満たされたときに完了とする。
- 完了条件は、第三者が手順を再実行して確かめられる形で書く。満たしたかどうかは [progress.md](progress.md) の検証状態（Tested / CI Verified / Real-device Verified）で示す。
- 現在の状態の詳細は progress.md、次に着手する作業は [next-actions.md](next-actions.md) を見る。
- プロダクトの成功条件: 業務コンテキストの理解によって、既存 IME より専門用語を正確かつ少ない操作で入力できることを、再現可能な評価で証明する。Phase 2 はこの証明のための段階である。

## 一覧

| Phase | 目的 | 現状 |
|---|---|---|
| 0 | 基盤・文書・CI | 進行中 |
| 1 | CLI MVP（走査 → 用語抽出 → 読み → 辞書 → エクスポート） | 未着手（crate の骨組みのみ） |
| 2 | KotoScope-Bench と再現可能な評価、既存 IME との比較 | 未着手 |
| 3 | 文脈切替・職種プロファイル・学習 | 未着手 |
| 4 | C ABI とネイティブ IME（Windows TSF / macOS InputMethodKit）の実機動作 | 未着手 |
| 5 | 設定 GUI、VS Code / シェル連携、配布 | 未着手 |
| 6 | 音声入力、AI 文章アクション（P2）、商用モジュール | 未着手 |

## Phase 0: 基盤・文書・CI

目的: 個人＋AI エージェントで安全に開発を続けられる土台を作る。

完了条件:
- [x] Rust ワークスペースと全 crate の骨組みがあり、`cargo test --workspace` が通る（2026-12-03 ローカルで確認）。
- [x] core の共通型・構造化エラー・かな正規化に単体テストがあり、通る。
- [x] security の秘密ファイル判定・秘密トークン判定・ScanPolicy 既定値に単体テストがあり、通る。
- [ ] `scripts/check.sh` が、fmt・clippy（`-D warnings`）・test・Python の pytest/ruff/mypy を一括で実行し、どれか1つでも失敗したら非 0 で終了する。
- [ ] GitHub Actions で上記と同じチェックが Windows・macOS・Linux で走り、緑になる（実行 URL を progress.md に記録）。
- [ ] LICENSE・SECURITY・CONTRIBUTING・AGENTS.md・ADR 0001〜0006 が揃う。
- [ ] ライセンス ADR（0006）が依存のライセンス調査を踏まえて Accepted になる。

## Phase 1: CLI MVP

目的: 独自 IME より先に、既存 IME への辞書エクスポートで価値を出す（ADR 0003）。

完了条件:
- [ ] `kotoscope init` / `scan` / `dictionary list|search|export|import` / `doctor` が動き、`--json`・`--dry-run`・`--verbose` と構造化エラー・明確な終了コードを持つ。
- [ ] 登録したディレクトリと Git リポジトリを走査し、`.gitignore`/`.kotoscopeignore` を尊重し、秘密ファイルを読まず、ScanPolicy の上限を守ることを統合テストで示す（悪意あるリポジトリの fixture を含む）。
- [ ] 用語抽出・読み生成・SQLite 層構造辞書・差分更新が、固定のサンプルリポジトリに対して Golden テストで安定した出力を出す。
- [ ] Mozc/Google 日本語入力・Microsoft IME・macOS ユーザ辞書・ATOK・CSV/JSON/JSONL の書き出しが、各形式の仕様に沿うことを Snapshot テストで示す。
- [ ] 書き出した辞書を、少なくとも1つの既存 IME に実機で取り込めたことを記録する（Real-device Verified）。
- [ ] CLI の E2E テストが CI で通る。
- [ ] 通常の CLI 操作で外部通信が発生しないことをテストで示す。

## Phase 2: KotoScope-Bench と再現可能な評価

目的: 成功条件を数値で証明する土台を作る。

完了条件:
- [ ] 評価データセット（入力読み・期待表記・文脈）の作り方と、学習用と評価用の分離（データリーク防止）が文書化されている。
- [ ] `kotoscope benchmark run` が、乱数シード・データセットの版・エンジンの版を記録したうえで、同じ入力から同じ結果を再現する。
- [ ] 指標（例: 上位 1 位の正解率、上位 k 位の正解率、確定までの操作回数）の定義が文書化されている。
- [ ] 既存 IME（エクスポート辞書あり／なし）と比較した結果を、手順・環境とともに `docs/benchmarks/` に掲載する。数値を README に載せるのはこの条件を満たしてから。
- [ ] ベンチの結果を出力するコードに、期待値のハードコードが無いことをレビューで確認する。

## Phase 3: 文脈切替・職種プロファイル・学習

完了条件:
- [ ] `kotoscope context list|activate|status|hint` が動き、プロジェクト/職種/アプリに応じて有効な層が切り替わることを統合テストで示す。
- [ ] engineer / marketing / bizdev の職種辞書があり、出典とライセンスが明記されている。
- [ ] 学習（ユーザー修正の反映）がプロジェクトごとに分離され、別プロジェクトの候補に漏れないことをテストで示す。
- [ ] 入力欄の機密度が Sensitive または Unknown のとき、文脈の取得と学習を行わないことをテストで示す。
- [ ] ranking のメモリ上インデックスの候補取得が p95 < 1ms であることを criterion で測定し、測定環境とともに記録する。インデックスの差し替え中も参照がブロックされないことをテストで示す。
- [ ] Phase 2 のベンチで、文脈ありが文脈なしより良いか悪いかを数値で記録する（結果がどちらでも記録する）。

## Phase 4: C ABI とネイティブ IME

前提: かな漢字変換エンジンの選定 ADR と、GUI ではなく IME 本体のプラットフォーム調査が完了していること。

完了条件:
- [ ] `crates/kotoscope-ffi` の C ABI があり、メモリ安全性（所有権の受け渡し、panic を境界の外に出さない）をテストで示す。
- [ ] Windows（TSF）の IME が、実機の Windows で、メモ帳・ブラウザ・VS Code など主要アプリで変換・確定できる（Real-device Verified、OS バージョンとアプリを記録）。
- [ ] macOS（InputMethodKit）の IME が、実機の macOS で同様に動く（Real-device Verified）。
- [ ] パスワード欄（macOS の Secure Input、Windows の InputScope）で文脈取得と学習を行わないことを実機で確認する。判定できない場合は安全側（取得・学習しない）になることを確認する。
- [ ] IME プロセスは重い処理を行わず、コアのメモリ上インデックスの参照だけを行う（ADR 0005）。IME プロセスから外部通信が発生しないことを確認する（ADR 0004）。

## Phase 5: 設定 GUI・連携・配布

完了条件:
- [ ] 設定 GUI（`apps/desktop`、技術は選定 ADR で決める）で、ソースの登録・削除、辞書の確認・修正、学習履歴の削除ができる。
- [ ] VS Code 拡張（`integrations/vscode`）とシェル連携（`integrations/shell`）が、現在のプロジェクトを KotoScope に伝えられる。外部通信は行わない。
- [ ] Windows・macOS 向けの署名付きインストーラーと、更新手順・アンインストール手順がある。
- [ ] 同梱する第三者の辞書・モデルのライセンス表示（THIRD_PARTY）が配布物に含まれる。
- [ ] 公開リリースとタグ付けは、利用者（プロジェクトの所有者）の承認を得てから行う。

## Phase 6: 音声入力・AI 文章アクション・商用モジュール

完了条件:
- [ ] 音声入力（ASR）が、コアの辞書・読み・学習を再利用して専門用語を認識できることを、評価データで示す。
- [ ] AI 文章アクション（P2）は利用者の明示操作でのみ動き、変換経路（ホットパス）と完全に分離されていることをテストで示す。外部 API を使う場合は、送信内容の確認と既定オフを守る。
- [ ] 商用モジュールが Community 版を不当に制限しないこと、モジュール境界とライセンスの扱いが [business-model.md](../business/business-model.md) と整合していることを確認する。
- [ ] 価格などの事業仮説を、business-model.md に書いた検証方法と撤退条件に沿って評価し、結果を記録する。
