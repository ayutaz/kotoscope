# 競合調査：新興の日本語IMEと間接競合

- 調査日：2026-12-03
- 対象：KotoScope（業務コンテキストを理解するローカルファーストの日本語IME。Git リポジトリや業務文書から専門用語と読みを抽出し、プロジェクト別辞書を自動生成する）
- 方法：公式サイト、GitHub（`gh api repos/...`、`releases`、`issues`）、公式ドキュメント、窓の杜などの報道を WebSearch / WebFetch で確認した。
- 表記の決まり：
  - 「不明」：公式の資料に記載が見当たらない項目。
  - 「確認できず」：存在や機能そのものを一次情報で確認できなかったもの。
  - GitHub Stars は、すべて 2026-12-03 に `gh api` で取得した値。
  - 精度・速度の数値は、断りがない限り各作者による自己計測。
  - 推論速度とメモリ使用量は、大半の製品で公式の数値が無い。
  - 「二次情報」と書いたものは、報道や第三者の記事による確認で、公式の資料では確かめていない。

---

## 要約

1. **「文書から辞書を自動生成する」は、大手が2027年2月に出す。** ジャストシステムは 2026-11-25 に、次期 ATOK の「ATOK辞書ジェネレーター」を発表した。ローカルLLMで「パソコンで利用中の文書ファイルから専門用語や固有名詞を自動的に抽出」し、スケジュールに沿って辞書を定期的に作り直し、ATOK Sync One で4つのOSに同期する。Windows 版は 2027年2月、ほかのOSでの辞書利用は 2027年夏以降。フォルダやプロジェクトの指定、辞書の切り替えは発表に書かれていない。（https://www.justsystems.com/jp/news/j20261125b.html ）
2. **「リポジトリから辞書を作り、プロジェクトごとに出し分ける」は、OSS で既に実装されている。** Kanade IME（owayo/kanade-ime、MIT、2026-11-14 公開、Stars 0）は、承認したフォルダのソースから識別子を抽出してプロジェクト辞書を作る。ファイル変更を監視して更新し、登録したアプリにだけ候補を出す。識別子ごとに読みを上書きでき、開発用語 663 件の読みを同梱している。対象はコードの識別子だけで、操作は CLI。まだ利用者はほとんどいない。
3. **外部で作った辞書をIMEに流し込む口も、既にある。** Mozkey（Mozc のフォーク、Stars 1,082）は外部の TSV 辞書を動的に読み込み、「Git や業務システム、自作スクリプトによる TSV の管理・生成とも連携」できると README に書いている。辞書を作る部分は利用者に任せている。
4. **新興の LLM 系 IME は、ほぼ同じ部品で作られている。** Mozc の辞書でラティスを作り、zenz / Zenzai か独自の小型モデルを llama.cpp で動かして並べ替える構成が主流（Meltype、Sweet IME、Asteria、Kanade、Beki IME、Mozkey、azooKey）。変換精度だけでは差がつきにくい。数 M〜数十 M パラメータの自作モデルで zenz-small に迫ると自称する製品（shunti IME）も出ている。
5. **アプリ別プロファイルは、もう当たり前の機能。** Meltype、Beki IME、Sweet IME、rakukan、Espanso、VoiceInk、superwhisper、Wispr Flow、Typeless、Raycast が、アプリ単位の切り替えを持つ。プロジェクト単位で辞書を切り替えるのは Kanade IME だけで、それもアプリ単位との組み合わせ。
6. **文脈で候補を選ぶ方式も広がっている。** azooKey のプロフィールプロンプト、Karukan の変換ペルソナ、Sumibi（前後 6 行を LLM へ）、iroha（カーソル手前の文章を LLM へ）、Asteria、Kanade、shunti、Mozkey（直前の文脈）。
7. **音声入力の製品は、文脈認識が最も進んでいる。** Wispr Flow は IDE に見えている変数名・関数名・ファイル名を拾い、修正から辞書を自動で学び、チームで辞書を共有できる。Aqua Voice も画面から変数名やプロジェクト名を拾い、CLI で辞書を書き換えられる。ただし、どれも「その場で画面に見えている語」か「手動・修正からの学習」で、リポジトリや文書を事前に解析して読み付きの辞書を作る製品は無かった。クラウド処理が前提の製品が多い。
8. **結論：KotoScope の差別化は、個々の機能としては既に実装か発表がされている。残っているのは組み合わせと、使い勝手の質。** 空白は次のとおり（詳しくは最後の節）。
   - コードと業務文書の両方から、用語と読みを抽出すること（Kanade はコードのみ、ATOK は文書のみで、まだ提供前）。
   - Git のリポジトリやブランチに連動して、辞書を自動で切り替えること（どれも確認できず）。
   - 英字略語・社内造語の読みを推定する質（Kanade は同梱 663 件と手動の上書き、ATOK は不明）。
   - リポジトリにある辞書をチームで共有すること（IME では確認できず）。
   - 音声入力ツールに辞書を書き出すこと（どれも確認できず）。

---

## 重点項目の比較表

| 製品 | 種類 | リポジトリ・文書から辞書を自動生成 | アプリ／プロジェクトごとの切り替え | カスタム語彙・文脈 | チーム辞書 | 処理場所 |
|---|---|---|---|---|---|---|
| **ATOK（次期、2027-02〜）** | IME | **あり（PC内の文書。コードは不明）** | 不明 | LLM で同音語を判別 | Sync One は個人の同期（組織配布は確認できず） | ローカルLLM＋同期はクラウド |
| **Kanade IME (owayo)** | IME | **あり（コードの識別子のみ）** | **プロジェクト辞書を登録アプリにだけ出す** | 識別子の読みを上書き、直前 40 文字 | 確認できず | ローカル |
| Mozkey | IME | なし（外部 TSV を動的に読み込む） | 確認できず | 前後の文脈を Zenz へ | 共有 TSV で代用可 | ローカル |
| azooKey-Desktop | IME | なし（Tuner が画面の文章から言語モデルを学習） | なし | プロフィールプロンプト、左側の文脈 | なし | ローカル（LLM 変換は任意でクラウド） |
| Meltype | IME | なし（GitHub の Issue/PR タイトルを `#番号` で候補に出す） | アプリごと4モード | ユーザー辞書、固有名詞ファイル | 確認できず | ローカル（GitHub 連携は任意） |
| Beki IME | IME | なし | 実行ファイルのパスごと | ユーザー辞書 | 確認できず | ローカル |
| Sweet IME | IME | なし | `apps.txt`（Windows） | ユーザー辞書 | 確認できず | ローカル（Simeji クラウドは任意） |
| Asteria | IME | なし | 学習を除外するアプリのみ | ユーザー辞書、直前の文 | 確認できず | ローカル |
| Karukan | IME | なし | なし | 変換ペルソナ、周辺テキスト | 確認できず | ローカル |
| Sumibi | Emacs IME | なし | メジャーモード・拡張子で除外 | 前後 6 行を LLM へ | 確認できず | クラウド LLM（ローカル LLM も可） |
| shunti IME | IME | なし | なし | 前後の文脈 | なし | ローカル（通信機能なし） |
| rakukan | IME | なし | アプリごとの IME オン／オフ | LLM に文脈 | なし | ローカル |
| iroha | IME | なし | AI 編集を除外するアプリのみ | カーソル手前の文章を LLM へ | なし（個人の同期のみ） | ローカル（AI 変換は任意でクラウド） |
| Copilot Keyboard | IME | なし（Bing の動向から毎月語彙を配る） | 不明 | 記載なし | 記載なし | 不明 |
| Wispr Flow | 音声入力 | なし（見えている語を拾う） | Styles | 修正から自動学習、IDE の変数名 | **あり** | クラウド |
| Aqua Voice | 音声入力 | なし（CLI で書き換え可） | 不明 | 画面の語を拾う | **あり** | クラウド |
| VoiceInk | 音声入力 | なし | Modes（アプリ・URL） | Auto Learn（置換） | なし | ローカル中心 |
| superwhisper | 音声入力 | なし（CLI で書き換え可） | Modes | 手動のヒント | 確認できず | ローカル・クラウド |
| Typeless | 音声入力 | なし | アプリごとの口調 | 修正から登録（iPhone） | 記載なし | クラウド |
| Raycast | ランチャー | なし | Auto Styling | 手動 50 語まで | Snippets のみ | クラウド（音声） |
| Espanso | テキスト展開 | なし | `filter_title` などで切り替え | なし | ファイルで配布 | ローカル |
| TextExpander | テキスト展開 | なし | アプリを除外 | なし | **あり** | クラウド |
| Shodo | 校正 | なし | なし | 表記ゆれ、My辞書 | **あり** | クラウド |
| 文賢 | 校正 | なし | 辞書を手動で切り替え | カスタム辞書 | **あり** | クラウド |

