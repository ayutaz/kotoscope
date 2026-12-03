# KotoScope fuzz targets

[cargo-fuzz](https://github.com/rust-fuzz/cargo-fuzz)（libFuzzer）用のファジングターゲットです。

このディレクトリは `Cargo.toml` に独自の `[workspace]` を持ち、ルートのワークスペース
（`crates/*`）には含まれません。そのため nightly が無くても、ルートでの `cargo build` /
`cargo test` には影響しません。

## ターゲット

| ターゲット | 対象 | 確かめること |
|---|---|---|
| `normalize_reading` | `kotoscope_core::kana::normalize_reading` | panic しない。成功した結果は正しい読みで、もう一度かけても変わらない |
| `normalize_surface` | `kotoscope_core::kana::normalize_surface` | panic しない。結果に制御文字が無く、冪等 |
| `redact_secrets` | `kotoscope_security::redact_secrets` | panic しない。冪等。結果に `looks_like_secret` が真になる語が残らない |
| `looks_like_secret` | `kotoscope_security::looks_like_secret` | panic しない。前後の空白で結果が変わらない |
| `is_secret_path` | `kotoscope_security::is_secret_path` | panic しない。秘密のパスをディレクトリの下に置いても秘密のまま |

## 実行方法

```sh
rustup toolchain install nightly   # 未導入の場合
cargo install cargo-fuzz           # 未導入の場合

cd fuzz
cargo +nightly fuzz list
cargo +nightly fuzz run redact_secrets
cargo +nightly fuzz run normalize_reading -- -max_total_time=60   # 60 秒で止める
```

見つかった入力は `fuzz/artifacts/<target>/` に保存されます。再現するには次のようにします。

```sh
cargo +nightly fuzz run redact_secrets artifacts/redact_secrets/crash-<hash>
```

`corpus/`、`artifacts/`、`target/` は `.gitignore` に入れてあります。
