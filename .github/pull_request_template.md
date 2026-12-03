## Summary / 概要

<!-- What does this change and why? Link issues: Closes #123 -->

## Verification status / 検証状態

Check every level this change has actually reached. Do not check a level based on expectation.
実際に到達した段階だけをチェックしてください。見込みではチェックしないでください。

- [ ] **Implemented** — code is written / 実装済み
- [ ] **Tested** — automated tests cover the change and pass locally / 自動テストを追加し、ローカルで通過
- [ ] **CI Verified** — all required CI checks pass on this PR / この PR の CI がすべて成功
- [ ] **Real-device Verified** — checked on a real machine with the IME / editor (state OS, version, app below) / 実機で確認（OS・バージョン・アプリを下に記載）

Real-device details (if checked) / 実機確認の詳細:

## TDD

- [ ] Tests were written first and failed for the right reason before the implementation / 実装前にテストを書き、正しい理由で失敗することを確認した
- [ ] Bug fixes include a regression test / 不具合修正には再発防止のテストがある
- [ ] Not applicable (docs / CI / config only) / 対象外（文書・CI・設定のみ）

## Test results / テスト結果

<!-- Paste the relevant output, e.g. `scripts/check.sh` summary, counts of passed tests. -->

```text

```

## Checklist / チェックリスト

- [ ] `scripts/check.sh` passes locally / ローカルで `scripts/check.sh` が通る
- [ ] No secrets, private code or personal data in code, tests, fixtures or logs / 秘密情報・非公開コード・個人情報を含まない
- [ ] New dependencies have acceptable licenses (`cargo deny check`) / 追加した依存のライセンスに問題がない
- [ ] Docs updated (README, docs/) if behavior changed / 挙動を変えた場合は文書を更新した
- [ ] CHANGELOG.md updated for user-visible changes / 利用者に見える変更は CHANGELOG.md に記載した