---

## 第1部：新興の直接競合（日本語IME）

### 名前を挙げた対象の存在確認

| 名前 | 結果 | 実体 |
|---|---|---|
| Meltype | 確認できた | https://github.com/yksr-melt/Meltype |
| BekiIME | 確認できた | https://nyk2.sakura.ne.jp/BekiIME/ （ソース非公開） |
| Sweet IME | 確認できた | https://github.com/frost-1256/sweet-ime |
| Kanade IME | 確認できた（同名が3つ） | 本命は https://github.com/owayo/kanade-ime 。ほかに MoomA-0750/kanade-ime、nkyossi/kanade-ime-android |
| Asteria | 確認できた | https://github.com/aruiki/Asteria-Japanese-IME （アステリア株式会社の「ASTERIA Warp」とは無関係） |
| Karukan | 確認できた | https://github.com/togatoga/karukan |
| Sumibi | 確認できた | https://github.com/kiyoka/Sumibi |
| Yume-IME | 確認できた | https://github.com/cyan-cs/yume-ime （ゲーム辞書「Yume2kki_IMEDictionary」とは別物） |
| shunti IME | 確認できた | https://github.com/shuntilettuce/Japanese-IME-for-HarmonyOS-next （リポジトリ名に「shunti」は無く、Web 検索で特定） |

### 1-1. Kanade IME（owayo/kanade-ime）：最も重なる競合

- 概要：選んだ言葉を覚える日本語 IME。ローカル AI「Tsumugi」が文脈に合う候補を選ぶ。https://github.com/owayo/kanade-ime
- 対応OS：macOS（Apple Silicon）、Windows x64。Linux と Intel Mac は対象外。
- ライセンス：MIT。使用言語：Rust。
- アーキテクチャ：Mozc ワーカーが候補を作り、llama.cpp の推論ワーカー（別プロセス）で Tsumugi が採点する。形態素解析器 hasami で訂正学習を判定し、学習・プロジェクト辞書の読みを正規化する。https://github.com/owayo/kanade-ime/blob/main/docs/architecture.md
- 使用モデル・サイズ：Tsumugi 26.11.107（約 2,806 万パラメータ、GGUF 66.5MB、CPU で動作）。
- 推論速度：最初の候補表示から更新終了まで、中央値 92ms、p95 165ms（26.11.120-preview.14）。
- 精度：6,600 件の一発変換正解率が 53.67%（Tsumugi 無効）から 74.85%（有効）に上がる。
- メモリ使用量：不明。
- 日英モードレス：なし（半角/全角などで切り替える）。外来語の読みから英字は出せる（「まんでー」→ Monday）。
- ライブ変換：未提供（文書に明記）。
- アプリ別プロファイル：学習から除外するアプリを設定できる。プロジェクト辞書はアプリ単位で有効にする。
- **プロジェクト認識と動的辞書**（`docs/usage.md` の「プロジェクト辞書」節で本調査でも一次確認）：
  - `kanade-indexer approve <名前> <フォルダ> <アプリID>` でフォルダを承認すると、astro-sight（同じ作者のコード解析器。`scan_symbols` / `split_identifier`）がソースから識別子を抽出し、プロジェクト辞書を作る。
  - `watch` で OS のファイル通知を受けて再索引する。解析に失敗したら直前の索引を残す。Windows では通知を使えず、手動で `index` する。
  - `CacheRequest` のような複合語や `Utf8` のような英数字名に対応する。読みは `reading` で上書きでき、同梱の読み（開発用語 663 件）より優先される。
  - 設定 `project_dictionary` を有効にすると、登録したアプリにだけ候補を出す。対象アプリは最大 64。
  - 指定外のフォルダは走査しない。承認を解除すると生成した辞書を消す。
  - https://github.com/owayo/kanade-ime/blob/main/docs/usage.md
  - https://github.com/owayo/kanade-ime/blob/main/docs/dictionary-management.md
- 文脈：キャレット直前の最大 40 文字。URL、パス、認証情報らしい文字列は渡さない。
- 業務文書（Markdown、Word など）からの抽出：確認できず。
- 外部サービス連携・音声入力・チーム辞書：確認できず。入力内容は外部に送らない。
- 価格：無料。
- GitHub Stars：0（2026-12-03）。作成は 2026-11-14。
- リリース頻度：計 8 回。最近は v26.12.100（12/03）、v26.11.120-preview.14（11/29）、preview.11（11/23）。
- 主な不具合（いずれも closed、作者自身の登録が中心）：配布版の推論が手元のビルドより約 4 割遅い（#37）、macOS で Mozc ワーカーが再起動を繰り返す（#83）、Windows のサインイン直後に入力できるまで時間がかかる（#69）。https://github.com/owayo/kanade-ime/issues
- ユーザーの不満：外部ユーザーの声は確認できず。
- 再利用できる技術：承認型のプロジェクト索引の設計（承認・監視・アプリ範囲・取り消し）、識別子を分割して読みを付ける方法、astro-sight との連携。いずれも MIT。

同名の別物：
- MoomA-0750/kanade-ime：Samsung DeX の物理キーボード向け Android IME（Windows、Linux 版もある）。MIT。Mozc 辞書と zenz v3.2-xsmall。ReazonSpeech と parakeet-ja / whisper による音声入力あり。Stars 0。https://github.com/MoomA-0750/kanade-ime
- nkyossi/kanade-ime-android：Esrille の Hiragana IME をもとにした、AI を使わない Android キーボード。Apache-2.0、Stars 0。https://github.com/nkyossi/kanade-ime-android

### 1-2. Meltype（yksr-melt/Meltype）

