# KotoScope ネイティブ IME プラットフォーム調査（Windows TSF / macOS InputMethodKit）

- 調査日: 2026-12-03
- 前提: 共通コアは Rust。Windows（Windows 11 x64 / ARM64）と macOS（Apple Silicon）で、それぞれ独立したネイティブ IME を作る。
- 方針: 出典は Microsoft Learn、Apple Developer Documentation、実在する OSS のソース（GitHub）に限定した。確認できなかった事項は「未確認」と書き、推測と区別するため推論には「（推論）」を付けた。
- OSS の最終更新日は GitHub API の `pushed_at`（調査日時点）。

## 1. Windows（Windows 11 x64 / ARM64）: TSF Text Input Processor

### 1.1 前提

- IME は TSF で作る（IMM32 方式の IME はシステムがブロックする）。IME の DLL は **各アプリのプロセスに読み込まれ**、アプリと同じ AppContainer の制約を受ける。ストアアプリ内かどうかは `ITfThreadMgrEx::GetActiveFlags` の `TF_TMF_IMMERSIVEMODE` で判定する。
  - 出典: https://learn.microsoft.com/en-us/windows/apps/develop/input/input-method-editor-requirements
- Rust の `windows` クレートは `windows::Win32::UI::TextServices`（Cargo feature `Win32_UI_TextServices`）に、以下で挙げるインターフェースと定数（`ITfTextInputProcessorEx`、`ITfKeyEventSink`、`ITfCandidateListUIElement`、`ITfFnReconversion`、`ITfInputScope`、`GUID_PROP_INPUTSCOPE`、`GUID_TFCAT_TIPCAP_IMMERSIVESUPPORT`、`GUID_LBI_INPUTMODE` など）を持つ。windows-rs のライセンスは MIT OR Apache-2.0。
  - https://microsoft.github.io/windows-docs-rs/doc/windows/Win32/UI/TextServices/index.html
  - https://github.com/microsoft/windows-rs/blob/master/crates/libs/windows/Cargo.toml

### 1.2 TIP を構成するインターフェース

| 役割 | インターフェース／API | 要点 | 出典 |
|---|---|---|---|
| 起動・終了 | `ITfTextInputProcessorEx::ActivateEx(ptim, tid, dwFlags)` / `Deactivate` | `ActivateEx` が呼ばれたら `Activate` は呼ばれない。dwFlags は `TF_TMAE_SECUREMODE` / `TF_TMAE_COMLESS` / `TF_TMAE_WOW16` / `TF_TMAE_CONSOLE`。COMLESS 時は COM 未初期化または MTA の可能性 | https://learn.microsoft.com/en-us/windows/win32/api/msctf/nf-msctf-itftextinputprocessorex-activateex |
| UILess 対応の条件 | 同上 | `ITfTextInputProcessorEx` を実装しない TIP は UILess モードのスレッドで起動されない | https://learn.microsoft.com/en-us/windows/win32/tsf/uiless-mode-overview |
| キー入力 | `ITfKeystrokeMgr::AdviseKeyEventSink(tid, sink, fForeground)` + `ITfKeyEventSink`（`OnTestKeyDown` / `OnKeyDown` / `OnPreservedKey` など） | foreground シンクは全キーを受ける。それ以外は PreservedKey と自分が所有するテキスト上のキーのみ | https://learn.microsoft.com/en-us/windows/win32/api/msctf/nf-msctf-itfkeystrokemgr-advisekeyeventsink |
| ショートカット | `ITfKeystrokeMgr::PreserveKey` | 押されると `OnPreservedKey` に GUID が渡る | https://learn.microsoft.com/en-us/windows/win32/api/msctf/nf-msctf-itfkeystrokemgr-preservekey |
| 編集 | `ITfContext::RequestEditSession` + `ITfEditSession` | テキストの読み書きは必ず編集セッション内。`TF_ES_SYNC` はキー処理など文書化された場面のみ。`OnEndEdit` 等の処理中に同期 READWRITE を要求すると失敗 | https://learn.microsoft.com/en-us/windows/win32/tsf/edit-sessions / https://learn.microsoft.com/en-us/windows/win32/api/msctf/nf-msctf-itfcontext-requesteditsession |
| 変換中文字列 | `ITfContextComposition::StartComposition` + `ITfCompositionSink::OnCompositionTerminated` | アプリ側から composition を終了されたときの通知を受ける | https://learn.microsoft.com/en-us/windows/win32/api/msctf/nn-msctf-itfcompositionsink |
| 下線などの表示 | `ITfDisplayAttributeProvider` / `IEnumTfDisplayAttributeInfo` / `ITfDisplayAttributeInfo` | `RegisterCategory(clsid, GUID_TFCAT_DISPLAYATTRIBUTEPROVIDER, clsid)` で登録。範囲には `GUID_PROP_ATTRIBUTE` に `RegisterGUID` で得た TfGuidAtom を VT_I4 で設定 | https://learn.microsoft.com/en-us/windows/win32/tsf/providing-display-attributes |
| 候補（UILess） | `ITfUIElementMgr::BeginUIElement` / `UpdateUIElement` / `EndUIElement`、`ITfCandidateListUIElement`、`ITfCandidateListUIElementBehavior`（`SetSelection` / `Finalize` / `Abort`） | `GUID_TFCAT_TIPCAP_UIELEMENTENABLED` を登録した TIP は UI を全て UIElementMgr 経由で出す。`BeginUIElement` が `*pbShow=FALSE` を返したら自分で描かない。候補はページ単位で送る | https://learn.microsoft.com/en-us/windows/win32/tsf/uiless-mode-overview / https://learn.microsoft.com/en-us/windows/win32/api/msctf/nn-msctf-itfcandidatelistuielementbehavior |
| 言語バー | `ITfLangBarItemMgr::AddItem` / `RemoveItem`、`ITfLangBarItemButton` + `ITfSource` | Windows 8 以降は `TF_LANGBARITEMINFO.guidItem = GUID_LBI_INPUTMODE` の項目のみ有効、他は無視 | https://learn.microsoft.com/en-us/windows/win32/tsf/language-bar / https://learn.microsoft.com/en-us/windows/win32/api/ctfutb/ns-ctfutb-tf_langbariteminfo |
| 入力モード | `ITfCompartmentMgr`、`GUID_COMPARTMENT_KEYBOARD_OPENCLOSE` / `GUID_COMPARTMENT_KEYBOARD_INPUTMODE_CONVERSION`（VT_I4、スレッドマネージャー単位）、`GUID_COMPARTMENT_KEYBOARD_DISABLED` / `GUID_COMPARTMENT_EMPTYCONTEXT`（コンテキスト単位） | 変換モード値 `TF_CONVERSIONMODE_*` は IMM32 の `IME_CMODE_*` と同値（NATIVE=0x1、KATAKANA=0x2、FULLSHAPE=0x8、ROMAN=0x10 など） | https://learn.microsoft.com/en-us/windows/win32/tsf/predefined-compartments / https://learn.microsoft.com/en-us/windows/win32/tsf/flags-for-conversion-mode |
| 再変換 | `ITfFnReconversion`（`QueryRange` / `GetReconversion` / `Reconvert`） | TIP が実装し、TSF は `ITfFunctionProvider::GetFunction(IID_ITfFnReconversion)` で取得 | https://learn.microsoft.com/en-us/windows/win32/api/ctffunc/nn-ctffunc-itffnreconversion |

- **候補ウィンドウ自前描画時の要件**（IME requirements）: owned window にし、親は `ITfContextView::GetWnd`（失敗時 `GetFocus()`）。表示・非表示・移動で `EVENT_OBJECT_IME_SHOW` / `HIDE` / `CHANGE` を `NotifyWinEvent`。UIA の AutomationId を `IME_Candidate_Window` に。InputPane API でタッチキーボードを避ける。DPI 認識レベルを IME 自身で宣言してはいけない。
  - https://learn.microsoft.com/en-us/windows/apps/develop/input/input-method-editor-requirements
- **タッチキーボード**: 候補ページ送りは Unicode 0xF003（次）/ 0xF004（前）が `VK_PACKET` で届く（同上）。
- **Windows 11 の言語バー**: 既定ではタスクトレイの入力インジケーター（ブランドアイコン＋ `GUID_LBI_INPUTMODE` のモードアイコン）。アイコンは DLL/EXE のリソースに白黒 16/20/24/32/40/48px で用意（IME requirements）。旧来の言語バーは「Use the desktop language bar when it's available」を ON にしたときのみ。
  - https://support.microsoft.com/en-us/help/4496404
  - https://learn.microsoft.com/en-us/powershell/module/international/set-winlanguagebaroption

### 1.3 登録・アンインストール

- COM inproc server の登録（`DllRegisterServer` / `DllUnregisterServer`、`regsvr32`）に加え、TSF への登録（プロファイルとカテゴリ）が必要。アンインストール時はカテゴリを個別に外す。
  - https://learn.microsoft.com/en-us/windows/win32/tsf/text-service-registration
- `ITfInputProcessorProfileMgr::RegisterProfile(clsid, langid, guidProfile, desc, cchDesc, iconFile, cchFile, iconIndex, hklSubstitute, dwPreferredLayout, bEnabledByDefault, dwFlags)`。dwFlags は `TF_RP_HIDDENINSETTINGUI` / `TF_RP_LOCALPROCESS` / `TF_RP_LOCALTHREAD`。削除は `UnregisterProfile`。
  - https://learn.microsoft.com/en-us/windows/win32/api/msctf/nf-msctf-itfinputprocessorprofilemgr-registerprofile
