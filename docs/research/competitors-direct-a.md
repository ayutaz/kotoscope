# 競合調査：直接競合 A 群（日本語 IME とかな漢字変換エンジン）

- 調査日：2026-12-03
- 対象：Mozc、Google日本語入力、Microsoft IME、ATOK、azooKey（iOS/macOS）、AzooKeyKanaKanjiConverter、Zenzai / zenz、Mozkey
- 方針：一次情報（公式サイト、GitHub リポジトリ、LICENSE、リリース、Issue、Hugging Face のモデルカード）で確認した。確認できなかった項目は「不明」と書いた。GitHub の数値は `gh api` で 2026-12-03 に取得した。
- 注：ユーザー辞書の形式の詳細は別担当のため、本書では辞書の「有無」と「インポート機能の有無」だけを扱う。

---

## 0. 要約

1. **エンジンの候補は実質 2 つ。** OSS のかな漢字変換エンジンとして KotoScope に組み込めるのは、Mozc（C++、BSD-3、Bazel）と AzooKeyKanaKanjiConverter（Swift、MIT、SwiftPM）の 2 つ。ニューラル補正の Zenzai（zenz モデル + llama.cpp）は、どちらにも接続した実例がある。
   - AzooKeyKanaKanjiConverter には純正の macOS IME（azooKey-Desktop）がある。
   - Mozc には Mozkey（Mozc fork、Windows / macOS 配布あり）がある。
2. **AzooKeyKanaKanjiConverter（以下 AKKC）は Windows でも動く。** 第三者の移植 `fkunn1326/azooKey-Windows`（MIT、Rust の TSF フロントエンド + Swift の動的ライブラリ、C ABI で呼び出す）が実証している。
   - ただしアルファ版（リリースは `v0.1.0-alpha1` の 1 回だけ）で、最終 push は 2026-07-26。学習・辞書登録・辞書インポートは未実装。
   - AKKC 本体の動作確認は iOS / macOS / visionOS / Ubuntu。Windows は公式の動作確認対象に入っていない。ただし `Package.swift` には Windows 向けの条件分岐がある。
3. **zenz モデルの重みは CC-BY-SA 4.0。** Hugging Face のモデルカードで確認した。
   - 現行の推奨は zenz-v3.2-small-gguf（Q5_K_M、73.9 MB）と zenz-v3.2-xsmall-gguf（21.0 MB）。
   - AKKC の既定辞書（azooKey_dictionary_storage）は Apache-2.0。
   - コード（MIT / BSD-3）と、モデル（CC-BY-SA）・辞書（Apache-2.0 / IPAdic 系）のライセンスが分かれている点に注意が要る。
4. **Mozc は全 OS でビルドできる。** Bazel（Bazelisk）で Windows（MSI）、macOS（pkg）、Linux、Android ライブラリをビルドでき、公式の GitHub Actions も 4 OS で回っている。
   - コードは BSD-3。同梱の OSS 辞書は IPAdic（NAIST の独自ライセンス）、沖縄辞書（Public Domain）、Google の追加分が混在する。
   - Google日本語入力のシステム辞書・共起データ・読み補正データは OSS 版に含まれない。
5. **差別化の一部は、既存製品で部分的に実現済み。** 「業務文書・Git からの用語抽出 → プロジェクト別辞書の自動生成」をそのまま実装した製品は、A 群には見当たらなかった。ただし近い機能が 2 つある。
   - **Mozkey の「外部辞書」**：Git や業務システムが生成した TSV を、約 3 秒以内に自動で再読み込みし、変換候補に出す。最大 32 ファイル。
   - **azooKey-Desktop の「プロフィールプロンプト」と Tuner 連携**：Tuner は、アクセシビリティ API で画面のテキストを集めて N-gram を学習する。
   - 自動抽出・読み推定・プロジェクト単位の切替・チーム共有は、確認した範囲ではどの製品にもない。
6. **商用 3 製品**（Google日本語入力 / Microsoft IME / ATOK）は、いずれもユーザー辞書を持つ。インポートの可否と組織配布の状況は各節を参照。
   - Microsoft IME には、グループポリシーや Intune で辞書を配る公式の手段が見つからなかった。
   - 2026-04 に別製品「Copilot Keyboard」が正式公開され、Microsoft IME のユーザー辞書をインポートできる。

---

## 1. 比較表（概要）

| 項目 | Mozc | Google日本語入力 | Microsoft IME | ATOK | azooKey (iOS) | azooKey-Desktop (macOS) | AKKC | Mozkey |
|---|---|---|---|---|---|---|---|---|
| 対応OS | Linux / Windows / macOS / Android(lib) | 別節 | Windows 10/11 | 別節 | iOS/iPadOS 17.6+、visionOS 1.3+ | macOS 15 で確認（14/26 は未検証） | iOS16+ / macOS13+ / visionOS1+ / Ubuntu22.04+ | Windows x64/ARM64、macOS Universal |
| ライセンス | BSD-3（辞書は混在） | プロプライエタリ | プロプライエタリ | プロプライエタリ | MIT | MIT | MIT（辞書 Apache-2.0、モデル CC-BY-SA 4.0） | BSD-3（Mozc 由来）＋同梱物は個別 |
| 言語 | C++ | 不明（非公開） | 不明（非公開） | 不明（非公開） | Swift | Swift | Swift | C++ |
| 変換エンジン | 統計的（辞書 + 連接コスト） | 不明 | 不明（公式説明なし） | 別節 | AKKC + Zenzai | AKKC + Zenzai | n-gram + Viterbi、Zenzai で補正 | Mozc + Zenz 補正（二層） |
| ニューラルモデル | なし | 不明 | 不明 | 別節 | zenz（オフライン） | zenz-v3.1-small Q5_K_M（同梱） | zenz 系 GGUF | zenz-v3.2-small Q5_K_M（同梱、CPU 推論） |
| ライブ変換 | なし（upstream） | 別節 | 不明 | 別節 | あり | あり | （ライブラリ） | あり（遅延付き） |
| 日英モードレス | なし | 別節 | 不明 | 別節 | Issue #792 で要望中 | Issue #401 で要望中 | 英字 reading の辞書エントリに対応 | 英字表記辞書（IME の切替不要） |
| 外部連携 | なし | 別節 | Bing のクラウド候補 | 別節 | なし | OpenAI API / Apple Foundation Models（いい感じ変換） | なし | なし（ローカル TSV のみ） |
| 価格 | 無償（OSS） | 別節 | OS 標準（価格の明記なし） | 別節 | 無料・課金なし | 無償（OSS） | 無償（OSS） | 無償（OSS） |
| GitHub Stars（2026-12-03） | 3,046 | — | — | — | 824 | 1,125 | 183 | 1,082 |