- 概要：日本語と英語を自動で判別する IME。半角/全角キーを押さずに打てる。https://github.com/yksr-melt/Meltype
- 対応OS：Windows 10/11（ARM64 は 11 のみ）、Mac、Linux（IBus / fcitx5）、TTY。Android はプレビュー版。https://github.com/yksr-melt/Meltype/blob/main/docs/README.md
- ライセンス：GPL-3.0。使用言語：主に C#（ほかに C++、Kotlin、TypeScript、Python、Swift）。
- アーキテクチャ：Windows には TSF の「Meltype IME」と、単体変換ボックス「Meltype キーボード」がある。同梱の `llama-server`（CPU 版、127.0.0.1）で Zenzai を動かす。GPU 版（Vulkan / CUDA）も指定できる。https://github.com/yksr-melt/Meltype/blob/main/docs/WINDOWS.md
- 変換エンジン：v1.6.0 から全OSで Mozc と Zenzai。https://forest.watch.impress.co.jp/docs/news/2156892.html
- 使用モデル：zenz-v3.2-small を同梱。モデルサイズ、推論速度、メモリ：不明。
- 日英モードレス：あり（中核機能）。例：`kyouhagoogledekensaku` → 「今日はgoogleで検索」。
- ライブ変換：あり（デスクトップ版は既定 ON）。https://github.com/yksr-melt/Meltype/blob/main/docs/USAGE.md
- アプリ別プロファイル：あり。一般／コード／ゲーム／OFF の 4 モード。コードモードでは、コメント（`//` `#` `--` など）と文字列の中だけ日英を判定する。Claude Code、Gemini CLI、Codex の入力行も判定し、`/command`、`$skill`、`@file` はそのまま入る。入力欄ごとのモードも記憶する。
- プロジェクト認識：部分的。GitHub 連携（任意）で、設定したリポジトリの `#番号` を api.github.com に問い合わせ、Issue / PR のタイトルを候補に出す。リポジトリの中身から辞書は作らない。https://github.com/yksr-melt/Meltype/blob/main/SECURITY.md
- 辞書：分類付きのユーザー辞書、`dictionaries/propernouns.txt`、定型文、任意で Mozc-UT 辞書、「リアルタイム敬語変換」。
- 外部サービス連携：GitHub、Discord Rich Presence、GitHub Releases による自動更新。
- 音声入力・チーム辞書：確認できず。
- 価格：無料。
- GitHub Stars：1,816。
- リリース頻度：2026-10-05 の公開から計 33 回。最近は v1.8.0-pre.2（11/28）、v1.7.1（11/21）、v1.7.0（11/20）、v1.6.0（11/14）。公開時の報道：https://forest.watch.impress.co.jp/docs/news/2149926.html
- 主な不具合：Issue 番号は 2,700 超。「誤判定」は closed 220 / open 41、「不具合」は closed 201 / open 108。例：「紙はA3…」が「神は…」になる（#2701）、Linux で画面ロック解除後に入力できない（#2712）、Claude Code のプロンプトで毎回英数になる（#1974）。https://github.com/yksr-melt/Meltype/issues
- ユーザーの不満：日英の誤判定とアプリごとの互換性。分野別・ジャンル別の辞書を求める要望が出ている（#2333、#1181、#1870）。https://github.com/yksr-melt/Meltype/issues/2333
- 再利用できる技術：コメントと文字列だけを判定するコードモード（`docs/dev/CODE_INPUT.md`）、日英判定、ブラウザで実 IME をテストする仕組み（`tools/ime-tests`）。GPL-3.0 なので流用ではなく設計の参考に留める。

### 1-3. Beki IME（冪）

- 公式：https://nyk2.sakura.ne.jp/BekiIME/ 。個人開発。GitHub は確認できず、ソースは非公開と見られる。
- 対応OS：Windows 11。
- ライセンス・価格：フリーソフト、独自 EULA。https://nyk2.sakura.ne.jp/BekiIME/licenses.html / https://forest.watch.impress.co.jp/docs/review/2161379.html
- 使用言語：不明（同梱物に Swift ランタイムと AzooKeyKanaKanjiConverter、llama.cpp があるため Swift を含むと推定）。
- 変換エンジン：開発者は「独自かな漢字変換エンジン」「Mozc 由来 291 万語辞書」と説明。ライセンスページには Zenzai モデルと azooKey 標準辞書があり、更新履歴にも「Zenzai で前後の文脈を使う」とある。https://nyk2.sakura.ne.jp/BekiIME/updates.html
- モデルサイズ：変換モデルは不明。翻訳用に CAT-Translate 0.8B（約 528MB）と Hy-MT3 1.8B（約 1,348MB）を別途取得できる（PC 内で処理）。https://nyk2.sakura.ne.jp/BekiIME/guide-writing.html
- 推論速度・メモリ：不明。インストーラーは 196.1MB。
- 日英モードレス：一部（試験機能の「一時的英語モード」。IT 企業名・製品名を含む英単語辞書約 1 万語）。https://nyk2.sakura.ne.jp/BekiIME/guide-input.html
- ライブ変換：あり（既定 ON）。予測補完もある。
- アプリ別プロファイル：あり。実行ファイルのフルパスで照合し、IME の ON/OFF、入力プロファイル、外観テーマを割り当てる。https://nyk2.sakura.ne.jp/BekiIME/guide-settings.html
- プロジェクト認識：確認できず。
- 辞書：ユーザー辞書（品詞 5 種、優先度 3 段階）、MS-IME / Google 日本語入力形式の取り込み、言い換え辞書など。
- その他：校正支援、手書き認識、多言語翻訳。
- 外部連携：Google 検索のキー割り当て、更新確認。音声入力・チーム辞書：確認できず。
- GitHub Stars：該当なし。
- リリース頻度：ほぼ毎日（最新 v0.67.0.1194、2026-12-03。最古の記録は 2026-10-24）。
- 主な不具合：公開の Issue 管理は確認できず。窓の杜のレビューでは、「MS IME風」プリセットで変換／無変換キーの設定が消えることと、誤変換の例が挙がっている。
- 再利用できる技術：実行ファイルのパスで照合し、入力・外観・ON/OFF を分けて持つアプリ別プロファイルの設計。

### 1-4. Sweet IME（frost-1256/sweet-ime）

- 概要：「高速軽量な日本語IME」。https://github.com/frost-1256/sweet-ime
- 対応OS：Windows 10/11、macOS 15 以降、Linux（fcitx5）、Android 10 以降。
- ライセンス：MIT（辞書は Mozc OSS と SudachiDict、AI モデルは CC BY-SA 4.0 で同梱しない）。使用言語：主に Rust。
- アーキテクチャ：Mozc 辞書と SudachiDict でラティスを探索し、Rust ネイティブの GPT-2 推論（INT8、AVX2 / NEON、KV キャッシュ）で並べ替える。llama.cpp は使わない。https://github.com/frost-1256/sweet-ime/blob/main/docs/ADVANCED.md
- 使用モデル・サイズ：zenz v3.1 xsmall（約 100MB、既定）、sweet-zenz v1.2 small（約 380MB、技術用語やネット用語向けに追加学習）。
- 推論速度：ラティスのみ平均 0.13ms、xsmall 併用で平均 4.6ms（最大 19.2ms）、small 併用で平均 14.2ms（最大 81.5ms）。
- メモリ：辞書のみ約 100MB、xsmall 約 250MB、small 512MB 以上。
- 日英モードレス：一部（Shift で英単語、文中の英単語と URL を扱う）。ライブ変換：あり。
- アプリ別プロファイル：`apps.txt` でアプリ別の初期モード（Windows のみ）。
- プロジェクト認識：確認できず。
- 辞書：`user_dict.tsv`（Mozc / MS-IME 形式を取り込める）、学習履歴、プライベートモード。
- 外部連携：Simeji クラウド変換（任意、既定オフ）。音声入力・チーム辞書：確認できず。
- 価格：無料。GitHub Stars：43。
- リリース頻度：2026-11-21 の作成から計 97 回（12/03 だけで3回）。
- 主な不具合：fcitx5 で SEGV（#126、#127）、Android 版のクラッシュ（#156）、「感じ」と「漢字」の誤り（#153）、同意を取り消してもキャッシュのため送信されうる（#165）。https://github.com/frost-1256/sweet-ime/issues
- 再利用できる技術：llama.cpp を使わない軽量 GPT-2 推論、AJIMEE-Bench の評価 CLI（MIT）。

### 1-5. Asteria（aruiki/Asteria-Japanese-IME）