- インストール時はレジストリへ直接書かず RegisterProfile を使う。インストール直後から使わせるには `InstallLayoutOrTip`（IME requirements）。
- `ThreadingModel=Apartment` は TSF 文書に明記なし（**未確認**）。実装例は SampleIME（`Define.h` / `Register.cpp`）、azooKey-Windows、chewing がいずれも Apartment。
  - https://github.com/microsoft/Windows-classic-samples/blob/main/Samples/IME/cpp/SampleIME/Register.cpp

**カテゴリ**（https://learn.microsoft.com/en-us/windows/win32/tsf/predefined-category-values ）

| カテゴリ | 意味 | KotoScope |
|---|---|---|
| `GUID_TFCAT_TIP_KEYBOARD` | キーボード TIP | 必須 |
| `GUID_TFCAT_DISPLAYATTRIBUTEPROVIDER` | 表示属性の提供 | 必須 |
| `GUID_TFCAT_TIPCAP_IMMERSIVESUPPORT` | ストアアプリで動作（IME requirements でもこれで宣言） | 必須 |
| `GUID_TFCAT_TIPCAP_SYSTRAYSUPPORT` | IMMERSIVE 無しでもタスクトレイ対応 | 推奨 |
| `GUID_TFCAT_TIPCAP_UIELEMENTENABLED` | UIElement（UILess）対応 | 推奨（ゲーム等の UILess アプリ用） |
| `GUID_TFCAT_TIPCAP_INPUTMODECOMPARTMENT` | 入力モードのコンパートメント対応 | 推奨 |
| `GUID_TFCAT_TIPCAP_COMLESS` | COM なしで起動可 | 推奨 |
| `GUID_TFCAT_TIPCAP_SECUREMODE` | secure mode（ログオン・UAC 画面）対応 | 任意。secure mode での振る舞い要件の詳細は**未確認** |

- 登録例: SampleIME は上の全てを登録（Register.cpp）。azooKey-Windows は SECUREMODE 以外ほぼ同じ: https://github.com/fkunn1326/azooKey-Windows/blob/master/crates/client/src/register.rs

### 1.4 32bit / 64bit / ARM64

- DLL は 32/64bit で共用できない。**同じ CLSID で 32bit 版と 64bit 版を両方作り、両方登録する**のが推奨。32bit 版だけの配布は非サポート。置き場所は Program Files (x86) と Program Files（`%WINDIR%\IME` は不可）。64bit 版インストーラを強く推奨。
  - https://learn.microsoft.com/en-us/windows/win32/tsf/64-bit-platform-considerations
- **ARM64**: x64 / ARM64EC アプリは x64 / ARM64EC のバイナリしか読めず、ARM64 ネイティブアプリは ARM64 しか読めない。x64 エミュレーションにはレジストリやフォルダの振り分けが無い。両方から読まれるプラグインには ARM64X（または pure forwarder）が必要。
  - https://learn.microsoft.com/en-us/windows/arm/arm64ec
  - https://learn.microsoft.com/en-us/windows/arm/apps-on-arm-x86-emulation
  - https://learn.microsoft.com/en-us/windows/arm/arm64x-pe
  - よって ARM 版 Windows 11 では「x86 DLL（WOW64 側）＋ ARM64X DLL（1 つの CLSID パス）」の組み合わせになる（推論。TSF 固有の公式記述は**未確認**）。
  - 実装例: mozc は ARM64X pure forwarder `mozc_tip64x.dll` から ARM64 版と x64 版へ転送（ https://github.com/google/mozc/blob/master/src/win32/tip/build_tip_forwarder_dll.py ）。CorvusSKK は ARM64EC 構成で `BuildAsX=true`（ https://github.com/nathancorvussolis/corvusskk/blob/master/imcrvtip/imcrvtip.vcxproj ）。Weasel、chewing、PIME も ARM64X 方式。
- Rust ターゲット: `x86_64-pc-windows-msvc` / `i686-pc-windows-msvc` / `aarch64-pc-windows-msvc` は Tier 1、`arm64ec-pc-windows-msvc` は Tier 2（host tools なし）。 https://doc.rust-lang.org/nightly/rustc/platform-support.html
  - Rust だけで ARM64X DLL を作る手順は**未確認**。forwarder 方式なら MSVC の `link /machine:arm64x` で作れる（Weasel の arm64x_wrapper）。

### 1.5 AppContainer・署名

- 辞書などは Program Files か Windows 配下に置けば AppContainer から読める。それ以外は ACL を明示的に変える。AppContainer 内ではネット接続が保証されないので、更新は別のデスクトッププロセスで行う（IME requirements）。
- 実装例は ALL APPLICATION PACKAGES（S-1-15-2-1）に読み取り・実行権を付与:
  - CorvusSKK: ビルド後に `icacls "$(TargetPath)" /grant *S-1-15-2-1:RX`（imcrvtip.vcxproj）。
  - mozc: MSI カスタムアクションで TIP・server・renderer に付与し、パイプの SDDL にも `SDDL_ALL_APP_PACKAGES` と低整合性ラベルを入れる。
    - https://github.com/google/mozc/blob/master/src/win32/custom_action/custom_action.cc
    - https://github.com/google/mozc/blob/master/src/base/win32/win_sandbox.cc
- **LPAC（Edge 等のより厳しいサンドボックス）と ALL RESTRICTED APPLICATION PACKAGES（S-1-15-2-2）**: IME の読み込み要件の一次情報は**未確認**。調べた OSS にも S-1-15-2-2 を付与する例は無かった。
- **コード署名**:
  - Windows 8 の互換性文書は「サードパーティ IME はデジタル署名が必須」、未署名ならダウンロード時に SmartScreen 警告、悪性 IME は Defender が削除。 https://learn.microsoft.com/en-us/windows/win32/w8cookbook/third-party-input-method-editors
  - TSF のセキュリティ文書は「署名すべき（should）」。 https://learn.microsoft.com/en-us/windows/win32/tsf/tsf-security-information
  - 現在の Windows 11 が未署名 TIP の読み込みを拒否するかは**未確認**。未署名のまま配布されている OSS（karukan-windows の README）はある。
  - 結論: 開発中は未署名で動作確認、配布時は署名する前提で設計する。

### 1.6 パスワード欄の検出

- InputScope 値: `IS_PASSWORD=31`、`IS_PRIVATE=61`、`IS_NUMERIC_PASSWORD=63`、`IS_NUMERIC_PIN=64`、`IS_ALPHANUMERIC_PIN=65`、`IS_ALPHANUMERIC_PIN_SET=66`。公式注記に「IS_PASSWORD is not supported and may be altered or unavailable in the future」「パスワード欄ではテキストサービスを無効にすべき」。
  - https://learn.microsoft.com/en-us/windows/win32/api/inputscope/ne-inputscope-inputscope
- 読み方: 編集セッション内で `ITfContext::GetAppProperty(GUID_PROP_INPUTSCOPE)` → `ITfReadOnlyProperty::GetValue(ec, range)`（VT_UNKNOWN）→ `QueryInterface(ITfInputScope)` → `GetInputScopes` → `CoTaskMemFree`。
  - https://learn.microsoft.com/en-us/windows/win32/api/inputscope/nn-inputscope-itfinputscope
  - https://learn.microsoft.com/en-us/windows/win32/api/inputscope/nf-inputscope-itfinputscope-getinputscopes
- `TS_STATUS` にパスワードを示すフラグは無い。 https://learn.microsoft.com/en-us/windows/win32/api/textstor/ns-textstor-ts_status
- mozc の実装: `IS_PASSWORD` を URL・メール・数字などと同じく一時的な直接入力に写す。フォーカス変更時に非同期セッションで読み、編集時に再評価。`KEYBOARD_DISABLED` か `EMPTYCONTEXT` が非ゼロなら無効コンテキスト扱い。
  - https://github.com/google/mozc/blob/master/src/win32/tip/tip_input_mode_manager.cc#L59-L115
  - https://github.com/google/mozc/blob/master/src/win32/tip/tip_range_util.cc#L193-L221
  - https://github.com/google/mozc/blob/master/src/win32/tip/tip_status.cc#L59-L81
  - 設計文書（HTML `type=password` は IE/Chromium/Firefox とも `IS_PASSWORD`、Windows 11 22H2 の MS-IME 互換の振る舞い表あり）: https://github.com/google/mozc/blob/master/docs/design_doc/input_scope.md
- CorvusSKK の実装: `IS_PRIVATE` を `OnSetFocus` ごとに判定してプライベートモード（ユーザー辞書を更新しない）にする。`KEYBOARD_DISABLED` / `EMPTYCONTEXT` が立っていればキーを処理しない。
  - https://github.com/nathancorvussolis/corvusskk/blob/master/imcrvtip/Property.cpp#L42-L94
  - https://github.com/nathancorvussolis/corvusskk/blob/master/imcrvtip/Compartment.cpp#L54-L108
- ES_PASSWORD のエディットや Chromium のパスワード欄で OS／アプリが `KEYBOARD_DISABLED` を実際に立てるかは**未確認**（実機で確認が必要）。
- KotoScope での扱い: `IS_PASSWORD` / `IS_NUMERIC_PASSWORD` / PIN 系 → 直接入力＋ログ・学習・文脈送信を完全停止。`IS_PRIVATE` → 変換はするが学習・文脈送信を停止。

### 1.7 公式サンプルと OSS 実装

