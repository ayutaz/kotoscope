# KotoScope

**Your context. Your words.** — 仕事を理解する、日本語入力システム。

[![CI](https://github.com/ayutaz/kotoscope/actions/workflows/ci.yml/badge.svg)](https://github.com/ayutaz/kotoscope/actions/workflows/ci.yml)

[日本語版 README はこちら](README.ja.md)

KotoScope is a local-first Japanese input system. It extracts your project's vocabulary (product names, library and API names, acronyms, identifiers) from Git repositories and local documents that you register, generates readings for it, and offers it as IME conversion candidates. Normal typing uses no external LLM and no network.

> **Status: early development (v0.1.0, not released).** There are no prebuilt binaries or installers. **Nothing is Real-device Verified yet.** The macOS and Windows IMEs have not yet been used as an actual input source. See [docs/development/progress.md](docs/development/progress.md) for the state of each feature.

## How it works

1. **Scan**: read a registered directory or Git repository, skip secret files, and extract text from code, documents (Markdown, DOCX, PDF, ...) and commit messages (`kotoscope-indexer`, `kotoscope-security`).
2. **Extract terms**: collect identifiers, definitions, manifest names, Japanese terms and so on, and score them by how useful they are as IME candidates (`kotoscope-context`). Generic English words that collide with common Japanese katakana loanwords (for example "footer" / フッター) are left to the base IME instead of being added (`kotoscope-pipeline`).
3. **Generate readings**: produce readings from spellings (built-in lexicon, segmentation, spelling rules, romaji, the CMUdict English pronouncing dictionary, ...; `kotoscope-reading`).
4. **Store and rank**: keep entries in SQLite in project, role (engineer / marketing / bizdev) and user layers (`kotoscope-dictionary`), and rank candidates for the active context — which project, which app (`kotoscope-ranking`, `kotoscope-profiles`).
5. **Two ways to use it**: export to an existing IME's user dictionary (`kotoscope-export`), or use the candidates from KotoScope's own IME (macOS / Windows).

## What works today and what does not

The states (Implemented / Tested / CI Verified / Real-device Verified) are defined in [progress.md](docs/development/progress.md). The table below summarizes the state as of 2026-12-03; the evidence is in each component's README.

| Area | State | Notes |
|---|---|---|
| CLI (`kotoscope`): init, scan, dictionary search/edit/export, context, lookup, learning reset, doctor, purge, benchmark | Tested (local) | [crates/kotoscope-cli](crates/kotoscope-cli) |
| Scanning, term extraction, reading generation, dictionary store, ranking, role dictionaries (Rust crates) | Tested (local) | `crates/*/README.md` |
| Export for existing IMEs (Mozc / Google Japanese Input, Microsoft IME, macOS, ATOK, CSV / JSON / JSONL) | Tested (local) | Importing into each IME has not been checked on a real machine ([crates/kotoscope-export](crates/kotoscope-export/README.md)) |
| macOS IME (InputMethodKit) | Implemented | Kana-kanji conversion by [AzooKeyKanaKanjiConverter](https://github.com/azooKey/AzooKeyKanaKanjiConverter) (pinned commit). KotoScope candidates through the C ABI (`crates/kotoscope-ffi`). The logic is tested with `swift test`. **Not yet checked as a real input source** ([platforms/macos](platforms/macos/README.md)) |
| Windows IME (TSF) | Implemented | **Cannot convert general sentences to kanji.** It converts only KotoScope dictionary words, hiragana / katakana and alphanumerics. The general kana-kanji engine is undecided ([ADR-0007](docs/adr/0007-kana-kanji-engine-selection.md), Proposed). **Never run on Windows hardware yet** ([platforms/windows](platforms/windows/README.md)) |
| Settings app (Tauri v2) | Implemented | A GUI that drives the CLI with `--json`. Not yet operated through the GUI against the real CLI ([apps/desktop](apps/desktop/README.md)) |
| Editor, shell and AI agent CLI integrations (report the working folder with `kotoscope context hint`) | Implemented | [VS Code / Cursor](integrations/vscode/README.md), [shell](integrations/shell/README.md), [AI agent CLIs](integrations/agents/README.md) |
| Signing, notarization, installers | Not started | |
| Voice input, AI writing actions | Planned | |

- **Nothing is Real-device Verified.** There is no record yet of typing into real applications through the IME.
- GitHub Actions workflows exist; whether a feature is CI Verified follows the records in progress.md.

## Benchmark results (KotoScope-Bench v0)

Measured on the reproducible KotoScope-Bench v0 set. The full results, conditions and limitations are in **[docs/benchmarks/results-v0.1.0.md](docs/benchmarks/results-v0.1.0.md)** (in Japanese).

- Measured on 2026-12-03 at KotoScope commit `6f0e0cc`, Apple M4 Max (macOS, aarch64), release build, Rust 1.93.1.
- Only the dev split was used for tuning; the test split was evaluated once, after the settings were frozen. Values below are **test split** unless noted.
- The sentence-level comparison is **the same AzooKeyKanaKanjiConverter (`anco evaluate`, commit `6da8174`, Zenzai off) with and without a KotoScope dictionary**. It is not a comparison with other IME products.

| Evaluation | Result (test) |
|---|---|
| Reading generation (spelling → reading, 1,109 terms) | Top-1 0.925, Top-3 0.947. Top-1 0.915 on terms not in the built-in lexicon (915 terms) |
| Term extraction (code → terms, overall recall) | 0.358 (dev 0.364) |
| Project term input (reading → spelling, KotoScope candidate index only, 909 cases) | Top-1: role dictionary only 0.092 → same-project dictionary 0.284 (Latin-script terms 0.110 → 0.424). Index lookup p95 2.5 µs |
| Sentence conversion (anco, 1,311 cases) | Top-1: no dictionary 0.489 → same-project KotoScope dictionary 0.529 (+0.040, 95% CI [+0.018, +0.064], McNemar p = 0.0008). Top-5: 0.606 → 0.676 |
| General-sentence regression (anco, 181 sentences × 6 dictionaries = 1,086 cases) | Top-1: 0.580 → 0.579 (1 worse, 0 better, p = 1.0) |

The gains are largest in sentences containing Latin-script names and identifiers (ja_en_mixed 0.473 → 0.640, code_mixed 0.020 → 0.180). **Some conditions get worse:**

- **The engineer category gets worse** (Top-1 0.791 → 0.696), because some loanwords still come out in Latin script ("レンダリング" becomes "Rendering"). This is unresolved ([known-issues.md](docs/development/known-issues.md)).
- **Enabling another project's dictionary makes results worse** (Top-1 0.489 → 0.474, −0.015, p = 0.017). The dictionary has to follow the project you are working in.
- The marketing / bizdev sentences are synthetic templates, not real text. Gold readings and terms include LLM annotations and rule-based extraction and have not been reviewed by people.
- Sentence-level results were measured with anco only. The KotoScope IME itself (as a real input source) and exported dictionaries in Mozc / MS-IME / ATOK and others have not been measured.

## Usage (CLI)

### Build and install

Only building from source is supported. Requires the Rust toolchain pinned in [rust-toolchain.toml](rust-toolchain.toml) (1.93.1).

```sh
git clone https://github.com/ayutaz/kotoscope.git
cd kotoscope
cargo install --path crates/kotoscope-cli
```

### Quick start

```sh
kotoscope init                                         # create the data directory, config.toml and dictionary DB
kotoscope scan ~/src/my-project --dry-run              # show the extracted terms without saving anything
kotoscope scan ~/src/my-project --activate             # scan, build the dictionary and make the project active
kotoscope dictionary export --format mozc -o my-project.txt   # export as a user dictionary for an existing IME
kotoscope dictionary validate --format mozc my-project.txt    # check the exported file
kotoscope lookup りあくと                               # show ranked candidates for a reading in the active context
kotoscope context hint --path ~/src/my-project --app vscode   # report the working folder (used by the integrations)
kotoscope doctor                                       # check config, data and privacy settings
kotoscope purge --yes                                  # delete all KotoScope data (--dry-run lists what would go)
```

- Export formats (`--format`): `mozc`, `google`, `microsoft-ime`, `macos` (plist), `macos-text`, `atok`, `csv`, `json`, `jsonl`. Per-format rules: [crates/kotoscope-export/README.md](crates/kotoscope-export/README.md).
- Later `scan` runs reread only changed files (`--full` rereads everything). `--no-git` skips Git history; `--role engineer|marketing|bizdev` sets the role.
- Other commands: `dictionary list|search|add|disable|enable|correct|reading|import`, `context list|activate|deactivate|status|remove`, `learning reset`, `benchmark run|score`. See `kotoscope <command> --help`.
- Global options: `--json` (machine-readable output and structured errors), `--data-dir` (or the `KOTOSCOPE_HOME` environment variable), `-v` / `-q`.

### IMEs and the settings app

- macOS IME: [platforms/macos/README.md](platforms/macos/README.md) (Swift 6.1+, macOS 13+; ad-hoc signed development builds only)
- Windows IME: [platforms/windows/README.md](platforms/windows/README.md) (Windows 11; manual install by script only, unsigned)
- Settings app: [apps/desktop/README.md](apps/desktop/README.md)

## Privacy and security

- **No network on the typing path.** Conversion never sends data out and never calls external LLM APIs ([ADR-0004](docs/adr/0004-no-network-on-typing-path.md)).
- **No telemetry.** There is no telemetry feature, and the config rejects any `telemetry` value other than `false`.
- **No input logs.** The Windows IME server's log does not contain keys or typed text either. Only committed candidates are learned, and `kotoscope learning reset` deletes them.
- **No learning in password fields.** Sensitive fields are detected with InputScope on Windows and secure input on macOS; in password fields keys are not passed to conversion. When sensitivity cannot be determined, KotoScope neither reads context nor learns. This detection has not been checked on real devices yet.
- **Only registered sources are read.** Nothing outside the registered root is read, and symlinks are not followed by default. `.env` files, private keys and credential files are excluded before opening; text that looks like a secret is redacted and never becomes a dictionary term.
- **`kotoscope purge --yes` deletes all dictionaries, learning, state and config.**

See [docs/architecture/threat-model.md](docs/architecture/threat-model.md) for the threat model and residual risks, and [SECURITY.md](SECURITY.md) to report a vulnerability.

## Reproducing the benchmark

```sh
scripts/fetch-bench-sources.sh --split dev          # pinned code repositories for the benchmark (about 0.5 GB)
benchmarks/azookey/build.sh                         # build anco (about 2 minutes)
benchmarks/azookey/run-kotoscope-bench.sh --split dev
```

Reading generation, term extraction and term input alone can be run with `kotoscope benchmark run --split dev --sources datasets/cache/code`. Use the test split only for published results ([docs/benchmarks/protocol.md](docs/benchmarks/protocol.md)). Raw data for the published results is in [benchmarks/results/v0.1.0/](benchmarks/results/v0.1.0/).

## Repository layout

| Path | Contents |
|---|---|
| [crates/](crates/) | Rust core (scanning, term extraction, reading generation, dictionary, ranking, export, input state machine, engine, C ABI, benchmark, CLI) |
| [platforms/macos/](platforms/macos/README.md) | macOS IME (Swift, InputMethodKit, AzooKeyKanaKanjiConverter) |
| [platforms/windows/](platforms/windows/README.md) | Windows IME (Rust, TSF text service and per-user server; a separate Cargo workspace) |
| [apps/desktop/](apps/desktop/README.md) | Settings app (Tauri v2) |
| [integrations/](integrations/) | VS Code / Cursor extension, shell and AI agent CLI integrations |
| [datasets/](datasets/) | KotoScope-Bench evaluation data |
| [benchmarks/](benchmarks/) | Evaluation harness (azooKey anco) and published results |
| [python/](python/) | Python tools for research, dataset building and checks |
| [docs/](docs/) | Design, ADRs, threat model, evaluation protocol, progress, research |

## Documentation

Most documents are written in Japanese.

- [Architecture overview](docs/architecture/overview.md) / [Threat model](docs/architecture/threat-model.md)
- [Roadmap](docs/development/roadmap.md) / [Progress](docs/development/progress.md) / [Known issues](docs/development/known-issues.md)
- [Architecture Decision Records](docs/adr/README.md)
- [Evaluation protocol](docs/benchmarks/protocol.md) / [v0.1.0 results](docs/benchmarks/results-v0.1.0.md)
- [Contributing](CONTRIBUTING.md) / [Security policy](SECURITY.md) / [Code of Conduct](CODE_OF_CONDUCT.md)
- For AI coding agents: [AGENTS.md](AGENTS.md)

## License

Licensed under either of the following, at your option ([ADR-0006](docs/adr/0006-license-mit-or-apache.md)):

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

Licenses of bundled third-party data and software (CMUdict, the katakana word list built from the Mozc dictionary, the benchmark data, AzooKeyKanaKanjiConverter in the macOS IME, and others) are listed in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in this project by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