- 実体：日本語 IME。提供は stemstudio.jp。https://github.com/aruiki/Asteria-Japanese-IME / https://www.stemstudio.jp/asteria
- 対応OS：Windows 10 1809 以降 / 11（64bit）。
- ライセンス：AGPL-3.0（Mozc 部分は BSD-3-Clause）。使用言語：主に Rust（設定画面は Tauri）。
- アーキテクチャ：TSF の DLL と常駐する `asteria-server`。Mozc がラティス候補を作り、LLM が前の文を読みながら採点し直す。https://github.com/aruiki/Asteria-Japanese-IME/blob/main/docs/USER_GUIDE.md
- 使用モデル：Standard は Genmai-310M と TinySwallow-1.5B の2段構成。GPU の Low は zenz-v2.5-medium。https://github.com/aruiki/Asteria-Japanese-IME/blob/main/docs/PERFORMANCE.md
- サイズ：本体約 1.6GB（NVIDIA 用の部品で +約 0.5GB）。
- 推論速度（RTX 3060）：GPU Standard は中央値 65ms / p95 87ms、CPU Low は中央値 287ms / p95 428ms。
- メモリ：GPU Standard は RAM 488MB と VRAM 増分 1,655MB、CPU Low は 596MB。要件は RAM 8GB・VRAM 3GB 以上。
- 精度（自社計測）：文脈で決まる同音語 300 問で 91%（Google 日本語入力 45%、MS-IME 48%）。
- 日英モードレス：一部（`githubnipusshusuru` → 「GitHubにプッシュする」）。ライブ変換：あり（既定オフ）。
- アプリ別プロファイル：学習を除外するアプリのみ。プロジェクト認識：確認できず。
- 辞書：ユーザー辞書、文脈つき学習（最大 2,000 件）、他社形式の取り込み（仕様）。https://github.com/aruiki/Asteria-Japanese-IME/blob/main/docs/SPEC.md
- 外部連携：なし（完全オフライン。クラウド LLM と音声入力は対象外と仕様に明記）。チーム辞書：確認できず。
- 価格：無料。GitHub Stars：7。
- リリース頻度：高い（v5.7.0 12/03、v5.6.x 12/01〜02、v5.4.0 11/25）。
- 主な不具合：「重い問題」（#246）、英訳候補が上位に入り込む（#208）。https://github.com/aruiki/Asteria-Japanese-IME/issues
- ユーザーの不満：重さ、GPU への依存、候補が汚れること。
- 再利用できる技術：ラティスと LLM 再採点の組み合わせ、締め切りを過ぎた推論の差分更新、精度評価セット（`docs/verification`）。AGPL なので設計の参考に留める。

### 1-6. Karukan（togatoga/karukan）

- 概要：Linux と macOS 向けのニューラルかな漢字変換 IME。https://github.com/togatoga/karukan
- 対応OS：Linux（fcitx5）、macOS（InputMethodKit）。openSUSE と AUR にパッケージあり。
- ライセンス：README は MIT OR Apache-2.0（GitHub の判定は Apache-2.0）。使用言語：Rust（macOS 側は Swift）。
- アーキテクチャ：`karukan-engine`（ローマ字変換と llama.cpp 推論）、`karukan-im`（ステートマシンと JSON-RPC サーバー）、各フロントエンド、`karukan-cli`（辞書ビルド、AJIMEE-Bench、HTTP サーバー）。
- 使用モデル：jinen-v2-small（Qwen3、109M、Q8 で 117MB、既定）、jinen-v2-xsmall（36M、39MB）。https://github.com/togatoga/karukan/blob/main/docs/configuration.md
- 推論速度：許容遅延 100ms（超えると軽量モデルへ）、変換は 500ms で打ち切り。実測値とメモリは不明。
- 日英モードレス：確認できず。ライブ変換：あり。アプリ別プロファイル：確認できず。プロジェクト認識：なし。
- **カスタム語彙・文脈**：「変換ペルソナ」。`persona = "プログラミング"` と書くと、その文字列が毎回モデルの文脈の先頭に付く（例：くろーど → Claude、らすと → Rust）。周辺テキストも使う。https://github.com/togatoga/karukan/blob/main/docs/persona.md
- 辞書：`user_dicts/` に置いたファイルを自動で読み込む（Mozc TSV とバイナリを混在可）。https://github.com/togatoga/karukan/blob/main/docs/user-dictionary.md
- 外部連携：初回に Hugging Face からモデルを取得。音声入力・チーム辞書：確認できず。
- 価格：無料。GitHub Stars：807。
- リリース頻度：GitHub Release は v0.1.0（2026-02-23）の1件のみ。開発はコミットで継続（最終 push 11/26）。
- 主な不具合：Fcitx 5 が落ちる（#20、open）、macOS の英数・かなショートカット（#49）、jinen モデルのライセンス（#108）。https://github.com/togatoga/karukan/issues
- 再利用できる技術：`karukan-engine` crate、`karukan-dict build`（Mozc TSV からバイナリ辞書）、ペルソナを文脈に入れる方式。プロジェクトごとにペルソナを差し替えるだけでも、KotoScope の「プロジェクト文脈」の簡易版になる点に注意。

### 1-7. Sumibi（kiyoka/Sumibi）

- 概要：Emacs 用の AI IME（モードレス）。https://github.com/kiyoka/Sumibi
- 対応OS：Emacs 29 以上（Windows / Linux / macOS）。
- ライセンス：GPL-3.0。使用言語：Emacs Lisp（ツールは Python）。
- アーキテクチャ・モデル：外部の LLM API を呼ぶ（OpenAI、Gemini、DeepSeek、OpenAI 互換、ローカルの LM Studio）。推奨は gpt-5.1 と gemini-2.0-flash（2025-11 時点）、ローカルの既定は gemma-4-e4b。
- 推論速度：実用の基準を 2 秒以内に置く。MLX 版 gemma-4-26b-a4b は中央値 2.12 秒。メモリ：不明。
- 日英モードレス：あり（Ctrl-J で変換）。ライブ変換に相当：Ambient 変換（助詞や句読点をきっかけに自動変換）。https://github.com/kiyoka/Sumibi/blob/main/AMBIENT.md
- アプリ別：Ambient 変換をメジャーモードや拡張子ごとに除外できる。
- 文脈：カーソル前後 6 行（既定）を LLM に送る。プロジェクト認識：なし。
- 辞書：SKK-JISYO.L 由来の同音異義語辞書、変換履歴、英単語辞書。ユーザー辞書は確認できず。https://github.com/kiyoka/Sumibi/blob/main/FAQ.md
- 外部連携：LLM API（入力と前後の行を送る）。音声入力・チーム辞書：確認できず。
- 価格：無料（API は従量課金）。GitHub Stars：67。
- リリース頻度：v6.2.0（2026-07-19）、v6.1.0（05/16）、v6.0.0（04/08）。
- 主な不具合：Gemini のセーフティフィルタの誤検知（#173）など。https://github.com/kiyoka/Sumibi/issues
- 再利用できる技術：LLM 変換のベンチマーク（`benchmark/`、AJIMEE-Bench、エラー率と速度・費用）、変換開始の判定方式。

### 1-8. Yume-IME（cyan-cs/yume-ime）

- 概要：Windows 向けの辞書方式 IME。https://github.com/cyan-cs/yume-ime / 解説：https://zenn.dev/cyan_cs/articles/296594bfcdb3a4
- 対応OS：Windows 10/11（x64、TSF）。ライセンス：MIT。使用言語：C++20。
- アーキテクチャ：TSF の DLL と、OSに依存しない ImeCore.lib（Trie 辞書、user_db など）。候補窓は Direct2D。https://github.com/cyan-cs/yume-ime/blob/main/Doc/ja/dev_doc/architecture_ja.md
- 変換エンジン：品詞・分野ごとの TSV 辞書と Trie。AI / LLM は使っていない。
- 使用モデル・速度・メモリ：該当なし／不明。
- 日英モードレス、ライブ変換、アプリ別、プロジェクト認識、動的辞書、外部連携、音声入力、チーム辞書：記載なし。
- 価格：無料。GitHub Stars：12。
- リリース頻度：Release は無い。コミットは 2026-04 と 06 のみで、止まっている。
- 主な不具合：Geany（GTK アプリ）で起動しない（#1、未解決）。
- 再利用できる技術：MIT の TSF IME の骨組み。

### 1-9. shunti IME（shuntilettuce/Japanese-IME-for-HarmonyOS-next）

