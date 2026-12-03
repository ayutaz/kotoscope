# kotoscope-ranking

キー入力ごとに呼ばれる、候補の検索とランキング（IME のホットパス）。
I/O はしない。辞書の読み込みは呼び出し側が `DictEntry` を渡す。

## 使い方

```rust
use kotoscope_ranking::{CandidateIndex, InMemoryHistory, MatchMode, RankingConfig, SharedIndex};

let shared = SharedIndex::new(CandidateIndex::build(entries));   // 起動時
let idx = shared.load();                                         // キー入力ごと（ロックなし）
let top = idx.lookup("くば", MatchMode::Prefix, &ctx, &history, &RankingConfig::default(), 10);
shared.swap(CandidateIndex::build(new_entries));                 // 辞書を作り直したとき
```

## 情報分離（層の可視性）

`layer_visible(layer, ctx)` が `false` の層は、スコアを計算する前に捨てる。

| 層 | 見える条件 |
|---|---|
| global / user / temporary | 常に |
| project | `scope == ctx.project` |
| app | `scope == ctx.app` |
| role | `Role::parse(scope) == ctx.role` |
| document | `scope == ctx.document` |
| team | 見えない（`ActiveContext` に team が無いため） |

プロジェクト未設定、または未知のアプリでは、global / user / temporary と、一致する role だけで動く。

## スコア式

候補 1 件（読み `r`、表記 `s`、層 `L`）のスコア:

```
score = layer_scale        * priority(L.kind) / 100      // 層の優先度（既定は LayerKind::default_priority）
      + entry_weight_scale * weight                      // DictEntry::weight（[0,1] に丸める。NaN は 0）
      + confidence_scale   * confidence                  // Reading::confidence（同上）
      - reading_rank_penalty * rank                      // 読みが DictEntry::readings の何番目か（0 が最良）
      + learning_weight    * ln(1 + count(r, s))         // 学習回数（対数）
      + role_kind_boost    * [role と kind の相性が良い]
      - [前方一致のみ] * (prefix_penalty + prefix_length_penalty * 余りの文字数)
```

| パラメータ | 既定値 | 意味 |
|---|---|---|
| `layer_priority` | 空（= `default_priority`） | 層の種類ごとの優先度の上書き |
| `layer_scale` | 1.0 | global 10 → 0.1、user 70 → 0.7 |
| `entry_weight_scale` | 0.5 | |
| `confidence_scale` | 0.3 | |
| `reading_rank_penalty` | 0.05 | 読みの順位 1 つにつき |
| `learning_weight` | 0.15 | 1 回で +0.10、10 回で +0.36、100 回で +0.69 |
| `role_kind_boost` | 0.1 | 「少し上げる」 |
| `prefix_penalty` | 2.0 | 学習以外の要素の差（最大 1.6）より大きい。完全一致が前方一致より必ず上に来る |
| `prefix_length_penalty` | 0.02 | 前方一致の中では短い補完を先に |

role と kind の相性（`role_kind_affinity`）:

- Engineer: Library, Type, Function, Command
- Marketing: Brand, Product, BusinessTerm
- BizDev: Organization, Person, BusinessTerm

## 統合と順序

- `build` は `enabled == false` を除く。同じ (表記, 読み) が複数の層にあれば、層ごとに保持する。
  同じ層の重複は 1 件にまとめる（weight → confidence → 読みの順位 の順に良いほうを残す）。
- `lookup` は、見える層の記録だけを採点し、同じ表記は最高スコアの 1 件にまとめる
  （読みが違っても 1 件。`Candidate.reading` と `layer` は勝った記録のもの）。
- 並びはスコア降順、同点は表記の昇順（コードポイント順）。入力の順序には依存しない。
- 空の読み、`limit == 0` は空を返す。読みの正規化はしない（呼び出し側が
  `kotoscope_core::kana::normalize_reading` 済みのひらがなを渡す）。

## 索引の構造と性能

- 一意な読みを辞書順に並べた配列と、読みごとの記録（posting）の連続区間。前方一致は二分探索 1 回で
  連続区間が決まる。表記と層は整数 ID に置き換え、ID の順が文字列の順と一致するようにしてある。
- `lookup` の手間は「前方一致した記録の数」に比例する。上位 `limit` 件は `select_nth_unstable` で選ぶ。
- `SharedIndex` は `arc-swap` で `Arc<CandidateIndex>` を差し替える。読み手はロックを取らない。

計測: `cargo run --release -p kotoscope-ranking --example latency`（10 万件の合成辞書、
打鍵ごとの前方一致 + 変換キーでの完全一致）。criterion: `cargo bench -p kotoscope-ranking`。
