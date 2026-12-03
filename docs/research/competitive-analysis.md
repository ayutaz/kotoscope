# 競合分析（統合版）

- 作成日：2026-12-03（元文書の調査日もすべて 2026-12-03）
- 担当：competitive
- 位置づけ：既存の調査文書を読み、製品・機能・ライセンス・エンジンの観点で整理し直したもの。**新しい調査はしていない。** 値はすべて元文書から取り、元文書に無いものは「不明」と書いた。
- 元文書
  - [competitors-direct-a.md](competitors-direct-a.md)（以下「A」）：Mozc、Google日本語入力、Microsoft IME、ATOK、azooKey、AzooKeyKanaKanjiConverter、Zenzai / zenz、Mozkey
  - [competitors-emerging-and-indirect.md](competitors-emerging-and-indirect.md)（以下「E」）：新興の日本語 IME と、音声入力・テキスト展開・校正などの間接競合
  - [license-analysis.md](license-analysis.md)（「L」）、[reading-generation-survey.md](reading-generation-survey.md)（「R」）、[ime-dictionary-formats.md](ime-dictionary-formats.md)（「D」）、[benchmarks-and-datasets.md](benchmarks-and-datasets.md)（「B」）、[native-ime-platforms.md](native-ime-platforms.md)（「N」）
- 書き分け：元文書に書かれた事実はそのまま書く。本書で新しく考えたことには「（本書の提案）」か「（推測）」を付ける。
- 注意：ライセンスの記述は技術調査の要約であり、法的助言ではない（L の注意書きに従う）。

---

## 1. 要約

### 1.1 方法

- 7 本の元文書を読み、製品ごとの値を「機能 × 製品」の表に並べ直した。
- 値の決め方
  - 元文書が「あり」「実装済み」と書いたものは ✓。
  - 「なし」「未実装」「対象外」と書いたものは ✗。
  - 限定的なもの、予定のもの、取り込みだけのものは「部分」。
  - 「記載なし」「確認できず」「不明」は「不明」。
- 元文書の値が食い違う場合は、より詳しい本文の値を採り、食い違いを §2.3 に残した。

### 1.2 結論：KotoScope の差別化は既存製品で実現済みか

**個々の機能は、大半がすでに実装済みか、提供が発表されている。** 一方で、次の組み合わせを持つ製品は、元文書が調べた範囲では確認できなかった。

| KotoScope の差別化要素 | 既存の状況 | 出典 |
|---|---|---|
| コード（リポジトリ）から用語を抽出して辞書を作る | **実装済みの OSS がある**：Kanade IME（識別子のみ、フォルダを承認する方式、Stars 0、公開 3 週間） | [E1-1]、[E差別化] |
| 業務文書から用語と読みを抽出して辞書を作る | **大手が発表済み**：ATOK辞書ジェネレーター（ローカル LLM、Windows は 2027-02-01、Mac は 2027 年夏以降） | [A5]、[E-atok] |
| 外部で作った辞書を動的に反映する | **実装済み**：Mozkey（外部 TSV、約 3 秒で反映）、Karukan（`user_dicts/`） | [A10]、[E差別化] |
| 文脈・プロフィールを変換に使う | **当たり前になりつつある**：zenz-v3 / Zenzai、Karukan の変換ペルソナ、Sumibi、iroha、Asteria ほか | [A9]、[E差別化] |
| 開発中の画面から語彙を拾う、チームで辞書を共有する | **音声入力で実装済み**：Wispr Flow（IDE に見えている識別子、修正からの自動登録、チーム辞書）、Aqua Voice | [E2-1]、[E2-2] |
| アプリ別プロファイル、ローカル処理 | **当たり前の機能** | [E差別化] |
| コード＋業務文書＋Git の統合 | 確認できず（Kanade はコードのみ、ATOK は文書のみ） | [E空白] |
| Git のリポジトリ・ブランチに連動した自動切替 | 確認できず | [E空白] |
| 英字略語・社内造語の読みの自動推定 | 確認できず（Kanade は同梱 663 件と手動の上書き、ATOK は不明） | [E空白] |
| IME でのチーム辞書（リポジトリ同梱） | 確認できず | [E空白]、[A11.2] |
| 他 IME・音声入力ツールへの辞書の書き出し | 「どの製品にも無い」 | [E空白] |
| OSS かつ macOS / Windows / Linux 対応で上記を持つ | 確認できず（ATOK は有料のプロプライエタリ） | [A11.2] |

- したがって、「辞書を自動生成する IME」という見せ方だけでは差別化にならない（[E打ち手]、[A11.2]）。
- 勝負は、**組み合わせ**と、**再現できる評価で示す質**（専門用語の入力精度、読みの推定）に移っている（§4）。

---

## 2. 製品別の概要

### 2.1 日本語 IME とかな漢字変換エンジン

GitHub Stars は、すべて元文書が 2026-12-03 に `gh api` で取得した値。「—」は GitHub で公開されていないもの。

| 製品 | 対応OS | ライセンス | 言語 | エンジン | モデルとサイズ | 価格 | Stars | リリース頻度 | 出典 |
|---|---|---|---|---|---|---|---|---|---|
| Mozc | Linux / Windows / macOS / Android（ライブラリ） | BSD-3（辞書は IPAdic 系・沖縄辞書 PD などが混在） | C++ | 統計的（辞書＋連接コスト） | ニューラルなし | 無償（OSS） | 3,046 | タグ版は 3〜4 か月に 1 回、コミットは毎週 | [A2] |
| Google日本語入力 | Windows / macOS | プロプライエタリ | 不明 | 不明（Web 由来の辞書、「もしかして」機能） | 不明 | 無料（窓の杜の収録情報） | — | 公式ノートなし。報道では Windows 版 v3.34.6260.0（2026-09-02） | [A3] |
| Microsoft IME | Windows 10 / 11 | プロプライエタリ | 不明 | 不明 | 不明 | OS 標準（価格の明記なし） | — | OS の更新で配布 | [A4] |
| ATOK | Windows 11 / macOS 14〜27 / iOS / Android | プロプライエタリ | 不明 | ディープコアエンジン。次期は LLM を取り入れた「インテグレーションエンジン」（Windows 2027-02-01） | 不明 | 660 円 / 月、7,920 円 / 年 | — | エンジンは年 1 回（2 月）、辞書は毎月 | [A5] |
| azooKey（iOS） | iOS / iPadOS 17.6+、visionOS 1.3+ | MIT | Swift | AKKC＋Zenzai | zenz（サイズの記載なし）。アプリは 188.1 MB | 無料・課金なし | 824 | 数か月おき（v3.0 2025-09 → v3.1 2026-08） | [A6] |
| azooKey-Desktop | macOS 15 で確認（アルファ版） | MIT（zenz の重みは CC BY-SA 4.0） | Swift | AKKC＋Zenzai | zenz-v3.1-small Q5_K_M を同梱（A）。E は v0.1.4 から zenz-v3.2 と記載 | 無償（OSS） | 1,125 | 正式版は 1〜6 か月おき | [A7]、[E-azD] |
| AzooKeyKanaKanjiConverter（AKKC） | iOS 16+ / macOS 13+ / visionOS 1+ / Ubuntu 22.04+ | MIT（辞書 Apache-2.0、モデル CC BY-SA 4.0） | Swift | 2-gram＋Viterbi、Zenzai で補正 | zenz-v3.2-small Q5_K_M 73.9 MB、xsmall 21.0 MB。Zenzai は約 150 MB のメモリ | 無償（OSS） | 183 | v0.11.1（2025-08）の次が v0.11.2（2026-04）。main への push は継続 | [A8]、[A9] |
| Mozkey | Windows x64 / ARM64、macOS Universal | BSD-3（Mozc 由来）＋同梱物は個別 | C++ | Mozc＋Zenz 補正（二層） | zenz-v3.2-small Q5_K_M を同梱（CPU 推論）。MSI 約 114 MB、pkg 約 179 MB | 無償（OSS） | 1,082 | 約半年で 12 回以上（A）／計 26 回（E） | [A10]、[E-mozkey] |
| Kanade IME | macOS（Apple Silicon）、Windows x64 | MIT | Rust | Mozc ワーカーの候補を Tsumugi が採点 | Tsumugi 約 2,806 万パラメータ、GGUF 66.5 MB | 無料 | 0 | 2026-11-14 の作成から計 8 回 | [E1-1] |
| Meltype | Windows 10/11、Mac、Linux（IBus / fcitx5）、TTY、Android（プレビュー） | GPL-3.0 | 主に C# | Mozc＋Zenzai | zenz-v3.2-small を同梱（サイズ不明） | 無料 | 1,816 | 2026-10-05 の公開から計 33 回 | [E1-2] |
| Beki IME | Windows 11 | フリーソフト、独自 EULA（ソース非公開） | 不明（Swift を含むと E が推定） | 開発者は「独自」と説明。同梱物に Zenzai と azooKey 標準辞書 | 変換モデルは不明。インストーラー 196.1 MB | 無料 | — | ほぼ毎日 | [E1-3] |
| Sweet IME | Windows 10/11、macOS 15+、Linux（fcitx5）、Android 10+ | MIT（AI モデルは CC BY-SA 4.0 で同梱しない） | 主に Rust | Mozc 辞書＋SudachiDict のラティスを Rust の GPT-2 推論で並べ替え | zenz v3.1 xsmall 約 100 MB、sweet-zenz v1.2 small 約 380 MB | 無料 | 43 | 2026-11-21 の作成から計 97 回 | [E1-4] |
| Asteria | Windows 10 1809+ / 11 | AGPL-3.0（Mozc 部分は BSD-3） | 主に Rust | Mozc のラティス候補を LLM が再採点 | Genmai-310M＋TinySwallow-1.5B。本体約 1.6 GB | 無料 | 7 | 高い（11/25〜12/03 に v5.4〜v5.7） | [E1-5] |
| Karukan | Linux（fcitx5）、macOS（IMK） | MIT OR Apache-2.0（GitHub の判定は Apache-2.0） | Rust（macOS 側は Swift） | llama.cpp によるニューラル変換 | jinen-v2-small（109M、Q8 で 117 MB）、xsmall（36M、39 MB） | 無料 | 807 | Release は v0.1.0 の 1 件。コミットは継続 | [E1-6] |
| Sumibi | Emacs 29+（Windows / Linux / macOS） | GPL-3.0 | Emacs Lisp | 外部の LLM API（ローカルの LM Studio も可） | 推奨は gpt-5.1 と gemini-2.0-flash、ローカル既定は gemma-4-e4b | 無料（API は従量課金） | 67 | v6.0〜v6.2（2026-04〜07） | [E1-7] |
| Yume-IME | Windows 10/11（x64） | MIT | C++20 | TSV 辞書＋Trie（AI なし） | 該当なし | 無料 | 12 | Release なし。コミットは 2026-04 と 06 のみ | [E1-8] |
| shunti IME | Windows 10/11、Linux（Fcitx5）、Android 8+、HarmonyOS NEXT | MIT（辞書 CC BY-SA 4.0。モデルは表記が食い違う） | C++、Kotlin、ArkTS、Python | 辞書で区切り、小型 Transformer で選ぶ | S9 6.3M・8.3 MB、XS6 2.7 MB。辞書約 96 MB | 無料 | 13 | 2026-09-26〜11-19 に約 50 回 | [E1-9] |
| rakukan | Windows | MIT | Rust | Karukan のエンジン＋Mozc 系辞書 | jinen-v1 / v2（xsmall 約 28 MB、small 約 81 MB） | 不明 | 46 | 2026-03-06〜11-21 に 58 回 | [E-rakukan] |
| iroha | macOS 14+、Windows 10+、Linux | MIT（モデルは CC BY-SA 4.0） | 不明 | iroha-kkc-v1（文字単位 T5）を MLX か llama.cpp で | 約 82 MB | 不明 | 4 | 2026-08-30〜12-01 に 43 回 | [E-iroha] |
| Copilot Keyboard | Windows 11（x64 / ARM） | プロプライエタリ | 不明 | 不明 | 不明 | 無料 | — | ベータ 2025-10、正式版 2026-04-23。語彙は毎月配布 | [A4]、[E-copilot] |

