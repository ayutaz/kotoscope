# Architecture Decision Records（ADR）

KotoScope の設計上の重要な決定を、理由と代替案とともに記録する。後から参加した人や AI エージェントが「なぜこうなっているか」を追えるようにするのが目的である。

## 書式

1 つの決定につき 1 ファイル。ファイル名は `NNNN-短い-英語のスラッグ.md`（4 桁の連番）。新しい ADR は [0000-template.md](0000-template.md) をコピーして作る。

各 ADR に書く項目:

| 項目 | 内容 |
|---|---|
| 番号・タイトル | `# ADR-NNNN: タイトル` |
| 状態 | `Proposed`（提案中）/ `Accepted`（採用）/ `Deprecated`（廃止。後継なし）/ `Superseded`（後継あり。`Superseded by ADR-NNNN` と書く） |
| 日付 | 状態を最後に変えた日（YYYY-MM-DD） |
| 背景 | 決定が必要になった事情、制約、前提 |
| 決定 | 何を決めたか。検証できる形で書く |
| 代替案 | 検討した他の案と、採らなかった理由 |
| 結果・影響 | 良い影響、悪い影響、守るべき決まり、テストやドキュメントへの影響 |
| 関連 | 関連する ADR、調査文書、Issue |

## 運用

- **Accepted の ADR は書き換えない。** 決定を変えるときは新しい ADR を書き、古い ADR の状態を `Superseded by ADR-NNNN` に変える（状態と日付の行だけ更新してよい）。誤字の修正とリンクの更新は例外とする。
- **Proposed** は、調査結果待ちなどで確定していない決定に使う。確定したら状態を `Accepted` に変え、日付を更新する。
- 未確定のことは未確定と書く。推測で埋めない。
- 番号は欠番を作らず、採用されなかった提案も `Deprecated` として残す。
- ADR を追加・変更したら、下の一覧を更新する。

## 一覧

| 番号 | タイトル | 状態 | 日付 |
|---|---|---|---|
| [0001](0001-rust-core-workspace.md) | コアを Rust のワークスペースで実装する | Accepted | 2026-12-03 |
| [0002](0002-sqlite-wal-dictionary-store.md) | 辞書の永続化に SQLite（WAL）を使う | Accepted | 2026-12-03 |
| [0003](0003-export-first-integration.md) | 独自 IME の前に、既存 IME への辞書エクスポートで価値を提供する | Accepted | 2026-12-03 |
| [0004](0004-no-network-on-typing-path.md) | 通常入力の経路でネットワークを使わない | Accepted | 2026-12-03 |
| [0005](0005-process-separation.md) | 重い処理と IME プロセスを分離する | Accepted | 2026-12-03 |
| [0006](0006-license-mit-or-apache.md) | ライセンスを `MIT OR Apache-2.0` にする | Proposed | 2026-12-03 |

## 予定（未作成）

次の ADR は調査結果を待って、統合担当が作成する予定。

- かな漢字変換エンジンの選定（既存 OSS の再利用。候補と比較は `docs/research/` の調査を参照）
- 設定 GUI（`apps/desktop`）の技術選定
