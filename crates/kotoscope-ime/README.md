# kotoscope-ime

ネイティブ IME（Windows TSF の `kotoscope-server`、必要なら macOS InputMethodKit）で共有する
入力状態機械です。ローマ字→かな変換、文節、候補選択、日英モードレス入力を担当します。

- I/O をしません。学習データも保存しません（確定時のコールバックだけを出します）。
- 依存は `kotoscope-core` と `kotoscope-protocol` のみです。

## 重要な制約：一般文の漢字変換はできません

[ADR-0007](../../docs/adr/0007-kana-kanji-engine-selection.md) のとおり、Windows の汎用かな漢字
エンジンは未確定です。それまでの実装 `DictionaryEngine` は次のことしかしません。

- 文節の区切り：左から順に、`CandidateSource`（KotoScope の文脈辞書）が知っている最長の読みを
  1 文節にします。どの辞書語にも当たらないかなの並びは、かなのまま 1 文節にします。
- 各文節の候補：KotoScope 辞書の候補 → ひらがな → カタカナ → 全角英数 → 半角英数（重複は除く）。
- 辞書に無い一般語（例：「きょうはいいてんき」）は **漢字になりません**。

汎用エンジン（karukan-engine、Mozc など）が決まったら、`ConversionEngine` を実装して差し替えます。

## 公開 API

```rust
// 状態機械
pub struct Composer<E: ConversionEngine>;
impl<E: ConversionEngine> Composer<E> {
    pub fn new(engine: E) -> Self;
    pub fn with_config(engine: E, config: ComposerConfig) -> Self;
    pub fn handle(&mut self, ev: &KeyEvent) -> CompositionState;
    pub fn state(&self) -> CompositionState;          // consumed = false
    pub fn phase(&self) -> Phase;                     // Empty / Composing / Converting
    pub fn reset(&mut self) -> CompositionState;      // 確定せずに破棄
    pub fn commit_all(&mut self) -> CompositionState; // アプリからの確定要求・フォーカス移動
    pub fn mode(&self) -> InputMode;
    pub fn set_mode(&mut self, mode: InputMode) -> CompositionState;
    pub fn sensitivity(&self) -> InputSensitivity;
    pub fn set_sensitivity(&mut self, s: InputSensitivity);
    pub fn set_commit_observer(&mut self, o: impl CommitObserver + Send + 'static);
    pub fn config(&self) -> &ComposerConfig;
    pub fn set_live_conversion(&mut self, on: bool);
    pub fn engine(&self) -> &E;
}
pub struct ComposerConfig { pub live_conversion: bool, pub max_preedit_chars: usize,
                            pub candidate_limit: usize, pub page_size: usize }
pub const MAX_PREEDIT_CHARS: usize = 256;
pub trait CommitObserver { fn on_commit(&mut self, reading: &str, surface: &str); } // FnMut(&str, &str) も可

// 変換エンジン
pub trait ConversionEngine {
    fn convert(&self, reading: &str) -> Vec<SegmentCandidates>;
    fn convert_segment(&self, reading: &str) -> Vec<CandidateDto>;
    fn predict(&self, reading: &str, limit: usize) -> Vec<CandidateDto>;
    fn convert_ascii(&self, typed: &str, limit: usize) -> Vec<CandidateDto>; // 日英モードレス用
}
pub trait CandidateSource {
    fn lookup(&self, reading: &str, prefix: bool, limit: usize) -> Vec<CandidateDto>;
    fn lookup_ascii(&self, typed: &str, limit: usize) -> Vec<CandidateDto>;
}
pub struct DictionaryEngine<S: CandidateSource>;
pub struct MemorySource; // BTreeMap の小さな CandidateSource（テスト・ベンチ・デモ用。本番の辞書ではない）

// 部品
pub mod romaji { pub fn feed(..); pub fn flush(..); pub fn romaji_to_kana(&str) -> String;
                 pub fn kana_to_romaji(&str) -> String; pub const TABLE: &[(&str, &str)]; }
pub mod width  { pub fn to_fullwidth_ascii(..); pub fn to_halfwidth_katakana(..); pub fn cycle_ascii_case(..); }
```

## キー操作