参考（元文書で名前だけ、または派生として挙がったもの）：Tuner（MIT、Stars 23）[A7]、azooKey-Windows（MIT、Stars 178、`v0.1.0-alpha1` のみ）[A8]、fcitx5-hazkey（MIT、Stars 259）[A8]、Hatoko（MIT、Stars 11）[E-hatoko]、Fumiori AI IME・Roman IME・AImai IME・Bonolith・Ohagey（簡易紹介のみ）[E-other]。

### 2.2 間接競合（音声入力・テキスト展開・校正）

| 製品 | 種類 | 対応OS | ライセンス | 言語 | エンジン・モデル | 価格 | Stars | リリース頻度 | 出典 |
|---|---|---|---|---|---|---|---|---|---|
| Wispr Flow | 音声入力 | Mac、Windows、iPhone、Android | プロプライエタリ | 不明（Windows 版は Electron という第三者の報告） | クラウド。追加学習した ASR と Llama、のちに自社モデル Canto | Free（週の上限あり）、Pro $12〜15、Growth $18〜33、Enterprise | — | 不明 | [E2-1] |
| Aqua Voice | 音声入力 | Mac、Windows、iPhone、Android | 不明 | 不明 | Avalon 1.5 | Business $19/席〜 | — | 不明 | [E2-2] |
| VoiceInk | 音声入力 | macOS 15+ | GPL-3.0 | Swift | whisper.cpp、Parakeet、SenseVoice など（ローカル）、クラウド事業者 | 買い切り $25〜$159 | 7,269 | v2.0〜v2.27（2026-07〜11）に 10 回 | [E2-3] |
| superwhisper | 音声入力 | Mac、Windows、iOS、Android（Linux はフッターに記載のみ） | プロプライエタリ | 不明 | ローカルの Whisper、クラウドの LLM | Free、Pro 月 $8.49 前後、買い切り | — | 不明 | [E2-4] |
| Typeless | 音声入力 | macOS、Windows、Linux、iOS、Android | 不明 | 不明 | クラウド（「On-device」の表現に疑義あり：二次情報） | Pro $12/月（年契約） | — | 不明 | [E2-5] |
| Raycast | ランチャー（Snippets / AI / Dictation） | Mac、Windows、iOS | プロプライエタリ | 不明 | 音声は ElevenLabs（クラウド） | Pro $10/月、Teams Pro $15/ユーザー | — | 不明（Dictation は 0.57 で追加、2.11 で拡張） | [E2-6] |
| Espanso | テキスト展開 | Windows、macOS、Linux | GPL-3.0 | Rust 中心 | AI なし | 記載なし | 14,874 | 2025 年に 7 回、2026 年に 2 回 | [E2-7] |
| TextExpander | テキスト展開 | Mac、Windows、Chrome 拡張、iOS、Android | プロプライエタリ | 不明 | 不明（AI で Snippet を作成・推薦） | Free（5 件）、Pro $6、Business $12/ユーザー/月（FAQ とは食い違う） | — | 不明 | [E2-8] |
| Shodo | AI 校正 | Web、ブラウザ拡張、Word / Google Docs アドオン | SaaS | 不明 | 非公開 | Business ¥2,000/人/月 | — | 不明 | [E2-9] |
| 文賢 | 推敲支援 | クラウド | 不明 | 不明 | 不明 | パーソナル ¥1,650/月、ビジネスチーム ¥2,750〜3,300/ユーザー/月 | — | 不明 | [E2-10] |

### 2.3 元文書間の食い違い

| 項目 | A の記述 | E・ほかの記述 | 本書の扱い |
|---|---|---|---|
| azooKey-Desktop の同梱モデル | zenz-v3.1-small Q5_K_M | v0.1.4 から zenz-v3.2 | 両方を併記 |
| azooKey-Desktop のアプリ別プロファイル | 「不明」（README に記載なし） | 「なし」 | ✗（E 本文の値） |
| Mozkey のリリース数 | v0.6.0〜v1.1.0 の約半年で 12 回以上 | 26 回 | 両方を併記 |
| Mozkey のライセンス | LICENSE は BSD-3 本文（API 判定は NOASSERTION） | 「BSD-3 系と推定、未確認」 | BSD-3 と書き、判定は NOASSERTION と注記 |
| zenz-v3.2-small-gguf のライセンス | HF のモデルカードは CC BY-SA 4.0。Mozkey の同梱表示は Apache-2.0 | L も CC BY-SA 4.0 | CC BY-SA 4.0 として扱う（採用時は作者に確認） |
| ATOK辞書ジェネレーターの Mac 提供 | Mac は 2027 年夏以降 | 「ほかの OS での辞書利用は 2027 年夏以降」、Sync One で 4 OS に同期 | 両方を併記 |
| Karukan のライセンス | — | E：README は MIT OR Apache-2.0。N：同じ。モデル重みは未確認（Issue #108） | コードは MIT OR Apache-2.0、モデルは未確認 |

---

## 3. 機能単位の比較表

### 3.1 凡例

- ✓：元文書が「あり」「実装済み」とするもの。
- ✗：元文書が「なし」「未実装」「対象外」とするもの。
- 部分：限定的、条件付き、提供予定、または一括取り込みだけのもの。
- 不明：元文書に記載が無い、または「確認できず」とされたもの。
- —：その製品の種類では該当しない（ライブラリ、音声入力ツールでのかな漢字変換の機能など）。
- 行の定義
  - **動的辞書（外部 TSV 等の取り込み）**：✓ は外部ファイルの変更を自動で反映するもの。部分は、一括の取り込みや CLI での書き込みだけのもの。
  - **他 IME への辞書書き出し**：E は「音声入力ツールや他の IME へ書き出す口は、どの製品にも無い」とまとめている（[E空白]）。E が扱った製品は、これに基づき ✗ とした。
  - **テレメトリー既定オフ**：✓ は、利用統計を送らないこと、または通信機能が無いことを元文書が明記しているもの。
- 各セルの出典は、列見出しの下の「出典」行の節。ほかの節を使ったセルは、セルの中に書いた。

### 3.2 大手・azooKey 系・Mozkey

| 機能 | Mozc | Google日本語入力 | Microsoft IME | ATOK | azooKey（iOS） | azooKey-Desktop | AKKC | Mozkey |
|---|---|---|---|---|---|---|---|---|
| 出典 | [A2]、[A1] | [A3] | [A4] | [A5]、[E-atok] | [A6] | [A7]、[E-azD] | [A8] | [A10]、[E-mozkey] |
| 日英モードレス | ✗ | 不明 | 不明 | 不明（英語推測変換などはある） | ✗（Issue #792 で要望） | ✗（Issue #401 で要望） | 部分（英字 reading の辞書項目） | 部分（英字表記辞書。混ぜ書きは #495 で open） |
| ライブ変換 | ✗（upstream） | 不明 | 不明 | 不明 | ✓ | ✓ | — | ✓（遅延付き） |
| アプリ別プロファイル | 不明 | 不明 | 不明（OS 側にアプリ別の入力方式がある） | 不明 | 不明 | ✗ | — | 不明 |
| プロジェクト認識 | 不明 | 不明 | 不明 | 不明（未確認） | 不明 | ✗ | — | ✗（自動判定は無い） |
| コードからの辞書生成 | ✗ [A11.2] | 不明 | 不明 | 不明（コードへの対応は記載なし） | ✗ [A11.2] | ✗ | ✗ [A11.2] | ✗ |
| 業務文書からの辞書生成 | ✗ [A11.2] | 不明 | 不明 | 部分（辞書ジェネレーター。Windows 2027-02-01 提供予定） | ✗ [A11.2] | ✗（Tuner は画面の文章から言語モデルを学習） | ✗ [A11.2] | ✗ |
| Git 履歴・差分の利用 | 不明 | 不明 | 不明 | 不明（Git 対応は未確認） | 不明 | 不明 | — | 不明（Git で管理した TSV を読む想定） |
| 動的辞書（外部 TSV 等の取り込み） | 部分（取り込み：MSIME / ATOK / Kotoeri / Gboard） | 部分（取り込み。Mozc のソースと報道による） | 部分（取り込み。Q&A の回答による） | 部分（取り込み。報道による） | 不明 | 不明 | 部分（動的ユーザ辞書の API、TSV からの辞書ビルド。カスタム辞書は「限定的」）[B4.1] | ✓（TSV を約 3 秒で反映、最大 32 ファイル） |
| 英字略語・造語の読み自動推定 | 不明 | 不明 | 不明 | 部分（予定。「より自然な読み」を付ける。英字略語は不明） | 不明 | 不明 | 不明 | ✗（読みの推定は無い） |
| 職種別プロファイル | 不明 | 不明 | 不明 | 部分（分野別の専門辞書を追加できる） | 不明 | 部分（プロフィールプロンプト） | 部分（Zenzai の `profile`） | 不明 |
| チーム辞書 | 不明 | 不明（同期は 2013 年に廃止：報道） | 不明（組織配布の公式手段は見つからない） | 不明（Sync One は個人の端末間） | 不明 | ✗ | — | 部分（共有 TSV で代用） |
| 他 IME への辞書書き出し | ✗ [E空白] | ✗ [E空白] | 不明 | ✗ [E空白] | 不明 | ✗ [E空白] | — | ✗ [E空白] |
| 音声入力 | 不明 | 不明 | 部分（OS の Win+H。オンライン） | 不明（一太郎2027 プラチナに JUST Voice Writer 2 が付く） | 不明 | 不明 | — | 不明 |
| 外部サービス連携 | ✗ | 部分（開発者向け CGI API） | ✓（Bing のクラウド候補） | ✓（ATOK MiRA、クラウド推測・校正・翻訳） | ✗ [A1] | ✓（OpenAI API / Apple Foundation Models） | ✗ [A1] | ✗（外部へ送らないと明記） |
| ローカル処理 / オフライン | ✓（外部連携なし） | 不明 | 部分（提案サービスをオンにすると送信。ポリシーで禁止できる） | 部分（辞書ジェネレーターはローカル LLM。クラウド機能もある） | ✓（完全オフライン） | ✓（LLM 変換は任意でクラウド） | ✓（オフライン推論）[A11.2] | ✓ |
| テレメトリー既定オフ | ✓（利用統計・クラッシュ報告なし） | 不明（利用統計などの機能はある。既定値は不明）[A2] | 不明（`AllowIMELogging` ポリシーがある） | 不明 | 不明 | 不明 | — | ✓（利用統計の送信は無効化） |
| Windows | ✓ | ✓ | ✓ | ✓（Windows 11 のみ） | ✗ | ✗（第三者の azooKey-Windows がある）[A8] | 部分（公式の動作確認対象外。第三者の移植がアルファ版） | ✓（x64 / ARM64） |
| macOS | ✓ | ✓ | ✗ | ✓ | ✗（iOS / iPadOS / visionOS） | ✓ | ✓ | ✓ |
| Linux | ✓ | ✗（Mozc を案内） | ✗ | ✗ | ✗ | ✗（第三者の fcitx5-hazkey がある）[A8] | ✓（Ubuntu 22.04+） | ✗（配布なし・未検証） |
| OSS | ✓（BSD-3） | ✗ | ✗ | ✗ | ✓（MIT） | ✓（MIT） | ✓（MIT） | ✓（BSD-3） |

