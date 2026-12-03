# アーキテクチャ概要

- 最終更新: 2026-12-03
- 状態: 初版。crate の分け方と、プロセス分離の契約は確定。各 crate の中身は大半が未実装（骨組みのみ）。
- 関連: [脅威モデル](threat-model.md)、[ADR 一覧](../adr/README.md)、[進捗](../development/progress.md)

この文書は「何がどこにあり、どこからどこへデータが流れ、どこに越えてはいけない境界があるか」を示す。実装済みと未実装を区別して書く。未確定の事項は「未確定」と書く。

## 1. 目的と設計の前提

KotoScope は、Git リポジトリやローカル文書から専門用語と読みを抽出し、プロジェクト・職種・アプリ別の辞書を作って、日本語入力の候補を最適化する。

設計の前提は次のとおり。

- **ローカルファースト。** 通常の入力の経路では外部と通信しない（[ADR 0004](../adr/0004-no-network-on-typing-path.md)）。テレメトリーは既定でオフ。入力ログは既定で保存しない。
- **プロセス分離。** 重い処理（走査・抽出・読み生成・辞書生成）は、バックグラウンドまたは CLI のプロセスで行う。IME のプロセスは、メモリ上のインデックスを引くだけにする（[ADR 0005](../adr/0005-process-separation.md)）。
- **エクスポート先行。** 独自 IME が完成する前は、既存 IME への辞書エクスポートで価値を出す（[ADR 0003](../adr/0003-export-first-integration.md)）。
- **安全側の既定値。** 入力欄の種類が判断できないときは、文脈の取得も学習もしない。

## 2. crate 一覧と実装状態

Rust ワークスペース（`crates/`、[ADR 0001](../adr/0001-rust-core-workspace.md)）。状態の定義は [progress.md](../development/progress.md) に従う。

| crate | 役割 | 現在の状態（2026-12-03） |
|---|---|---|
| `kotoscope-core` | 共通型（`Term`, `TermKind`, `Reading`, `ReadingSource`, `Provenance`, `DictEntry`, `Layer`/`LayerKind`, `Document`/`DocKind`, `ActiveContext`, `ProjectId`, `AppId`, `Role`, `InputSensitivity`）、構造化エラー（`ErrorCode`, `KotoError`）、かな・表記の正規化 | 実装済み・単体テストあり。I/O を持たない |
| `kotoscope-security` | 秘密ファイル判定（`is_secret_path`）、秘密トークン判定（`looks_like_secret`）、走査の上限（`ScanPolicy`） | 基本部のみ実装済み・単体テストあり。redact、root 外アクセス防止、プラグイン権限は未実装 |
| `kotoscope-indexer` | ディレクトリ/Git の走査 → `Document`。`.gitignore`/`.kotoscopeignore` 尊重、git CLI を安全なフラグで呼ぶ、DOCX/PDF 抽出（zip bomb 対策）、増分スキャン | 骨組みのみ |
| `kotoscope-context` | 用語抽出と IME 有用度スコアリング（定義箇所・README・日本語文中の出現を重視、一般語ペナルティ、表記ゆれ統合） | 骨組みのみ |
| `kotoscope-reading` | 読み生成（組み込み辞書、分割、頭字語、ローマ字、規則 G2P、CMUdict 音素→カナ） | 骨組みのみ。CMUdict の利用はライセンス確認中 |
| `kotoscope-dictionary` | SQLite（WAL）の層構造辞書、差分更新、ユーザー修正、学習、JSONL 入出力、指紋 | 骨組みのみ（[ADR 0002](../adr/0002-sqlite-wal-dictionary-store.md)） |
| `kotoscope-ranking` | メモリ上の不変インデックス、文脈スコアリング | 骨組みのみ。p95 < 1ms は目標で、未測定 |
| `kotoscope-profiles` | 職種辞書（engineer / marketing / bizdev）、アプリ分類、文脈 → 有効な層 | 骨組みのみ |
| `kotoscope-export` | Mozc / Google 日本語入力、Microsoft IME、macOS ユーザ辞書、ATOK、CSV / JSON / JSONL | 骨組みのみ |
| `kotoscope-bench` | KotoScope-Bench（評価） | 骨組みのみ |
| `kotoscope-cli` | `kotoscope` コマンド | 骨組みのみ（現状はバージョンを表示するだけ） |

将来の追加（すべて Planned、未着手）:

| 場所 | 役割 |
|---|---|
| `crates/kotoscope-ffi` | ネイティブ IME フロントエンド向けの C ABI |
| `platforms/windows` | Windows TSF の IME フロントエンド |
| `platforms/macos` | macOS InputMethodKit の IME フロントエンド（Swift） |
| `integrations/vscode`, `integrations/shell` | エディタ・シェルから文脈を伝える連携 |
| `apps/desktop` | 設定 GUI |
| `python/` | 研究・データセット・評価ツール（パッケージ `kotoscope-tools`。現状は骨組み） |