| 状態 | キー | 動作 |
|---|---|---|
| 空 | 文字 | 入力開始（Shift+英字で始めると英字のまま入力） |
| 空 | Enter / Space / Backspace / 矢印 / Tab / F6〜F10 など | `consumed = false`（アプリへ渡す） |
| 入力中 | 文字 | ローマ字→かな。未確定の子音は英字のまま表示（`k`, `ky`） |
| 入力中 | Space / Shift+Space | 変換（英字入力中は空白を入れる） |
| 入力中 | Enter | 確定 |
| 入力中 | Backspace / Delete | 1 文字削除（未確定の子音を先に消す） |
| 入力中 | Escape | 全消去 |
| 入力中 | Left / Right / Home / End | カーソル移動 |
| 入力中 | Tab | 予測候補（辞書の前方一致＋英字の前方一致） |
| 入力中・変換中 | F6 / F7 / F8 / F9 / F10 | ひらがな / カタカナ / 半角カタカナ / 全角英数 / 半角英数（F9・F10 は押すたびに小文字→大文字→先頭大文字） |
| 変換中 | Space / Down / Tab | 次候補（最初の 1 回で候補窓を開く） |
| 変換中 | Shift+Space / Up / Shift+Tab | 前候補 |
| 変換中 | PageDown / PageUp | 候補ページ移動 |
| 変換中 | Left / Right / Home / End | 文節フォーカス移動 |
| 変換中 | Shift+Left / Shift+Right | 文節を縮める / 伸ばす（後ろは再変換） |
| 変換中 | Escape / Backspace | 入力中に戻る |
| 変換中 | 文字 | 確定してから新しい入力を始める |
| すべて | Ctrl / Meta 付きのキー | `consumed = false`（ショートカットを奪わない） |
| すべて | ToggleInputMode / Eisu / Kana | 直接入力 ⇄ ひらがな。直接入力に切り替えるときは確定する |

機密欄（`set_sensitivity(InputSensitivity::Sensitive)`）では入力中の文字列を確定せずに破棄し、
すべてのキーを `consumed = false` にします（`CompositionState::mode` は `Direct`）。

## ローマ字テーブル

KotoScope のために書いたテーブルです（Mozc などのテーブルファイルは使っていません）。
ヘボン式・訓令式、拗音、`nn` / `n'` / `xn`、子音の重ねによる促音（`kka` → `っか`、`tch` → `っち`）、
`x`・`l` で始まる小書き、`-` → `ー`、`,` `.` → `、` `。`、`[` `]` → `「` `」`、`/` → `・`、
`z/` `z.` `z,` `z-` `zh` `zj` `zk` `zl` などの記号に対応します。変換できない文字（数字など）は
そのまま残ります。

## 日英モードレス入力と誤爆防止

1. Shift+英字で始めた入力は、確定まで英字のまま入力します（Space は空白）。
2. ローマ字として変換できない英字（`kubernetes` → `くべrねてs` の `r` や末尾の `s`）が残った
   ときだけ、その周辺を英単語の文節にします。正しいローマ字だけの入力（`make` → `まけ`）は
   英単語の文節になりません。
3. 英単語の範囲は、`convert_ascii` で完全一致する最長の語（`kubernetes` → `Kubernetes`）です。
   辞書に無ければ、句読点・数字・前の文節で区切った英字の並びを範囲にします。
4. 候補の順：辞書の正式表記（完全一致）→ 入力どおりの英字 → 辞書の前方一致 → 全角英字 → かな混じり表示。
5. 入力全体が 3 文字以上の正しいローマ字で、英字辞書に完全一致するとき（`make` → `Make`）は、
   かなの候補の **後ろ** に英字の候補を足します。
6. 前方一致（`kube` → `Kubernetes`）は Tab の予測候補でだけ出します。

例：`kubernetesnosettei` + Space → `[Kubernetes][の][設定]`（辞書に `kubernetes`、`せってい` がある場合）。

## ライブ変換

`ComposerConfig::live_conversion`（既定 off）を on にすると、入力中に第 1 候補を preedit に表示します
（ひらがなモードで、カーソルが末尾にあるときだけ）。Enter で表示どおりに確定します。

## 学習フック

`set_commit_observer` で、確定した文節ごとに `on_commit(reading, surface)` を呼びます。
学習するかどうかは呼び出し側が `InputSensitivity::allows_learning()` などで決めます。
この crate は何も保存しません。

## 性能

`cargo bench -p kotoscope-ime`（criterion）。`handle` 1 回ごとの p50 / p95 / p99 も表示します。
目標は p95 < 1 ms です。

## 既知の制約

- 一般文の漢字変換はできません（上記）。
- 英単語の範囲が辞書に無いとき、ローマ字の語と英字がつながっていると全体を英単語とみなします
  （`watashihakubernet` など）。Shift+Left / Right で直せます。
- 長さの上限（既定 256 文字）を超えた文字は黙って無視します。
- 入力中に Shift+英字を打つと、その後は確定まで英字入力になります。