### 3.3 新興の日本語 IME（その 1）

| 機能 | Kanade IME | Meltype | Beki IME | Sweet IME | Asteria | Karukan |
|---|---|---|---|---|---|---|
| 出典 | [E1-1] | [E1-2] | [E1-3] | [E1-4] | [E1-5] | [E1-6] |
| 日英モードレス | ✗（外来語の読みから英字は出せる） | ✓（中核機能） | 部分（試験機能の一時的英語モード） | 部分（Shift で英単語） | 部分 | 不明 |
| ライブ変換 | ✗（未提供と明記） | ✓（既定オン） | ✓（既定オン） | ✓ | ✓（既定オフ） | ✓ |
| アプリ別プロファイル | 部分（学習の除外と、プロジェクト辞書を出すアプリの指定） | ✓（一般／コード／ゲーム／OFF の 4 モード） | ✓（実行ファイルのパスで照合） | 部分（`apps.txt` の初期モード。Windows のみ） | 部分（学習の除外のみ） | 不明 |
| プロジェクト認識 | 部分（承認したフォルダをアプリに結びつける。自動判定ではない） | 部分（GitHub 連携で、設定したリポジトリの Issue / PR タイトルを候補に） | 不明 | 不明 | 不明 | ✗ |
| コードからの辞書生成 | ✓（識別子のみ。astro-sight で抽出） | ✗ [E表] | ✗ [E表] | ✗ [E表] | ✗ [E表] | ✗ [E表] |
| 業務文書からの辞書生成 | 不明（確認できず） | ✗ [E表] | ✗ [E表] | ✗ [E表] | ✗ [E表] | ✗ [E表] |
| Git 履歴・差分の利用 | 不明（ファイル通知で再索引する） | 不明 | 不明 | 不明 | 不明 | 不明 |
| 動的辞書（外部 TSV 等の取り込み） | 部分（生成した辞書を監視で更新。外部ファイルは不明） | 不明（`propernouns.txt` がある） | 部分（MS-IME / Google 形式の取り込み） | 部分（Mozc / MS-IME 形式の取り込み） | 部分（他社形式の取り込み：仕様） | ✓（`user_dicts/` を自動で読み込む）[E差別化] |
| 英字略語・造語の読み自動推定 | 部分（同梱の 663 件と `reading` での手動上書き。複合語・英数字名に対応） | 不明 | 不明 | 不明 | 不明 | 不明 |
| 職種別プロファイル | 不明 | 不明（分野別辞書の要望が出ている） | 不明 | 不明 | 不明 | 部分（変換ペルソナ） |
| チーム辞書 | 不明 | 不明 | 不明 | 不明 | 不明 | 不明 |
| 他 IME への辞書書き出し | ✗ [E空白] | ✗ [E空白] | ✗ [E空白] | ✗ [E空白] | ✗ [E空白] | ✗ [E空白] |
| 音声入力 | 不明 | 不明 | 不明 | 不明 | ✗（仕様で対象外） | 不明 |
| 外部サービス連携 | 不明（入力内容は外部に送らない） | ✓（GitHub、Discord、自動更新） | 部分（Google 検索のキー割り当て、更新確認） | 部分（Simeji クラウド変換。任意・既定オフ） | ✗（完全オフライン） | 部分（初回に Hugging Face からモデルを取得） |
| ローカル処理 / オフライン | ✓ | ✓（GitHub 連携は任意） | ✓ | ✓ | ✓ | ✓ |
| テレメトリー既定オフ | 不明 | 不明 | 不明 | 不明（同意を取り消しても送信されうる不具合 #165） | ✓（「完全オフライン」の記載による） | 不明 |
| Windows | ✓（x64） | ✓ | ✓（Windows 11） | ✓ | ✓ | ✗（第三者の karukan-windows がある）[N1.7] |
| macOS | ✓（Apple Silicon） | ✓ | ✗ | ✓ | ✗ | ✓ |
| Linux | ✗（対象外） | ✓ | ✗ | ✓ | ✗ | ✓ |
| OSS | ✓（MIT） | ✓（GPL-3.0） | ✗（ソース非公開） | ✓（MIT） | ✓（AGPL-3.0） | ✓（MIT OR Apache-2.0） |

### 3.4 新興の日本語 IME（その 2）

| 機能 | Sumibi | Yume-IME | shunti IME | rakukan | iroha | Copilot Keyboard |
|---|---|---|---|---|---|---|
| 出典 | [E1-7] | [E1-8] | [E1-9] | [E-rakukan] | [E-iroha] | [E-copilot]、[A4] |
| 日英モードレス | ✓ | 不明（記載なし） | ✓ | 不明 | 不明 | 不明 |
| ライブ変換 | 部分（Ambient 変換） | 不明（記載なし） | 不明（記載なし） | ✓（作者は「クセがありバグも残る」） | 不明 | 不明 |
| アプリ別プロファイル | 部分（メジャーモード・拡張子で除外） | 不明 | ✗ | 部分（アプリごとの IME の初期オン／オフ） | 部分（AI 編集を除外するアプリのみ） | 不明（将来の構想のみ） |
| プロジェクト認識 | ✗ | 不明 | ✗ | 不明 | 不明 | 不明 |
| コードからの辞書生成 | ✗ [E表] | 不明 | ✗ [E表] | ✗ [E表] | ✗ [E表] | ✗ [E表] |
| 業務文書からの辞書生成 | ✗ [E表] | 不明 | ✗ [E表] | ✗ [E表] | ✗ [E表] | ✗（Bing の動向から毎月語彙を配る） |
| Git 履歴・差分の利用 | 不明 | 不明 | 不明 | 不明 | 不明 | 不明 |
| 動的辞書（外部 TSV 等の取り込み） | 不明 | 不明 | 不明 | 不明 | 不明 | 部分（MS-IME 辞書の取り込み） |
| 英字略語・造語の読み自動推定 | 不明 | 不明 | 不明 | 不明 | 不明 | 不明 |
| 職種別プロファイル | 不明 | 不明 | 不明 | 不明 | 不明 | 不明 |
| チーム辞書 | 不明 | 不明 | ✗ | ✗ [E表] | ✗（個人の同期のみ） | 不明 |
| 他 IME への辞書書き出し | ✗ [E空白] | ✗ [E空白] | ✗ [E空白] | ✗ [E空白] | ✗ [E空白] | ✗ [E空白] |
| 音声入力 | 不明 | 不明 | 不明 | 不明 | ✓（「こえ」モード、端末内で認識） | 不明 |
| 外部サービス連携 | ✓（LLM API に入力と前後の行を送る） | 不明 | ✗（通信機能を持たない） | 不明 | 部分（AI 変換は任意でクラウド） | ✓（Copilot Search と連携） |
| ローカル処理 / オフライン | 部分（クラウド LLM が基本。ローカル LLM も可） | 不明 | ✓ | ✓ [E表] | ✓ [E表] | 不明（入力内容は外部に送らないと説明） |
| テレメトリー既定オフ | 不明 | 不明 | ✓（通信機能を持たない） | 不明 | 不明 | 不明 |
| Windows | ✓（Emacs） | ✓ | ✓ | ✓ | ✓ | ✓（Windows 11） |
| macOS | ✓（Emacs） | ✗ | ✗ | ✗ | ✓ | ✗ |
| Linux | ✓（Emacs） | ✗ | ✓（Fcitx5） | ✗ | ✓ | ✗ |
| OSS | ✓（GPL-3.0） | ✓（MIT） | ✓（MIT。辞書は CC BY-SA 4.0） | ✓（MIT） | ✓（MIT。モデルは CC BY-SA 4.0） | ✗ |

### 3.5 間接競合