出典は各節に記載。

---

## 2. Mozc（google/mozc）

- **リポジトリ**：https://github.com/google/mozc
  - Stars 3,046、forks 594（2026-12-03 取得）
  - 最終 push 2026-12-02、最終コミット 2026-12-01
- **概要**：Google日本語入力のソースコードの一部を OSS として公開したもの。
  - README には「not an officially supported Google product」とある。
  - QA は無く、「There is no stable version」とされている（README の Release Plan 節）。
  - 出典：https://github.com/google/mozc/blob/master/README.md
- **Google日本語入力との違い**（出典：https://github.com/google/mozc/blob/master/docs/about_branding.md）
  - システム辞書：Google日本語入力は社内辞書、Mozc は OSS 辞書。
  - Collocation Data、Reading Correction Data、Suggestion Filter：Mozc では "Placeholder only"（中身なし）。
  - クラッシュ報告・利用統計・Google Update：Mozc には無い。
- **対応OS**：Linux、Windows、macOS、Android（ライブラリ）。README のビルドバッジで、4 OS の GitHub Actions が動いている。
  - macOS のビルド要件は「64-bit macOS 12 and later」、Windows は「64-bit Windows 10 or later」（各ビルド文書）。
  - Issue #1458 で、最低 macOS を 13 に上げる提案が出ている。
- **ライセンス**：Google が書いたコードは BSD-3-Clause。`src/third_party` と `src/data/dictionary_oss/` は別扱い。
  - 出典：README の License 節
  - GitHub API の `license` は `NOASSERTION`（LICENSE ファイルは BSD-3 の本文）。
- **同梱辞書のライセンス**（出典：https://github.com/google/mozc/blob/master/src/data/dictionary_oss/README.txt）
  - 語彙は基本的に IPAdic（mecab-ipadic-2.7.0-20070801）と同じ。IPAdic は NAIST のライセンスで、ICOT Free Software の条件を含む。
  - 固有名詞は沖縄辞書で補っている。沖縄辞書は「Public Domain Data です。使用・変更・配布に関しては一切の制限をつけません」。
  - そのほか、Google が手で加えた語と、Web から集めたカタカナ語・複合語が入っている。
  - 郵便番号辞書は OSS 版に含まれない（自分で生成する手順は記載されている）。
- **使用言語・アーキテクチャ**
  - 使用言語：C++（GitHub の言語表示）
  - クライアント・サーバ構成：`mozc_server`、`mozc_renderer`、Windows は TSF の `tip`。Issue #1376、#1600 や azooKey-Windows の参考文献欄で、`src/win32/tip` への言及がある。
- **ビルド体系**：Bazel（Bazelisk 経由）。
  - macOS：Xcode 16 以上（Command Line Tools だけでは不可）、Python 3.12 以上、CMake 3.18.4 以上（Qt6 のビルド用）、Qt 6.9.1。`bazelisk build package --config release_build` で `Mozc.pkg` を作る。`--macos_cpus` で Universal ビルドもできる。
    - 出典：https://github.com/google/mozc/blob/master/docs/build_mozc_in_osx.md
  - Windows：Visual Studio 2022（2026 も可）、Windows 11 SDK、MSVC v143、ATL、Python 3.12 以上、.NET 6 以上、Bazelisk。`update_deps.py` が LLVM 23.1.6、MSYS2、Ninja、Qt 6.9.1 を取得する。成果物は `Mozc64.msi`。
    - 出典：https://github.com/google/mozc/blob/master/docs/build_mozc_in_windows.md
  - GitHub Actions の成果物から MSI / pkg をダウンロードすることもできる（各ビルド文書）。
- **変換エンジン・モデル**
  - 辞書と連接コストによる統計的変換。ニューラルモデルは upstream にない。
  - モデルサイズ・推論速度・メモリ使用量は、一次情報に記載がなく「不明」。
- **ユーザー辞書**：あり。
  - 保存形式は protobuf の `UserDictionaryStorage`（`src/protocol/user_dictionary_storage.proto`）。
  - インポーターは `IMEType` として MOZC / MSIME / ATOK / KOTOERI / GBOARD_V1 を列挙している（`src/client/user_dictionary/user_dictionary_importer.h`）。
  - 形式の詳細は別担当。
- **ライブ変換・日英モードレス・アプリ別プロファイル・プロジェクト認識・動的辞書・チーム辞書・音声入力・外部連携**：upstream の README・文書では確認できず「不明」。Mozkey などの fork はライブ変換を追加している。
- **価格**：無償（OSS）。
- **リリース頻度**：GitHub Releases は無く、タグで版を管理している。

  | タグ | コミット日 |
  |---|---|
  | 2.32.5994.102 | 2025-10-22 |
  | 3.33.6133 | 2026-03-12 |
  | 3.34.6239 | 2026-06-24 |
  | 3.35.6354 | 2026-10-16 |

  概ね 3〜4 か月に 1 回。コミットは毎週ある。
- **主な不具合**（open Issue 35 件。抜粋）
  - #1545：macOS Apple Silicon で、約 4.2 万語のユーザー辞書を扱うと DictionaryTool が約 100GB のメモリを消費する（Google日本語入力 v3.33）。
  - #1620：macOS 27 で、Google日本語入力のひらがな等のモードが AppleEnabledInputSources に登録されない。
  - #1640：macOS の候補ウィンドウが (0,0) に再表示される。
  - #1608：Windows のサジェストウィンドウが、キーを打つたびに上下へ跳ぶ。
  - #1483：データ生成の genrule が HOME にアクセスしてビルドエラーになる。
  - 出典：https://github.com/google/mozc/issues