- 概要：自作の小型モデル「shuntelligence」で変換する IME。https://github.com/shuntilettuce/Japanese-IME-for-HarmonyOS-next
- 対応OS：Windows 10/11、Linux（Fcitx5）、Android 8 以降、HarmonyOS NEXT。
- ライセンス：アプリと推論エンジンは MIT、辞書は CC BY-SA 4.0。モデルは README では MIT だが、一部のリリースノートでは CC BY 4.0 で、表記が食い違っている。https://github.com/shuntilettuce/Japanese-IME-for-HarmonyOS-next/releases/tag/shuntelligence-v8
- 使用言語：C++（エンジン）、Kotlin、ArkTS、Python。
- 変換エンジン：辞書で区切り、小さな Transformer が前後の文脈で語を選ぶ。zenz は使っていないと明記。
- モデルサイズ：S9 は 6.3M パラメータ・8.3MB、XS6 は 2.7MB。辞書は約 96MB。
- 精度（作者調べ、1,052 問の1位正解率）：S9 85.6%、zenz-v3.2-small 85.8%、Google日本語入力 69.3%。他社は左の文脈が届かない条件での比較。
- 推論速度・メモリ：ms 単位の数値は無い。
- 日英モードレス：あり（ぎっとはぶ → GitHub）。誤字訂正：あり。ライブ変換：記載なし。
- アプリ別・プロジェクト認識：なし。文脈：前後の文脈を使う。
- 外部連携：なし（通信機能を持たない）。チーム辞書：なし。
- 価格：無料。GitHub Stars：13（作成 2026-05-29）。
- リリース頻度：2026-09-26〜11-19 に約 50 回。
- 再利用できる技術：約 6M パラメータの MIT の C++ 推論エンジン（shuntelligence-open-engine-v1）。KotoScope が軽量な並べ替えモデルを持つ場合の参考になる。

### 1-10. その他、2025〜2026年に確認できた新興・AI系IME

#### ATOK（ジャストシステム）：次期版の辞書ジェネレーター

- 対応OS：Windows、macOS、Android、iOS（ATOK Passport）。プロプライエタリ。
- **ATOK辞書ジェネレーター**（2026-11-25 発表、本調査で公式発表を一次確認）：
  - 「AI言語モデル（ローカルLLM）を活用し」、「パソコンで利用中の文書ファイルから専門用語や固有名詞を自動的に抽出」して、変換辞書や省入力データに登録する。
  - 「実行スケジュールを設定することで、ファイル内容の更新に合わせて辞書が定期的に再構築」される。
  - 作った辞書は ATOK Sync One で4つのOSに同期できる。
  - 提供は Windows が 2027年2月、ほかのOSでの辞書利用は 2027年夏以降。
  - 対象のファイル形式、フォルダやプロジェクトの指定、辞書の切り替え、ソースコードへの対応：記載なし。
  - https://www.justsystems.com/jp/news/j20261125b.html / https://www.techno-edge.net/article/2026/11/25/5813.html
- ATOKインテグレーションエンジン：LLM で解析する「インテリジェントコア」と、個人の傾向を学ぶ「パーソナライズドコア」を統合（2027-02-01 提供）。モデル名、サイズ、ローカルかクラウドか：記載なし。
- ATOK MiRA：生成AIの文章作成支援（二次情報：https://innovatopia.jp/ai/ai-news/72740/ ）。
- 音声入力：一太郎2027 プラチナに JUST Voice Writer 2 が付く。
- 価格：ATOK Passport［プレミアム］月 660 円、年 7,920 円（税込）。
- 推論速度・メモリ：不明。GitHub Stars：該当なし。

#### azooKey-Desktop（azooKey on macOS）

- https://github.com/azooKey/azooKey-Desktop 。macOS 15 で確認（アルファ版）。MIT（zenz の重みは CC BY-SA 4.0）。Swift。Stars 1,125。
- 変換エンジン：AzooKeyKanaKanjiConverter と Zenzai（v0.1.4 から zenz-v3.2）。モデルサイズは zenz-v3.2-small 95.1M、xsmall 25.6M（二次情報）。推論速度・メモリ：不明。
- ライブ変換：あり。日英モードレス：未対応（#401 で要望）。アプリ別プロファイル：なし。
- **プロフィールプロンプト**：設定に「変換プロフィール」欄があり、例として「田中太郎/高校生」と書かれている（`Config.ZenzaiProfile`）。カーソル左側の文字列（leftSideContext）も使う。
- **Tuner**（https://github.com/azooKey/Tuner 、Stars 23）：アクセシビリティAPIで表示中のアプリの文章を JSONL に集め、重複を除いて N-gram 言語モデルを学習する。集めないアプリを除外できる。辞書ではなく言語モデルの個人化。
- 外部連携：「いい感じ変換」（OpenAI 互換 API、Apple Intelligence）。チーム辞書：なし。価格：無料。
- リリース：33 回。最近は v0.1.3（2026-01）、v0.1.4（2026-05）、v0.1.5（2026-11-22）。https://github.com/azooKey/azooKey-Desktop/releases/tag/v0.1.5
- 主な不具合：入力時に数秒フリーズ（#380、#395）、Chromium 系で入力が反映されない（#389）、Warp や Finder のクラッシュ（#385）、システムのユーザ辞書をサンドボックスで読めない（#354）。https://github.com/azooKey/azooKey-Desktop/issues
- 再利用できる技術：AzooKeyKanaKanjiConverter（MIT、https://github.com/azooKey/AzooKeyKanaKanjiConverter ）、プロフィール文字列を変換条件に入れる仕組み、Tuner の文章収集と重複除去。KotoScope が macOS で動くなら、変換エンジンの土台の第一候補。

#### Mozkey（Mozc の非公式フォーク）

- https://github.com/koyasi777/mozkey 。Windows（x64、ARM64）、macOS。C++。ライセンス表示は NOASSERTION（Mozc 由来で BSD-3 系と推定、未確認）。Stars 1,082（作成 2026-04-20）。
- アーキテクチャ：Mozc の通常変換に、ローカルの Zenz（llama-server、localhost）で補正をかける二層構成。補正開始の遅延は既定 700ms、最大 250ms 待って超えたら Mozc の結果に戻す。
- 文脈：前後の文脈を Zenz に渡す（右側は既定 6 字）。固有名詞や技術用語を勝手に置き換えないよう保護する。
- 日英：「英字表記辞書」で、ひらがなモードのまま `GitHub` などを入力できる。
- **外部辞書**（README で一次確認）：「外部の TSV ファイルから変換候補として利用」でき、「ファイルの更新を自動で反映」する。複数の辞書を名前付きで管理でき、「Git や業務システム、自作スクリプトによる TSV の管理・生成とも連携」できる。外部辞書の候補は学習の対象外。
- アプリ別プロファイル・音声入力：確認できず。チーム辞書：専用機能は無いが、共有 TSV で代用できる。価格：無料。
- リリース：26 回、最新 v1.1.0（2026-11-11）。
- 主な不具合：macOS 27.2.1 で切り替わらない（#516）、かな入力ができなくなる（#472）。Windows の MSI は未署名。https://github.com/koyasi777/mozkey/issues
- 再利用できる技術：外部 TSV の動的読み込みの設計。KotoScope が生成した辞書を、Mozkey に流し込む出力先にもできる。

#### Copilot Keyboard（Microsoft）

- Windows 11（x64、ARM）。ベータ 2025-10、正式版 2026-04-23。プロプライエタリ、無料。
- 変換エンジン、モデル、サイズ、速度、メモリ：公式に記載なし。
- 語彙：Bing の検索データから流行語を拾い、毎月 1,000〜2,000 語を配る。ユーザー辞書（MS-IME 辞書の取り込み）。
- 文脈・アプリ別：記載なし。将来の構想として「SNS と仕事のメールで口調を変える」を挙げている。
- 入力内容は外部に送らず、LLM の学習にも使わないとしている。
- https://www.microsoft.com/ja-jp/area/atlife/CopilotKeyboard / https://blogs.windows.com/japan/2026/04/23/copilot-keyboard-its-finally-here-the-official-release/