**未確定事項:**

- かな漢字変換エンジン（既存 OSS を再利用する予定）: **調査中・ADR 未作成。** 候補とライセンスは `docs/research/` と `docs/research/license-analysis.md` を参照。
- 設定 GUI（`apps/desktop`）の技術: **調査中・ADR 未作成。**

### 2.1 依存の向き

依存は一方向にする。`kotoscope-core` は I/O と重い依存を持たない。ネイティブ IME フロントエンドにリンクできるようにするためである。

```mermaid
graph TD
    core[kotoscope-core]
    security[kotoscope-security] --> core
    indexer[kotoscope-indexer] --> core
    indexer --> security
    context[kotoscope-context] --> core
    reading[kotoscope-reading] --> core
    dictionary[kotoscope-dictionary] --> core
    ranking[kotoscope-ranking] --> core
    profiles[kotoscope-profiles] --> core
    export[kotoscope-export] --> core
    bench[kotoscope-bench] --> core
    cli[kotoscope-cli] --> core
    cli -.予定.-> indexer & context & reading & dictionary & export & profiles & bench
    ffi[kotoscope-ffi 予定] -.予定.-> ranking & profiles & core
```

実線は 2026-12-03 時点の `Cargo.toml` にある依存。点線は予定。

規則（予定を含む）:

- `kotoscope-ranking` と `kotoscope-ffi` は、SQLite・ファイル走査・ネットワークの crate に依存しない。ホットパスに I/O を持ち込まないためである。
- 辞書のスナップショットを読み込むのはバックグラウンド側の仕事で、ranking は読み込み済みの不変なデータを受け取るだけにする。

## 3. プロセス分離

```mermaid
flowchart LR
    subgraph Apps["各アプリ（エディタ、ブラウザ、チャット等）"]
        A1[入力欄]
    end

    subgraph IME["IME プロセス（ホットパス）"]
        FE["IME フロントエンド<br/>Windows: TSF / macOS: InputMethodKit<br/>（Planned）"]
        FFI["kotoscope-ffi（C ABI, Planned）"]
        ENG["かな漢字エンジン<br/>（既存 OSS を再利用。選定は調査中）"]
        IDX["kotoscope-ranking<br/>メモリ上の不変インデックス<br/>Arc&lt;Index&gt;"]
        FE <--> FFI
        FFI --> ENG
        FFI --> IDX
    end

    subgraph BG["バックグラウンド / CLI プロセス"]
        IX[kotoscope-indexer<br/>走査・抽出]
        CX[kotoscope-context<br/>用語抽出・スコア]
        RD[kotoscope-reading<br/>読み生成]
        DB[(kotoscope-dictionary<br/>SQLite WAL)]
        SNAP[スナップショット生成]
        EXP[kotoscope-export]
        IX --> CX --> RD --> DB --> SNAP
        DB --> EXP
    end

    SRC[(登録済みのソース<br/>Git リポジトリ・ローカル文書)] --> IX
    A1 <-->|キー入力・候補| FE
    SNAP -->|新しいスナップショット| IDX
    FE -.学習イベント<br/>Normal 欄のみ.-> DB
    EXP --> OUT[既存 IME 用の辞書ファイル]
```

### 3.1 インデックスの差し替え（予定）

1. バックグラウンド側が、SQLite の辞書から、有効な層をまとめた不変のスナップショットを作る。
2. IME プロセスは、新しいスナップショットを読み込んで `Arc<Index>` を作り、ポインタを入れ替える。
3. 変換中の処理は、古い `Arc` を持ったまま最後まで進む。入れ替えで入力が止まらない。
4. 古いインデックスは、最後の参照が外れたときに解放される。

スナップショットの形式（ファイル、共有メモリ、IPC 経由など）と受け渡しの方法は**未確定**。ネイティブ IME の設計時に決める。

### 3.2 現在使える経路（エクスポート先行）

ネイティブ IME ができるまでは、利用者は次の経路だけを使う（いずれも CLI が完成した時点で使える。現時点では未実装）。

```
kotoscope scan → 辞書（SQLite） → kotoscope dictionary export → 既存 IME の辞書インポート機能
```

既存 IME の非公開 API による自動同期は、標準の機能にしない（[ADR 0003](../adr/0003-export-first-integration.md)）。

## 4. データフロー