- **KotoScope が再利用できるもの**
  - BSD-3 で、Windows（TSF）、macOS（InputMethodKit）、Linux（IBus / Fcitx）のフロントエンド実装一式とインストーラまでそろう。OS を横断する IME の土台としては最も成熟している。
  - Bazel と Qt を含むビルドは重い。C++ なので、Rust からは FFI、Swift からは C++ 相互運用で包むことになる。
  - Mozc サーバのプロトコルは protobuf の IPC なので、プロセスを分けて組み込むこともできる。

---

## 3. Google日本語入力

（ATOK と Google日本語入力は別の調査担当がまとめた。下記の出典 URL はその担当が確認したもの。）

<!-- GOOGLE_PLACEHOLDER -->

---

## 4. Microsoft IME

（Microsoft の公式一次情報を別の調査担当がまとめた。）

- **対応OS**：Windows 11 / Windows 10。Windows 10 のサポートは 2025-10-14 に終了。
  - 出典：https://support.microsoft.com/ja-jp/windows/microsoft-日本語-ime-da40471d-6b91-4042-ae8b-713a96476916
- **価格**：OS の標準機能として提供されている。公式ページに価格の明記はなく「不明」（同上の en-us ページ）。
- **ライセンス・使用言語・アーキテクチャ・使用モデル・モデルサイズ・推論速度・メモリ使用量**：非公開で「不明」。
- **変換エンジン**：AI・LLM を使っているという公式の説明は見つからず「不明」。
  - 2017 年の公式ブログには、誤変換レポートを基に「語彙の拡充や言語モデルの改良」を行っているとある。
  - 出典：https://blogs.windows.com/japan/2017/02/02/windows-10-ime-accuracy-improvement-with-w10gohenkan/
- **予測入力・外部サービス連携**：「全般 > 予測入力」で次の 3 つを設定できる。
  - 「入力履歴を使用する」
  - 「システム辞書を使用する」
  - 「提案サービスを使用する」：オンにすると入力内容が暗号化されて Microsoft に送られ、Bing から候補を受け取る（クラウド候補）。
  - 出典：https://support.microsoft.com/en-us/windows/microsoft-japanese-ime-da40471d-6b91-4042-ae8b-713a96476916 、https://support.microsoft.com/ja-JP/Windows/Hardware/Input-Devices/advanced-input-methods-for-east-asian-languages
  - 「りんな」の候補と住所の提案サービスは 2020-08-13 に終了（https://support.microsoft.com/kb/4576767）。
  - 管理ポリシー `AllowIMENetworkAccess` で、拡張辞書・検索連携・クラウド候補をまとめて禁止できる（https://learn.microsoft.com/en-us/windows/client-management/mdm/policy-csp-textinput）。
- **ライブ変換・日英モードレス**：公式の記述はなく「不明」。
  - 関連して「あ/A キー（ImeOn/ImeOff）」が入った（https://blogs.windows.com/japan/2021/05/10/windows-10-japanese-input-improvements/）。
- **アプリ別プロファイル**：IME 自体の機能としては「不明」。
  - OS 側に「アプリ ウィンドウごとに異なる入力方式を設定する」がある。Q&A では、アップデート後に効かなくなったという報告（2025-02）がある。
  - 出典：https://learn.microsoft.com/en-us/answers/questions/2154765/let-me-set-a-different-input-method-for-each-app-w
- **ユーザー辞書**：あり（「学習と辞書 > ユーザー辞書ツールを開く」、「単語の追加」）。出典：上記の ja-jp ページ
- **辞書のインポート**：Microsoft 公式記事では記述を確認できなかった（公式記述は「不明」）。
  - Microsoft Q&A の回答（社員ではない独立アドバイザー）は、「ツール > テキストファイルからの登録」で読み込めると案内している。
  - 出典：https://learn.microsoft.com/ja-jp/answers/questions/3835868/ime
- **システム辞書**：「学習と辞書 > システム辞書」でオン/オフできる。個々の辞書名は公式ページに無い。
- **チーム辞書・組織配布**：GPO や Intune で辞書を配る公式の手段は見つからなかった（「不明」）。
  - TextInput CSP にあるのは、`AllowJapaneseUserDictionary`（ユーザー辞書の許可/禁止）、`AllowIMELogging`、`ConfigureJapaneseIMEVersion`（新旧の版の固定）、文字コード範囲の制限など。
  - 出典：https://learn.microsoft.com/en-us/windows/client-management/mdm/policy-csp-textinput
- **音声入力**：Win+H。Azure Speech によるオンライン認識で、インターネット接続が必要。
  - 出典：https://support.microsoft.com/ja-jp/help/4042244/windows-10-use-dictation 、https://blogs.windows.com/japan/2021/02/10/new-voice-typing-with-japanese-support/
- **新旧の切替**：「全般 > 以前のバージョンの Microsoft IME を使用」。
- **2025〜2026 年の動き**：Microsoft IME 本体で、AI 変換や Copilot 連携の公式発表は見つからなかった。
  - 別製品「Copilot Keyboard」が出ている（Microsoft IME は存続し、併存する）。
    - ベータ版 2025-10、正式版 2026-04-23。Windows 11（x64/ARM）専用で無料。
    - 新語を定期的に追加する。Copilot Search と連携する。
    - Microsoft IME のユーザー辞書をインポートできる。
    - 学習データは端末内にだけ保存すると説明されている。
  - 出典：https://blogs.windows.com/japan/2026/04/23/copilot-keyboard-its-finally-here-the-official-release/ 、https://www.microsoft.com/ja-jp/area/atlife/CopilotKeyboard 、https://blogs.windows.com/japan/2026/01/20/copilot-keyboard-japanese-input/