#### Google日本語入力 / Mozc

- https://github.com/google/mozc （Stars 3,046、C++）。OSS の Mozc に LLM やニューラル変換は入っていない。2026年後半の変更は辞書更新（20260816）、C++20 化、語彙方針の文書（https://github.com/google/mozc/blob/master/VOCABULARY_POLICY.md ）が中心。https://github.com/google/mozc/commits
- AI 化は Mozkey など派生側で進んでいる。Gboard の音声入力では、言いよどみを整える「Rambler」が発表された（https://blog.google/products-and-platforms/platforms/android/gemini-intelligence/ ）。
- 再利用できる技術：Mozc の辞書と連接コスト（BSD-3）。多くの新興 IME の土台になっている。

#### rakukan（fukuyori/rakukan）

- https://github.com/fukuyori/rakukan 。Windows、MIT、Rust。Stars 46。
- Karukan のエンジンと Mozc 系辞書を併用。jinen-v1 / v2（xsmall 約 28MB、small 約 81MB）。CUDA と jinen-v2-small で、6〜10 字の変換は中央値 51ms（ビーム幅 6）。
- ライブ変換：あり（作者自身が「クセがありバグも残る」と書いている）。
- アプリ別：`ime_off_apps` / `ime_on_apps` でアプリごとに IME の初期状態を決める。
- 2026-03-06〜11-21 に 58 回リリース。README で「Windows が不安定になるかも」と注意している。
- 再利用できる技術：TSF と推論ホストのプロセス分離、llama.cpp の GPU バックエンドの自動選択。

#### iroha（TetsuakiBaba/iroha）

- https://github.com/TetsuakiBaba/iroha 。macOS 14 以降、Windows 10 以降、Linux。コードは MIT、モデルは CC BY-SA 4.0。Stars 4。
- 自作の iroha-kkc-v1（文字単位の T5、約 82MB）を MLX か llama.cpp で動かす。
- 文脈：「カーソル手前にあるアプリの文章」を LLM に条件として与える。アプリ別：AI 編集を除外するアプリのみ。
- 音声：「こえ」モード（macOS 26 以降、端末内で認識）。AI 変換は Apple Intelligence、Ollama、OpenAI 互換、Claude などから選べる。
- 2026-08-30〜12-01 に 43 回リリース。

#### Hatoko（chigichan24/hatoko）

- https://github.com/chigichan24/hatoko 。macOS、MIT、Swift。Stars 11。AzooKeyKanaKanjiConverter を使い、Ctrl+Space で LLM（Claude、OpenAI、Gemini、Apple Intelligence）との対話モードに入る。最終 push は 2026-06-28 で、止まり気味。

#### 簡易紹介（実在のみ確認、詳しくは調べていない）

- Fumiori AI IME（Windows、Apache-2.0）：Mozc の候補を 70M の Dual-Encoder がローカルで並べ替える。前後の文脈、「文書分野」、「カスタム指示」を使う。https://github.com/YAMA-TANA/fumiori-ai-ime
- Roman IME（macOS）：ローカル LLM が文脈を読んで変換。メモリ 16GB 以上。https://github.com/taizoy0725/roman
- AImai IME（macOS、MIT、2026-11 公開）：英数モードのままローマ字を打ち、打ち間違いがあっても文ごと変換する。https://github.com/michi-1221/AImaiIME
- Bonolith（Linux、Rust、MIT）：IPADIC 辞書の結果を Qwen2.5-1.5B が並べ替える。https://github.com/BonoJovi/Bonolith
- Ohagey（Windows）：azooKey のニューラル変換を使う。https://github.com/C0uki/Ohagey
- 新しい IME を探す手がかりとして、komatsuh 氏の月刊「IMEニュース」（https://zenn.dev/komatsuh/articles/komatsuh_ime_news_2026_05 など）を使った。2026年9〜11月号は URL が 404 で読めておらず、見落としがありうる。

---

## 第2部：間接競合

### 2-1. Wispr Flow（音声入力）：文脈認識が最も進んだ競合

- 対応OS：Mac、Windows、iPhone、Android。https://wisprflow.ai/pricing
- ライセンス：プロプライエタリ。Windows 版は Electron という第三者の報告がある。
- アーキテクチャ・モデル：クラウド型。追加学習した ASR と、追加学習した Llama による整形を Baseten（AWS、TensorRT-LLM）で動かし、p99 で 700ms 未満を目標にしていた。https://baseten.co/customers/wispr-flow ／ その後、自社の音声モデル Canto を出した。https://wisprflow.ai/canto
- メモリ：アイドル時に約 800MB、CPU 約 8%（第三者レビュー）。https://www.getvoibe.com/resources/wispr-flow-review/
- 日本語：100 以上の言語に対応。日本語の精度を測った資料は見つからず。
- **カスタム語彙**：
  - 手動登録、誤認識の置換、CSV の一括取り込み（1,000 件、3MB まで）。https://docs.wisprflow.ai/articles/4052411709-teach-flow-your-words-with-the-dictionary
  - 「Auto-add to Dictionary」：貼り付けた欄の編集を監視し、修正した語を自動で登録する（置換ルールは作らない）。https://wisprflow.ai/data-controls
- **文脈認識**：Context Awareness は既定でオン。アプリの情報、画面の文字、会話の参加者、コード中の変数名とファイル名を読む。「コーディングアプリのファイル名は、そのアプリでの後の入力に再利用されうる」。https://docs.wisprflow.ai/articles/4678293671-feature-context-awareness
- **IDE 連携**（本調査で一次確認）：
  - Variable recognition：Cursor、Windsurf、VS Code で「visible variable, function, and class names from the frontmost supported IDE」を使う。IDE の Screen Reader Optimized モードとアクセシビリティ権限が必要。
  - File tagging：Cursor と Windsurf の AI チャットで、話したファイル名を `@` タグにする。タブで開いているか、サイドバーに見えているファイルが対象。
  - プロジェクト全体の索引は記載が無い。「names in very large files may not all be picked up」とも書かれている。
  - https://docs.wisprflow.ai/articles/6434410694-use-flow-with-cursor-vs-code-and-other-ides
- アプリ別プロファイル：Styles（書式ルールを利用者が変えられる）。https://wisprflow.ai/post/personalized-style
- **チーム辞書**：Pro 以上で辞書と Snippets をチームで共有できる。自動で学んだ語は個人の辞書に残る。管理者は共有を止められる。https://docs.wisprflow.ai/articles/7133384604-restrict-org-wide-snippet-and-dictionary-sharing-snippet-sharing-policy
- 外部連携：MCP とアプリ連携（Pro）。
- 価格：Free（週ごとの上限あり）、Pro $12〜15、Growth $18〜33、Enterprise は個別見積もり。
- ユーザーの不満：画面のスクリーンショット送信をめぐる炎上と CTO の謝罪（第三者の報道：https://www.eesel.ai/blog/wispr-flow-review ）、CPU・RAM の使用量、Windows 版の不安定さ。
- 再利用できる技術：アクセシビリティ API で IDE の可視範囲から識別子を拾う方式。KotoScope の「その場の文脈」を補う手段として参考になる。

### 2-2. Aqua Voice（音声入力）

- 対応OS：Mac、Windows、iPhone、Android。49 言語。日本語の精度は不明。モデルは「Avalon 1.5」。https://aquavoice.com/pricing
- Deep Context：画面を読み、変数名、ライブラリ名、CLI フラグを認識する。エディタに出ているプロジェクト名を優先する。https://aquavoice.com/blog/voice-coding-cursor-claude-code
- **辞書**（本調査で一次確認）：手動登録（カンマや改行区切りでまとめて追加できる）。「To change your dictionary from a terminal or a coding agent, use the Aqua CLI」。自動学習や、リポジトリ・文書からの生成は記載なし。https://aquavoice.com/guide/dictionary
- 公式の Cursor 向けページは「リポジトリ名、ライブラリ名、ファイル名を辞書に入れる」ことを勧めている。https://aquavoice.com/use-cases/cursor
- チーム辞書：Business（$19/席〜）で共有辞書。Pro の辞書は 800 件まで。
- ライセンス、モデルサイズ、推論速度、メモリ：不明。