| 機能 | Wispr Flow | Aqua Voice | VoiceInk | superwhisper | Typeless | Raycast | Espanso | TextExpander | Shodo | 文賢 |
|---|---|---|---|---|---|---|---|---|---|---|
| 出典 | [E2-1] | [E2-2] | [E2-3] | [E2-4] | [E2-5] | [E2-6] | [E2-7] | [E2-8] | [E2-9] | [E2-10] |
| 日英モードレス | — | — | — | — | — | — | — | — | — | — |
| ライブ変換 | — | — | — | — | — | — | — | — | — | — |
| アプリ別プロファイル | ✓（Styles） | 不明 | ✓（Modes：アプリ、URL） | ✓（Modes） | ✓（アプリごとの口調） | ✓（Auto Styling） | ✓（`filter_exec` など） | 部分（アプリの除外） | ✗ [E表] | 不明（辞書は手動で切り替え） |
| プロジェクト認識 | 部分（IDE に見えている変数名・ファイル名。プロジェクト全体の索引は記載なし） | 部分（エディタに出ているプロジェクト名を優先） | 不明（IDE 連携の記載なし） | 不明 | 不明 | 不明 | 部分（`filter_title` でウィンドウタイトルに当てる） | 不明 | ✗ | 不明 |
| コードからの辞書生成 | ✗（見えている語を拾う）[E表] | ✗（CLI で書き換えは可）[E表] | ✗ [E表] | ✗ [E表] | ✗ [E表] | ✗ [E表] | ✗ [E表] | ✗ [E表] | ✗ [E表] | ✗ [E表] |
| 業務文書からの辞書生成 | ✗ [E表] | ✗ [E表] | ✗ [E表] | ✗ [E表] | ✗ [E表] | ✗ [E表] | ✗ [E表] | ✗ [E表] | ✗ [E表] | ✗ [E表] |
| Git 履歴・差分の利用 | 不明 | 不明 | 不明 | 不明 | 不明 | 不明 | 不明 | 不明 | 不明 | 不明 |
| 動的辞書（外部 TSV 等の取り込み） | 部分（CSV 一括取り込み 1,000 件まで） | 部分（CLI で辞書を書き換え） | 部分（ファイルの入出力） | 部分（CSV 取り込み、`superwhisper vocab` CLI） | 部分（CSV 取り込み） | 部分（他製品からの移行、Snippets の JSON 入出力） | 不明 | 不明 | 部分（他ソフトからの辞書移行） | 不明 |
| 英字略語・造語の読み自動推定 | —（辞書は綴りのヒントで、読みを持たない）[E音声] | —（同左）[E音声] | — | — | — | — | — | — | — | — |
| 職種別プロファイル | 不明 | 不明 | 不明 | 不明 | 不明 | 不明 | 不明 | 不明 | 不明 | 不明 |
| チーム辞書 | ✓（Pro 以上） | ✓（Business） | ✗ | 不明（記載なし） | 不明（記載なし） | 部分（Snippets のみ） | 部分（Hub パッケージや YAML で配布） | ✓（Business） | ✓（Business） | ✓（組織のカスタム辞書） |
| 他 IME への辞書書き出し | ✗ [E空白] | ✗ [E空白] | ✗ [E空白] | ✗ [E空白] | ✗ [E空白] | ✗ [E空白] | ✗ [E空白] | ✗ [E空白] | ✗ [E空白] | ✗ [E空白] |
| 音声入力 | ✓ | ✓ | ✓ | ✓ | ✓ | ✓（Dictation） | ✗ | 不明（記載なし） | ✗ | ✗ |
| 外部サービス連携 | ✓（MCP、アプリ連携） | 不明 | 部分（クラウド事業者を選べる） | ✓（クラウド LLM） | 不明 | ✓（ElevenLabs、AI） | 不明 | ✓（MCP） | ✓（校正 API、Slack、CLI） | 不明 |
| ローカル処理 / オフライン | ✗（クラウド） | ✗（クラウド） | ✓（ローカル中心） | 部分（ローカル・クラウド） | ✗（クラウド） | ✗（音声はクラウド） | ✓ | ✗ [E表] | ✗ | ✗ |
| テレメトリー既定オフ | 不明（Context Awareness は既定オン） | 不明 | 不明 | 不明 | 不明 | 不明 | 不明 | 不明 | 不明 | 不明 |
| Windows | ✓ | ✓ | ✗ | ✓ | ✓ | ✓ | ✓ | ✓ | —（Web など） | —（クラウド） |
| macOS | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | — | — |
| Linux | ✗ | ✗ | ✗ | 不明（フッターに記載のみ） | ✓ | ✗ | ✓ | 不明（Chrome 拡張はある） | — | — |
| OSS | ✗ | 不明 | ✓（GPL-3.0） | ✗ | 不明 | ✗ | ✓（GPL-3.0） | ✗ | 不明（SaaS） | 不明 |

### 3.6 表から読み取れること

- **全製品で ✓ が 1 つも無い行**：「Git 履歴・差分の利用」「他 IME への辞書書き出し」。
- **✓ が 1 製品だけの行**
  - コードからの辞書生成：Kanade IME だけ。
  - 外部 TSV の自動反映：Mozkey と Karukan だけ。
- **部分しか無い行**
  - 業務文書からの辞書生成：ATOK（予定）だけ。
  - 英字略語・造語の読み推定：ATOK（予定）と Kanade（同梱辞書と手動上書き）だけ。
  - 職種別プロファイル：ATOK（分野別の専門辞書）、azooKey-Desktop と AKKC（profile）、Karukan（ペルソナ）だけ。
- **IME のチーム辞書は、✓ が 1 つも無い。** ✓ は音声入力・テキスト展開・校正（Wispr Flow、Aqua Voice、TextExpander、Shodo、文賢）にだけある。

---

## 4. 差別化の再評価

### 4.1 既に実現されている点

| 実現されている機能 | 製品 | 中身 | KotoScope との差 | 出典 |
|---|---|---|---|---|
| プロジェクト辞書 | Kanade IME | `kanade-indexer approve` でフォルダを承認すると、識別子を抽出して辞書を作る。`watch` で再索引する。登録したアプリにだけ候補を出す。同梱の開発用語 663 件の読み、`reading` で上書きできる | コードの識別子だけ。業務文書は確認できず。プロジェクトの判定はフォルダとアプリの結びつけで、自動判定ではない。Windows ではファイル通知が使えず手動で `index` する | [E1-1] |
| 文書からの辞書生成 | ATOK辞書ジェネレーター | ローカル LLM で文書から専門用語・固有名詞を抽出し、「より自然な読み」を付ける。スケジュールで再構築。Sync One で同期 | 提供は Windows 2027-02-01、Mac 2027 年夏以降。Git、プロジェクト単位の切替、チーム共有、コードへの対応は記載なし。有料のプロプライエタリ | [A5]、[E-atok] |
| 外部辞書の動的反映 | Mozkey | 2 列 TSV を最大 32 ファイル、約 3 秒で反映。README に「Git や業務システム、自作スクリプトによる TSV の管理・生成とも連携」 | 辞書の生成は利用者任せ。品詞・コストは指定できず、文中の語として連接しない | [A10] |
| 外部辞書の読み込み | Karukan | `user_dicts/` に置いたファイル（Mozc TSV とバイナリ）を自動で読み込む | 生成は利用者任せ | [E1-6] |
| 文脈語彙（開発） | Wispr Flow | IDE（Cursor、Windsurf、VS Code）に見えている変数・関数・クラス名を使う。修正から辞書へ自動登録。チームで辞書を共有 | 見えている範囲だけ。読みを持たず、日本語の精度の資料は無い。クラウド前提 | [E2-1]、[E音声] |
| 文脈語彙（開発） | Aqua Voice | 画面から変数名・ライブラリ名・CLI フラグを拾う。CLI で辞書を書き換えられる | 自動学習やリポジトリからの生成は記載なし。クラウド前提 | [E2-2] |
| 文脈を条件にした変換 | zenz-v3 / Zenzai、Karukan、azooKey-Desktop | profile、左右の文脈、topic / style（実験的）。変換ペルソナ。プロフィールプロンプト | 辞書ではなく変換時の条件。プロジェクトごとの自動差し替えは無い | [A9]、[E1-6]、[E-azD] |
| 個人の文章からの学習 | azooKey-Desktop＋Tuner | アクセシビリティ API で画面の文章を集め、N-gram 言語モデルを学習 | 辞書ではなく言語モデルの個人化。プロジェクト単位ではない | [A7] |
| 日英モードレス | Meltype ほか | コードモードではコメントと文字列の中だけ判定。Claude Code などの入力行も判定 | KotoScope の差別化要素ではない | [E1-2] |

### 4.2 まだ空いている点

元文書（[E空白]、[A11.2]）が「確認できなかった」としたもの。

1. **コードと業務文書をまとめて扱う。** README、設計書、Issue、議事録、コードのコメントやシンボル名を、一つのプロジェクト辞書にまとめる製品は確認できなかった。
2. **Git に連動した自動切替。** 今いるリポジトリやブランチ、ディレクトリを判定して辞書を切り替える製品は無かった。
   - Kanade は「フォルダを承認し、アプリに結びつける」方式。同じエディタで複数のプロジェクトを行き来すると区別できない可能性がある（E の記述。未検証）。
3. **Git の履歴・差分の利用。** §3 の表で ✓ も部分も無い。
4. **読みの推定の質。** 英字略語（`k8s`、`OAuth`）、キャメルケースの識別子、社内造語に自然な読みを付ける仕組みは確認できなかった。
5. **IME でのチーム辞書、特にリポジトリ同梱の辞書。** 辞書ファイルをリポジトリに置き、レビューして共有する運用は空いている。
6. **他 IME・音声入力ツールへの書き出し。** Mozkey の TSV、Karukan の `user_dicts/`、Mozc 形式、Wispr の CSV、superwhisper の CLI、Aqua の CLI、Raycast の JSON などへ書き出す口は、どの製品にも無い。
7. **ATOK が出るまでの時間と、ATOK が覆わない範囲。** macOS と Linux、ソースコード、Git 連動、OSS の点では、しばらく先行できる（E の評価）。

### 4.3 KotoScope が勝つべき軸と、その証明方法

証明には、B の KotoScope-Bench の設計案（[B5.6] の条件 A〜E、[B5.4] のタスク T1〜T5）を使う。

- B の設計案自体が「提案であり、まだ検証していない」と明記されている。
- 下表の「証明方法」の列のうち、B・R・D・N に無い工夫には「（本書の提案）」を付けた。

