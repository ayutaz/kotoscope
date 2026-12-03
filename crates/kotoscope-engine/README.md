# kotoscope-engine

IME のフロントエンドが使うエンジンです。`kotoscope-protocol` の `Request` を受けて `Response` を返します。

- macOS: `kotoscope-ffi`（C ABI）から 1 セッションで使います。かな漢字変換は Swift 側の AzooKey が行い、
  この crate は KotoScope 辞書の候補（`Lookup`）と学習（`Commit`）と文脈（`SetContext`）を担当します。
- Windows: `kotoscope-server.exe` が `SharedEngine` を 1 つ持ち、接続ごとにセッションを作ります。
  `Key` 要求でエンジン側の入力（`kotoscope-ime` の `Composer`）も動かします。

## 重要な制約：エンジン側の変換は一般文の漢字変換ができません

[ADR-0007](../../docs/adr/0007-kana-kanji-engine-selection.md) のとおり、Windows の汎用かな漢字エンジンは
未確定です。`Key` 要求で動く変換は `kotoscope-ime::DictionaryEngine` で、**KotoScope 辞書にある語と、
ひらがな・カタカナ・英数の形だけ**を出します（「きょうはいいてんき」は漢字になりません）。
`Status` 応答の `general_conversion` が `false`、`Hello` 応答の `server` にも同じ旨を書いています。

## 公開 API

```rust
pub struct EngineOptions { pub data_dir: PathBuf }
impl EngineOptions {
    pub fn new(data_dir: impl Into<PathBuf>) -> Self;
    pub fn resolve(flag: Option<&Path>) -> Result<Self>; // flag > KOTOSCOPE_HOME > OS の既定（CLI と同じ）
}

pub struct SharedEngine;          // 辞書・学習・DB を全セッションで共有（Clone, Send + Sync）
impl SharedEngine {
    pub fn open(opts: EngineOptions) -> Result<Self>;
    pub fn session(&self) -> Engine;
    pub fn reload(&self) -> Result<()>;
    pub fn data_dir(&self) -> &Path;
    pub fn index_version(&self) -> u64;
    pub fn entries(&self) -> u64;
}

pub struct Engine;                // 1 クライアント（入力欄の文脈、preedit、候補窓、入力モード）
impl Engine {
    pub fn open(opts: EngineOptions) -> Result<Self>;   // SharedEngine::open(opts)?.session()
    pub fn handle(&mut self, req: Request) -> Response; // panic しない。失敗は Response::Error
    pub fn take_learning_errors(&mut self) -> Vec<KotoError>;
    pub fn shared(&self) -> &SharedEngine;
    pub fn mode(&self) -> InputMode;
}
pub const SERVER_NAME: &str;      // Hello の server
pub const MAX_LOOKUP_LIMIT: usize; // 200。Lookup の limit はこれで頭打ち
```

## データディレクトリ（CLI と同じ形式）

| ファイル | 書き手 | engine の扱い |
|---|---|---|
| `kotoscope.db` | CLI（scan など）と engine（学習） | `kotoscope-dictionary::Store` で開く。無ければ空の辞書で動き、作らない。学習する語ができたときだけ作る |
| `config.toml` | CLI（`init`） | 読むだけ。`[user] role`（職種辞書）と `[privacy] learning` を使う。検証は CLI と同じ（version 1、既知の role、telemetry = false）。無ければ既定値 |
| `state.json` | CLI（`context activate` / `hint`） | 読むだけ。`active_project` を使う。engine は書かない |

形式の正本は `crates/kotoscope-cli/src/{paths,config,state}.rs` です。

## 要求ごとの動作

| 要求 | 応答 | 動作 |
|---|---|---|
| `Hello` | `Hello` | `protocol_version` が一致しなければ `Unsupported` |
| `SetContext` | `Ok` | `path_hint` があれば、`kotoscope context hint` と同じ規則（正規化したパスを含む、登録済みの最も長い root）でプロジェクトを決める。存在しないパスや未登録の場所は「プロジェクトなし」。`path_hint` が無ければ、その時点の `state.json` の `active_project`。職種は `config.toml` の role（CLI の `active_context` と同じ） |
| `Lookup` | `Candidates` | メモリ上の索引だけを引く（SQLite もファイルも読まない）。読みは `normalize_reading` で正規化し、かなにならない読みは候補なし（エラーではない）。`source` は層の表示形式（`project:<id>`、`user`、`global`、`role:engineer` など）、`annotation` は層の種類 |
| `Commit` | `Ok` | 学習してよいときだけ学習（下記） |
| `Reload` | `Ok` | `config.toml` と DB の層の版（`list_layers`）を見て、変わっていれば索引を作り直して差し替える（`index_version` が 1 増える）。学習の記録が変わっていれば（`kotoscope learning reset` など）読み直す |
| `Status` | `Status` | 有効な層、索引の件数、`index_version`、学習の可否、`general_conversion: false` |
| `Key` | `Composition` | `kotoscope-ime` の `Composer` に渡す。`consumed = false` のときは commit も preedit も変えない。英数キーで直接入力、かなキーでひらがな |
| `Reset` | `Ok` | 入力中の文字列を確定せずに捨てる |
| `SetMode` | `Composition` | 入力モードを直接指定（直接入力にすると確定） |
| `SelectCandidate` | `Composition` | 表示中の候補窓の番号を選ぶ。候補窓が無ければ `consumed = false`、範囲外は `InvalidInput`（状態は変えない） |
| `SetConfig` | `Ok` | `live_conversion`。省略した項目は変えない |
| `CommitComposition` | `Composition` | 表示どおりに確定（フォーカス移動など） |