- **主な不具合・不満**
  - 2024-06-25 以降の更新で、IME 使用中に WPF アプリが応答しなくなる問題があった。2024-12-10 以降の更新で解決（https://support.microsoft.com/help/5047288）。
  - Windows 10 22H2（Citrix 経由）で IME が固まるという利用者報告がある（https://techcommunity.microsoft.com/discussions/windows10space/windows-10-ime-freezing/4364694/replies/4379162）。
  - 「ひらがなを既定の入力モードにしてほしい」という長年の要望がある（https://learn.microsoft.com/en-us/answers/questions/5581022/why-cant-microsoft-make-hiragana-the-default-input）。
- **GitHub Stars・リリース頻度**：該当なし（OS の更新で配布）。
- **KotoScope が再利用できるもの**：なし（プロプライエタリ）。
  - 差別化の観点では、Microsoft IME に「組織への辞書配布」の公式手段が見当たらない。チーム辞書の需要に対する空白と言える。

---

## 5. ATOK

<!-- ATOK_PLACEHOLDER -->

---

## 6. azooKey（iOS / iPadOS）

- **リポジトリ**：https://github.com/azooKey/azooKey
  - Stars 824（2026-12-03 取得）、ライセンス MIT、使用言語 Swift
  - 最終 push 2026-11-30、open Issue 32 件
- **配布**：App Store（https://apps.apple.com/jp/app/id1542709230）
  - 無料。「広告や課金は一切ありません」と書かれている。
  - 対応 OS：iOS / iPadOS 17.6 以降、visionOS 1.3 以降
  - 最新版 3.1.2、評価 4.4（812 件）、サイズ 188.1 MB（App Store ページを 2026-12-03 に取得）
- **変換エンジン**：AKKC（自前開発）と Zenzai。「文脈を考慮した変換を完全オフラインで行う」（App Store の説明）。
- **機能**（App Store・README）
  - ライブ変換
  - ユーザ辞書：iOS のユーザ辞書も利用でき、時刻・ランダム変換などにも対応
  - Apple Intelligence 対応端末での絵文字推薦
  - カスタムキー・カスタムタブ
  - クリップボード履歴
- **日英モードレス**：未実装。Issue #792（2026-11-10）「ローマ字入力のまま英単語を英字で入力できる『日英混在入力』」が open。
- **アプリ別プロファイル・プロジェクト認識・チーム辞書・音声入力・外部連携**：App Store の説明と README には記載がなく「不明」。
- **リリース頻度**（GitHub Releases）

  | 版 | 日付 |
  |---|---|
  | v2.4 | 2025-05-14 |
  | v3.0 | 2025-09-08 |
  | v3.0.1 | 2025-09-28 |
  | v3.0.2 | 2025-10-14 |
  | v3.1 | 2026-08-25 |
  | v3.1.1 | 2026-09-20 |

  App Store では 3.1.2 が配布されているが、GitHub Releases には未掲載（2026-12-03 時点）。
- **主な不具合**（open Issue 抜粋）
  - #770：ライブ変換中にカーソルを移動すると、表示と内部状態がずれる。
  - #715：X の検索欄で最初の 1 文字が変換対象にならない。
  - #582：テキストを選択した状態で入力すると、最後の 1 文字しか置き換わらない。
- **ユーザーの不満**（App Store の表示レビュー）
  - 予測変換が一度入力した語を覚えにくい。
  - 固有名詞が上位に出る。
  - iOS 18 以降で、助詞と名詞の組み合わせの変換が弱い。
  - 変換バーのタッチ判定が狭い。
- **KotoScope が再利用できるもの**：エンジン（AKKC）は §8 を参照。iOS キーボードは KotoScope の対象外なら参考程度。

---

## 7. azooKey-Desktop（macOS 版 azooKey）

- **リポジトリ**：https://github.com/azooKey/azooKey-Desktop
  - Stars 1,125（2026-12-03 取得）、ライセンス MIT、使用言語 Swift
  - 最終 push 2026-12-01、open Issue 37 件
- **状態**：README に「**現在アルファ版のため、動作は一切保証できません**」とある。
  - v1.0 へのロードマップは Issue #181。
  - IPA 2024 年度未踏 IT 人材発掘・育成事業の支援を受けている。
  - 出典：https://github.com/azooKey/azooKey-Desktop/blob/main/README.md
- **対応OS**：macOS 15 で動作を確認している。macOS 14 / 26 でも利用できるが、検証はしていない。
  - 開発に必要なもの：macOS 15 以上、Xcode 26.1 以上、Git LFS、SwiftLint
- **アーキテクチャ**：InputMethodKit の macOS IME。
  - Xcode プロジェクト `azooKeyMac.xcodeproj` と `Core` Swift パッケージで構成される。
  - 配布形態は `.pkg` と Homebrew（`brew install azooKey`）。
- **変換エンジン・モデル**：AKKC + Zenzai。
  - 同梱モデルは `azooKeyMac/Resources/zenz-v3.1-small-gguf/ggml-model-Q5_K_M.gguf`。
  - これに加えて、言語モデル `base_n5_lm`（`.marisa`）を Git LFS のサブモジュールとして含む（README の開発ガイド）。
- **機能**（README の「機能」節）
  - Zenzai による変換、プロフィールプロンプト機能、履歴学習、ユーザ辞書
  - 個人最適化システム「Tuner」との連携
  - LLM による「いい感じ変換」
  - ライブ変換
  - AZIK のネイティブサポート
- **外部サービス連携**：「いい感じ変換」の AI バックエンドは `Foundation Models`（Apple、macOS 26 以上で利用可能なら既定）と `OpenAI API`（API キーとエンドポイントを指定）。
  - 出典：https://github.com/azooKey/azooKey-Desktop/blob/main/Core/Sources/Core/MagicConversion/AIBackend.swift
- **Tuner**（https://github.com/azooKey/Tuner）
  - MIT、Stars 23、最終 push 2025-06-08。
  - macOS のアクセシビリティ API で、アクティブなアプリのテキストを継続的に記録して JSONL に保存し、N-gram 言語モデルを構築・追加学習する。
  - アプリ単位の除外設定、テキストファイルのインポートがある。
  - KotoScope の「業務コンテキストの学習」に**最も近い既存の実装**。ただし対象は画面のテキストで、Git や文書から用語と読みを抽出して辞書を作る機能ではない（README で確認した範囲）。