| 段 | 入力 | 出力 | 担当 | 主な制約 |
|---|---|---|---|---|
| 登録 | 利用者が明示したディレクトリ / リポジトリ | ソースの登録 | cli | 登録していない場所は解析しない |
| 走査 | 登録済みのソース | `Document`（`DocKind`: Code, Markdown, Manifest, Structured, Csv, Text, Pdf, Docx, GitCommit, GitDiff, PathList） | indexer + security | `ScanPolicy` の上限、秘密ファイル除外、ignore 尊重、symlink を既定で辿らない、root の外を読まない |
| 抽出 | `Document` | 用語の候補とスコア | context | 秘密らしいトークン（`looks_like_secret`）は用語にしない |
| 読み生成 | 表記 | `Reading`（`ReadingSource` で出所を記録） | reading | 読みはかなに正規化する（core の `kana`） |
| 保存 | `DictEntry`（表記・読み・層・出所） | SQLite（WAL） | dictionary | 層の形式チェック（`Layer::is_well_formed`）。プロジェクトごとに分離 |
| 配布 | 有効な層 | 不変スナップショット / エクスポートファイル | dictionary, export | 書き出し先は利用者が指定した場所だけ |
| 変換 | 読み + `ActiveContext` | 並べ替えた候補 | ranking（IME プロセス） | I/O なし、ネットワークなし、ロック待ちなし |
| 学習 | 確定した候補 | 学習の記録 | dictionary（バックグラウンド） | `InputSensitivity::Normal` の欄だけ。プロジェクトごとに分離 |

### 4.1 層と優先度（実装済み: `kotoscope-core::layer`）

| `LayerKind` | 既定の優先度 | スコープ |
|---|---|---|
| Global | 10 | なし |
| Role | 30 | 職種名（engineer / marketing / bizdev） |
| Team | 35 | チーム ID（将来の拡張） |
| App | 40 | アプリ ID（macOS の bundle id、Windows の実行ファイル名を小文字にしたもの） |
| Project | 50 | プロジェクト ID |
| Document | 60 | 文書 ID |
| User | 70 | なし |
| Temporary | 80 | なし（リセットを越えて保存しない） |

値が大きいほど優先される。文脈ごとに利用者が上書きできる設計にする（上書きの仕組みは未実装）。

`ProjectId` は `[a-z0-9][a-z0-9._-]{0,63}` で `..` を含まない。辞書のスコープとファイル名に使うため、意図して厳しくしている。

### 4.2 文脈（`ActiveContext`、実装済みの型）

`ActiveContext` は `project`, `app`, `role`, `document`, `sensitivity` を持つ。`InputSensitivity` は次の3つ。

| 値 | 意味 | 文脈の取得 | 学習 |
|---|---|---|---|
| `Normal` | 通常の入力欄 | する | する |
| `Sensitive` | パスワード・セキュア入力・機密と明示された欄 | しない | しない |
| `Unknown`（既定値） | OS が欄の種類を判断できない | しない | しない |

この規則は `InputSensitivity::allows_learning` と `allows_context_capture` で実装し、テスト済み（`unknown_sensitivity_fails_safe`）。

### 4.3 エラーと終了コード（実装済み: `kotoscope-core::error`）

すべての crate が `KotoError { code: ErrorCode, message, source }` を返す。CLI は `ErrorCode` を終了コードに対応させる（CLI 側は未実装）。

| `ErrorCode` | 文字列 | 終了コード |
|---|---|---|
| InvalidInput | `invalid_input` | 2 |
| NotFound | `not_found` | 3 |
| PolicyDenied | `policy_denied` | 4 |
| LimitExceeded | `limit_exceeded` | 5 |
| Io | `io` | 6 |
| Storage | `storage` | 7 |
| Parse | `parse` | 8 |
| Unsupported | `unsupported` | 9 |
| Conflict | `conflict` | 10 |
| Internal | `internal` | 70 |

番号は付け替えない。追加は末尾にだけ行う。

## 5. ホットパスとバックグラウンドの境界

| | ホットパス（IME プロセス） | バックグラウンド / CLI |
|---|---|---|
| 処理 | 候補の検索と並べ替え、文脈の当てはめ | 走査、抽出、読み生成、辞書生成、学習の反映、エクスポート |
| I/O | しない（読み込み済みのインデックスだけを使う） | する（登録済みのソースと、KotoScope のデータディレクトリだけ） |
| ネットワーク | しない | 通常は使わない。将来の任意ダウンロード（モデル・辞書）は明示操作のときだけ |
| ロック | 待たない（`Arc` の差し替えだけ） | SQLite WAL で読み書きを分ける |
| 失敗したとき | KotoScope の候補を足さずに、エンジンの候補だけを返す（入力を止めない） | 構造化エラーを返す |
| 性能目標 | p95 < 1ms（**目標。未測定**） | 対話的に使える時間（数値目標は未設定） |

