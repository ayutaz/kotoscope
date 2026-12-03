# KotoScope for macOS（InputMethodKit）

KotoScope の macOS 版の日本語入力システム（IME）。かな漢字変換は
[AzooKeyKanaKanjiConverter](https://github.com/azooKey/AzooKeyKanaKanjiConverter)（以下 AzooKey）で行い、
KotoScope の文脈辞書（Rust エンジン）の候補を統合する（ADR-0007）。

## 状態（2026-12-03 時点）

| 項目 | 状態 |
|---|---|
| ロジック（`KotoScopeIMECore`：protocol の JSON、候補統合、文脈判定、キー変換、変換の状態機械） | Tested（`swift test`、ローカル） |
| AzooKey アダプタ（`KotoScopeAzooKey`） | Tested（固定コミットの実辞書で結合テスト） |
| IMK アプリ本体（`KotoScopeIME`）と `.app` の組み立て | Implemented。ビルドと `--self-test`（同梱辞書での変換）まで確認。**実機での入力は未確認** |
| KotoScope 候補（Rust エンジン、`crates/kotoscope-ffi`） | Tested（`build-ffi.sh` で作った staticlib をリンクして `swift test`。ローカルと CI の macos-ime ジョブで実行）。**実機での入力は未確認** |
| 署名・公証・配布パッケージ | 未着手（Developer ID が必要） |

### KotoScope 候補なしで動く構成（既定）

`KOTOSCOPE_FFI_LIB` を指定せずにビルドすると、Rust エンジンをリンクせず `FFICandidateProvider` も
コンパイルしない。この場合、**AzooKey の候補だけで動く普通の日本語 IME** になる
（入力メニューに「KotoScope 辞書: なし（Rust エンジンを含まないビルド）」と表示）。

## 構成

```
platforms/macos/
  Package.swift                 SwiftPM（AzooKey をコミット固定）
  Sources/
    CKotoScope/                 Rust エンジンの C ABI ヘッダ（kotoscope.h）と module map
    KotoScopeIMECore/           IMK に依存しないロジック（テスト対象）
    KotoScopeAzooKey/           AzooKey を KanaKanjiEngine として包む
    KotoScopeIME/               IMK アプリ本体（InputController、候補パネル、secure input の検出）
  Tests/                        swift-testing
  Resources/Info.plist          .app の Info.plist の雛形
  scripts/build-app.sh          .app の組み立て（swift build または xcodebuild）
  scripts/make-icons.swift      入力メニューのアイコン（テンプレート PDF）を生成
  THIRD_PARTY_NOTICES.md        同梱する第三者ソフトウェア・データのライセンス
```

- bundle ID: `dev.kotoscope.inputmethod.KotoScope`。入力モードは「日本語」（`….Japanese`）と「英字」（`….Roman`）。
- 候補ウィンドウは IMKCandidates ではなく、枠なし・非アクティブ化の `NSPanel`（調査文書 §2.1 の推奨）。
- データ: `KOTOSCOPE_HOME`、未設定なら `~/Library/Application Support/dev.KotoScope.KotoScope`
  （Rust CLI と同じ）。AzooKey の学習データはその下の `macos-ime/azookey-memory`。
  `kotoscope purge` の対象ディレクトリにまとめるため。

## 必要なもの

- macOS 13 以降（開発機で確認したのは macOS 26.2 / Apple Silicon）
- Swift 6.1 以上（確認は Swift 6.2 / Xcode 26.0.1）

## ビルドとテスト

```sh
cd platforms/macos
swift build                 # ライブラリと実行ファイル
swift test                  # ユニットテスト + AzooKey の結合テスト
./scripts/build-app.sh      # build/KotoScope.app を組み立て、--self-test を実行
```

- 初回は SwiftPM が AzooKey と既定辞書（サブモジュール、約 42MB）を取得する。
  AzooKey の Package.swift の都合で、Zenzai 用のバイナリ（`ZenzBackend.xcframework.zip`）も取得されるが、
  Zenzai は無効なのでリンクも同梱もしない。
- `BUILDER=xcodebuild ./scripts/build-app.sh` で、実行ファイルを `xcodebuild`（署名なし、
  `CODE_SIGNING_ALLOWED=NO`）で作ってから組み立てる。`xcodebuild test -scheme KotoScopeIME-Package
  -destination 'platform=macOS'` でテストも流せる。
- `ARCHS="arm64 x86_64"` で universal バイナリ（SwiftPM のみ）。
- `build-app.sh` は最後に `KotoScope.app/Contents/MacOS/KotoScopeIME --self-test` を実行する。
  IMKServer を起動せず、入力ソースの設定にも触れずに、同梱辞書を読み込んで「kanji」を変換し、
  候補に「漢字」が入ることを確かめる（学習データは一時ディレクトリに書き、終了時に消す）。

### Rust エンジン（KotoScope 候補）をリンクする

```sh
./platforms/macos/scripts/build-ffi.sh      # universal の libkotoscope_ffi.a を作り、パスを表示する
KOTOSCOPE_FFI_LIB=$PWD/platforms/macos/build/ffi/libkotoscope_ffi.a \
  ./platforms/macos/scripts/build-app.sh
```

- `KOTOSCOPE_FFI_LIB` は `libkotoscope_ffi.a`（staticlib）の絶対パス。dylib は同梱しない
  （開発機のパスを参照して入力ソース一覧から消える事故の回避。調査文書 §2.5）。
- Rust の staticlib が追加のシステムライブラリを要する場合は、`cargo rustc -- --print native-static-libs`
  の結果を `KOTOSCOPE_FFI_EXTRA_LDFLAGS` に空白区切りで渡す（CoreFoundation、Security、iconv は既定で渡す）。
- `KOTOSCOPE_FFI_LIB` を指定して `swift test` すると、C ABI を実際に呼ぶテスト
  （`FFICandidateProviderTests`：hello → set_context → lookup → commit、壊れた JSON への error 応答）も実行される。

## インストール（手動。開発ビルド）

> このリポジトリの作業では、インストールと入力ソースの登録は行っていない。以下は手順のみ。

1. `./scripts/build-app.sh` で `build/KotoScope.app` を作る（ad-hoc 署名。**このビルドを作った Mac でのみ動く**）。
2. `.app` を自分用の入力メソッドのフォルダにコピーする。
   ```sh
   mkdir -p ~/Library/Input\ Methods
   ditto build/KotoScope.app ~/Library/Input\ Methods/KotoScope.app
   ```
3. ログアウトして、ログインし直す（初回は必須。2 回目以降の更新は `killall KotoScopeIME` で再読み込み。
   アイコンやモード定義が古いままなら `killall TextInputMenuAgent`）。
4. 「システム設定」→「キーボード」→「入力ソース」→「編集…」→「＋」→「日本語」から
   「KotoScope」を追加する（日本語・英字の 2 モード）。

### 設定

入力メニュー（メニューバーの入力ソースのアイコン）から「ライブ変換」を切り替えられる。
ほかの設定は `defaults` で変える（反映には `killall KotoScopeIME`）。

```sh
defaults write dev.kotoscope.inputmethod.KotoScope liveConversion -bool NO   # ライブ変換（既定 YES）
defaults write dev.kotoscope.inputmethod.KotoScope fullWidthSpace -bool YES  # 日本語モードの空白を全角に（既定 NO）
```

## アンインストール

1. 「システム設定」→「キーボード」→「入力ソース」で KotoScope を削除する。
2. `killall KotoScopeIME; rm -rf ~/Library/Input\ Methods/KotoScope.app`
3. ログアウトして、ログインし直す。
4. 学習データも消す場合: `rm -rf ~/Library/Application\ Support/dev.KotoScope.KotoScope/macos-ime`
   （KotoScope 全体のデータを消すなら `kotoscope purge`）。

## 署名と公証

- Mac App Store では IME を配布できない。配布は **Developer ID 署名 + Hardened Runtime + 公証 + pkg**（調査文書 §2.4）。
- Developer ID が無い場合は ad-hoc 署名（既定の `SIGN_IDENTITY=-`）の**開発ビルド**で、ビルドした Mac でのみ使う。
- Developer ID がある場合:
  ```sh
  SIGN_IDENTITY="Developer ID Application: <Name> (<TeamID>)" ./scripts/build-app.sh
  ditto -c -k --keepParent build/KotoScope.app build/KotoScope.zip
  xcrun notarytool submit build/KotoScope.zip --keychain-profile <profile> --wait
  xcrun stapler staple build/KotoScope.app
  ```
  （`build-app.sh` は `--options runtime --timestamp` で署名する。pkg 化と公証は未自動化。）
- App Sandbox は現在**無効**。有効にする場合は `com.apple.security.temporary-exception.mach-register.global-name`
  に `dev.kotoscope.inputmethod.KotoScope_Connection` が要り、データの置き場所もコンテナ内に変わる（未対応）。

## キー操作

| 状態 | キー | 動作 |
|---|---|---|
| 入力なし | 英数 / かな | 英字モード / 日本語モード |
| 入力なし | 空白 | 半角空白（`fullWidthSpace` で全角。Shift+空白は常に半角） |
| 入力中 | ローマ字 | かなに変換して未確定文字列に追加（AzooKey の roman2kana） |
| 入力中 | Enter | 表示中の文字列を確定（ライブ変換中は変換結果、そうでなければかな） |
| 入力中 | 空白 / ↓ | 変換して候補ウィンドウを表示 |
| 入力中 | Shift+← / Shift+→ | 変換範囲（先頭の文節）を縮める / 伸ばして変換 |
| 入力中 | ← / → | カーソル移動 |
| 入力中 | F6 / F7 / F8 / F9 / F10 | ひらがな / カタカナ / 半角カタカナ / 全角英数 / 半角英数で全体を確定 |
| 入力中 | Esc | 取り消し |
| 入力中 | 英数 | 確定して英字モード |
| 変換中 | 空白 / ↓、Shift+空白 / ↑ | 次 / 前の候補（端で折り返し） |
| 変換中 | PageDown / PageUp | 次 / 前のページ |
| 変換中 | 1〜9 | ページ内の番号の候補で文節を確定 |
| 変換中 | Enter / → | 選択中の候補で先頭の文節を確定し、残りを続けて変換 |
| 変換中 | Shift+← / Shift+→ | 文節を縮める / 伸ばす |
| 変換中 | Esc | 変換をやめて入力中に戻る |
| 変換中 | BackSpace | 入力中に戻って 1 文字削除 |
| 変換中 | 文字キー | 全体を確定して、新しい入力を始める |
| 共通 | ⌘ との組み合わせ | アプリにそのまま渡す |

文節の扱いは azooKey-Desktop と同じく「先頭の文節を確定して残りを再変換する」方式で、
後ろの文節へ戻って選び直すことはできない。

## 候補統合の規則（`CandidateMerger`）

AzooKey の候補（エンジン候補）と KotoScope の候補を次の規則で 1 つの一覧にする。

1. **読みの照合**: KotoScope 候補は、読み（ひらがなに正規化）が変換対象の読みの**先頭部分**と一致するものだけを使う。
   変換時は、変換対象の読み全体と、その先頭部分（長い順、2 文字以上、最大 8 回）を完全一致で問い合わせる。
   ライブ変換中は読み全体だけを問い合わせ、末尾がローマ字のまま（例「らg」）なら問い合わせない。
2. **重複除去**: 表記と読みの長さが同じ候補は 1 行にまとめ、KotoScope の層を注記として表示する。
   KotoScope 候補どうしの重複は、強い層（下記 3）を残す。
3. **層の強さ**: ユーザー層（`user`）> 文脈の層（`project:*`、`document:*`、`app:*`、`team:*`、`temporary`）>
   補助の層（`global`、`role:*`、不明）。同じ強さなら読みの一致が長いもの、次に Rust が返した順。
4. **AzooKey の第 1 候補は原則として 1 位のまま**。例外は次の 2 つだけ:
   - ユーザー層の候補で、読みの一致が AzooKey の第 1 候補以上の長さのもの
     （利用者がこの読みで以前に選んだ語。学習は AzooKey と KotoScope の両方に同じ確定を送る）。
   - AzooKey の第 1 候補が**無変換**（読みのひらがな・カタカナそのもの）で、
     文脈の層の候補の読みの一致がそれ以上の長さのとき（例: 「らぐ」→「RAG」）。
5. 上の例外に当たらないユーザー層・文脈の層の候補は、**2 位から**順に入れる（合計 3 件まで）。
6. 補助の層の候補と、5 の上限を超えた分は、AzooKey の上位 5 件の後ろに入れる。
   AzooKey 候補と重複する場合は AzooKey 側の位置のまま、注記だけ付ける。

KotoScope 候補を確定したときは、AzooKey 側では読みを消費するだけで学習しない。
AzooKey 候補・KotoScope 候補のどちらを確定しても、学習が許される文脈なら KotoScope に `commit` を送る。

## 入力先の判定（`InputContextGuard`）

| 状況 | 判定 | 変換 | 学習・文脈の取得 |
|---|---|---|---|
| 通常のアプリ | `normal` | する | する |
| secure input が有効で、有効にしたプロセスの bundle ID がクライアントと一致（パスワード欄） | `sensitive` | **しない（キーを素通し）** | しない |
| ログイン画面・認証ダイアログなどパスワード入力専用アプリ | `sensitive` | しない（素通し） | しない |
| secure input は有効だが、有効にしたプロセスを特定できない | `unknown` | する | しない |
| クライアントの bundle ID が取れない | `unknown` | する | しない |
| secure input を別アプリが握ったまま（解除し忘れ） | `normal` | する | する（fcitx5-macos と同じ扱い。ログに記録） |

- secure input の検出: `IsSecureEventInputEnabled()` と、IORegistry の
  `IOConsoleUsers[*].kCGSSessionSecureInputPID` → `NSRunningApplication.bundleIdentifier`（調査文書 §2.7）。
  IORegistry の読み取りは、入力の開始時・クライアントが変わったとき・secure input の状態が変わったときだけ行う。
- 入力先アプリは IMK クライアントの `bundleIdentifier()` を正とし、`SetContext` で Rust エンジンに渡す。
- ターミナルの「セキュアキーボード入力」を有効にしていると、そのターミナルでは日本語入力されない（素通し）。

## 実機確認のチェックリスト（未実施）

`~/Library/Input Methods` へのインストール後に確認する。結果は `docs/development/progress.md` に
OS・アプリ・手順とともに記録する（Real-device Verified）。

- [ ] 入力ソースに「KotoScope」が表示され、日本語・英字モードのアイコンが出る
- [ ] 英数 / かなキーでモードが切り替わり、メニューバーの表示も追従する
- [ ] テキストエディット: ローマ字入力 → ライブ変換表示 → 空白で候補ウィンドウ → 選択・確定
- [ ] テキストエディット: Shift+←/→ で文節を伸縮、Enter / → で文節ごとに確定
- [ ] テキストエディット: F6〜F10、Esc、BackSpace、数字キーでの候補選択、マウスで候補をクリック
- [ ] 候補ウィンドウが入力位置の下（画面下端では上）に出る。複数ディスプレイでも位置が合う
- [ ] Safari のテキスト欄・アドレスバー、Google Chrome（Chromium 系で固まらないこと）
- [ ] VS Code（エディタと統合ターミナル）
- [ ] Terminal.app / iTerm2（未確定文字列の表示、確定）
- [ ] メモ.app で長文を入力しても確定した文字が消えない（azooKey-Desktop #425 の再発確認）
- [ ] 入力中に別のアプリへ切り替えると、未確定文字列が確定される
- [ ] **パスワード欄**（Safari のログインフォーム、システム設定の認証、`sudo` 実行中の Terminal）:
      入力が素通しになり、`~/Library/Application Support/dev.KotoScope.KotoScope/macos-ime/azookey-memory`
      が更新されない（学習されない）こと。Console.app で `dev.kotoscope.inputmethod.KotoScope` の
      「input context: secureInputByClient」ログを確認
- [ ] secure input を握ったままのアプリがある状態で、別アプリでは通常どおり入力・学習できる
- [ ] KotoScope 候補（`KOTOSCOPE_FFI_LIB` 付きビルド）: プロジェクト語が 2 位以内に出る、
      注記（「PJ:<id>」等）が表示される、確定で KotoScope に学習が送られる
- [ ] Intel Mac（`ARCHS="arm64 x86_64"`）と macOS 13〜15（同梱した `libswiftCompatibilitySpan.dylib` で起動するか）

## 既知の制限

- 予測変換・ユーザー辞書の編集 UI・Zenzai・AZIK・かな入力（JIS かな配列）は未対応。
- 文節は「先頭から順に確定」のみ（後ろの文節に戻れない）。
- 変換範囲指定時、AzooKey は範囲内のより短い候補（例「かんじ」の範囲で「感」「か」）も後ろに返す。そのまま表示する（azooKey と同じ）。
- KotoScope 候補は、変換対象の先頭部分に一致するものだけ。文の途中にある語は、その語が先頭の文節になったとき
  （先頭の文節を確定した後や、Shift+←/→ で範囲を合わせたとき）に候補に出る。
  AzooKey の変換結果そのものに KotoScope の語を混ぜるには、Rust 側に一括取得の要求が要る（下記）。

## Rust FFI 側の仕様（`crates/kotoscope-ffi`）

以下は Swift 側から出した要求で、`crates/kotoscope-ffi` はこれに沿って実装されている（「将来の要望」を除く）。

- `Sources/CKotoScope/include/kotoscope.h` の 5 関数をそのまま公開する staticlib
  （`crate-type = ["staticlib"]`）。`aarch64-apple-darwin` と `x86_64-apple-darwin` を `lipo` で universal に。
  `MACOSX_DEPLOYMENT_TARGET=13.0` でビルドする（IME の最小 OS に合わせる）。
- `ks_engine_call` はパニックを越境させない（`catch_unwind` → `{"type":"error","code":"internal",...}`）。
  壊れた JSON や未知の `type` にも NULL ではなく `error` 応答を返す。NULL は引数が NULL・不正な UTF-8 のときだけ。
- 最初の `hello` に `protocol_version: 1` で応答する。`set_context` / `commit` は `ok`、`lookup` は `candidates`。
- `CandidateDto.source` は `Layer` の表示形式（`project:<id>`、`user`、`global`、`role:<role>` など）。
  macOS 側はこの文字列で層を判定する。
- `commit` は Rust 側でも `sensitivity` を見て、`normal` 以外では学習しない（macOS 側も送らないが二重の防御）。
- Swift はメインスレッドからだけ呼ぶ。`KsEngine` は内部で排他しなくてよいが、`Send` であること。
- 1 回の変換で最大 8 回（読み全体とその先頭部分）、ライブ変換中は 1 キーごとに 1 回 `lookup` を呼ぶ。
  1 回 1ms 未満を目標にしたい。
- 将来の要望: 先頭一致の一括問い合わせ（`mode: "common_prefix"`。1 回で上記の複数回を置き換える）と、
  文脈の語彙の一括取得（AzooKey の `importDynamicUserDictionary` に渡し、文の途中の語も変換結果に混ぜるため）。