| リポジトリ | 言語 | ライセンス | 構成の要点 | 最終更新 |
|---|---|---|---|---|
| [microsoft/Windows-classic-samples SampleIME](https://github.com/microsoft/Windows-classic-samples/tree/main/Samples/IME/cpp/SampleIME) | C++ | MIT（一部フォントは SIL OFL） | 単一 DLL。KeyEventSink / Composition / DisplayAttribute / CandidateListUIPresenter / LanguageBar / Compartment / FunctionProviderSink / TableDictionaryEngine。中国語簡体字プロファイル、Win32/x64 のみ、v110 ツールセット | Samples/IME へのコミットは 2015-09・2016-06 のみ |
| [fkunn1326/azooKey-Windows](https://github.com/fkunn1326/azooKey-Windows) | Rust（+ Swift, TS） | MIT | TIP DLL `crates/client`（cdylib、`windows` 0.58、TSF 実装は `src/tsf/`）。変換は別プロセス `azookey-server.exe`（tonic）が Swift 製 AzooKeyKanaKanjiConverter の DLL を FFI で呼ぶ。IPC は名前付きパイプ上の gRPC（`\\.\pipe\azookey_server`）、SDDL `D:(A;;GA;;;AC)…S:(ML;;NW;;;LW)` で AppContainer と低整合性から接続可。x64/x86（ARM64 なし）。Inno Setup | 2026-07-26 |
| [nathancorvussolis/corvusskk](https://github.com/nathancorvussolis/corvusskk) | C/C++ | MIT | imcrvtip（TIP）、imcrvmgr（辞書管理プロセス）、imcrvcnf（設定）。名前付きパイプ（`PIPE_REJECT_REMOTE_CLIENTS`、DACL に AC＋低整合性）。x86/x64/ARM64/ARM64EC（ARM64X）。Inno Setup、署名スクリプトあり | 2026-12-01 |
| [google/mozc](https://github.com/google/mozc)（`src/win32/tip`） | C++ | BSD-3-Clause（辞書データは IPAdic 等の別ライセンスを `src/data/dictionary_oss/README.txt` に記載） | TIP DLL（32/64）＋ mozc_server（変換）＋ mozc_renderer（候補描画）＋ broker。名前付きパイプ＋protobuf。ARM64X forwarder。WiX MSI | 2026-12-02 |
| [EasyIME/PIME](https://github.com/EasyIME/PIME) | C++ / Python / Rust | README は LGPL-2.1、LICENSE.txt は LGPL-2.0（食い違い、要確認） | C++ TIP＋Rust 製ランチャー＋Python/Node バックエンド。パイプ上の行区切り JSON。x86/x64/ARM64。NSIS | 2026-11-29 |
| [chewing/windows-chewing-tsf](https://github.com/chewing/windows-chewing-tsf) | Rust（`windows` 0.62.2） | GPL-3.0 | libchewing を DLL 内に直接リンク。補助 host exe とはパイプ上の varlink（DACL に AC）。x86/x64/ARM64＋ARM64X forwarder。WiX | 2026-12-02 |
| [rime/weasel](https://github.com/rime/weasel) | C++ | GPL-3.0 | WeaselTSF（TIP）＋ WeaselServer（librime）。パイプ `\\.\pipe\<user>\WeaselNamedPipe`。arm64x_wrapper。NSIS | 2026-11-28 |
| [fukuyori/rakukan](https://github.com/fukuyori/rakukan) | Rust | MIT | azooKey の TSF 層を参考。TSF DLL とエンジンホストは別プロセス。パイプ DACL に AC が無く AppContainer から接続不可の設定。x64 のみ | 2026-11-21 |
| 0Re0-8192/karukan-windows | Rust | MIT OR Apache-2.0 | 64bit アプリのみ、未署名で配布 | 2026-11-30 |
| mominul/tsf-example | Rust | MIT | 最小例 | 2025-02-16 |

- KotoScope に設計・コードを流用しやすいのは MIT / BSD 系（SampleIME、azooKey-Windows、CorvusSKK、mozc）。chewing と Weasel は GPL-3.0、PIME は LGPL なのでコード流用は避け、構成の参考に留める。
- 出典（IPC 部分）: https://github.com/fkunn1326/azooKey-Windows/blob/master/crates/client/src/engine/ipc_service.rs 、 https://github.com/nathancorvussolis/corvusskk/blob/master/imcrvmgr/Server.cpp 、 https://github.com/google/mozc/blob/master/src/ipc/win32_ipc.cc 、 https://github.com/chewing/windows-chewing-tsf/blob/main/crates/chewing_tip_core/src/ipc/named_pipe.rs 、 https://github.com/rime/weasel/blob/master/include/WeaselIPC.h
- mozc の IPC 設計文書: IPC は全キーイベントで発生するので、IPC 名はユーザー専用かつ乗っ取りに強くする。1 キーごとの one-shot 呼び出し。 https://github.com/google/mozc/blob/master/docs/design_doc/mozc_ipc.md

### 1.8 GitHub Actions（Windows）

- ラベル: `windows-latest` = `windows-2025`（Windows Server 2025 x64）、`windows-2022`、`windows-11-arm`（Windows 11 Enterprise arm64。public は 4CPU/16GB、private は 2CPU/8GB。管理者権限、UAC 無効）。
  - https://docs.github.com/en/actions/reference/runners/github-hosted-runners
  - https://github.com/actions/runner-images/blob/main/README.md
  - Arm64 ランナーの public 向け GA は 2025-08-07: https://github.blog/changelog/2025-08-07-arm64-hosted-runners-for-public-repositories-are-now-generally-available/
- イメージ移行中: 2026-11-20 の告知で Windows Server 2025 と Windows 11 Arm64 のイメージが VS2027 に上がり、VS2026 固定ラベルは 12 月から廃止開始。 https://github.com/actions/runner-images/issues/15373
- 搭載ツール（2026-11 のイメージ readme）: Rust 1.100.0（rustup）、VC.Tools x86.x64 / ARM64 / ARM64EC、Windows SDK 10.1.26100。
  - https://github.com/actions/runner-images/blob/main/images/windows/Windows2025-VS2026-Readme.md
  - https://github.com/actions/runner-images/blob/main/images/windows/Windows11-VS2026-Arm64-Readme.md
  - `aarch64-pc-windows-msvc` の rustup target が最初から入っているかは**未確認**（`rustup target add` で追加可能）。
- ランナーに対話デスクトップがあるかの公式記述は**未確認**。TIP を有効にして実アプリでキー入力する確認、ストアアプリ・Edge・UAC 画面での確認を CI で行える一次情報は無い。

## 2. macOS（Apple Silicon）: InputMethodKit

- 出典の取り方: Apple Developer Documentation は JS 描画のため、調査担当は `https://developer.apple.com/tutorials/data/documentation/<path>.json` から本文を読んだ（下の出典欄は人が読める URL）。IMKTextInput、Text Input Source Services（TIS）、Secure Event Input は Web 上に現行の公式ページが見つからず、macOS SDK のヘッダ（`MacOSX26.2.sdk/.../HIToolbox.framework/Headers/` の `IMKInputSession.h`、`TextInputSources.h`、`CarbonEventsCore.h`、`TextServices.h`。以下「SDK ヘッダ」）を一次情報とした。
- OSS の URL は調査時点のコミット（短縮 SHA）に固定した。

### 2.1 InputMethodKit の API

| 対象 | 要点 | 出典 |
|---|---|---|
| `IMKServer` | `init(name:bundleIdentifier:)` は Info.plist を読み、`InputMethodConnectionName` の名前で NSConnection を登録する。`init(name:controllerClass:delegateClass:)` もある | https://developer.apple.com/documentation/inputmethodkit/imkserver/init(name:bundleidentifier:) / https://developer.apple.com/documentation/inputmethodkit/imkserver |
| `IMKInputController` | クライアントの入力セッションごとに 1 つ生成。IMKStateSetting と IMKMouseHandling を実装 | https://developer.apple.com/documentation/inputmethodkit/imkinputcontroller |
| IMKServerInput（非形式プロトコル） | キー受け取りは 3 方式から 1 つ: `inputText(_:client:)`＋`didCommand(by:client:)`、`inputText(_:key:modifiers:client:)`、`handle(_:client:)`（NSEvent を直接） | https://developer.apple.com/documentation/inputmethodkit/imkserverinput |
| `commitComposition(_:)` | クライアントが即時確定を求めたときに呼ばれる。insertText してバッファを片付ける | https://developer.apple.com/documentation/objectivec/nsobject-swift.class/commitcomposition(_:) |
| `composedString(_:)` / `originalString(_:)` / `candidates(_:)` | 同じ非形式プロトコル | 同上（imkserverinput） |
| IMKStateSetting | `activateServer` / `deactivateServer` / `recognizedEvents` / `value(forTag:client:)` / `setValue(_:forTag:client:)` / `modes` / `showPreferences` | https://developer.apple.com/documentation/inputmethodkit/imkstatesetting |
| `recognizedEvents` | 既定は NSKeyDownMask。この既定のままだと変換範囲外のクリックで commitComposition が自動送信される | https://developer.apple.com/documentation/inputmethodkit/imkstatesetting/recognizedevents(_:) |
| `setValue(_:forTag:client:)` | 文書は「Set the value for the provided key」のみでタグの意味は**未確認**。SDK ヘッダ `TextServices.h` に `kTextServiceInputModePropertyTag = 'imim'` と `com.apple.inputmethod.Roman` / `.Japanese` 等のモード文字列 | https://developer.apple.com/documentation/inputmethodkit/imkstatesetting/setvalue(_:fortag:client:) |
| `IMKCandidates` | 任意。`init(server:panelType:)`、`show` / `hide`、`setSelectionKeys`、`update`。パネル種別は 1 列×9 行スクロール、5 列グリッド、9 列×1 行ステップ。`candidateSelected(_:)` の時点でパネルは閉じている | https://developer.apple.com/documentation/inputmethodkit/imkcandidates / https://developer.apple.com/documentation/inputmethodkit/imkcandidatepaneltype / https://developer.apple.com/documentation/inputmethodkit/imkinputcontroller/candidateselected(_:) |

- **IMKTextInput**（SDK ヘッダ `IMKInputSession.h`）:
  - `insertText:replacementRange:` / `setMarkedText:selectionRange:replacementRange:`。現在位置なら NSNotFound。クライアントが TSMDocumentAccess 非対応なら範囲指定は無視される。
  - `attributesForCharacterIndex:lineHeightRectangle:` は候補ウィンドウの配置に使う。`firstRectForCharacterRange:actualRange:` もある。
  - `selectedRange` / `length` / `attributedSubstringFromRange` は多くのアプリが非対応で nil や NSNotFound を想定すべき、と注記。→ 周辺文字列（文脈）が取れないアプリが多い前提で設計する。
  - `bundleIdentifier`（セッション接続先プロセスの bundle ID）、`supportsUnicode`、`overrideKeyboardWithKeyboardNamed:`、`selectInputMode:`。
- **入力モード切替の実装例**:
  - azooKey は value を `"com.apple.inputmethod.Roman"` と比べて英語／日本語を切替: https://github.com/azooKey/azooKey-Desktop/blob/42173d3/azooKeyMac/InputController/azooKeyMacInputController.swift#L214
  - macSKK は value を `InputMode(rawValue:)` に変換: https://github.com/mtgto/macSKK/blob/c9f6181/macSKK/InputController.swift#L379
- **IMKCandidates の制約と独自候補ウィンドウ**:
  - Apple 文書に既知の不具合の記述は無い（**未確認**）。vChewing の開発者は「内部 API の Bridging Header が要る」「バグが多い」ことを理由に IMKCandidates をやめたと書いている（開発者の主張）: https://github.com/vChewing/vChewing-macOS/blob/0d0b283/Sources/vChewingIME_macOS/Resources/en.lproj/Localizable.strings#L102
  - macSKK: `CandidatesPanel: NSPanel`、`[.borderless, .nonactivatingPanel]`。コメントに「borderless にしないと deactivateServer が呼ばれる」: https://github.com/mtgto/macSKK/blob/c9f6181/macSKK/View/CandidatesPanel.swift
  - Squirrel: `SquirrelPanel: NSPanel`: https://github.com/rime/squirrel/blob/5304e30/sources/SquirrelPanel.swift
  - azooKey: borderless NSWindow を `.popUpMenu` レベルで使用。Chromium のデッドロック回避のため初期化時に client へ問い合わせないとコメント: https://github.com/azooKey/azooKey-Desktop/blob/42173d3/azooKeyMac/InputController/azooKeyMacInputController.swift#L44
  - hallelujahIM: "Custom candidate panel replacing IMKCandidates": https://github.com/dongyuwei/hallelujahIM/blob/b5d0191/src/CandidatePanel.h#L12

### 2.2 Info.plist

- **Apple が明記しているキー**（IMKServer 初期化子の文書）: `LSBackgroundOnly`（=1、入力メソッドはバックグラウンド専用アプリ）、`InputMethodConnectionName`、`InputMethodServerControllerClass`、`tsInputMethodIconFileKey`、`tsInputMethodCharacterRepertoireKey`（ISO の文字種コード配列）。
  - https://developer.apple.com/documentation/inputmethodkit/imkserver/init(name:bundleidentifier:)
- `InputMethodServerDelegateClass`: Apple の表に無い。Squirrel と vChewing は記述、azooKey と macSKK は無し → 必須ではない（実例からの判断）。
- `TICapsLockLanguageSwitchCapable`: Caps Lock でラテン入力ソースと切替可能にする。 https://developer.apple.com/documentation/bundleresources/information-property-list/ticapslocklanguageswitchcapable
- `LSUIElement`: https://developer.apple.com/documentation/bundleresources/information-property-list/lsuielement
- **`ComponentInputModeDict` 系**（`tsInputModeListKey`、`tsVisibleInputModeOrderedArrayKey`、`tsInputModePrimaryInScriptKey`、`tsInputModeScriptKey`、`TISInputSourceID`、`TISIntendedLanguage`、`TISIconIsTemplate`、`tsInputModeJISKeyboardShortcutKey` など）: Apple の Information Property List 文書に個別ページが無く、公式定義は**未確認**。根拠は OSS の実例のみ。
- `tsInputMethodIsKeyboardLayout`: 調べた OSS の Info.plist に無く、公式記述も**未確認**。
- **実例**:
  - azooKey（日本語＋英語の 2 モード。モードキー `com.apple.inputmethod.Japanese` / `.Roman`、`TISInputSourceID` は `dev.ensan.inputmethod.azooKeyMac.*`、`tsInputModeScriptKey` は smJapanese / smRoman、Repertoire は Latn・Hira・Kana、LSBackgroundOnly と LSUIElement は true）: https://github.com/azooKey/azooKey-Desktop/blob/42173d3/azooKeyMac/Info.plist
  - macSKK（ascii・hiragana・katakana・hankaku・eisu の 5 モード。LSUIElement / LSBackgroundOnly は Release ビルド時のみ PlistBuddy で追加）: https://github.com/mtgto/macSKK/blob/c9f6181/macSKK/Info.plist
  - Squirrel（LSBackgroundOnly=false、LSUIElement=true、TICapsLockLanguageSwitchCapable=true、InputMethodServerDelegateClass あり、ScriptKey は smUnicodeScript）: https://github.com/rime/squirrel/blob/5304e30/resources/Info.plist
  - KotoScope は azooKey の Info.plist（MIT）を雛形にするのが最も近い（日本語＋英字の 2 モード構成）。

### 2.3 配置と登録

- `TISRegisterInputSource`（SDK ヘッダ `TextInputSources.h`）: 登録できるのは `/Library/Input Methods/`（全ユーザー）と `~/Library/Input Methods/`（現在のユーザー）のバンドル。登録するとキャッシュが作り直され、すぐ `TISCreateInputSourceList` で取得できる。
- `TISEnableInputSource` は enable-capable な入力ソースのみ。モードを有効化するには親の入力メソッドが先に有効である必要がある。`TISSelectInputSource` は select-capable かつ有効化済みが条件（同ヘッダ）。
- **ログアウトせずに反映させる実例**:
  - Squirrel: postinstall でログイン中ユーザーとして `killall Squirrel` → `--register-input-source` → `--enable-input-source` → `--select-input-source`。 https://github.com/rime/squirrel/blob/5304e30/scripts/postinstall / https://github.com/rime/squirrel/blob/5304e30/sources/InputSource.swift
  - hallelujahIM: main.mm で Register → Enable → Select。 https://github.com/dongyuwei/hallelujahIM/blob/b5d0191/src/main.mm
  - vChewing: インストーラで TISRegisterInputSource → TextInputMenuAgent を終了 → 0.5 秒待って有効化。 https://github.com/vChewing/vChewing-macOS/blob/0d0b283/Packages/vChewing_InstallerAssembly4Darwin/Sources/InstallerAssembly4Darwin/InstallerVMProtocol.swift#L192
  - azooKey: `/Library/Input Methods` に ditto でコピーして `pkill`。 https://github.com/azooKey/azooKey-Desktop/blob/42173d3/install.sh
  - macSKK: postinstall で osascript から quit。 https://github.com/mtgto/macSKK/blob/c9f6181/script/scripts/postinstall
  - karukan: 初回はログアウトが必要、2 回目以降は `killall KarukanIME`。アイコンや Info.plist のモード定義はキャッシュされるため `killall TextInputMenuAgent` が要ることがある。 https://github.com/togatoga/karukan/blob/main/karukan-im/macos/README.md

### 2.4 署名・公証・Sandbox

- **公証**: macOS 10.15 以降、Developer ID 配布のソフトは公証が必要。条件は Hardened Runtime、secure timestamp、Developer ID 証明書。Mac App Store 配布は公証不要。
  - https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution
  - https://developer.apple.com/documentation/security/hardened-runtime
- **macOS 15 の変更**: 署名・公証が正しくないソフトを Control クリックで開いて Gatekeeper を回避できなくなり、「システム設定 > プライバシーとセキュリティ」から許可が必要（2024-08-06）。 https://developer.apple.com/news/?id=saqachfa
- **Mac App Store**: Apple DTS の回答「No…your only option is to distribute outside of the Mac App Store」（2020 年のスレッド）。macSKK の README も「Mac App Store では日本語入力システムを配布できない」。
  - https://developer.apple.com/forums/thread/134115
  - https://github.com/mtgto/macSKK/blob/c9f6181/README.md
  - → KotoScope は **Developer ID 署名＋公証＋pkg 配布**が前提。
- **App Sandbox**: IME でも有効化できる。実例は macSKK、azooKey、vChewing（`com.apple.security.app-sandbox` と `com.apple.security.temporary-exception.mach-register.global-name` = `<bundleID>_Connection`）。Squirrel は sandbox 無効で disable-library-validation を使う。
  - https://github.com/mtgto/macSKK/blob/c9f6181/macSKK/macSKK.entitlements
  - https://github.com/azooKey/azooKey-Desktop/blob/42173d3/azooKeyMac/azooKeyMac.entitlements
  - https://github.com/rime/squirrel/blob/5304e30/resources/Squirrel.entitlements
  - mach-register 例外の公式定義（sandbox 下ではこれが無いとグローバル Mach サービスの動的登録が失敗）: https://developer.apple.com/library/archive/documentation/Miscellaneous/Reference/EntitlementKeyReference/Chapters/AppSandboxTemporaryExceptionEntitlements.html
- macOS 14 以降の sandbox 強化（Team ID の違うビルドが同じデータを読むと「ほかのアプリからのデータへのアクセス」ダイアログ）は macSKK の README の記述のみで、Apple 側の一次文書は**未確認**。
- 公証の実例: azooKey（notarytool＋stapler）: https://github.com/azooKey/azooKey-Desktop/blob/42173d3/pkgbuild.sh 、Squirrel（`codesign --options runtime`＋notarytool）: https://github.com/rime/squirrel/blob/5304e30/package/sign_app

### 2.5 Swift から Rust を呼ぶ構成

| 方式 | ライセンス | 公式文書 | 向き・不向き |
|---|---|---|---|
| cbindgen（C ヘッダ生成）＋手書き Swift ラッパ | MPL-2.0 | https://github.com/mozilla/cbindgen/blob/master/docs.md | FFI 面が小さい（数関数）なら最も単純で依存が少ない |
| swift-bridge | Apache-2.0 | https://chinedufn.github.io/swift-bridge/ （Xcode 連携: https://chinedufn.github.io/swift-bridge/building/xcode-and-cargo/index.html ） | Swift⇔Rust の型を直接やり取りしたい場合 |
| UniFFI | MPL-2.0 | https://mozilla.github.io/uniffi-rs/latest/swift/overview.html （Xcode 連携: https://mozilla.github.io/uniffi-rs/latest/swift/xcode.html ） | 将来 Kotlin/Python など他言語にも出すなら有利 |

- ターゲット: `aarch64-apple-darwin` は Tier 1（macOS 11+）、`x86_64-apple-darwin` は Tier 2 with Host Tools。 https://doc.rust-lang.org/rustc/platform-support.html
- universal binary は `lipo -create`（静的ライブラリも対象）: https://developer.apple.com/documentation/apple-silicon/building-a-universal-macos-binary 。XCFramework は `xcodebuild -create-xcframework -library <.a> -headers <dir>`: https://developer.apple.com/documentation/xcode/creating-a-multi-platform-binary-framework-bundle
- **Rust コア＋Swift の IME 実例**:
  - karukan（日本語、MIT OR Apache-2.0）: Swift の IMK 側が Rust の `karukan-imserver` を子プロセスとして起動し、stdin/stdout 上の JSON-RPC で通信。エンジンが落ちたら自動再起動。 https://github.com/togatoga/karukan/blob/main/karukan-im/macos/README.md
  - ongeul（韓国語、Apache-2.0）: UniFFI、aarch64 と x86_64 を別ビルド。 https://github.com/hiking90/ongeul/blob/main/scripts/build.sh
  - inputx（Cargo 上 MIT と Apache-2.0、GitHub API 上は NOASSERTION）: cbindgen で staticlib のみ。Cargo.toml のコメントに「cdylib を併用すると開発機の dylib パスを参照してしまい、IME 一覧から黙って消えた」。 https://github.com/goliajp/inputx/blob/main/core/crates/inputx-core-ffi/Cargo.toml
  - BopoMola（Apache-2.0）: C ABI ヘッダを SwiftPM の system module（modulemap）で取り込む。 https://github.com/Nanako0129/BopoMola/blob/main/macos/Sources/CShanjie/module.modulemap
  - → **IME バンドルには staticlib を静的リンクし、dylib を同梱・参照しない**のが安全（inputx の教訓）。

### 2.6 macOS の IME OSS

| リポジトリ | 言語 | ライセンス | 構成の要点 | 最終更新 |
|---|---|---|---|---|
| [azooKey/azooKey-Desktop](https://github.com/azooKey/azooKey-Desktop) | Swift | MIT | エンジンは SwiftPM の AzooKeyKanaKanjiConverter（同一プロセス）。候補は独自 borderless NSWindow。旧版の XPC ConverterServer は撤去済み（`Tools/remove_converter_server_launch_agent.sh`） | 2026-12-01 |
| [mtgto/macSKK](https://github.com/mtgto/macSKK) | Swift | GPL-3.0 | エンジンは同一プロセス。候補は NSPanel＋SwiftUI。skkserv 接続と更新確認だけ XPC Service に分離 | 2026-11-28 |
| [rime/squirrel](https://github.com/rime/squirrel) | Swift | GPL-3.0 | librime（C++ dylib）を C API で呼ぶ。候補は NSPanel。IPC なし | 2026-11-27 |
| [vChewing/vChewing-macOS](https://github.com/vChewing/vChewing-macOS) | Swift | GitHub 上 NOASSERTION（LICENSE は本体 MulanPSL-2.0、エンジン LGPLv3＋静的リンク例外と記載） | SwiftPM モジュール分割。独自 NSPanel。sandbox 有効 | 2026-12-03 |
| [fcitx/fcitx5-macos](https://github.com/fcitx/fcitx5-macos) | Swift＋C++ | GPL-3.0 | fcitx5 の C++ コアを同一プロセスに組込み。候補は webview | 2026-11-14 |
| [dongyuwei/hallelujahIM](https://github.com/dongyuwei/hallelujahIM) | Objective-C++ | GPL-3.0 | 独自 NSPanel | 2026-11-27 |
| [togatoga/karukan](https://github.com/togatoga/karukan) | Rust＋Swift | MIT OR Apache-2.0（README。GitHub API 上は Apache-2.0） | Rust エンジンを子プロセス化（JSON-RPC over stdio） | 2026-11-26 |

- コード流用の観点では MIT / Apache の azooKey-Desktop と karukan が使いやすい。macSKK・Squirrel・fcitx5-macos・hallelujahIM は GPL-3.0 なので構成の参考に留める。

### 2.7 パスワード欄（Secure Input）

- SDK ヘッダ `CarbonEventsCore.h`:
  - `EnableSecureEventInput`: 有効な間、キー入力はフォーカスのあるアプリにだけ届く。参照カウント式で、同数の Disable まで解除されない。
  - `IsSecureEventInputEnabled`: 自プロセスに限らず、どれか 1 つのプロセスが有効にしていれば true。
- SDK ヘッダ `TextServices.h` に `kTextServiceInputModePassword = "com.apple.inputmethod.Password"` と、アプリが使える入力ソースを制限する `kTSMDocumentEnabledInputSourcesPropertyTag` がある。
- 「secure input 中は IME に入力が来ない」「ASCII 入力ソースに自動で切り替わる」という Apple の一次記述は見つからなかった（**未確認**）。TN2150 にも IME への言及なし: https://developer.apple.com/library/archive/technotes/tn2150/_index.html
- OSS の扱い:
  - fcitx5-macos: `activateServer` 時とキー処理ごとに `IsSecureEventInputEnabled()` を確認し、エンジンにパスワード扱いを伝える。Disable を呼ばずに放置するアプリがあるため、secure input を有効にしたプロセスの bundle ID と現在のクライアントの bundle ID が一致するときだけ従う。loginwindow 等「パスワード入力しかないアプリ」の一覧も持つ。
    - https://github.com/fcitx/fcitx5-macos/blob/6322853/src/controller.swift#L71-L98
    - https://github.com/fcitx/fcitx5-macos/blob/6322853/macosfrontend/macosfrontend.swift#L11-L17
  - vChewing: IORegistry の `kCGSSessionSecureInputPID` で secure input を有効にしているプロセスを特定。 https://github.com/vChewing/vChewing-macOS/blob/0d0b283/Packages/vChewing_OSFrameworkImpl/Sources/OSFrameworkImpl/SecureEventInputSputnik.swift
- KotoScope での扱い: `IsSecureEventInputEnabled()` が true かつ有効化した PID が現在のクライアントと一致 → 学習・ログ・文脈送信を停止（fcitx5-macos と同じ判定）。

### 2.8 入力先アプリの bundle ID

- `NSWorkspace.shared.frontmostApplication`（キーイベントを受け取るアプリ）: https://developer.apple.com/documentation/appkit/nsworkspace/frontmostapplication
- IMKTextInput の `bundleIdentifier`（入力セッションの接続先プロセス、SDK ヘッダ `IMKInputSession.h`）。`IMKInputController.client()`: https://developer.apple.com/documentation/inputmethodkit/imkinputcontroller/client()
- 実例:
  - macSKK: `textInput.bundleIdentifier()` を保持し、アプリ別の直接入力やワークアラウンドに使う。Terminal と iTerm2 の replacementRange 対応の違いも bundle ID で分岐。
    - https://github.com/mtgto/macSKK/blob/c9f6181/macSKK/InputController.swift#L77
    - https://github.com/mtgto/macSKK/blob/c9f6181/macSKK/StateMachine.swift#L629-L670
  - Squirrel: `client?.bundleIdentifier()` で `app_options/<bundleID>` のアプリ別設定を引く。 https://github.com/rime/squirrel/blob/5304e30/sources/SquirrelInputController.swift#L48
  - azooKey: 入力先判定に client の bundleIdentifier は使わず、`NSWorkspace.shared.frontmostApplication` を選択テキスト変換等で使用（アプリ別設定の有無は**未確認**）。 https://github.com/azooKey/azooKey-Desktop/blob/42173d3/azooKeyMac/InputController/azooKeyMacInputController+SelectedTextTransform.swift#L103
- → KotoScope は **client の bundleIdentifier を正**とし、frontmostApplication は補助（両者がずれる場面があり得るため。ずれの具体例は**未確認**）。

### 2.9 GitHub Actions（macOS）

- ラベル: `macos-latest` / `macos-15` / `macos-26` は arm64（3 vCPU / 7 GB）。Intel は `macos-15-intel` / `macos-26-intel`。イメージ一覧では `macos-latest` は macOS 26 arm64。
  - https://docs.github.com/en/actions/reference/runners/github-hosted-runners
  - https://github.com/actions/runner-images
- `macos-14` は GitHub Actions の arm64 で 2026-11-02 に廃止: https://github.com/actions/runner-images/issues/13518
- Xcode: macos-15-arm64 は既定 16.4（26.3 まで同梱）、macos-26-arm64 は既定 26.6。
  - https://github.com/actions/runner-images/blob/main/images/macos/macos-15-arm64-Readme.md
  - https://github.com/actions/runner-images/blob/main/images/macos/macos-26-arm64-Readme.md
- 署名なしビルドの実例: azooKey は `xcodebuild ... CODE_SIGNING_ALLOWED=NO CODE_SIGNING_REQUIRED=NO CODE_SIGN_IDENTITY=""` で Release ビルド（ https://github.com/azooKey/azooKey-Desktop/blob/42173d3/.github/workflows/swift.yml#L53-L61 ）。macSKK は `DEVELOPMENT_TEAM=` を空にして `xcodebuild test`（ https://github.com/mtgto/macSKK/blob/c9f6181/.github/workflows/test.yml ）。
- CI で IME の実操作テストができない公式の理由は**未確認**。調べた OSS（azooKey、macSKK、Squirrel、fcitx5-macos、karukan）の CI はいずれもビルド・単体テスト・lint のみで、入力ソースを有効化した E2E は行っていない（fcitx5-macos の appium テストも ci.yml では未実行: https://github.com/fcitx/fcitx5-macos/blob/6322853/.github/workflows/ci.yml ）。

## 3. アクティブコンテキスト（どのアプリ・どのプロジェクトで入力しているか）

### 3.1 Windows: 前面アプリのプロセス名

| API | 要点 | 出典 |
|---|---|---|
| `GetForegroundWindow` | 操作中のウィンドウを返す。非アクティブ化の途中などで NULL を返すことがある | https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-getforegroundwindow |
| `GetWindowThreadProcessId` | ウィンドウを作ったスレッド ID と、任意でプロセス ID を返す。無効ハンドルなら 0 | https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-getwindowthreadprocessid |
| `OpenProcess` | 要求したアクセス権を相手のセキュリティ記述子と照合。System / CSRSS は `ERROR_ACCESS_DENIED` | https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-openprocess |
| `QueryFullProcessImageNameW` | `PROCESS_QUERY_INFORMATION` か `PROCESS_QUERY_LIMITED_INFORMATION` のハンドルが必要。flags 0 で Win32 形式パス | https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-queryfullprocessimagenamew |
| `PROCESS_QUERY_LIMITED_INFORMATION` | 保護プロセスに対しても禁止されない権利の一つ | https://learn.microsoft.com/en-us/windows/win32/procthread/process-security-and-access-rights |
| `GetModuleFileNameW(NULL)` | 現在のプロセスの実行ファイルのパス | https://learn.microsoft.com/en-us/windows/win32/api/libloaderapi/nf-libloaderapi-getmodulefilenamew |

- **TIP は各アプリのプロセス内で動く。** IME requirements に "When an app starts, TSF loads the IME DLL"、"your IME runs in the context of each application's process"、"it's subject to the same app container restrictions as the app" とある。ストアアプリかどうかは `ITfThreadMgrEx::GetActiveFlags` の `TF_TMF_IMMERSIVEMODE` で判別する。
  - 出典: https://learn.microsoft.com/en-us/windows/apps/develop/input/input-method-editor-requirements
  - したがって TIP 内では、前面ウィンドウを調べなくても `GetModuleFileNameW(NULL)` で入力先アプリの実行ファイルが分かる（推論。実機未確認）。
- 前面ウィンドウ方式（常駐プロセス側で使う場合）の注意:
  - 中整合性プロセスから昇格プロセスを `PROCESS_QUERY_LIMITED_INFORMATION` で開けるかは、既定 DACL 次第で **未確認**。MIC の説明: https://learn.microsoft.com/en-us/windows/win32/secauthz/mandatory-integrity-control
  - UWP アプリで前面 HWND が `ApplicationFrameHost.exe` になる件は非公式情報のみで、公式一次情報は **未確認**。
- Rust `windows` クレートの該当 API（docs ページの存在を確認済み）:
  - https://microsoft.github.io/windows-docs-rs/doc/windows/Win32/UI/WindowsAndMessaging/fn.GetForegroundWindow.html
  - https://microsoft.github.io/windows-docs-rs/doc/windows/Win32/UI/WindowsAndMessaging/fn.GetWindowThreadProcessId.html
  - https://microsoft.github.io/windows-docs-rs/doc/windows/Win32/System/Threading/fn.OpenProcess.html
  - https://microsoft.github.io/windows-docs-rs/doc/windows/Win32/System/Threading/fn.QueryFullProcessImageNameW.html
  - https://microsoft.github.io/windows-docs-rs/doc/windows/Win32/System/LibraryLoader/fn.GetModuleFileNameW.html
  - https://microsoft.github.io/windows-docs-rs/doc/windows/Win32/System/Diagnostics/ToolHelp/fn.CreateToolhelp32Snapshot.html
  - https://microsoft.github.io/windows-docs-rs/doc/windows/Win32/System/Diagnostics/ToolHelp/struct.PROCESSENTRY32W.html

### 3.2 AppContainer 内の TIP から常駐プロセスへの通信

- 辞書ファイルは Program Files か Windows 配下に置くか、ACL を設定する。AppContainer の制約を回避しようとすると "your IME may be treated as malware and blocked"。
  - 出典: https://learn.microsoft.com/en-us/windows/apps/develop/input/input-method-editor-requirements
- 名前付きパイプは既定で同一パッケージ内に限られる（フルトラストのプロセスは例外）。パッケージをまたぐには sharing named objects の手順で ACL を付け、名前は `\\.\pipe\LOCAL\` を使う。
- loopback（localhost TCP）はパッケージアプリでは既定でブロックされ、例外化 (`CheckNetIsolation.exe LoopbackExempt`) は管理者権限が必要でサイドロード／デバッグ用途。
  - 出典: https://learn.microsoft.com/en-us/windows/apps/develop/communication/interprocess-communication
- AppContainer 内から `OpenProcess` やツールヘルプで他プロセスを調べられるかは **未確認**（AppContainer isolation の説明は https://learn.microsoft.com/en-us/windows/win32/secauthz/appcontainer-isolation ）。

### 3.3 ターミナル内で動く Claude Code / Codex CLI の判別の限界

- **コンソールの構造**: conhost.exe（OSS 版は OpenConsole.exe）は従来型ではサーバーと表示を兼ね、ConPTY ではサーバー役だけになる。Windows Terminal は表示側。
  - https://learn.microsoft.com/en-us/windows/console/ecosystem-roadmap
  - https://learn.microsoft.com/en-us/windows/console/creating-a-pseudoconsole-session
  - Windows Terminal のパッケージ定義（`WindowsTerminal.exe` / `OpenConsole.exe` / `wt.exe`）: https://github.com/microsoft/terminal/blob/main/src/cascadia/CascadiaPackage/Package.appxmanifest
  - よって TIP が見る自プロセスはターミナル本体（WindowsTerminal.exe など）で、その中の `claude` / `codex` は見えない（推論。実機未確認）。
- **プロセスツリー**: `CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS)` + `Process32FirstW/NextW`。`PROCESSENTRY32W.th32ParentProcessID` で親子をたどれる（仕様上 "desktop apps only"）。
  - https://learn.microsoft.com/en-us/windows/win32/toolhelp/taking-a-snapshot-and-viewing-processes
  - https://learn.microsoft.com/en-us/windows/win32/api/tlhelp32/ns-tlhelp32-processentry32w
  - これで「どこかのタブで claude が動いている」ことは分かるが、**どのタブ／ペインがアクティブかを外部から問い合わせる公開 API は見つからなかった（未確認）**。
- **Claude Code の実行形態**: 推奨はネイティブインストール。Windows は `%USERPROFILE%\.local\bin\claude.exe`、macOS/Linux は `~/.local/bin/claude`（`~/.local/share/claude/versions/<VERSION>` へのシンボリックリンク）。npm 版も同じネイティブバイナリを入れ、"The installed `claude` binary does not itself invoke Node."
  - https://code.claude.com/docs/en/setup
  - 調査担当の実機観測（macOS、一次資料ではない）: カーネル上のプロセス名（`ps -o ucomm`）がバージョン文字列（例 `2.1.335`）になり、`argv[0]` は `claude` だった。名前照合では注意が要る。
- **Codex CLI の実行形態**: Rust 製（`codex-rs/`）、バイナリ名 `codex`（Windows は `codex.exe`）。npm 版の `bin/codex.js` は Windows 以外では `process.execve` で置き換わるが、Windows では `spawn` するので node.exe の子として codex.exe が動く。
  - https://github.com/openai/codex/blob/main/docs/install.md
  - https://github.com/openai/codex/blob/main/codex-cli/bin/codex.js
- **ターミナル側から cwd を出す仕組み（ただし受け手はターミナル）**:
  - Windows Terminal の OSC 9;9（`ESC ] 9 ; 9 ; "<path>" ESC \`）: https://learn.microsoft.com/en-us/windows/terminal/tutorials/new-tab-same-directory
  - Windows Terminal の OSC 7 対応（ソース）: https://github.com/microsoft/terminal/blob/main/src/terminal/adapter/adaptDispatch.cpp
  - iTerm2 の OSC 7 / OSC 1337;CurrentDir: https://iterm2.com/documentation-escape-codes.html
  - これらの値を外部の IME から読む公開 API は **未確認**。
- **ツール側のフックで外へ通知する（確実な方法）**:
  - Claude Code hooks: `SessionStart`、`CwdChanged`（`old_cwd` / `new_cwd`）、`SessionEnd` など。共通の stdin JSON に `session_id`・`cwd`・`hook_event_name`。command 型と http 型があり、ローカルファイルやローカル HTTP に cwd を書き出せる。 https://code.claude.com/docs/en/hooks
  - Codex: `notify` は `agent-turn-complete` 時に JSON（`cwd` を含む）を外部プログラムに渡す。hooks には `SessionStart` / `SessionEnd` などがあり入力に `cwd`。
    - https://learn.chatgpt.com/docs/config-file/config-advanced
    - https://learn.chatgpt.com/docs/hooks
    - 実装: https://github.com/openai/codex/blob/main/codex-rs/hooks/src/legacy_notify.rs

### 3.4 VS Code 拡張から現在のワークスペースパスを外部へ通知

API リファレンス: https://code.visualstudio.com/api/references/vscode-api

| API | 用途 |
|---|---|
| `workspace.workspaceFolders` / `workspace.onDidChangeWorkspaceFolders` | 開いているフォルダー一覧と変化（最初のフォルダーの変更は拡張ごと再起動されるため発火しない） |
| `workspace.workspaceFile` | `.code-workspace` の URI |
| `window.activeTextEditor` / `window.onDidChangeActiveTextEditor` | アクティブなファイル（どのフォルダーに属するかの判定に使う） |
| `window.state` / `window.onDidChangeWindowState` | `focused` でそのウィンドウが前面か（複数ウィンドウの区別に必須） |
| `env.remoteName` | `wsl` / `ssh-remote` など。ローカルなら undefined |
| `window.activeTerminal` + `Terminal.shellIntegration.cwd` | 統合ターミナルの cwd（shell integration 有効時のみ） |

- 起動: `activationEvents` に `onStartupFinished`。 https://code.visualstudio.com/api/references/activation-events#onStartupFinished
- 実行場所: Workspace 拡張はリモート側（VS Code Server）で動く。ローカルの IME に届けるには `extensionKind: ["ui"]` にする（推論。根拠: https://code.visualstudio.com/api/advanced-topics/remote-extensions 、 https://code.visualstudio.com/api/references/extension-manifest ）。
- 書き出し: Node の `net.connect(path)`。Windows は `\\.\pipe\...`、Unix はドメインソケット（パス長制限あり）。 https://nodejs.org/api/net.html#identifying-paths-for-ipc-connections
- 統合ターミナルの shell integration は `OSC 633 ; P ; Cwd=<path>` に対応。 https://code.visualstudio.com/docs/terminal/shell-integration

### 3.5 シェル連携（cd フック）

| シェル | フック | 出典 |
|---|---|---|
| zsh | `chpwd`（cd のたび）、`precmd`（プロンプト前）、`add-zsh-hook chpwd fn` | https://zsh.sourceforge.io/Doc/Release/Functions.html#Hook-Functions / https://zsh.sourceforge.io/Doc/Release/User-Contributions.html#Manipulating-Hook-Functions |
| bash | `PROMPT_COMMAND`（配列なら各要素を実行） | https://www.gnu.org/software/bash/manual/html_node/Bash-Variables.html |
| PowerShell | `prompt` 関数の上書き（profile） | https://learn.microsoft.com/en-us/powershell/module/microsoft.powershell.core/about/about_prompts |
| PowerShell | `$ExecutionContext.InvokeCommand.LocationChangedAction`（cwd 変化ごと） | https://learn.microsoft.com/en-us/dotnet/api/system.management.automation.commandinvocationintrinsics.locationchangedaction |
| fish | `function --on-variable PWD`（呼ばれる時機の保証はないと明記） | https://fishshell.com/docs/current/cmds/function.html |

- macOS 標準の `/etc/zshrc_Apple_Terminal` は `add-zsh-hook precmd update_terminal_cwd` で OSC 7 を送っている（調査担当がローカルのファイルで確認）。
- 公式ドキュメントの例はどれも「エスケープシーケンスを出す」もので、「ファイル／ソケットに書く」公式例は無い。フックは任意コマンドを実行できるので実装は可能。
- 注意: シェルのフックは「そのシェルの cwd」を出すだけで、複数タブのどれが前面かは分からない。前面判定は「最後に通知が来たもの」か「前面アプリ＋フォーカス時刻」で近似するしかない（推論）。

### 3.6 macOS

- `NSWorkspace.shared.frontmostApplication`（キーイベントを受け取るアプリ。KVO 対応）: https://developer.apple.com/documentation/appkit/nsworkspace/frontmostapplication
- `NSWorkspace.didActivateApplicationNotification`（`NSWorkspace.shared.notificationCenter` に登録が必要）: https://developer.apple.com/documentation/appkit/nsworkspace/didactivateapplicationnotification
- `NSRunningApplication.bundleIdentifier`（Info.plist の無いアプリでは nil）: https://developer.apple.com/documentation/appkit/nsrunningapplication/bundleidentifier
- ターミナル内のプロセスの cwd: `proc_pidinfo(pid, PROC_PIDVNODEPATHINFO, ...)` の `pvi_cdir`、子の列挙は `proc_listchildpids`（xnu の libproc.h）。
  - https://github.com/apple-oss-distributions/xnu/blob/main/libsyscall/wrappers/libproc/libproc.h
  - https://github.com/apple-oss-distributions/xnu/blob/main/bsd/sys/proc_info.h
  - Apple Developer 上の公式リファレンスと権限まわりの制約は **未確認**。
- bundle ID（調査担当が実機の Info.plist で確認）: Terminal.app `com.apple.Terminal`、iTerm2 `com.googlecode.iterm2`、VS Code `com.microsoft.VSCode`。

### 3.7 判別の限界まとめ

- **アプリ単位**: Windows の TIP は自プロセス（`GetModuleFileNameW(NULL)`）、macOS の IMK は `client().bundleIdentifier()` で分かる。
- **ターミナル内**: 見えるのはターミナル本体まで。プロセスツリーで claude / codex の存在は分かるが、どのタブが前面かは分からない。
- **プロジェクト（cwd）**: 外から読めるのは macOS の `proc_pidinfo` 程度。Windows に公式の手段は無い。確実なのは「内側から通知してもらう」方式（Claude Code hooks、Codex hooks / notify、VS Code の UI 拡張、シェルフック）で、KotoScope の常駐プロセスが受ける。
- **Windows の AppContainer 内 TIP** から常駐プロセスへの問い合わせは、パイプの ACL 設定が必要。loopback は既定で使えない。

## 4. かな漢字エンジン候補（調査日時点、GitHub API で確認）

| 候補 | 言語 | コードのライセンス | データ・モデルの注意 | KotoScope との相性 |
|---|---|---|---|---|
| [google/mozc](https://github.com/google/mozc) | C++（Bazel） | BSD-3-Clause（LICENSE 本文） | OSS 辞書は IPAdic ベース＋沖縄辞書など。各ライセンスは `src/data/dictionary_oss/README.txt` に記載。郵便番号辞書は同梱なし | 品質の基準線。Rust から呼ぶには C++ ビルドと FFI か、mozc_server を別プロセスとして使う形になり、統合コストは大きい |
| [togatoga/karukan](https://github.com/togatoga/karukan)（`karukan-engine`） | Rust | MIT OR Apache-2.0（README） | システム辞書は SudachiDict（Apache-2.0）から構築。ニューラル変換は llama.cpp で GPT-2/Qwen3 ベースのモデルを推論し、初回に Hugging Face からダウンロード。**モデル重みのライセンスは未確認** | Rust ネイティブで最も近い。macOS では Swift＋Rust 子プロセスの実績あり。Windows は karukan-windows（MIT OR Apache-2.0）がある |
| [akaza-im/akaza](https://github.com/akaza-im/akaza)（`libakaza`） | Rust | MIT | 既定モデルに SKK-JISYO.L（GPL-2.0）、UniDic（BSD-3/GPL-2.0）、SudachiDict（Apache-2.0）由来のデータを含む（`default-model/NOTICE`）。**同梱配布時は GPL-2.0 データの扱いに注意** | 単語 bigram の統計変換で軽量。README に「開発途中、非互換の変更あり」 |
| [azooKey/AzooKeyKanaKanjiConverter](https://github.com/azooKey/AzooKeyKanaKanjiConverter) | Swift | MIT | ニューラル変換「Zenzai」は追加の Trait 設定が必要 | macOS では自然。Windows では Swift ランタイムの同梱が必要（azooKey-Windows が DLL 化して実現） |
| [daac-tools/vibrato](https://github.com/daac-tools/vibrato) / [lindera/lindera](https://github.com/lindera/lindera) | Rust | Apache-2.0 / MIT | 形態素解析器であって、かな漢字変換器ではない | 辞書・言語モデルを作る段で使う（akaza は vibrato を使用） |

- 推奨: コア側に「変換エンジン」の trait を切り、**最初は karukan-engine（または libakaza）を Rust で直接組み込む**。品質比較の基準として Mozc を別プロセスで並走評価できるようにする。どれを採るかは、ライセンス（特にモデル重みと辞書データ）を個別に確認してから決める。

## 5. KotoScope の推奨構成（プロセス分離、FFI 境界、エンジンとの組み合わせ）

### 5.1 全体像

```
                 ┌─────────────── 共通 Rust ワークスペース ───────────────┐
                 │ kotoscope-core      状態機械・ローマ字→かな・候補管理     │
                 │ kotoscope-engine    変換エンジン trait＋実装(karukan等)   │
                 │ kotoscope-protocol  Request/Response 型（serde）          │
                 │ kotoscope-context   アプリ／cwd 文脈の集約・プライバシー判定 │
                 └──────────────────────────────────────────────────────┘

Windows                                             macOS
┌──────────────────────────┐                        ┌──────────────────────────────┐
│ 各アプリのプロセス内       │                        │ KotoScope.app（IMK、単独プロセス）│
│ kotoscope_tip.dll         │                        │ Swift: IMKInputController     │
│  Rust cdylib (windows-rs) │                        │  + 独自 NSPanel 候補ウィンドウ  │
│  TSF・表示属性・候補UI     │                        │        │ C ABI（cbindgen）      │
│  InputScope 判定           │                        │ libkotoscope_ffi.a（staticlib）│
└──────────┬───────────────┘                        │  core + engine + protocol     │
           │ 名前付きパイプ（ユーザー専用・AC/低IL許可）  └──────────────┬───────────────┘
┌──────────▼───────────────┐                                       │ Unix ソケット
│ kotoscope-server.exe      │◀── 文脈通知（パイプ）──┐             ┌──▼──────────────────┐
│  core + engine + context  │                       │             │ kotoscope-agent      │
└──────────────────────────┘                       │             │  context 集約         │
                                                    │             └──▲──────────────────┘
        Claude Code hooks / Codex hooks・notify / VS Code UI 拡張 / シェルの cd フック
```

### 5.2 プロセス分離

- **Windows: TIP（薄い）＋変換サーバ（別プロセス）**
  - 理由: TIP は全アプリのプロセスに読み込まれ、AppContainer の制約を受ける（1.1）。辞書・モデルをプロセスごとに持つとメモリが膨らみ、モデル更新やネットワークもできない（1.5）。32bit と 64bit／ARM64X の DLL が同じエンジン状態を共有できる。TIP 内のクラッシュがアプリを巻き込む範囲を減らせる。
  - 先例: mozc（mozc_server）、azooKey-Windows（azookey-server.exe）、CorvusSKK（imcrvmgr）、Weasel（WeaselServer）。
  - IPC: 名前付きパイプ。ユーザー専用の名前、`PIPE_REJECT_REMOTE_CLIENTS`、SDDL に AppContainer（AC）と低整合性ラベルを許可（azooKey-Windows・CorvusSKK・mozc の方式）。mozc の設計文書どおり、全キーで IPC が走るので 1 往復を小さく保つ。
  - 候補ウィンドウは最初は TIP 内で描く（SampleIME 方式）。UILess（`BeginUIElement` が `pbShow=FALSE`）に対応する。mozc のような別プロセスのレンダラは後回し。
- **macOS: IMK プロセス内に Rust を静的リンク**
  - 理由: IMK の IME はもともとアプリとは別プロセス（IMKServer は NSConnection を登録）なので、Windows のようにアプリへ読み込まれる問題が無い。azooKey-Desktop も XPC の変換サーバを撤去し、同一プロセスに戻している（2.6）。
  - 重いニューラルモデルを使う場合だけ、karukan と同じく Rust の子プロセス（stdio JSON-RPC、落ちたら再起動）に逃がせるよう、境界を protocol 型で切っておく。
- **文脈集約（kotoscope-agent）**: Windows では kotoscope-server.exe に同居させ、macOS では常駐エージェント（LaunchAgent）にする。Claude Code の hooks（`SessionStart` / `CwdChanged` の `cwd`）、Codex の hooks / notify、VS Code 拡張（`extensionKind: ["ui"]`、`window.state.focused`＋`workspaceFolders`）、シェルの cd フック（zsh `chpwd`、PowerShell `LocationChangedAction`）から cwd を受ける。

### 5.3 FFI 境界

- **境界は「メッセージ 1 本」にする**: `ks_handle(req_ptr, req_len, out_ptr, out_len) -> status` のように、protocol 型をシリアライズしたバイト列を渡す C ABI 関数を少数だけ公開する（ほかに `ks_init` / `ks_free_buffer` / `ks_shutdown`）。
  - Windows の TIP→パイプ→サーバと、macOS の Swift→C ABI→コアが**同じ Request/Response 型**になり、プラットフォーム差は「運び方」だけになる。
  - 生成ツールは cbindgen（関数が少ないので十分）。型を細かく公開したくなったら UniFFI に移る。
  - macOS では staticlib だけを作り、dylib を同梱しない（inputx の教訓、2.5）。`aarch64-apple-darwin`＋`x86_64-apple-darwin` を `lipo` で universal に。
- **Windows の TIP は Rust の cdylib**（`windows` クレート、`Win32_UI_TextServices`）。COM の実装は `#[implement]` マクロで書き、TSF の型は TIP の外に出さない。ビルドは x86 / x64 / ARM64 と、ARM64X forwarder（MSVC の `link /machine:arm64x`、mozc・Weasel 方式。Rust だけで作る手順は未確認）。
- **プライバシー判定は FFI の手前で行う**: パスワード欄（Windows: `IS_PASSWORD` / `IS_NUMERIC_PASSWORD` / PIN 系、`KEYBOARD_DISABLED` / `EMPTYCONTEXT`。macOS: secure input の PID がクライアントと一致）のときは、キーをエンジンに送らず直接入力にする。`IS_PRIVATE` のときは変換はするが、学習・ログ・文脈送信を止める。毎回のリクエストにアプリ識別子（Windows `GetModuleFileNameW(NULL)`、macOS `client.bundleIdentifier()`）とプライバシーフラグを付ける。

### 5.4 配布

| | Windows | macOS |
|---|---|---|
| 置き場所 | Program Files（64bit）と Program Files (x86)（32bit）。`%WINDIR%\IME` は不可 | `/Library/Input Methods` か `~/Library/Input Methods` |
| 登録 | `regsvr32`（DllRegisterServer 内で `RegisterProfile` と `RegisterCategory`）＋`InstallLayoutOrTip` | `TISRegisterInputSource` → `TISEnableInputSource` → `TISSelectInputSource`、プロセスの再起動 |
| 権限 | DLL・辞書に ALL APPLICATION PACKAGES（S-1-15-2-1）の RX | sandbox を使うなら `mach-register.global-name` 例外 |
| 署名 | 配布時は署名する（Windows 8 文書では必須、TSF 文書では should） | Developer ID＋Hardened Runtime＋公証。Mac App Store では配布不可 |
| インストーラ | WiX（MSI）か Inno Setup | pkg（postinstall で登録） |

## 6. CI で検証できる範囲／実機が必要な範囲

| 項目 | CI（GitHub Actions） | 実機が必要 | 根拠・備考 |
|---|---|---|---|
| Rust コア（変換・状態機械・protocol）の単体テスト | ○ ubuntu / windows / macos 全て | | プラットフォーム非依存 |
| 変換品質のベンチマーク（固定コーパス） | ○ | | karukan は AJIMEE-Bench を CLI で回す |
| Windows TIP DLL のビルド x64 / x86 | ○ `windows-latest`（MSVC、Windows SDK 10.1.26100、Rust 同梱） | | 1.8 |
| Windows ARM64 / ARM64X のビルド | ○ `windows-11-arm`、または x64 からクロス（VC.Tools.ARM64 / ARM64EC 同梱） | | 1.8。ARM64X の Rust 単体での作り方は未確認 |
| `regsvr32` による登録・解除の試行 | △ 試行はできる（管理者権限、UAC 無効のランナー） | | 対話セッションの有無は未確認 |
| 変換サーバとパイプ IPC の結合テスト（TIP 抜き） | ○ | | プロセス間テストとして書ける |
| TIP の実入力（メモ帳・Word・ブラウザ・ターミナル） | × | ○ Windows 11 x64 と ARM64 の実機 | ランナーで TIP を有効にして入力した一次情報なし |
| ストアアプリ・Edge（LPAC）・UAC 画面・UILess アプリ（ゲーム） | × | ○ | LPAC の要件は未確認なので実機で確認必須 |
| パスワード欄で `KEYBOARD_DISABLED` が立つか | × | ○ | 1.6。未確認事項 |
| ARM 版 Windows の x64 アプリ（エミュレーション）での読み込み | × | ○ ARM64 実機 | 1.4 |
| 未署名 TIP の挙動・SmartScreen | × | ○ | 1.5。未確認事項 |
| macOS IME の Xcode ビルド（署名なし） | ○ `macos-latest`（macOS 26 arm64）、`CODE_SIGNING_ALLOWED=NO` | | 2.9 |
| Rust staticlib の universal 化（lipo） | ○ | | 2.5 |
| Swift 側の単体テスト（`xcodebuild test`） | ○ | | macSKK の CI と同じ |
| 署名・公証 | △ 証明書を Secrets に置けば可能（azooKey・Squirrel は notarytool を使用） | | 2.4 |
| 入力ソースの登録・有効化・実入力 | × | ○ Apple Silicon の実機 | 調べた OSS のどれも CI で E2E をしていない |
| Secure Input（パスワード欄）の判定 | × | ○ | 2.7 |
| client の bundleIdentifier と frontmostApplication のずれ | × | ○ | 2.8 |
| 文脈通知（hooks・VS Code 拡張・シェルフック）→ agent の受信 | ○ 受信側と送信スクリプトの単体テスト | ○ 実際の Claude Code / Codex / VS Code での通しの確認 | 3 章 |
| ターミナル内でどのタブが前面か | — | — | 公開 API なし（3.3）。hooks の最終通知で近似する |

## 7. 未確認事項の一覧

- Windows: LPAC（Edge 等）で IME が読み込まれる要件と S-1-15-2-2 の要否。現在の Windows 11 が未署名 TIP を拒否するか。`ThreadingModel=Apartment` の公式明記。secure mode での振る舞いの詳細。Rust だけで ARM64X DLL を作る手順。GitHub ランナーの対話セッションの有無。パスワード欄で `KEYBOARD_DISABLED` が実際に立つか。PIME のライセンス表記の食い違い。UWP の ApplicationFrameHost.exe の扱い。昇格プロセスを `PROCESS_QUERY_LIMITED_INFORMATION` で開けるか。AppContainer 内からツールヘルプ等が使えるか。
- macOS: `setValue:forTag:` のタグの意味。`ComponentInputModeDict` 系キーと `tsInputMethodIsKeyboardLayout` の公式定義。IMKCandidates の不具合の公式記述。パスワード欄で IME がどう扱われるかの公式記述。macOS 14 の sandbox 強化の公式文書。CI で IME の E2E ができない公式の理由。`proc_pidinfo` の公式リファレンスと権限制約。
- 共通: karukan のモデル重みのライセンス。ターミナルの前面タブを外部から知る手段。

