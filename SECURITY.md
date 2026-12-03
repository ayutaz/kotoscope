# セキュリティポリシー / Security Policy

KotoScope は、入力内容やプロジェクトの文書という機密性の高い情報を扱う日本語入力システムです。脆弱性の報告を歓迎します。

KotoScope is a Japanese IME that handles sensitive data (what you type, and the documents of your projects). We welcome vulnerability reports.

## 報告の方法 / How to report

**脆弱性を公開の Issue、Pull Request、Discussions に書かないでください。**

推奨：GitHub Security Advisories の非公開報告（private vulnerability reporting）を使ってください。

1. リポジトリの **Security** タブを開く。
2. **Report a vulnerability** を押す。
3. 次の内容を書く。
   - 影響を受けるコンポーネント（crate 名、CLI のサブコマンド、ファイル形式など）とコミット（`git rev-parse HEAD`）
   - 再現手順（できれば最小の再現用リポジトリや文書）
   - 想定される影響（情報漏えい、任意コード実行、DoS など）
   - 回避策があれば、その内容

<!-- TODO(統合担当): GitHub の remote が未設定のため、private vulnerability reporting が有効かどうかは未確認。リポジトリ公開時に Settings → Code security で有効化し、この注記を消す。有効化できない場合の代替連絡先（専用メールなど）も決めてここに書く。 -->

> 注意：2026-12-03 時点で、公開リポジトリの設定（private vulnerability reporting の有効化）は未確認です。Security タブに **Report a vulnerability** が表示されない場合は、公開の Issue に「非公開で報告したい脆弱性がある」とだけ書き、詳細は書かないでください。メンテナーが非公開の連絡手段を案内します。

報告に、実際の秘密情報（API キー、パスワード、他人の入力内容など）を含めないでください。再現にはダミーの値を使ってください。

## 対応の流れと目安 / Response process

KotoScope は個人と AI エージェントを中心に開発しています。以下の日数は**目標**であり、保証ではありません。

| 段階 | 目標 |
|---|---|
| 受領の連絡 | 報告から 7 日以内 |
| 初期評価（再現の確認、深刻度の判断） | 報告から 14 日以内 |
| 修正 | 深刻度に応じて決める。重大なものを優先する |
| 公開（GitHub Security Advisory） | 修正の提供後。報告者と時期を調整する |

- 修正には、脆弱性を再現する回帰テストを付けます（[CONTRIBUTING.md](CONTRIBUTING.md) の TDD 手順に従います）。
- 報告者が望む場合は、Advisory に謝辞として名前を載せます。
- 現時点で、報奨金（bug bounty）制度はありません。

## 対象範囲 / Scope

対象：

- `kotoscope` CLI（`crates/kotoscope-cli`）
- コアの crate（`crates/kotoscope-*`。特に `kotoscope-security` と `kotoscope-indexer`）
  - 例：登録したルートの外にあるファイルが読まれる、symlink を辿ってしまう、秘密ファイル（`.env`、秘密鍵など）が読まれる、秘密情報が辞書に入る、走査の上限（サイズ・件数・深さ）を回避できる、悪意ある DOCX/PDF/Git リポジトリによるクラッシュや資源の枯渇（zip bomb など）
- 辞書の生成・保存・学習（`kotoscope-dictionary` など）
  - 例：機密入力欄での学習、プロジェクト間で辞書や学習履歴が混ざる
- エクスポート（`kotoscope-export`）
  - 例：出力ファイルを読み込んだ既存 IME 側で問題を起こす内容が生成される
- 研究・評価用の Python ツール（`python/`）
- 将来のネイティブ IME（Windows TSF、macOS InputMethodKit）、FFI、拡張機能、設定 GUI。これらは 2026-12-03 時点では未実装（Planned）です。
- 「通常の入力でネットワーク通信をしない」「テレメトリーは既定でオフ」「入力ログを既定で保存しない」という方針に反する挙動

対象外：

- 依存しているライブラリそのものの脆弱性。上流のプロジェクトへ報告してください（KotoScope 側での回避が必要な場合は、対象として扱います）。
- 既存の IME（Mozc、Google 日本語入力、Microsoft IME、ATOK、macOS 標準の入力など）そのものの脆弱性。各提供元へ報告してください。
- 攻撃者がすでに利用者のアカウントや OS を完全に制御している前提の攻撃。
- 利用者が明示的に有効にした、安全でない設定（例：symlink を辿る設定）に起因するもののうち、文書に記載された挙動の範囲内のもの。

脅威の詳細と、対策・残存リスクは [docs/architecture/threat-model.md](docs/architecture/threat-model.md) を参照してください。

## サポート対象のバージョン / Supported versions

2026-12-03 時点で、リリースは一度も行っていません。セキュリティ修正の対象は `main` ブランチのみです。

| バージョン | サポート |
|---|---|
| `main` | 対象 |
| リリース版 | まだありません |

最初のリリース後に、この表を更新します。