- **日英モードレス**：未実装。Issue #401（2026-11-10）で「日英混在入力」が要望されている。
- **アプリ別プロファイル**：README に記載がなく「不明」。
- **プロジェクト認識・チーム辞書・音声入力**：README に記載がなく「不明」。
- **価格**：無償（OSS）。GitHub Sponsors で支援を受け付けている。
- **リリース頻度**：v0.1（2025-08-25）以降、正式版は 1〜6 か月おき。

  | 版 | 日付 |
  |---|---|
  | v0.1.1 | 2025-10-04 |
  | v0.1.2 | 2025-11-10 |
  | v0.1.3 | 2026-01-10 |
  | v0.1.4 | 2026-05-17 |
  | v0.1.5 | 2026-11-22 |

  2025 年前半は alpha 版をほぼ毎月出していた。
- **主な不具合**（open Issue 抜粋）
  - #425：「メモ」で長文を入力していると、確定した文字が消える。
  - #385：`setMarkedText` 経由で CFEqual(NULL) になり、Warp や Finder がクラッシュする。
  - #348：不可視ウィンドウが大量に残り、WindowServer の負荷が高くなる（macOS 14.6.1）。
  - #354：「システムのユーザ辞書」の読み込みが、サンドボックスにより常に失敗する。
  - #356：同じ読みで確定を繰り返しても、Zenzai の並べ替えで元に戻る。
- **KotoScope が再利用できるもの**
  - MIT なので、InputMethodKit の実装（候補ウィンドウ、marked text の処理、設定 UI）を土台やお手本にできる。
  - ただしアルファ版で、ホストアプリとの相性の不具合（#385、#425）が残っている。

---

## 8. AzooKeyKanaKanjiConverter（AKKC）【重点】

- **リポジトリ**：https://github.com/azooKey/AzooKeyKanaKanjiConverter
  - Stars 183（2026-12-03 取得）、ライセンス MIT、使用言語 Swift
  - 最終 push 2026-11-29、open Issue 17 件
- **概要**：azooKey のために開発したかな漢字変換エンジン。「数行のコードでかな漢字変換を iOS / macOS / visionOS のアプリケーションに組み込むことができます」。
  - 1.0 まではマイナーバージョンでも破壊的変更がありうるため、`.upToNextMinor` で固定することが推奨されている。
  - 出典：https://github.com/azooKey/AzooKeyKanaKanjiConverter/blob/main/README.md
- **動作環境**：iOS 16 以降、macOS 13 以降、visionOS 1 以降、Ubuntu 22.04 以降で動作を確認している。Swift 6.1 以上が必要（README）。
  - `Package.swift` には `#if os(Linux) || os(Windows)` の分岐がある。この場合、llama.cpp を `systemLibrary` として `libllama` にリンクする。
  - Windows と Android では SwiftyMarisa が使えないため、EfficientNGram は除外される（Package.swift のコメント）。Issue #355「EfficientNGram を Windows でも有効にでき…」が open。
  - 出典：https://github.com/azooKey/AzooKeyKanaKanjiConverter/blob/main/Package.swift
- **Swift Package としての使い方**（README）
  - 依存の追加：`.package(url: "https://github.com/azooKey/AzooKeyKanaKanjiConverter", .upToNextMinor(from: "0.8.0"))`
  - プロダクト `KanaKanjiConverterModuleWithDefaultDictionary`：既定辞書つき。`KanaKanjiConverter.withDefaultDictionary()` で初期化する。
  - プロダクト `KanaKanjiConverterModule`：辞書なし。`KanaKanjiConverter(dictionaryURL:preloadDictionary:)` で独自の辞書ディレクトリを指定する。
  - 入力は `ComposingText`（ローマ字かな変換を含む）で受け取り、`converter.requestCandidates(c, options: ConvertRequestOptions(...))` で候補を得る。
  - `ConvertRequestOptions` で指定する主な値：学習の種類（`learningType`）、学習データの保存先（`memoryDirectoryURL`）、ユーザ辞書の場所（`sharedContainerURL`）、英語予測（`requireEnglishPrediction`）、`zenzaiMode` など。
- **辞書**
  - 既定辞書は `azooKey_dictionary_storage` をサブモジュールとして参照している。
    - ライセンスは **Apache-2.0**（https://github.com/azooKey/azooKey_dictionary_storage 、`gh api` の license と LICENSE ファイルで確認）。
    - 同リポジトリの README は「TBW」で、語彙の出典は「不明」。
  - 辞書の構成は、LOUDS トライ（`louds/*.louds` 等）、品詞の連接（`cb/*.binary`、`mm.binary`）などのバイナリ。
  - 辞書の元データは 6 列の TSV（読み・表記・左品詞 ID・右品詞 ID・意味 ID・スコア）。`anco dict build` でビルドする（README）。
  - **英字 reading のエントリ**（例：`GitHub`）に対応している。大文字小文字の照合規則と、使える記号（`.NET`、`R & D` など）が README で決められている。技術用語の辞書には有利。
  - 「カスタム辞書データのサポートは限定的」と README に明記されている。
- **変換方式**
  - 従来の方式：2-gram 言語モデル + Viterbi（Zenn 記事による。下記）。
  - Zenzai：従来エンジンを「ドラフト」とする投機的デコーディング。zenz が各トークンを検証し、却下したときは接頭辞の制約を返して、従来エンジンが再探索する。
  - 出典：https://zenn.dev/azookey/articles/ea15bacf81521e （2024-05-16 公開、zenz-v1 当時の記事）
