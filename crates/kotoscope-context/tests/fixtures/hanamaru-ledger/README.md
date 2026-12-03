# Hanamaru Ledger

Hanamaru Ledger は、**受注管理** と与信枠の判定を行う社内向けの台帳サービスです。
決済は HanamiPay と連携し、データは PostgreSQL に保存します。本番環境は Kubernetes 上で動きます。

## 特徴

- 需要予測モデルを ONNX に変換し、CoreML でも動かせます。
- 問い合わせ対応では llama.cpp を使った RAG と Zero-Shot 分類を試しています。
- 読み上げには piper-plus を使います。
- CI は GitHub Actions、レビューには Claude Code を使っています。

## 開発

```bash
cargo test
npm run build
uv run pytest -q
```

詳しくは https://example.com/hanamaru/wiki を参照してください。問い合わせは ledger-team@example.com まで。
