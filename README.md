# KotoScope

**Your context. Your words.**

A local-first, context-aware Japanese IME for engineers, marketers, and business professionals on Windows and macOS.

[日本語版 README はこちら](README.ja.md)

> **Status: early development (pre-alpha).** Nothing has been released. Most features below are **Planned** or **In Progress**. See [docs/development/progress.md](docs/development/progress.md) for the current state of each feature.

## What it is for

General-purpose Japanese IMEs do not know the words *your* work uses: project names, library and API names, internal product names, acronyms, and the way your team reads them. KotoScope aims to:

1. Extract domain terms and their readings from Git repositories and local documents that **you explicitly register**.
2. Build dictionaries per project, role (engineer / marketing / bizdev), and application.
3. Rank conversion candidates using the active context (which project, which app).

The goal is to show, with a **reproducible benchmark** (KotoScope-Bench), that this lets you type domain terms more accurately and with fewer keystrokes than existing IMEs. Benchmark results will be published **after they are measured**; there are none yet.

## Approach

- **Export first.** Before KotoScope has its own IME, it exports generated dictionaries to existing IMEs (Mozc / Google Japanese Input, Microsoft IME, macOS user dictionary, ATOK, plus CSV/JSON/JSONL). (Planned)
- **Native IME later.** A Windows (TSF) and macOS (InputMethodKit) IME is planned. The kana-kanji conversion engine will reuse an existing open-source project; **the choice is still under investigation.** (Planned)

## Feature status (summary)

| Area | Status |
|---|---|
| Core types, structured errors, kana normalization (`kotoscope-core`) | Tested (local) |
| Secret-file / secret-token detection, scan limits (`kotoscope-security`, basic parts) | Tested (local) |
| Indexer, term extraction, reading generation, dictionary store, ranking, profiles, export, benchmark, CLI | In Progress (skeletons) |
| Native IME (Windows TSF / macOS InputMethodKit), FFI, settings GUI, VS Code / shell integrations | Planned |
| Voice input, AI writing actions | Planned (later phases) |

No feature is CI Verified yet (CI is not set up) and nothing is Real-device Verified. Details: [progress.md](docs/development/progress.md).

## Install

Only building from source is supported. Requires the Rust toolchain pinned in `rust-toolchain.toml`.

```sh
git clone <repository-url> kotoscope
cd kotoscope
cargo install --path crates/kotoscope-cli
```

There are no prebuilt binaries or packages.

## CLI usage

> At present the `kotoscope` binary only prints its version. The commands below are the **planned** interface and are not implemented yet.

```sh
kotoscope init                                   # create local config and data directories
kotoscope scan ~/src/my-project                  # register and scan a repository (local only)
kotoscope scan ~/src/my-project --dry-run        # show what would be read, without reading it
kotoscope dictionary list
kotoscope dictionary search "けーぶいえす"
kotoscope dictionary export --format mozc -o my-project.txt
kotoscope dictionary import corrections.jsonl
kotoscope context list
kotoscope context activate my-project
kotoscope context status --json
kotoscope benchmark run
kotoscope doctor
```

Planned common options: `--json` (machine-readable output and structured errors), `--dry-run`, `--verbose`. Errors map to stable exit codes (for example `2` invalid input, `3` not found, `4` denied by security policy).

## Privacy

These are design principles. Only parts of them are implemented and tested today (secret-file and secret-token detection, scan limits); the rest is Planned. See [progress.md](docs/development/progress.md).

- **No network on the typing path.** Normal conversion never sends anything over the network and never calls external LLM APIs.
- **Telemetry is off by default.**
- **Input logs are not stored by default.**
- **Only sources you register are scanned.** Files outside the registered root are not read; symlinks are not followed by default; `.env` files, private keys, and credentials are skipped; text that looks like a secret is never turned into a dictionary term.
- **Sensitive fields are handled conservatively.** In password and other sensitive fields — and whenever sensitivity cannot be determined — KotoScope does not read context and does not learn.
- Learning is separated per project.

See [docs/architecture/threat-model.md](docs/architecture/threat-model.md) for the threat model and known residual risks.

## Documentation

- [Architecture overview](docs/architecture/overview.md)
- [Threat model](docs/architecture/threat-model.md)
- [Roadmap](docs/development/roadmap.md) / [Progress](docs/development/progress.md) / [Known issues](docs/development/known-issues.md)
- [Architecture Decision Records](docs/adr/README.md)
- [Contributing](CONTRIBUTING.md) / [Security policy](SECURITY.md) / [Code of Conduct](CODE_OF_CONDUCT.md)
- For AI coding agents: [AGENTS.md](AGENTS.md)

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option. The license choice is recorded in [ADR 0006](docs/adr/0006-license-mit-or-apache.md) (status: Proposed, pending review of third-party dependency, dictionary, and model licenses).

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in this project by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