| 勝つべき軸 | 競合の状況 | 証明方法 |
|---|---|---|
| 1. 再現可能な評価による専門用語の入力精度 | 専門用語の公開ベンチは無い（[B0]）。精度の数値は各作者の自己計測（Kanade 74.85%、Asteria 91%、shunti 85.6% など。[E1-1]、[E1-5]、[E1-9]） | `anco evaluate` をコミット固定で使う。同じ評価 JSON で `user_dictionary` だけを差し替え、A（辞書なし）、B（KotoScope）、C（上限）、D（素朴な全部登録）を比べる。T1（用語単体の Top-1 / Top-k / MRR）、T2（文脈つきの用語命中率）を測る。Acc@1 の差は McNemar 検定、MRR はブートストラップの 95% 信頼区間。Zenzai（`--zenz`）でも同じ A〜E を回す [B5.6]。T3（AJIMEE-Bench と Mozc の回帰テスト）で一般文の精度が落ちないことを示す [B5.4] |
| 2. コード＋業務文書＋Git の統合 | Kanade はコードのみ、ATOK は文書のみ（予定） | B の条件 B を、「コードだけ」「文書だけ」「統合」で作り分けて差を見る（本書の提案）。Kanade 相当（識別子のみ）と ATOK 相当（文書のみ）の入力に近い比較になる。train / test は B の第一案どおり、Git のコミット時刻で分ける [B5.5] |
| 3. プロジェクトの自動切替 | 自動判定は確認できず。Kanade はフォルダとアプリの結びつけ | T4（誤爆）：別プロジェクトの文書を読みに変え、条件 E（他プロジェクトの辞書）で正解率が下がる割合を測る [B5.4]、[B5.6]。切替そのものの正しさは、N の文脈通知（Claude Code / Codex の hooks、VS Code 拡張、シェルの cd フック）の結合テストで確かめる [N6]。ターミナルの前面タブは公開 API が無く、近似になる [N3.7] |
| 4. 読み推定の質 | Kanade は同梱 663 件と手動上書き。ATOK は不明 | R の評価セット（表記、期待する読み、許容する揺れ。数百語規模）で、kanalizer と e2k C2K を完全一致と CER で比べる [R4.1]。e2k の公開値は C2K の完全一致 67.1%（一般語）[R2.2]。B の往復確認（推定した読みを `user_dictionary` に入れ、その読みから用語が出るか）を合わせて使う [B5.3] |
| 5. 既存 IME・音声入力への書き出し | どの製品にも無い | D のテスト観点（文字コード、ヘッダ、列数、品詞名の集合、文字数の上限）を CI で検査する [D7]。Mozc の `GuessIMEType` 相当で MSIME / ATOK と判別されるかを見る [D7]。Mozc 形式の辞書を `converter_main` の `--user_profile_dir` に置いて A と並べる（手順は B で未確認）[B4.2] |
| 6. チーム共有はリポジトリ同梱の辞書 | IME では確認できず。音声入力・校正はクラウドの共有 | 使ったコミット、エンジンのコミット、辞書、オプションをマニフェストに記録する（B の「固定」）[B5.5]。同じコミットから同じ辞書と同じ評価結果が出ることを CI で確かめる（本書の提案） |
| 7. クロスプラットフォームの OSS | OSS で Windows / macOS / Linux を全部持つのは Mozc、Meltype、Sumibi（Emacs）、iroha など。KotoScope の差別化機能を持つものは無い | N の CI 範囲（Rust コアの単体テストは ubuntu / windows / macos、TIP と IMK のビルド）を回す [N6]。依存ライセンスは `cargo-deny` の許可リストで、GPL と CC BY-SA の混入を CI で止める [LC1] |

### 4.4 脅威

| 脅威 | 根拠（事実） | 見立て |
|---|---|---|
| ATOK辞書ジェネレーターの提供 | Windows は 2027-02-01、Mac は 2027 年夏以降。ローカル LLM で用語を抽出し、「より自然な読み」を付ける。定期再構築。Sync One で 4 OS に同期。法人向けに ATOK Pro と ATOK Medical がある [A5]、[E-atok] | 「文書からの自動辞書化」だけでは差別化にならない（[A11.2] の結論）。対象のファイル形式、フォルダ指定、コード・Git 対応、組織での共有は公表されていないため、提供時に再確認が要る |
| Kanade IME の追随 | MIT、Rust、Windows / macOS。プロジェクト辞書の設計（承認・監視・アプリ範囲・取り消し）がすでにある。作成から約 3 週間で 8 回リリース [E1-1] | 業務文書の抽出や Git 連動の追加は、既存の設計の延長で可能と見られる（推測）。現時点で Stars 0、外部ユーザーの声は確認できず |
| Meltype の機能追加 | Stars 1,816、公開 2 か月で 33 回リリース。コードモードと GitHub 連携がある。分野別辞書の要望が Issue に出ている（#2333 ほか）[E1-2] | 開発者向けの利用者層が重なる（推測） |
| 音声入力の文脈語彙 | Wispr Flow は IDE の識別子、修正からの自動登録、チーム辞書を持つ。superwhisper と Aqua は CLI で外から辞書を書ける [E2-1]、[E音声] | E は「利用者がコーディングエージェントにリポジトリから語彙を作らせる運用は、今でも組めてしまう」と指摘。一方で E は、音声系を「KotoScope の辞書の供給先」と位置づけるほうが得とも評価している |
| 無料の大手 IME | Copilot Keyboard は無料で、毎月 1,000〜2,000 語を配る [E-copilot] | 一般語の新語対応では大手が強い。専門用語・社内語は対象外（記載なし） |

### 4.5 リスク

| リスク | 根拠（事実） | 出典 |
|---|---|---|
| エンジンへの依存 | AKKC は 0.x で、マイナー版でも破壊的変更がありうる。「カスタム辞書は限定的サポート」。Windows は公式の動作確認対象外。Mozc は Bazel＋Qt でビルドが重い（CI で 35〜115 分）。Karukan のモデル重みのライセンスは未確認 | [A8]、[B4.2]、[N4] |
| モデルのライセンス | zenz はすべて CC BY-SA 4.0。改変（量子化・微調整・蒸留）して配るとその重みは BY-SA。Mozkey の同梱表示（Apache-2.0）とモデルカードが食い違う | [L2.3]、[A9] |
| 差別化要素の陳腐化 | アプリ別プロファイル、文脈の利用、ローカル処理は「当たり前」 | [E差別化] |
| 文脈判定の限界 | ターミナル内のどのタブが前面かは分からない。Windows で外から cwd を知る公式の手段は無く、hooks などから通知してもらう方式になる | [N3.7] |
| 書き出し先の未確認事項 | MS-IME の新しい IME でのヘッダやコメント列の扱い、ATOK の UTF-8 受け付けなどが未確認。Google日本語入力 / Mozc と macOS には登録用の公開 API が無い | [D5]、[D8] |
| 評価の信頼性 | `anco evaluate` の動的ユーザ辞書は固定スコア `-10` で入り、KotoScope の重みを渡せない。公開文書は LLM の学習に入っている可能性がある。自作ベンチなので、比較条件の公開が前提になる | [B4.1]、[B5.5] |
| プライバシーへの警戒 | Wispr Flow は画面のスクリーンショット送信をめぐって炎上し、CTO が謝罪した（第三者の報道） | [E2-1] |

---

## 5. 再利用可能な技術とライセンス上の扱い

区分は L の結論（[L0]）に合わせた。

- **再利用可**：MIT / BSD / Apache-2.0 など。表示を残せば、コードの取り込みやデータの同梱ができる。
- **参考のみ**：GPL / AGPL / LGPL、ソース非公開、プロプライエタリ。コードは使わず、設計の参考に留める。
- **実行時ダウンロード**：CC BY-SA。本体に同梱せず、利用者の操作で取得する。

| 技術・資源 | 提供元 | ライセンス | 扱い | KotoScope での使い道 | 出典 |
|---|---|---|---|---|---|
| Mozc（エンジン、TSF / IMK / IBus のフロントエンド、インポーター） | google/mozc | BSD-3。辞書は NAIST / ICOT 条項と沖縄辞書 PD の表示が必要 | 再利用可 | 変換エンジンの候補、品質の基準線、他 IME 辞書の読み込み | [A2]、[L2.1] |
| Mozc の回帰テスト（`oss.tsv`、`regression.tsv`） | google/mozc | BSD-3 | 再利用可（`myoji.tsv` は元データが未確認） | T3 の退行テスト、命令の書式 | [B1.2] |
| AzooKeyKanaKanjiConverter（`anco` CLI を含む） | azooKey | MIT | 再利用可 | 変換エンジンの候補、評価 CLI | [A8]、[L2.2]、[B4.1] |
| azooKey_dictionary_storage | azooKey | Apache-2.0 | 再利用可（元データの出典が未記載なので、同梱前に作者へ確認） | 既定辞書 | [L2.2] |
| azooKey-Desktop（IMK の実装） | azooKey | MIT | 再利用可 | macOS フロントエンドのお手本 | [A7]、[N2.6] |
| Tuner（画面の文章の収集と重複除去） | azooKey | MIT | 再利用可 | 個人の文章からの学習の参考 | [A7]、[E-azD] |
| azooKey-Windows（Rust の TSF＋Swift DLL、C ABI） | fkunn1326 | MIT | 再利用可 | Windows で Swift エンジンを呼ぶ構成の参考 | [A8]、[N1.7] |
| Mozkey の外部 TSV 動的読み込み | koyasi777/mozkey | BSD-3（API 判定は NOASSERTION） | 再利用可 | 動的辞書の設計。KotoScope の辞書の書き出し先 | [A10]、[E-mozkey] |
| Kanade IME の承認型プロジェクト索引、識別子の分割と読み付け | owayo/kanade-ime | MIT | 再利用可 | プロジェクト索引（承認・監視・アプリ範囲・取り消し）の設計 | [E1-1] |
| karukan-engine、`karukan-dict build`、変換ペルソナ | togatoga/karukan | MIT OR Apache-2.0（モデル重みは未確認） | 再利用可（コード） | Rust 製エンジンの候補、Mozc TSV からの辞書ビルド | [E1-6]、[N4] |
| Sweet IME の軽量 GPT-2 推論、AJIMEE-Bench の評価 CLI | frost-1256/sweet-ime | MIT | 再利用可 | llama.cpp を使わない推論の参考 | [E1-4] |
| shuntelligence-open-engine-v1（約 6M パラメータの推論） | shuntilettuce | MIT（モデルの表記は食い違い） | 再利用可（コード） | 軽量な並べ替えモデルの参考 | [E1-9] |
| rakukan（TSF と推論ホストのプロセス分離、GPU バックエンドの自動選択） | fukuyori/rakukan | MIT | 再利用可 | Windows の構成の参考 | [E-rakukan] |
| Yume-IME（TSF の骨組み） | cyan-cs/yume-ime | MIT | 再利用可 | TSF IME の骨組み | [E1-8] |
| SampleIME、CorvusSKK | Microsoft、nathancorvussolis | MIT | 再利用可 | TSF の実装と名前付きパイプの ACL | [N1.7] |
| akaza（libakaza、`akaza-data evaluate`） | akaza-im | MIT（既定モデルに SKK-JISYO.L〔GPL-2.0〕由来のデータを含む） | コードは再利用可、既定モデルは同梱に注意 | 統計変換の候補、LCS ベースの評価 | [N4]、[B4.4] |
| lindera / vibrato / sudachi.rs / jpreprocess | 各プロジェクト | MIT / MIT OR Apache-2.0 / Apache-2.0 / BSD-3 | 再利用可 | 漢字かな混じり語の読み付け | [L2.5]、[R3.1] |
| kanalizer（英単語→読み） | VOICEVOX | コード・モデル・データセットとも MIT | 再利用可 | 英字の技術用語の読み推定（既定） | [L2.6]、[R4] |
| CMUdict、e2k の NGram 判定（CMUdict 由来） | cmusphinx、Patchethium | BSD-2 型 | 再利用可 | 発音できる語か、文字読みする略語かの判定 | [L2.6]、[R4] |
| IPAdic、UniDic 2.x（BSD を選択）、SudachiDict、naist-jdic、Wikidata（CC0） | 各提供元 | NAIST / ICOT、BSD、Apache-2.0、BSD-3、CC0 | 再利用可（表示が必要） | 辞書・読みのデータ | [LC2] |
| Meltype のコードモード、日英判定、ブラウザで実 IME を試す仕組み | yksr-melt/Meltype | GPL-3.0 | 参考のみ | コメント・文字列だけを判定する設計、IME の E2E テスト | [E1-2] |
| Asteria のラティス＋LLM 再採点、締め切り後の差分更新、精度評価セット | aruiki | AGPL-3.0 | 参考のみ | 再採点の設計 | [E1-5] |
| Sumibi のベンチマーク、変換開始の判定 | kiyoka/Sumibi | GPL-3.0 | 参考のみ | LLM 変換の評価（エラー率・速度・費用） | [E1-7] |
| Espanso のウィンドウタイトルでの切替 | espanso | GPL-3.0 | 参考のみ | プロジェクトに近い単位での切替 | [E2-7] |
| VoiceInk の Auto Learn の判定条件 | Beingpax/VoiceInk | GPL-3.0 | 参考のみ | 修正からの学習 | [E2-3] |
| macSKK、Squirrel、fcitx5-macos、hallelujahIM、Weasel、windows-chewing-tsf | 各プロジェクト | GPL-3.0 | 参考のみ | IME の構成 | [N1.7]、[N2.6] |
| PIME | EasyIME | LGPL（README と LICENSE で版が食い違う） | 参考のみ | IME の構成 | [N1.7] |
| SKK-JISYO 等、alkana / bep-eng.dic、KAKASI、pykakasi | 各提供元 | GPLv2+ / GPLv2 / GPL-3.0-or-later | 使わない（使うなら別配布） | — | [LC4] |
| Beki IME のアプリ別プロファイル（実行ファイルのパスで照合） | 個人開発 | 独自 EULA、ソース非公開 | 参考のみ（設計） | アプリ別プロファイルの設計 | [E1-3] |
| Wispr Flow のアクセシビリティ API による IDE 識別子の取得 | Wispr | プロプライエタリ | 参考のみ（設計） | その場の文脈を補う手段 | [E2-1] |
| zenz-v1〜v3.2（Zenzai の重み） | Miwa-Keita（Hugging Face） | CC BY-SA 4.0 | 実行時ダウンロード | ニューラル補正 | [L2.3]、[LC3] |
| iroha-kkc-v1 のモデル、Sweet IME の AI モデル、shunti の辞書 | 各作者 | CC BY-SA 4.0 | 実行時ダウンロード（使う場合） | — | [E-iroha]、[E1-4]、[E1-9] |
| JMdict / EDICT、Wikipedia 由来の読み | EDRDG、Wikipedia | CC BY-SA 4.0 | 実行時ダウンロード | 英語→カタカナの補助、読みのクロスチェック | [LC3]、[R2.1] |
| e2k の C2K / P2K の重み | Patchethium | 学習データが CC BY-SA（作者が派生物の可能性を指摘） | 実行時ダウンロード（任意） | kanalizer との比較 | [LC3]、[R2.2] |
| AJIMEE-Bench | azooKey | データ CC BY-SA 3.0、評価コード CC0 | 別のサブセットとして表示・継承を守って配る | T3 の退行テスト | [B1.1] |