- **Zenzai の要件**（https://github.com/azooKey/AzooKeyKanaKanjiConverter/blob/main/Docs/zenzai.md）
  - Swift Package Traits で `Zenzai`（GPU：Metal / CUDA 等）か `ZenzaiCPU`（CPU のみ）を指定する。
  - Apple の各 OS では、llama.cpp を含む `ZenzBackend.xcframework` をバイナリターゲットとして取得する（zenz-backend-v4、2026-11-29 公開、ZIP 約 9.8 MB）。
  - Linux / Windows では `libllama` にリンクする。
  - 「M1 以上のスペックのある macOS 環境が望ましいです。GPU を利用します」
  - 「モデルサイズに依存しますが、現状 150MB 程度のメモリを必要とします」
  - 「Linux 環境・Windows 環境でも CUDA を用いて動作します」
  - `zenzaiMode: .on(weight: url, inferenceLimit: 1, versionDependentMode: .v3(.init(profile:..., leftSideContext:...)))`：プロフィールと左文脈を渡せる。
  - `inferenceLimit` は通常 1 で、精度を優先するなら 5 程度。
- **推論速度**（Zenn 記事、zenz-v1 当時。計測機の記載なし。主観評価は M2 Pro の Mac mini）
  - 150 件の問い合わせでの平均：従来 0.0262 s、Zenzai 法 0.0598 s、並べ替え法 0.1206 s
  - ライブ変換：一操作あたり約 40ms
  - 現行モデル（v3.x）の速度の公式値は「不明」。
- **精度**（同記事、zenz-v1 当時）
  - 独自 150 件：従来 56、Google CGI API 69、Zenzai 100
  - Anthy コーパス 1,745 件：従来 1,065、Google CGI API 1,104、Zenzai 1,179
- **リリース頻度**
  - タグ版：v0.8.1（2025-04-26）〜 v0.11（2025-08-25）は月 1〜2 回。v0.11.1（2025-08-26）の次は v0.11.2（2026-04-18）。
  - 2026-11-29 に zenz-backend-v1〜v4（XCFramework）を公開。
  - main ブランチへの push は継続している。
- **主な不具合**（open Issue 抜粋）
  - #386：既定辞書 v3.1.3-beta.3 で、Zenzai なしの変換が一部の基本的な文で悪化する。
  - #371：促音形の数詞（ひゃっ・じゅっ）が使われない。
  - #345：Zenzai でない構成で、GGML バックエンドのモック宣言が重複してビルドできない。
  - #302：Swift 6.2 / Xcode 26.0.1 でビルドが通らない。
  - #338：ユーザー辞書の単語の優先度を上げたい。
  - #11：ユーザ辞書の使い方の文書が無い。
  - #26：API の非同期化。
  - #203：WASM 対応。
- **Windows で使えるか（派生の状態）**
  - **azooKey-Windows（fkunn1326）**：https://github.com/fkunn1326/azooKey-Windows
    - MIT、Stars 178、最終 push 2026-07-26。リリースは `v0.1.0-alpha1`（2025-03-29）の 1 回だけ。
    - 構成は、Rust の TSF クライアント（`crates/client` 等）、Tauri の設定 UI、Swift のサーバ（`server-swift`、`type: .dynamic` のライブラリ）。
    - Swift 側は `@_silgen_name("Initialize")`、`AppendText`、`RemoveText`、`MoveCursor` などを C ABI で公開し、Rust から呼んでいる。プロセス間は protobuf（`crates/shared/service.proto`）でやりとりする。
    - Zenzai のバックエンドは CPU（「動作が非常に遅いため、非推奨」）、CUDA（CUDA Toolkit 12 系が必要）、Vulkan の 3 つ。
    - 実装済み：ライブ変換、Zenzai。未実装：学習、辞書登録、辞書のインポート/エクスポート、予測変換など（README のチェックリスト）。
    - 主な不具合：#47 Excel がフリーズする、#42 Smart App Control にブロックされる、#44 アンインストールが完了しない。
  - azooKey-Desktop の README は「Community Forks」として、azooKey-Windows（Windows）、fcitx5-hazkey（Linux、MIT、Stars 259、最新 0.2.1 / 2026-02-08）、azoo-key-skkserv を挙げている。
  - そのほか、AKKC を使う Windows IME の小規模なリポジトリが複数ある（`unok/myime` Stars 17、`C0uki/Ohagey`、`g0083/ZeroConvert-IME` など。2026-12-03 の `gh search repos` で確認）。いずれも Stars は一桁〜十数で、成熟度は不明。
- **macOS IME（InputMethodKit）で使えるか**：使える。純正の azooKey-Desktop が実例（§7）。
- **C / Rust / Swift からの呼び出し方**
  - Swift：SwiftPM の依存としてそのまま使える。
  - Rust / C：AKKC 自体は C API を提供していない（README に記載なし）。azooKey-Windows のように、Swift の動的ライブラリを作って `@_silgen_name` や `@_cdecl` で C ABI の関数を公開し、それを FFI で呼ぶ必要がある。Windows では Swift for Windows のツールチェーンとランタイム DLL の同梱が要る。
- **KotoScope が再利用できるもの**
  - MIT の Swift ライブラリ。macOS 版は「SwiftPM 依存 + InputMethodKit」で最短で作れる。
  - 英字 reading 対応と、TSV から辞書をビルドする仕組み（`anco dict build`）がある。プロジェクト別辞書を独自の辞書ディレクトリとして生成する設計と相性が良い。
  - Zenzai の `profile` と `leftSideContext` で、プロジェクトの文脈をプロンプトとして渡せる。
  - 注意点
    - 0.x 系で API が不安定。
    - 「カスタム辞書は限定的サポート」。
    - Windows は公式の動作確認対象外。
    - モデル（CC-BY-SA 4.0）と辞書（Apache-2.0）のライセンス表示義務がある。

---

## 9. Zenzai / zenz（モデル）【重点】