### 2-3. VoiceInk（音声入力、OSS）

- 対応OS：macOS 15 以降。ライセンス：GPL-3.0（GitHub API は NOASSERTION だが、LICENSE と README は GPLv3）。使用言語：Swift。https://github.com/Beingpax/VoiceInk
- エンジン：whisper.cpp、FluidAudio（Parakeet）、transcribe.cpp（GGUF）、SenseVoice Small、Apple Speech、クラウド事業者。
- ローカルモデル：Parakeet、Nemotron、Whisper（Tiny〜Large v3 Turbo）、Cohere Transcribe、SenseVoice。日本語に対応するのは Nemotron Multilingual、Cohere Transcribe、SenseVoice Small。サイズ・速度・メモリは不明。https://tryvoiceink.com/docs/local-models
- **カスタム語彙**：Vocabulary を認識と AI 補正の手がかりに使う。Word Replacements（置換）。**Auto Learn**：欄を離れたときや次の録音を始めたときに修正を調べ、置換ルールを提案する（既定はローカルのルール）。https://tryvoiceink.com/docs/auto-learn-dictionary
- アプリ別プロファイル：Modes と Mode Triggers で、アプリ、URL、フレーズ、ショートカットごとにモデル、言語、AI 補正を切り替える。https://tryvoiceink.com/docs/modes
- 文脈：選択テキスト、クリップボード、画面（ローカル OCR）。使うのは AI 補正だけで、認識には使わない。IDE 連携の記載なし。https://tryvoiceink.com/docs/context-awareness
- チーム辞書：なし（ファイルの入出力のみ）。
- 価格：買い切り $25〜$159。https://tryvoiceink.com/pricing
- GitHub Stars：7,269。リリース：v2.0（2026-07-16）〜 v2.27（2026-11-11）に 10 回。
- 主な不具合：同じ文字起こしの繰り返し、クリップボードへの干渉、長い録音で Whisper が同じ句を繰り返す、macOS 27.3 beta で貼り付けに失敗。「挿入前に編集した内容を Auto Learn に学ばせたい」という要望も出ている。https://github.com/Beingpax/VoiceInk/issues
- 再利用できる技術：Auto Learn の判定条件（設計の参考。GPL-3.0 のためコード流用は不可）。

### 2-4. superwhisper（音声入力）

- 対応OS：Mac、Windows、iOS、Android、Linux（Linux はフッターに記載のみ）。プロプライエタリ。https://superwhisper.com/pricing
- モデル：ローカルの Whisper と、クラウドの LLM（GPT-5、Claude Haiku 4.5、Gemini 3.0 Flash など）。
- **語彙**：手動登録。登録語を「recognition hints」として音声と一緒に送り、置換もする。「語が多すぎるとモデルが混乱する」と注意している。CSV と他社製品から取り込める。**CLI の `superwhisper vocab` で外から語彙を書き込める**。自動学習はない。https://superwhisper.com/docs/get-started/interface-vocabulary
- アプリ別プロファイル：Modes の「Activate for apps」で、アプリやサイトごとに自動で切り替える。文脈は Application、Copied text、Selected text。https://superwhisper.com/docs/modes
- チーム辞書：記載なし（Enterprise は請求とモデルの管理）。
- 価格：Free と Pro（月 $8.49 前後）、買い切りもある。

### 2-5. Typeless（音声入力）

- 対応OS：macOS、Windows、Linux、iOS、Android。https://www.typeless.com/pricing
- アーキテクチャ：文字起こしはクラウド処理。料金ページには「On-device」の選択肢もあるとされるが、その表現に問題があるとの指摘が出ている（二次情報：https://www.laxis.com/ja/blog/typeless-review/ ）。モデル・速度・メモリは不明。
- 語彙：個人辞書（Free から）、デスクトップでは CSV 取り込み、iPhone では修正した語を自動で辞書に登録（二次情報）。文体の学習もある。https://www.typeless.com/help/quickstart/personalization
- アプリ別：「Different tones for each app」。文脈：使用中アプリの関連テキストを送る。
- チーム辞書：記載なし。
- 価格：Pro $12/月（年契約）。
- 不満：言い換えが強すぎる、辞書に登録するまで語が置き換えられ続ける、9 分で録音が切れる。

### 2-6. Raycast（Snippets / AI / Dictation）

- 対応OS：Mac、Windows、iOS。プロプライエタリ。https://www.raycast.com/pricing
- Dictation：macOS 0.57（2026-05-08）で追加。2.11（2026-11-04）で手前のアプリの内容と組み合わせて AI に渡す「Dictate to AI」。音声は ElevenLabs（Zero Data Retention）でクラウド処理。https://www.raycast.com/changelog/macos/0-57 / https://raycast.com/changelog/macos/2-11
- **カスタム語彙**：手動登録のみで、**上限 50 語、1 語 20 文字まで**。Wispr Flow、superwhisper、VoiceInk などから移行できる。https://manual.raycast.com/ai/dictation
- アプリ別：Auto Styling（入力先のアプリやサイトでスタイルを選ぶ）。App Context で手前のアプリと周りの文字を読む。
- Snippets：キーワード展開と動的プレースホルダー、JSON の入出力。https://manual.raycast.com/snippets
- チーム：Teams で Snippets を共有できる。音声の語彙の共有は記載なし。
- 日本語：言語の自動判定はあるが、日本語が対応一覧にあるかは確認できず。
- 価格：Pro $10/月、Teams Pro $15/ユーザー。

### 2-7. Espanso（テキスト展開、OSS）

- 対応OS：Windows、macOS、Linux。GPL-3.0。Rust 中心。https://espanso.org/docs/get-started/
- AI・音声入力：なし。日本語 IME との相性：不明。
- アプリ別：`filter_exec`、`filter_title`、`filter_class` などを正規表現で指定。`filter_title` はウィンドウタイトル（開いているファイル名など）に当たるので、プロジェクト単位に近い切り替えができる。https://espanso.org/docs/configuration/app-specific-configurations/
- チーム共有：Hub パッケージか YAML ファイルで配布。
- GitHub Stars：14,874。リリース：v2.2.1（2023-12）のあと約1年半止まり、2025年に 7 回、2026年に 2 回（v2.4.1、09-02）。
- 主な不具合：Wayland での展開失敗、macOS 27 でトレイアイコンが出ない、Windows で IPC エラーから panic。https://github.com/espanso/espanso/issues
- 再利用できる技術：ウィンドウタイトルでの切り替え設計（GPL-3.0 のため設計の参考に留める）。

### 2-8. TextExpander（テキスト展開）

- 対応OS：Mac、Windows、Chrome 拡張、iOS、Android。プロプライエタリ。https://textexpander.com/pricing
- AI：Snippet の作成、編集、推薦。MCP 対応。モデルは不明。音声入力・日本語：記載なし。
- アプリ別：グループごとにアプリを除外できる。https://textexpander.com/learn/using/preferences/prevent-snippets-from-expanding-in-specific-apps
- チーム共有：Business プランで共有ライブラリ。https://textexpander.com/learn/using/snippets/snippet-groups/sharing-snippet-groups
- 価格：Free（5 件まで）、Pro $6、Business $12/ユーザー/月（FAQ には $5 / $10 とあり食い違う）。
- 不満：Notion で略語が消えない。https://community.textexpander.com/t/abbreviation-doesnt-disappear-in-notion/460

### 2-9. Shodo（AI校正）

