# 既知の問題と制約

- 最終更新: 2026-12-03
- 事実だけを書く。解消したら行を消さず「解消」と日付と根拠（コミット・PR）を書く。
- Blocked の項目は、阻害要因と解除条件を必ず書く。

## 未解消

| # | 区分 | 内容 | 影響 | 解除・解消の条件 |
|---|---|---|---|---|
| 1 | 機能 | CLI（`kotoscope`）はバージョン表示のみで、サブコマンド（init, scan, dictionary, context, benchmark, doctor）は未実装 | CLI で何もできない | Phase 1 の完了 |
| 2 | 機能 | core と security 以外の crate（indexer, context, reading, dictionary, ranking, profiles, export, bench）は骨組みのみで、テストが 0 件 | 走査・抽出・読み・辞書・書き出しは動かない | 各 crate の実装 |
| 3 | 機能 | security の redact、root 外アクセス防止、プラグイン権限は未実装 | indexer を実装する前に必要 | security への追加と単体テスト |
| 4 | 開発基盤 | `scripts/check.sh` が無い | 一括チェックの手順が文書（AGENTS.md・CONTRIBUTING.md）と食い違う | スクリプトの作成 |
| 5 | 開発基盤 | CI（GitHub Actions）が無い。`.github/` が無く、git remote も未設定 | CI Verified の項目が 0 件。Windows・Linux でのビルドとテストは未確認（macOS のローカルのみ） | ワークフローの作成と remote の設定 |
| 6 | 開発基盤 | `cargo clippy`・`cargo fmt --check`・`ruff`・`mypy` の結果が記録されていない | 警告や書式の崩れを見落とす可能性 | check.sh と CI で常に実行する |
| 7 | 設計 | かな漢字変換エンジン（既存 OSS を再利用予定）が未選定 | Phase 4（ネイティブ IME）に着手できない | 調査（`docs/research/`）を踏まえた選定 ADR |
| 8 | 設計 | 設定 GUI の技術が未選定 | Phase 5 に着手できない | 選定 ADR |
| 9 | ライセンス | 本体のライセンス `MIT OR Apache-2.0` を記した ADR 0006 は Proposed のまま | 依存のライセンスと整合しない可能性が残る | `docs/research/license-analysis.md` の完成と統合担当による整合確認 |
| 10 | ライセンス | 読み生成に使う予定の CMUdict などの辞書・モデルのライセンスを確認中 | 同梱できるか、実行時に任意ダウンロードにするかが未確定 | license-analysis.md の結論に従い、reading の設計に反映 |
| 11 | 評価 | KotoScope-Bench は未実装で、ベンチマークの測定結果は無い | 既存 IME より良いとは、まだ言えない。README に数値を載せない | Phase 2 の完了 |
| 12 | 性能 | ranking の p95 < 1ms は目標で、未測定 | | criterion による測定と記録 |
| 13 | プラットフォーム | 機密入力欄の検出能力は OS ごとに違う（macOS の Secure Input、Windows の InputScope）。アプリによっては判定できない | 判定できないときは安全側（文脈取得・学習をしない）に倒すため、その欄では文脈による改善が効かない | 仕様上の制約。詳細は [threat-model.md](../architecture/threat-model.md) |
| 14 | テスト | カバレッジは未計測 | 目標値（[test-strategy.md](test-strategy.md)）を満たしているか不明 | cargo-llvm-cov の導入 |

## 解消済み

（まだ無い）
