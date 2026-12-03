# 次の作業

- 最終更新: 2026-12-03
- 上から優先順。着手したら担当（人または AI エージェント）を書き、終わったら progress.md を更新してこの表から消す。
- 公開リリース・タグ付け・課金 API・大規模 GPU の利用は、優先度に関係なく利用者の承認が要る。

| 優先 | 作業 | 完了条件 | 依存 | 担当 |
|---|---|---|---|---|
| 1 | `scripts/check.sh` を作る | fmt・clippy（`-D warnings`）・`cargo test --workspace`・Python の pytest/ruff/mypy を順に実行し、1つでも失敗したら非 0 で終了する。現状のコードで緑になる | なし | 未定 |
| 2 | GitHub Actions を作る | check.sh と同じ内容を Windows・macOS・Linux で実行する。remote を設定し、初回の実行 URL を progress.md に記録する（remote の作成は利用者の承認を得てから） | 1 | 未定 |
| 3 | ライセンス ADR 0006 を確定する | `docs/research/license-analysis.md` の結論と照合し、Accepted にする。THIRD_PARTY 表示の方針を決める | license-analysis.md の完成 | 統合担当 |
| 4 | かな漢字エンジン選定の ADR を書く | 候補・評価軸（ライセンス、Windows/macOS への組み込み、性能、辞書）・結論を書く | 調査（`docs/research/`）の完成 | 統合担当 |
| 5 | security に root 外アクセス防止と redact を足す | 単体テスト（symlink・`..`・絶対パスでの脱出、秘密トークンの伏せ字化）が通る | なし | 未定 |
| 6 | indexer を実装する | ディレクトリ走査・ignore 尊重・ScanPolicy の上限・秘密ファイルの除外を、悪意ある fixture を含む統合テストで示す。続いて Git 走査、DOCX/PDF 抽出（zip bomb 対策）、増分スキャン | 5 | 未定 |
| 7 | context・reading・dictionary の最小経路 | 固定のサンプルリポジトリから用語と読みを出し、SQLite に入れる流れを Golden テストで示す | 6。reading の CMUdict 利用は 3 の結論待ち | 未定 |
| 8 | export と CLI の MVP | `kotoscope scan` → `dictionary export` が動き、各形式の Snapshot テストと CLI の E2E テストが通る | 7 | 未定 |
| 9 | KotoScope-Bench の設計 | データセットの作り方・学習と評価の分離・指標の定義を文書にする | `docs/research/benchmarks-and-datasets.md` | 未定 |
| 10 | カバレッジ計測の導入 | `cargo llvm-cov` の結果を初めて記録する | 1 | 未定 |