- 形態：Web、ブラウザ拡張、Word / Google Docs アドオン、WordPress。SaaS。モデル名は非公開で、文章を学習しないとしている。https://shodo.ink/pricing/
- 辞書：Premium で表記ゆれ設定と独自ルール、Business で「My辞書」と他ソフトからの辞書移行。手動登録が中心。
- チーム：Business（3 人以上、¥2,000/人/月）でルールと表記ゆれ設定を共有。https://workspace.google.com/marketplace/app/shodo_ai%E6%A0%A1%E6%AD%A3/849529889214
- 外部連携：校正 API、Slack 通知、CLI（PyPI の `shodo`、Go 版 goshodo）。https://pypi.org/project/shodo / https://github.com/Songmu/goshodo
- 音声入力・文脈認識・プロジェクト認識：なし。

### 2-10. 文賢（ウェブライダー）

- 形態：クラウド型の推敲支援。Word、Excel、PowerPoint、PDF、TXT を読み込める。https://rider-store.jp/bun-ken/
- 辞書：個人の「デフォルト辞書」と、組織の「カスタム辞書」（パーソナル 5 件、ビジネスチーム 15 件まで）。複数の辞書を切り替えて使える。登録は手動で、用途は校正。
- チーム：組織の内外で共有・編集でき、権限を付けられる。https://www.itreview.jp/products/bunken/profile
- AI：AIアシスト（誤字脱字、リライトなど）。モデルは不明。
- 価格（税込）：パーソナル ¥1,650/月（年契約）、ビジネスチーム ¥2,750〜3,300/ユーザー/月。
- 音声入力・文脈認識・ローカル処理：なし。

### 2-11. その他の日本語AI入力支援

- Typoless（朝日新聞社、AI校正）：公式サイトは取得できず、報道で確認。カスタム辞書（プレミアム 1 件、エンタープライズ 3 件）。組織での辞書共有は確認できず。https://webtan.impress.co.jp/n/2025/02/14/48662
- Windows の音声入力（fluid dictation）：Copilot+ PC のオンデバイス SLM で動くが、対象は英語のみ。カスタム語彙は記載なし。https://support.microsoft.com/en-gb/accessibility/windows/voice-access/history-of-voice-access-updates
- Gboard の音声入力：一次情報は取っていない（Mozc の節で Rambler の発表のみ記載）。

---

## 差別化の再評価

### KotoScope の差別化要素ごとの判定

| KotoScope の差別化要素 | 既に実現している製品 | 判定 |
|---|---|---|
| リポジトリ（ソースコード）から用語を抽出して辞書を作る | Kanade IME（識別子、ファイル監視で更新） | **実装済みの OSS がある**。ただし Stars 0、CLI 操作、公開3週間 |
| 業務文書から専門用語を抽出して辞書を作る | ATOK辞書ジェネレーター（ローカルLLM、定期再構築） | **大手が発表済み、2027年2月提供**。対象形式とフォルダ指定は不明 |
| 抽出した語に読みを付ける | Kanade（同梱 663 件と手動の上書き）、ATOK（不明） | 部分的。英字略語や社内造語の読みを自動で推定する仕組みは確認できず |
| プロジェクトごとに辞書を切り替える | Kanade（プロジェクト辞書を登録アプリにだけ出す） | 部分的。「今いるリポジトリやブランチ」を自動で判定して切り替える製品は確認できず |
| アプリごとに挙動を変える | Meltype、Beki、Sweet、rakukan、VoiceInk、superwhisper、Wispr ほか多数 | **当たり前の機能**。差別化にはならない |
| 文脈（前後の文、職業、分野）を変換に使う | azooKey、Karukan、Sumibi、iroha、Asteria、Kanade、Mozkey、Fumiori | **当たり前になりつつある** |
| 外部で作った辞書を動的に読み込む | Mozkey（外部 TSV、Git やスクリプトとの連携を明記）、Karukan（`user_dicts/`） | 実装済み。辞書の「生成」は利用者任せ |
| ローカルで完結する | Kanade、Asteria、shunti、Mozkey、Karukan、VoiceInk ほか | **当たり前の機能**（ローカルLLM IME はほぼ全部） |
| チームで辞書を共有する | Wispr Flow、Aqua Voice（音声）、Shodo、文賢、TextExpander（校正・展開） | IME では確認できず。ATOK の Sync One は個人の同期 |

### 音声入力系との重なり

- Wispr Flow と Aqua Voice は「その場で画面に見えている語を拾う」ことで、開発者が困る場面のかなりの部分を先に埋めている。Wispr はファイル名を後の入力に再利用し、修正から辞書を自動で学び、チームで辞書を共有できる。開発者の体験としては、KotoScope と最も近い。
- 一方で、次の点で KotoScope とは仕組みが違う。
  - 対象は画面に見えている範囲だけ。開いていないファイルや、リポジトリ全体の用語は拾わない。
  - 辞書は綴りのヒントで、かな漢字変換用の読みは持たない。日本語の精度を示す資料も見つからなかった。
  - Wispr、Aqua、Typeless、Raycast はクラウド処理が前提。ローカルで動くのは VoiceInk と superwhisper（ローカルモデル選択時）。
- superwhisper（`vocab` CLI）と Aqua（CLI）は外から辞書を書き込めるので、利用者がコーディングエージェントにリポジトリから語彙を作らせる運用は、今でも組めてしまう。
- 評価：音声系は「競合」というより「KotoScope が作った辞書の供給先」として位置づけるほうが得。Wispr の CSV、superwhisper の CLI、Aqua の CLI、Raycast の JSON に書き出せれば、補完関係を作れる。

### 空白として残っているところ

1. **コードと業務文書をまとめて扱うこと。** Kanade はコードの識別子だけ、ATOK は文書だけ（しかもコードへの対応は不明）。README、設計書、Issue、議事録、コードのコメントやシンボル名を一つのプロジェクト辞書にまとめる製品は確認できなかった。
2. **Git に連動した自動の切り替え。** 今いるリポジトリやブランチ、ディレクトリを判定して辞書を切り替える製品は無かった。Kanade は「フォルダを承認し、アプリに結びつける」方式で、同じエディタで複数のプロジェクトを行き来すると区別できない可能性がある（未検証）。
3. **読みの推定の質。** 英字略語（例：`k8s`、`OAuth`）、キャメルケースの識別子、社内造語に、自然な日本語の読みを付ける部分。Kanade は同梱の 663 件と手動の上書き、ATOK は不明。ここが KotoScope の実力差を出しやすい。
4. **チームの辞書をリポジトリと一緒に管理すること。** IME でチーム辞書を持つ製品は確認できなかった。辞書ファイルをリポジトリに置き、レビューして共有する運用は空いている。
5. **辞書の書き出し。** 音声入力ツールや他の IME（Mozkey の TSV、Karukan の `user_dicts/`、Mozc 形式）へ書き出す口は、どの製品にも無い。
6. **ATOK が出るまでの時間。** ATOK辞書ジェネレーターの Windows 提供は 2027年2月、ほかのOSは 2027年夏以降。macOS と Linux、ソースコード、Git 連動、OSS という点では、しばらく先行できる。

### 打ち手の示唆

- 「辞書を自動生成する IME」という見せ方だけでは、Kanade と ATOK に並ばれる。訴求は「プロジェクト（Git）と業務文書をまとめて理解し、読み付きの辞書をチームで共有できる」に寄せる。
- 変換エンジンは自作せず、AzooKeyKanaKanjiConverter（MIT）や Mozc（BSD-3）、zenz を土台にし、辞書の生成と切り替えに集中するのが合理的。
- 生成した辞書を Mozkey、Karukan、Google 日本語入力、MS-IME、音声入力ツールの形式に書き出せるようにすると、IME を乗り換えない人にも届く。
- 流用の注意：Meltype、Sumibi、Espanso、VoiceInk は GPL-3.0、Asteria は AGPL-3.0 なので、コードは使わず設計の参考に留める。Kanade、Sweet、Karukan、azooKey、shunti、iroha、rakukan のエンジン部分は MIT または Apache-2.0。