- **配布**：Hugging Face の `Miwa-Keita`（https://huggingface.co/Miwa-Keita 、API で 2026-12-03 に取得）
- **ライセンス**：確認したモデル（v1、v2.5 系、v3.1-small、v3.2-small-gguf、v3.2-xsmall-gguf）のモデルカードは、すべて **`license: cc-by-sa-4.0`**。
  - zenz-v1 は `ku-nlp/gpt2-small-japanese-char`（CC-BY-SA 4.0）をファインチューニングしたもの。
  - 出典：https://huggingface.co/Miwa-Keita/zenz-v1
  - 注意：Mozkey の同梱物の表示（`src/win32/installer/zenz_runtime/licenses/THIRD_PARTY_NOTICES.md`）は、zenz-v3.2-small-gguf を「Apache License 2.0」と記載している。Hugging Face のモデルカード（cc-by-sa-4.0）と食い違うため、採用する際は作者に確認が必要。
- **アーキテクチャ**：GPT-2 系の条件付き言語モデル。文字単位 + バイト単位の BPE トークナイザー（zenz-v1 / v2.5 のモデルカード）。
- **世代と入力形式**（https://github.com/azooKey/AzooKeyKanaKanjiConverter/blob/main/Docs/zenzai.md）
  - v1：カタカナ入力 → 出力
  - v2：左文脈を追加
  - v3：文脈を前置し、`` のプロフィールを学習済み。実験的に、トピック（``）、スタイル（``）、設定（``）も扱える。
  - v3.2：右文脈（``）を追加
- **モデル一覧とサイズ**（Hugging Face API。サイズは主要ファイル）

  | モデル | 公開日 | パラメータ | 主要ファイル | ダウンロード数 |
  |---|---|---|---|---|
  | zenz-v1 | 2024-05-12 | 90M | Q8_0 GGUF 102.3 MB | — |
  | zenz-v2.5-xsmall / small / medium | 2025-01-13 | 26M / 91M / 310M | medium の safetensors 619.0 MB | — |
  | zenz-v3-small-gguf | 2025-02-06 | 不明 | — | — |
  | zenz-v3.1-small | 2025-11-15 | 不明（記載なし） | safetensors 180.9 MB | — |
  | zenz-v3.1-small-gguf | 2025-08-30 | 不明 | — | — |
  | zenz-v3.1-xsmall-gguf | 2025-09-03 | 不明 | — | — |
  | zenz-v3.2-small-gguf | 2026-05-06（最終更新 2026-11-07） | 不明 | Q5_K_M 73.9 MB | 5,486 |
  | zenz-v3.2-xsmall-gguf | 2026-07-20 | 不明 | Q5_K_M 21.0 MB | 877 |

  - v2.5 のパラメータ数は zenz-v2.5 のモデルカードによる。
  - v3.x のモデルカードは本文が空で、パラメータ数・学習データ・評価は「不明」。
- **推論の要件**：llama.cpp（GGUF）。
  - AKKC の文書：GPU（Metal / CUDA）を推奨。メモリは約 150MB。
  - azooKey-Windows：CPU は非推奨で、CUDA / Vulkan を推奨。
  - Mozkey の Windows 版：**CPU だけ**の `llama-server.exe`（llama.cpp を静的リンク、トークナイザ互換パッチを適用）を同梱している。補正は非同期で、既定の待ち時間は 250ms、デバウンスは 700ms（Mozkey の README）。
- **KotoScope への意味**
  - zenz-v3 の「プロフィール / トピック / スタイル」の条件入力は、プロジェクト文脈を渡す入口になる。
  - ただし CC-BY-SA 4.0 の重みを同梱する場合、改変したモデル（ファインチューニングを含む）を配るときは同じライセンスにする義務が生じうる。

---

## 10. Mozkey（koyasi777/mozkey）

- **リポジトリ**：https://github.com/koyasi777/mozkey
  - Stars 1,082（2026-12-03 取得）、使用言語 C++
  - 作成 2026-04-20、最終 push 2026-12-03、open Issue 17 件
- **概要**：google/mozc の非公式 fork。
  - 説明文は「遅延付きライブ変換・ローカル Zenz 補正・外観カスタマイズ機能・句読点単打確定・学習ロジックの改善・文脈を見た変換補正などを統合した、ローカルファーストな日本語入力 fork」。
  - 出典：https://github.com/koyasi777/mozkey/blob/main/README.md
- **ライセンス**：LICENSE は Mozc と同じ BSD-3 の本文（GitHub API では `NOASSERTION`）。
  - 同梱物の扱い（`THIRD_PARTY_NOTICES.md`）
    - 辞書：Mozc OSS 辞書、merge-ut-dictionaries（「Mixed/Combined」）、dic-nico-intersection-pixiv、mozcdic-ut-personal-names（Apache-2.0）、SudachiDict など。
    - 推論：llama.cpp（MIT）、zenz-v3.2-small Q5_K_M。
- **対応OS・配布**
  - Windows x64 / ARM64 の MSI、macOS Universal の pkg。v1.1.0 の容量は、Windows MSI が約 114MB、macOS pkg が約 179MB。
  - Linux はインストーラを配布しておらず、固有機能も未検証。
  - Windows MSI は未署名。
- **アーキテクチャ**：Mozc の通常変換に、Zenz の補正を重ねる二層構成。
  - Windows：`mozc_server` → named pipe → `mozc_zenz_scorer.exe` → 同梱の `llama-server.exe`（127.0.0.1）の順に呼ぶ。
  - macOS：Unix ドメインソケットを使う。
  - Zenz の結果は検証してから採用し、失敗したときは Mozc の結果に戻す（README の「Zenz ライブ補正」節）。
- **ライブ変換**：あり（遅延・最小文字数を設定できる、ルビ表示つき）。
- **日英モードレス**：「英字表記辞書（IME 切り替え不要）」で `GitHub`、`ChatGPT` などを、ひらがなモードのまま候補に出せる。
  - Issue #495「英字の混ぜ書き対応」、#450（Shift で英語にしたあとのライブ変換の不具合）が open。