ホットパスに入れてはいけないもの: ファイルの読み書き、SQLite への問い合わせ、ネットワーク、プラグイン、AI 文章アクション、長く握るロック、無制限のメモリ確保。

## 6. 将来の音声入力（ASR）との関係（構想。未確定）

音声入力は、まだ着手していない。ここに書くのは、今のコアを音声入力でも使い回せるようにするための設計の方向で、確定事項ではない。

- **ASR エンジンは未選定。** ローカルで動くことを前提にする。通常の入力と同じく、音声を外部に送らない。
- **再利用するもの:**
  - 辞書（層構造、プロジェクト・職種・アプリ別）: ASR の語彙バイアスやホットワードとして渡す。どの形式で渡せるかは、選ぶエンジン次第である。
  - 読み（`kotoscope-reading`）: 表記と読みの対応を、発音の手がかりとして使う。
  - 文脈（`ActiveContext`, `kotoscope-profiles`）: 有効な層を決める規則を、キー入力と共通にする。
  - 学習（`kotoscope-dictionary`）: 利用者が直した結果を、同じ学習の記録に入れる。機密欄の規則（`Normal` 以外は学習しない）もそのまま適用する。
- **分けるもの:** 音声の取り込みと認識は、IME のホットパスとは別のプロセスまたはモジュールにする。
- 音声入力の高度な機能は、商用の候補にも挙がっている（[business-model.md](../business/business-model.md)）。どこまでを Community に入れるかは未確定。

## 7. AI 文章アクションの分離（P2。未着手）

AI 文章アクション（言い換え、要約、敬語化など）は、優先度 P2 の機能である。かな漢字変換とは完全に分ける。

- **明示操作のときだけ動く。** 利用者がショートカットやメニューで呼んだときだけ。変換のたびに呼ぶことはしない。
- **既定でオフ。** 利用者が有効にし、接続先（ローカルモデル、または利用者が設定した外部 API）を自分で選ぶ。
- **送信前のプレビュー。** 外部 API に送る場合は、送る文面と送り先を利用者に見せ、承認を得てから送る。
- **変換経路と別のプロセス・別のモジュール。** ranking と IME フロントエンドは、AI 文章アクションのコードに依存しない。AI 側が失敗しても、通常の入力には影響しない。
- 機密欄（`Sensitive` / `Unknown`）では使えないようにする。
- 外部 API のキーは OS の資格情報ストアに置く予定（未実装）。辞書や設定ファイルに平文で書かない。

## 8. プラグイン境界（未着手）

- プラグインの権限は**既定で拒否**する。ファイルの読み取り範囲、ネットワーク、学習データへのアクセスは、それぞれ利用者が明示的に許可したときだけ与える。権限モデルは `kotoscope-security` に置く予定（未実装）。
- プラグインは**ホットパスに入れない。** プラグインが関われるのは、バックグラウンドでの抽出・読み生成・エクスポートの段だけにする。結果は通常の辞書の層として取り込み、IME プロセスはプラグインのコードを実行しない。
- プラグインの実行形式（別プロセス、WASM など）は**未確定**。

## 9. Community 版と商用のモジュール境界（方針。未確定）

- OSS のコア（この `crates/` のすべてと、将来のネイティブ IME フロントエンド）は `MIT OR Apache-2.0`（[ADR 0006](../adr/0006-license-mit-or-apache.md)、状態 Proposed）。
- **OSS 版を不当に制限しない。** ローカルでの走査、辞書生成、変換、エクスポート、ローカルの学習は Community 版で使える。商用のために、OSS 版の機能をわざと削ったり遅くしたりしない。
- 商用の候補（高度な外部連携、クラウド同期、チーム辞書の管理、法人向け管理、高度な音声入力、サポートなど）は、OSS のコアに依存する**別のリポジトリまたは別の crate** として作る想定である。どれを商用にするか、どこで分けるかは**未確定**。仮説と検証方法は [business-model.md](../business/business-model.md) を参照。
- 商用のモジュールも、通常の入力経路でネットワークを使わないという原則（[ADR 0004](../adr/0004-no-network-on-typing-path.md)）に従う。同期などの通信はバックグラウンドで、利用者が有効にしたときだけ行う。

## 10. 未決事項（TODO）

- [ ] かな漢字変換エンジンの選定と ADR（統合担当）
- [ ] 設定 GUI の技術選定と ADR（統合担当）
- [ ] IME プロセスとバックグラウンドの間の、スナップショットの形式と受け渡し方法
- [ ] ホットパスの性能（p95 < 1ms）の測定方法と結果
- [ ] プラグインの実行形式と権限モデル
- [ ] ASR エンジンの選定（着手時）
- [ ] 依存ライセンス調査の結果を反映する（`docs/research/license-analysis.md`）