---

## 6. かな漢字変換エンジン候補の比較

元文書の記述を並べたもの。**結論は書かない。選定は ADR-0007 で行う。**

- 統合担当が、本表と [native-ime-platforms.md §4](native-ime-platforms.md#4-かな漢字エンジン候補調査日時点github-api-で確認) を見て決める。
- N §4 には、別担当の推奨（コア側に変換エンジンの trait を切る案）が書かれている。

| 項目 | Mozc | AzooKeyKanaKanjiConverter | Zenzai / zenz | Mozkey 方式（Mozc＋llama-server＋zenz） | karukan-engine | akaza（libakaza） |
|---|---|---|---|---|---|---|
| ライセンス | コード BSD-3。辞書は IPAdic（NAIST / ICOT）・沖縄辞書 PD などが混在 [L2.1] | コード MIT、辞書 Apache-2.0（元データの出典は未記載）[L2.2] | 重み CC BY-SA 4.0。推論の llama.cpp は MIT [L2.3]、[A10] | BSD-3＋MIT＋CC BY-SA。同梱表示とモデルカードが食い違う [A11.1] | MIT OR Apache-2.0（README）。モデル重みは未確認 [N4] | MIT。既定モデルに GPL-2.0 由来のデータ [N4] |
| 言語 | C++ | Swift（6.1 以上） | GGUF（llama.cpp） | C++ | Rust | Rust |
| macOS への移植性 | 公式ビルド（pkg）、IMK [A2] | 純正の azooKey-Desktop が実例 [A7] | Metal。「M1 以上が望ましい」[A8] | macOS Universal の pkg を配布 [A10] | Swift の IMK 側が Rust を子プロセスとして起動する実例 [N2.5] | 不明（macOS でのビルドは未確認）[B4.4] |
| Windows への移植性 | 公式ビルド（MSI）、TSF [A2] | 公式の動作確認対象外。第三者の azooKey-Windows（アルファ）が Swift DLL＋C ABI で実証。Swift ランタイムの同梱が要る [A8] | CUDA / Vulkan（azooKey-Windows）、CPU は非推奨。Mozkey は CPU 版 llama-server で実用化 [A9] | x64 / ARM64 の MSI（未署名）[A10] | 第三者の karukan-windows（64bit アプリのみ、未署名）。rakukan もエンジンを利用 [N1.7]、[E-rakukan] | 不明 |
| ビルド | Bazel（Bazelisk）＋Qt。macOS は Xcode 16 以上。CI で 35〜115 分 [A2]、[B4.2] | SwiftPM。CLI は手元で 116 秒（実測、Zenzai なし）[B4.1] | Swift Package Traits の `Zenzai` / `ZenzaiCPU`。Apple では `ZenzBackend.xcframework` を取得 [A8] | Mozc と同じ（Bazel）＋llama-server [A10] | cargo（N は「Rust ネイティブで最も近い」と記載）[N4] | cargo（`--package akaza-data`）[B4.4] |
| 呼び出し方 | 別プロセスの mozc_server へ protobuf IPC、または C++ を直接リンク（Rust からは FFI）[A2] | Swift は SwiftPM。C / Rust は、Swift の dylib / DLL に `@_cdecl` などで C ABI を自作して FFI [A8] | AKKC の `zenzaiMode`（`profile`、`leftSideContext`）、または llama-server を別プロセス [A8]、[A10] | `mozc_server` → named pipe / Unix ソケット → `llama-server`（127.0.0.1）[A10] | Rust crate を直接、または JSON-RPC over stdio [N2.5] | Rust を直接 [N4] |
| ユーザー辞書の動的反映 | upstream は不明。ユーザー辞書は protobuf の `user_dictionary.db`、インポーターあり [A2] | `importDynamicUserDictionary`（固定スコア `-10`）、`anco dict build` で TSV から再ビルド。「カスタム辞書は限定的」[A8]、[B4.1] | 辞書ではなく並べ替えの条件（profile、文脈、topic）[A9] | ✓ 外部 TSV を約 3 秒で反映 [A10] | `user_dicts/` を自動で読み込む [E1-6] | 不明（ユーザー辞書の渡し方は未確認）[B4.6] |
| 評価 CLI | `converter_main`、`quality_regression_main`（Bazel が要る。手元は未実測）[B4.2] | `anco evaluate`（JSON、`user_dictionary` で辞書あり・なしを比較できる。実測済み）[B4.1] | `anco evaluate --zenz`（未実測）[B4.6] | 不明 | `karukan-cli`（AJIMEE-Bench を回せる）[E1-6]、[N6] | `akaza-data evaluate`（LCS ベース）[B4.4] |

その他の参考

- **Kanade IME**（MIT、Rust）：Mozc ワーカーと Tsumugi（GGUF 66.5 MB）の構成。6,600 件の一発変換正解率は 53.67%（Tsumugi なし）から 74.85%（あり）。作者の自己計測 [E1-1]。
- **Sweet IME**（MIT、Rust）：llama.cpp を使わない GPT-2 推論。xsmall 併用で平均 4.6 ms。作者の自己計測 [E1-4]。

---

## 7. 出典

元文書に書かれた URL を、元文書の節ごとに集めた。URL の確認は元文書の担当が行った（本書では再確認していない）。本書で参照しなかった URL は、各元文書を見ること。

### 7.1 competitors-direct-a.md

- 要約（ATOK 機能ページ）：https://www.atok.com/features/
- Mozc：https://github.com/google/mozc / https://github.com/google/mozc/blob/master/README.md / https://github.com/google/mozc/blob/master/docs/about_branding.md / https://github.com/google/mozc/blob/master/src/data/dictionary_oss/README.txt / https://github.com/google/mozc/blob/master/docs/build_mozc_in_osx.md / https://github.com/google/mozc/blob/master/docs/build_mozc_in_windows.md / https://github.com/google/mozc/issues
- Google日本語入力：https://www.google.co.jp/ime/ / https://jetstream.blog/2024/11/13/windows-google-japanese-input-arm-support-provisional/ / https://pc.watch.impress.co.jp/docs/column/macinfo/2109409.html / https://www.gizmodo.jp/2026/02/google-japanese-input-for-mac-now-supports-apple-silicon.html / https://www.google.com/intl/ALL_jp/ime/feature.html / https://support.google.com/ime/japanese/answer/166769?hl=ja / https://support.google.com/ime/japanese/answer/166765?hl=ja / https://internet.watch.impress.co.jp/docs/news/355796.html / https://forest.watch.impress.co.jp/docs/news/20131111_623062.html / https://www.google.co.jp/ime/cgiapi.html / https://forest.watch.impress.co.jp/docs/update/library/2137428.html / https://support.google.com/gboard/thread/370772954?hl=ja
- Microsoft IME：https://support.microsoft.com/ja-jp/windows/microsoft-日本語-ime-da40471d-6b91-4042-ae8b-713a96476916 / https://support.microsoft.com/en-us/windows/microsoft-japanese-ime-da40471d-6b91-4042-ae8b-713a96476916 / https://blogs.windows.com/japan/2017/02/02/windows-10-ime-accuracy-improvement-with-w10gohenkan/ / https://support.microsoft.com/ja-JP/Windows/Hardware/Input-Devices/advanced-input-methods-for-east-asian-languages / https://support.microsoft.com/kb/4576767 / https://learn.microsoft.com/en-us/windows/client-management/mdm/policy-csp-textinput / https://blogs.windows.com/japan/2021/05/10/windows-10-japanese-input-improvements/ / https://learn.microsoft.com/en-us/answers/questions/2154765/let-me-set-a-different-input-method-for-each-app-w / https://learn.microsoft.com/ja-jp/answers/questions/3835868/ime / https://support.microsoft.com/ja-jp/help/4042244/windows-10-use-dictation / https://blogs.windows.com/japan/2021/02/10/new-voice-typing-with-japanese-support/ / https://blogs.windows.com/japan/2026/04/23/copilot-keyboard-its-finally-here-the-official-release/ / https://www.microsoft.com/ja-jp/area/atlife/CopilotKeyboard / https://blogs.windows.com/japan/2026/01/20/copilot-keyboard-japanese-input/ / https://support.microsoft.com/help/5047288 / https://techcommunity.microsoft.com/discussions/windows10space/windows-10-ime-freezing/4364694/replies/4379162 / https://learn.microsoft.com/en-us/answers/questions/5581022/why-cant-microsoft-make-hiragana-the-default-input
- ATOK：https://www.atok.com/info/spec.html / https://www.atok.com/plan/ / https://www.justsystems.com/jp/news/j20261125b.html / https://www.watch.impress.co.jp/docs/news/2066336.html / https://gigazine.net/news/20251126-atok-update/ / https://www.atok.com/features/2026/ / https://www.atok.com/history/ / https://www.atok.com/info/features/engine.html / https://www.atok.com/info/comparing/windows.html / https://www.atok.com/info/features/cloud.html / https://forest.watch.impress.co.jp/docs/news/2066099.html / https://www.atok.com/
- azooKey（iOS）：https://github.com/azooKey/azooKey / https://apps.apple.com/jp/app/id1542709230
- azooKey-Desktop：https://github.com/azooKey/azooKey-Desktop / https://github.com/azooKey/azooKey-Desktop/blob/main/README.md / https://github.com/azooKey/azooKey-Desktop/blob/main/Core/Sources/Core/MagicConversion/AIBackend.swift / https://github.com/azooKey/Tuner
- AzooKeyKanaKanjiConverter：https://github.com/azooKey/AzooKeyKanaKanjiConverter / https://github.com/azooKey/AzooKeyKanaKanjiConverter/blob/main/README.md / https://github.com/azooKey/AzooKeyKanaKanjiConverter/blob/main/Package.swift / https://github.com/azooKey/AzooKeyKanaKanjiConverter/blob/main/Docs/zenzai.md / https://github.com/azooKey/azooKey_dictionary_storage / https://zenn.dev/azookey/articles/ea15bacf81521e / https://github.com/fkunn1326/azooKey-Windows
- Zenzai / zenz：https://huggingface.co/Miwa-Keita / https://huggingface.co/Miwa-Keita/zenz-v1
- Mozkey：https://github.com/koyasi777/mozkey / https://github.com/koyasi777/mozkey/blob/main/README.md

### 7.2 competitors-emerging-and-indirect.md

- 要約（ATOK辞書ジェネレーターの発表）：https://www.justsystems.com/jp/news/j20261125b.html
- 対象の存在確認：https://github.com/yksr-melt/Meltype / https://nyk2.sakura.ne.jp/BekiIME/ / https://github.com/frost-1256/sweet-ime / https://github.com/owayo/kanade-ime / https://github.com/aruiki/Asteria-Japanese-IME / https://github.com/togatoga/karukan / https://github.com/kiyoka/Sumibi / https://github.com/cyan-cs/yume-ime / https://github.com/shuntilettuce/Japanese-IME-for-HarmonyOS-next
- Kanade IME：https://github.com/owayo/kanade-ime/blob/main/docs/architecture.md / https://github.com/owayo/kanade-ime/blob/main/docs/usage.md / https://github.com/owayo/kanade-ime/blob/main/docs/dictionary-management.md / https://github.com/owayo/kanade-ime/issues / https://github.com/MoomA-0750/kanade-ime / https://github.com/nkyossi/kanade-ime-android
- Meltype：https://github.com/yksr-melt/Meltype/blob/main/docs/README.md / https://github.com/yksr-melt/Meltype/blob/main/docs/WINDOWS.md / https://forest.watch.impress.co.jp/docs/news/2156892.html / https://github.com/yksr-melt/Meltype/blob/main/docs/USAGE.md / https://github.com/yksr-melt/Meltype/blob/main/SECURITY.md / https://forest.watch.impress.co.jp/docs/news/2149926.html / https://github.com/yksr-melt/Meltype/issues / https://github.com/yksr-melt/Meltype/issues/2333
- Beki IME：https://nyk2.sakura.ne.jp/BekiIME/licenses.html / https://forest.watch.impress.co.jp/docs/review/2161379.html / https://nyk2.sakura.ne.jp/BekiIME/updates.html / https://nyk2.sakura.ne.jp/BekiIME/guide-writing.html / https://nyk2.sakura.ne.jp/BekiIME/guide-input.html / https://nyk2.sakura.ne.jp/BekiIME/guide-settings.html
- Sweet IME：https://github.com/frost-1256/sweet-ime/blob/main/docs/ADVANCED.md / https://github.com/frost-1256/sweet-ime/issues
- Asteria：https://www.stemstudio.jp/asteria / https://github.com/aruiki/Asteria-Japanese-IME/blob/main/docs/USER_GUIDE.md / https://github.com/aruiki/Asteria-Japanese-IME/blob/main/docs/PERFORMANCE.md / https://github.com/aruiki/Asteria-Japanese-IME/blob/main/docs/SPEC.md / https://github.com/aruiki/Asteria-Japanese-IME/issues
- Karukan：https://github.com/togatoga/karukan/blob/main/docs/configuration.md / https://github.com/togatoga/karukan/blob/main/docs/persona.md / https://github.com/togatoga/karukan/blob/main/docs/user-dictionary.md / https://github.com/togatoga/karukan/issues
- Sumibi：https://github.com/kiyoka/Sumibi/blob/main/AMBIENT.md / https://github.com/kiyoka/Sumibi/blob/main/FAQ.md / https://github.com/kiyoka/Sumibi/issues
- Yume-IME：https://zenn.dev/cyan_cs/articles/296594bfcdb3a4 / https://github.com/cyan-cs/yume-ime/blob/main/Doc/ja/dev_doc/architecture_ja.md
- shunti IME：https://github.com/shuntilettuce/Japanese-IME-for-HarmonyOS-next/releases/tag/shuntelligence-v8
- ATOK（次期版）：https://www.techno-edge.net/article/2026/11/25/5813.html / https://innovatopia.jp/ai/ai-news/72740/
- azooKey-Desktop：https://github.com/azooKey/azooKey-Desktop/releases/tag/v0.1.5 / https://github.com/azooKey/azooKey-Desktop/issues
- Mozkey：https://github.com/koyasi777/mozkey/issues
- Google日本語入力 / Mozc：https://github.com/google/mozc/blob/master/VOCABULARY_POLICY.md / https://github.com/google/mozc/commits / https://blog.google/products-and-platforms/platforms/android/gemini-intelligence/
- rakukan：https://github.com/fukuyori/rakukan
- iroha：https://github.com/TetsuakiBaba/iroha
- Hatoko：https://github.com/chigichan24/hatoko
- 簡易紹介：https://github.com/YAMA-TANA/fumiori-ai-ime / https://github.com/taizoy0725/roman / https://github.com/michi-1221/AImaiIME / https://github.com/BonoJovi/Bonolith / https://github.com/C0uki/Ohagey / https://zenn.dev/komatsuh/articles/komatsuh_ime_news_2026_05
- Wispr Flow：https://wisprflow.ai/pricing / https://baseten.co/customers/wispr-flow / https://wisprflow.ai/canto / https://www.getvoibe.com/resources/wispr-flow-review/ / https://docs.wisprflow.ai/articles/4052411709-teach-flow-your-words-with-the-dictionary / https://wisprflow.ai/data-controls / https://docs.wisprflow.ai/articles/4678293671-feature-context-awareness / https://docs.wisprflow.ai/articles/6434410694-use-flow-with-cursor-vs-code-and-other-ides / https://wisprflow.ai/post/personalized-style / https://docs.wisprflow.ai/articles/7133384604-restrict-org-wide-snippet-and-dictionary-sharing-snippet-sharing-policy / https://www.eesel.ai/blog/wispr-flow-review
- Aqua Voice：https://aquavoice.com/pricing / https://aquavoice.com/blog/voice-coding-cursor-claude-code / https://aquavoice.com/guide/dictionary / https://aquavoice.com/use-cases/cursor
- VoiceInk：https://github.com/Beingpax/VoiceInk / https://tryvoiceink.com/docs/local-models / https://tryvoiceink.com/docs/auto-learn-dictionary / https://tryvoiceink.com/docs/modes / https://tryvoiceink.com/docs/context-awareness / https://tryvoiceink.com/pricing / https://github.com/Beingpax/VoiceInk/issues
- superwhisper：https://superwhisper.com/pricing / https://superwhisper.com/docs/get-started/interface-vocabulary / https://superwhisper.com/docs/modes
- Typeless：https://www.typeless.com/pricing / https://www.laxis.com/ja/blog/typeless-review/ / https://www.typeless.com/help/quickstart/personalization
- Raycast：https://www.raycast.com/pricing / https://www.raycast.com/changelog/macos/0-57 / https://raycast.com/changelog/macos/2-11 / https://manual.raycast.com/ai/dictation / https://manual.raycast.com/snippets
- Espanso：https://espanso.org/docs/get-started/ / https://espanso.org/docs/configuration/app-specific-configurations/ / https://github.com/espanso/espanso/issues
- TextExpander：https://textexpander.com/pricing / https://textexpander.com/learn/using/preferences/prevent-snippets-from-expanding-in-specific-apps / https://textexpander.com/learn/using/snippets/snippet-groups/sharing-snippet-groups / https://community.textexpander.com/t/abbreviation-doesnt-disappear-in-notion/460
- Shodo：https://shodo.ink/pricing/ / https://workspace.google.com/marketplace/app/shodo_ai%E6%A0%A1%E6%AD%A3/849529889214 / https://pypi.org/project/shodo / https://github.com/Songmu/goshodo
- 文賢：https://rider-store.jp/bun-ken/ / https://www.itreview.jp/products/bunken/profile
- その他の日本語 AI 入力支援：https://webtan.impress.co.jp/n/2025/02/14/48662 / https://support.microsoft.com/en-gb/accessibility/windows/voice-access/history-of-voice-access-updates

### 7.3 ほかの元文書（本書で参照した節の URL）

- license-analysis.md
  - Mozc：https://github.com/google/mozc/blob/master/LICENSE
  - AKKC：https://github.com/azooKey/AzooKeyKanaKanjiConverter/blob/main/LICENSE / https://github.com/azooKey/AzooKeyKanaKanjiConverter/blob/main/.gitmodules / https://github.com/azooKey/azooKey_dictionary_storage/blob/main/LICENSE
  - zenz：https://huggingface.co/Miwa-Keita/zenz-v2.5-small / https://huggingface.co/Miwa-Keita/zenz-v3.1-small / https://huggingface.co/Miwa-Keita/zenz-v3.2-small-gguf / https://huggingface.co/ku-nlp/gpt2-small-japanese-char
  - 読み生成の資源：https://github.com/VOICEVOX/kanalizer / https://huggingface.co/VOICEVOX/kanalizer-model / https://github.com/cmusphinx/cmudict/blob/master/LICENSE / https://www.edrdg.org/edrdg/licence.html / https://github.com/Patchethium/e2k#license / https://www.wikidata.org/wiki/Wikidata:Licensing
  - 互換性の一次情報：https://www.gnu.org/licenses/license-list.html / https://creativecommons.org/licenses/by-sa/4.0/legalcode.en / https://rust-lang.github.io/api-guidelines/necessities.html#crate-and-its-dependencies-have-a-permissive-license-c-permissive
- reading-generation-survey.md：https://github.com/Patchethium/e2k#performance / https://github.com/VOICEVOX/kanalizer/tree/main/infer/crates/kanalizer-rs / https://github.com/Patchethium/e2k/blob/master/e2k-rs/README.md
- ime-dictionary-formats.md：https://learn.microsoft.com/en-us/windows/win32/api/msime/nn-msime-ifedictionary / https://learn.microsoft.com/en-us/windows/win32/api/msime/nf-msime-ifedictionary-registerword / https://developer.apple.com/documentation/appkit/nsspellchecker/userreplacementsdictionary / https://developer.apple.com/documentation/uikit/uilexicon
- benchmarks-and-datasets.md：https://github.com/azooKey/AJIMEE-Bench / https://github.com/google/mozc/tree/master/src/data/test/quality_regression_test / https://github.com/azooKey/AzooKeyKanaKanjiConverter/blob/main/Docs/cli.md / https://github.com/azooKey/AzooKeyKanaKanjiConverter/blob/main/Sources/CliTool/Subcommands/EvaluateCommand.swift / https://github.com/google/mozc/blob/master/src/converter/converter_main.cc / https://github.com/akaza-im/akaza
- native-ime-platforms.md：https://github.com/microsoft/Windows-classic-samples/tree/main/Samples/IME/cpp/SampleIME / https://github.com/nathancorvussolis/corvusskk / https://github.com/EasyIME/PIME / https://github.com/chewing/windows-chewing-tsf / https://github.com/rime/weasel / https://github.com/mtgto/macSKK / https://github.com/rime/squirrel / https://github.com/fcitx/fcitx5-macos / https://github.com/dongyuwei/hallelujahIM / https://github.com/togatoga/karukan/blob/main/karukan-im/macos/README.md / https://github.com/daac-tools/vibrato / https://github.com/lindera/lindera

<!-- 元文書の節へのリンク（参照形式） -->

[A1]: competitors-direct-a.md#1-比較表概要
[A2]: competitors-direct-a.md#2-mozcgooglemozc
[A3]: competitors-direct-a.md#3-google日本語入力
[A4]: competitors-direct-a.md#4-microsoft-ime
[A5]: competitors-direct-a.md#5-atok
[A6]: competitors-direct-a.md#6-azookeyios--ipados
[A7]: competitors-direct-a.md#7-azookey-desktopmacos-版-azookey
[A8]: competitors-direct-a.md#8-azookeykanakanjiconverterakkc重点
[A9]: competitors-direct-a.md#9-zenzai--zenzモデル重点
[A10]: competitors-direct-a.md#10-mozkeykoyasi777mozkey
[A11.1]: competitors-direct-a.md#111-エンジンの再利用候補
[A11.2]: competitors-direct-a.md#112-差別化が既存で実現されているか
[E表]: competitors-emerging-and-indirect.md#重点項目の比較表
[E1-1]: competitors-emerging-and-indirect.md#1-1-kanade-imeowayokanade-ime最も重なる競合
[E1-2]: competitors-emerging-and-indirect.md#1-2-meltypeyksr-meltmeltype
[E1-3]: competitors-emerging-and-indirect.md#1-3-beki-ime冪
[E1-4]: competitors-emerging-and-indirect.md#1-4-sweet-imefrost-1256sweet-ime
[E1-5]: competitors-emerging-and-indirect.md#1-5-asteriaaruikiasteria-japanese-ime
[E1-6]: competitors-emerging-and-indirect.md#1-6-karukantogatogakarukan
[E1-7]: competitors-emerging-and-indirect.md#1-7-sumibikiyokasumibi
[E1-8]: competitors-emerging-and-indirect.md#1-8-yume-imecyan-csyume-ime
[E1-9]: competitors-emerging-and-indirect.md#1-9-shunti-imeshuntilettucejapanese-ime-for-harmonyos-next
[E-atok]: competitors-emerging-and-indirect.md#atokジャストシステム次期版の辞書ジェネレーター
[E-azD]: competitors-emerging-and-indirect.md#azookey-desktopazookey-on-macos
[E-mozkey]: competitors-emerging-and-indirect.md#mozkeymozc-の非公式フォーク
[E-copilot]: competitors-emerging-and-indirect.md#copilot-keyboardmicrosoft
[E-rakukan]: competitors-emerging-and-indirect.md#rakukanfukuyorirakukan
[E-iroha]: competitors-emerging-and-indirect.md#irohatetsuakibabairoha
[E-hatoko]: competitors-emerging-and-indirect.md#hatokochigichan24hatoko
[E-other]: competitors-emerging-and-indirect.md#簡易紹介実在のみ確認詳しくは調べていない
[E2-1]: competitors-emerging-and-indirect.md#2-1-wispr-flow音声入力文脈認識が最も進んだ競合
[E2-2]: competitors-emerging-and-indirect.md#2-2-aqua-voice音声入力
[E2-3]: competitors-emerging-and-indirect.md#2-3-voiceink音声入力oss
[E2-4]: competitors-emerging-and-indirect.md#2-4-superwhisper音声入力
[E2-5]: competitors-emerging-and-indirect.md#2-5-typeless音声入力
[E2-6]: competitors-emerging-and-indirect.md#2-6-raycastsnippets--ai--dictation
[E2-7]: competitors-emerging-and-indirect.md#2-7-espansoテキスト展開oss
[E2-8]: competitors-emerging-and-indirect.md#2-8-textexpanderテキスト展開
[E2-9]: competitors-emerging-and-indirect.md#2-9-shodoai校正
[E2-10]: competitors-emerging-and-indirect.md#2-10-文賢ウェブライダー
[E差別化]: competitors-emerging-and-indirect.md#kotoscope-の差別化要素ごとの判定
[E音声]: competitors-emerging-and-indirect.md#音声入力系との重なり
[E空白]: competitors-emerging-and-indirect.md#空白として残っているところ
[E打ち手]: competitors-emerging-and-indirect.md#打ち手の示唆
[L0]: license-analysis.md#0-結論の要約
[L2.1]: license-analysis.md#21-mozc
[L2.2]: license-analysis.md#22-azookeykanakanjiconverter
[L2.3]: license-analysis.md#23-zenzai--zenz-モデルhugging-face-miwa-keita
[L2.5]: license-analysis.md#25-rust-の形態素解析器
[L2.6]: license-analysis.md#26-読み生成に使える資源
[LC1]: license-analysis.md#c1-本体のライセンス
[LC2]: license-analysis.md#c2-同梱してよい資源本体リポジトリとバイナリに入れてよい
[LC3]: license-analysis.md#c3-ビルド時実行時ダウンロードにすべき資源
[LC4]: license-analysis.md#c4-使わない資源
[R2.1]: reading-generation-survey.md#21-方式の一覧
[R2.2]: reading-generation-survey.md#22-e2k-の公開精度
[R3.1]: reading-generation-survey.md#31-辞書サイズとライセンス
[R4]: reading-generation-survey.md#4-推奨するベースライン構成
[R4.1]: reading-generation-survey.md#41-次にやること実装者向け
[D5]: ime-dictionary-formats.md#5-公開-api-による自動登録
[D7]: ime-dictionary-formats.md#7-実装者向けテスト観点仕様から直接導けるもの
[D8]: ime-dictionary-formats.md#8-未確認事項実機での確認が必要
[B0]: benchmarks-and-datasets.md#0-要約
[B1.1]: benchmarks-and-datasets.md#11-ajimee-benchazookey
[B1.2]: benchmarks-and-datasets.md#12-mozc-の評価データ
[B4.1]: benchmarks-and-datasets.md#41-azookey-の-cli-anco推奨実測済み
[B4.2]: benchmarks-and-datasets.md#42-mozc-の-converter_main--quality_regression_main本物の-mozcただしビルドが重い
[B4.4]: benchmarks-and-datasets.md#44-akazaakaza-data-check--evaluate
[B4.6]: benchmarks-and-datasets.md#46-比較のまとめ
[B5.3]: benchmarks-and-datasets.md#53-評価対象の用語と読みの決め方クロスチェック
[B5.4]: benchmarks-and-datasets.md#54-タスクの種類
[B5.5]: benchmarks-and-datasets.md#55-データの分け方とリークの防止
[B5.6]: benchmarks-and-datasets.md#56-比較の条件同じエンジン同じ入力辞書だけを変える
[N1.7]: native-ime-platforms.md#17-公式サンプルと-oss-実装
[N2.5]: native-ime-platforms.md#25-swift-から-rust-を呼ぶ構成
[N2.6]: native-ime-platforms.md#26-macos-の-ime-oss
[N3.7]: native-ime-platforms.md#37-判別の限界まとめ
[N4]: native-ime-platforms.md#4-かな漢字エンジン候補調査日時点github-api-で確認
[N6]: native-ime-platforms.md#6-ci-で検証できる範囲実機が必要な範囲