- **動的辞書**：**外部辞書（TSV の動的読み込み）**。
  - UTF-8 の 2 列 TSV（読み・候補）を最大 32 ファイル登録できる。ファイルの変更は「通常約 3 秒以内」に反映される。
  - 一致方式は、ファイルごとに完全一致か、完全一致 + 前方一致を選べる。
  - 上限：1 ファイル 16 MiB / 20 万件、同じ読みにつき 64 候補。
  - 外部辞書の候補は学習の対象外で、シークレット入力では候補を出さない。
  - README には「Git や業務システム、自作スクリプトによる TSV の管理・生成とも連携でき」とあり、外部プログラムで為替や天気を取り込む例も載っている。
  - 品詞やコストは指定できない（2 列のみ）。「語彙の形態素解析への追加…ではありません」とあり、文中の語として連接はしない。
- **プロジェクト認識・アプリ別プロファイル・チーム辞書・音声入力**：README に記載がなく「不明」。
  - 外部辞書を Git で共有すれば、チーム辞書の代わりにはなる（README の示唆による）。
- **外部サービス連携**：「Mozkey 自体が API に接続したり、入力した読みを外部サービスへ送信したりする機能ではありません」。利用統計の送信は無効化されている。
- **価格**：無償（OSS）。
- **リリース頻度**：v0.6.0（2026-05-19）から v1.1.0（2026-11-11）までの約半年で 12 以上のリリース。v1.0.0 は 2026-11-01。
- **主な不具合**（open Issue 抜粋）
  - #445：IME が特定の条件で有効にならない（コメント 13 件）。
  - #516：macOS 27.2.1 で入力ソースを選んでも切り替わらない。
  - #472：かな入力ができなくなる。
  - #287：BattlEye（アンチチート）にブロックされる。
  - #253：Google 検索の AI モードの入力欄で、内容の一部が消える。
- **KotoScope への意味**
  - Mozc + Zenz の組み合わせを Windows / macOS で実際に配布している唯一の例。
  - 「業務データ → TSV → 自動反映」の動的辞書を**すでに実装している**ため、KotoScope の差別化の一部（辞書の自動反映、Git 連携）と重なる。
  - 一方で、用語の自動抽出、読みの推定、品詞・コストの付与、プロジェクトの自動判定は、Mozkey 本体には無い。

---

## 11. KotoScope への示唆

### 11.1 エンジンの再利用候補

| 候補 | ライセンス | macOS (IMK) | Windows (TSF) | 呼び出し方 | 長所 | 懸念 |
|---|---|---|---|---|---|---|
| **AKKC (+Zenzai)** | MIT（辞書 Apache-2.0、モデル CC-BY-SA 4.0） | ◎ 純正の azooKey-Desktop が実例 | △ 第三者のアルファ版（azooKey-Windows）、公式の動作確認対象外 | Swift は SwiftPM。C / Rust は Swift の dylib / DLL に C ABI を自作して FFI で呼ぶ | 小さく組み込みやすい。英字 reading、TSV から辞書をビルド。Zenzai の profile / context | 0.x で API が変わる。カスタム辞書は「限定的」。Windows ではツールチェーンとランタイムを同梱 |
| **Mozc** | BSD-3（辞書は IPAdic 系の混在） | ◎ 公式ビルド | ◎ 公式ビルド（MSI） | C++。プロセスを分けて protobuf IPC、または C++ を直接リンク | 4 OS のフロントエンドが成熟。ユーザー辞書のインポーター（MSIME / ATOK / Kotoeri / Gboard） | Bazel + Qt でビルドが重い。OSS 辞書は Google 版より弱い（README）。ニューラルなし |
| **Mozkey 方式（Mozc + llama-server + zenz）** | BSD-3 + MIT + CC-BY-SA | ◎ | ◎（x64 / ARM64） | Mozc のサーバから別プロセスの推論サーバへ IPC | CPU だけで Zenz 補正を実用化。動的 TSV 辞書の実装もある | fork の保守が個人。未署名配布。zenz のライセンス表示が食い違っている |

- **macOS を先に出すなら** AKKC が最短。Windows も視野に入れるなら、次の 2 案がある。
  - (a) Mozc 系に統一し、Mozkey と同じ構成で Zenz を後から付ける。
  - (b) コアは AKKC で、Windows は azooKey-Windows の構成（Rust TSF + Swift DLL）を参考に自作する。
- どちらを選んでも、zenz の重み（CC-BY-SA 4.0）を同梱・改変するときの条件は、法務の確認が要る。

### 11.2 差別化が既存で実現されているか

| KotoScope の差別化要素 | 既存の状況（A 群） |
|---|---|
| Git リポジトリや業務文書からの専門用語・読みの**自動抽出** | **未確認**。どの製品の一次情報にも記載がない。 |
| プロジェクト別の辞書の**自動生成**と、**プロジェクトの自動切替** | **未確認**。Microsoft IME のアプリ別入力方式は OS の機能で、IME のプロファイルではない。 |
| 外部ファイル由来の辞書の**動的反映** | **Mozkey が実装済み**（TSV、約 3 秒で反映、Git 連携を想定）。ただし手作りの 2 列 TSV が前提で、品詞・コストは付けられない。 |
| 利用者のテキストからの個人最適化 | **azooKey-Desktop + Tuner が部分的に実装**（画面テキスト → N-gram）。プロジェクト単位ではない。 |
| 文脈・プロフィールを条件にした変換 | **zenz-v3 / Zenzai が実装**（profile、左右文脈、topic / style は実験的）。 |
| チーム辞書・組織配布 | Microsoft IME には公式の配布手段が見当たらない。ATOK と Google は §3・§5 を参照。 |
| ローカルファースト | Mozkey、azooKey、Zenzai はすべてオフライン推論。差別化の要因としては弱い。 |

- **結論**：「辞書を外部ファイルから動的に反映」と「文脈を条件にした変換」は、既存の OSS ですでに実現されている。
- KotoScope 固有の価値として残るのは、次の 3 点。
  1. 抽出：Git / 文書 → 用語 + 読み + 品詞・コストの推定
  2. プロジェクトの自動認識と辞書の切替
  3. チームでの共有・配布
- 実装では、Mozkey の外部辞書の仕様、または AKKC の `anco dict build`（6 列 TSV）を**出力先の形式**として利用すれば、エンジンを作り直さずに差別化部分へ集中できる。