## 学習の規則

学習（`selections` への記録）は、次をすべて満たすときだけ行います。

1. `SetContext` の `sensitivity` が `Normal`（`Unknown`・`Sensitive` は学習しない。`SetContext` 前は `Unknown`）
2. アプリがパスワード管理ソフトでない（`kotoscope_profiles::learning_allowed`）
3. `config.toml` の `[privacy] learning` が `true`
4. 確定した (読み, 表記) が、いまの文脈で見える **KotoScope 辞書の候補である**

4 により、辞書に無い文字列（一般文、AzooKey の候補、英字の打鍵）は保存しません。保存するのは
「どの候補を何回選んだか」だけで、入力ログになりません。学習は同じ `SharedEngine` の全セッションに
すぐ反映され（メモリ上の記録も更新）、プロジェクトごとに分かれます。

`Key` の経路で学習の保存に失敗しても、確定した文字列はそのままアプリに渡します（入力を止めない）。
失敗は `take_learning_errors` で取り出せます（Windows サーバはエラーコードだけを記録）。

## 通信と記録をしないこと

- 依存に通信できる crate を入れていません。`tests/privacy.rs` が `Cargo.toml` の依存を許可リストと照合し、
  `src/` に `std::net` などが無いことを確かめます。
- 学習できない欄では、何を打っても確定してもデータディレクトリのファイルが 1 バイトも変わらないこと、
  `Normal` の欄でも新しいファイルができず、`selections` に辞書の候補の回数しか入らないことをテストしています。

## 性能（実測）

`cargo run --release -p kotoscope-engine --example latency`（`examples/latency.rs`）。合成辞書 10 万件
（プロジェクト層 9 万件 + global 1 万件、読みは 2〜6 音節）を実際の SQLite に書き、`Engine` を開いて測ります。
`lookup prefix` は読みの 1 文字目から全体まで 1 文字ずつ前方一致（limit 8）、`lookup json` はそれに
要求の JSON 解析と応答の JSON 生成を加えたもの（`ks_engine_call` の中身にあたる）です。

2026-12-03、Apple M4 Max、macOS 26.2、Rust 1.93.1、release（`lto = "thin"`）で 1 回実行した値:

| 測定 | 回数 | p50 | p95 | p99 |
|---|---|---|---|---|
| `lookup prefix` | 8,018 | 2.3 µs | 53.6 µs | 62.1 µs |
| `lookup exact` | 2,000 | 0.58 µs | 1.3 µs | 1.5 µs |
| `lookup json` | 8,018 | 2.7 µs | 48.7 µs | 54.5 µs |
| `key`（ローマ字 1 打鍵） | 4,146 | 0.17 µs | 0.25 µs | 0.29 µs |
| `convert`（Space で変換） | 500 | 57.3 µs | 64.5 µs | 70.4 µs |

索引の作成（`Engine::open`）は 208 ms でした。前方一致の p95 は、1 文字目（約 2,000 件が一致する）の
採点が占めます。実機の IME の中での測定ではありません。

## 既知の制約

- 一般文の漢字変換はできません（上記）。
- 索引は DB の全層（全プロジェクト）を読み込み、文脈で見える層だけを使います。プロジェクトが多いと
  メモリを使います。
- 学習の記録は `selections` 表を読み取り専用の別接続で直接読みます（`kotoscope-dictionary` に一括で
  読む API が無いため。`src/history.rs`）。
- `SelectCandidate` は `kotoscope-ime` に直接選ぶ API が無いため、Down キーを必要な回数送って実現しています。
- `Reload` は呼ばれたときだけ確認します（ファイルの監視はしません）。
- `Hello` の前の要求も受け付けます（Windows ではサーバの接続処理が順序を強制します）。

## 共通化の提案

CLI（`crates/kotoscope-cli`）と engine に同じ処理が重複しています。

- `DataPaths::resolve`、`config.toml` と `state.json` の読み込み、`canonical_dir`（`\\?\` の除去を含む）
  → 小さな crate（例 `kotoscope-datadir`）に移し、両方から使う。
- `Store` に「あるスコープ（または全スコープ）の学習記録を一括で返す」メソッドを足し、
  `src/history.rs` の直接の SQL をやめる。
- `kotoscope-ime::Composer` に `select_candidate(index)` を足し、Down キーの送り込みをやめる。

## テスト

```sh
cargo test -p kotoscope-engine
cargo clippy -p kotoscope-engine --all-targets -- -D warnings
cargo run --release -p kotoscope-engine --example latency
```
