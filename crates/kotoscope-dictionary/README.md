# kotoscope-dictionary

Persistent, layered dictionary store for KotoScope, backed by one SQLite database
(`rusqlite`, bundled SQLite).

It stores:

- dictionary entries per layer (global / role / team / app / project / document / user / temporary),
- layer versions and the generation history,
- registered projects (data sources) and their scan fingerprints,
- learned candidate selections, isolated per project.

The IME hot path does **not** query SQLite: the ranking crate loads
`Store::entries_for_layers` into memory and reloads when `Store::layer_version` changes.
`lookup_reading` / `search` serve tooling, the CLI and cold starts.

## API overview

| Area | Methods |
|---|---|
| Open | `Store::open(path)`, `Store::open_in_memory()` |
| Projects | `upsert_project`, `get_project`, `list_projects`, `remove_project`, `find_project_for_path` |
| Generation | `apply_generation`, `layer_version`, `list_layers`, `generation_history` |
| Read | `entries`, `entries_for_layers`, `lookup_reading`, `search`, `entry_origin` |
| User edits | `add_user_entry`, `set_entry_enabled`, `correct_reading`, `delete_layer`, `purge_all` |
| Learning | `record_selection`, `selection_counts`, `reset_learning` |
| Incremental scan | `save_fingerprints`, `load_fingerprints` |
| Native format | `export_jsonl`, `import_jsonl` |

All errors are `kotoscope_core::KotoError`; SQLite failures have code `storage` and keep
the `rusqlite::Error` as their source.

### Generation semantics

`apply_generation(layer, entries, generator)` runs in one transaction:

1. Each input entry is validated and normalized (`kotoscope_core::kana::normalize_surface`
   / `normalize_reading`, weight and confidence clamped to `[0, 1]`). Entries with an
   invalid reading, no reading, an empty surface or a different layer are skipped and
   reported in `rejected` (with input index and reason).
2. Entries with the same normalized surface are merged (readings unioned, max weight, ...)
   in a way that does not depend on input order.
3. Generated entries are added / updated / removed / left unchanged to match the input.
4. Entries the user owns are never touched: entries added with `add_user_entry`
   (origin `user`), entries the user disabled or whose reading was corrected
   (`user_locked = 1`), and imported entries. They count as `preserved`.
5. The layer version is incremented and a row is appended to `generation_history`.

Every other mutation of a layer (user edits, imports, `delete_layer`) also increments its
version, so version-keyed caches stay correct.

### Isolation

Project data is scoped by project id: the `project:<id>` layer, fingerprints keyed by
project id, and selections in scope `project:<id>` (or `global` without a project).
Queries only ever read the layers / scope they are given, and `remove_project` deletes
all of it. `tests/isolation.rs` checks that a term stored for project A never appears in
B's lookup, search, bulk load, learning, fingerprints or export.

Learning is refused (`record_selection` returns `Ok(false)` and writes nothing) unless
`ActiveContext::sensitivity.allows_learning()`, i.e. for password and unknown fields.

## Schema

Version 1 (`src/schema.rs`):

| Table | Columns | Notes |
|---|---|---|
| `entries` | `id`, `layer_kind`, `layer_scope`, `surface`, `kind`, `weight`, `enabled`, `origin` (`generated`/`user`/`imported`), `user_locked`, `comment`, `created_at`, `updated_at` | `UNIQUE (layer_kind, layer_scope, surface)`; a missing scope is stored as `''` so the constraint applies |
| `readings` | `entry_id`, `kana`, `source`, `confidence`, `rank` | PK `(entry_id, rank)`; index `readings_by_kana (kana, entry_id)` for exact and prefix lookup |
| `provenance` | `entry_id`, `source_id`, `path`, `line`, `extractor` | index on `entry_id` |
| `layer_versions` | `layer_kind`, `layer_scope`, `version`, `updated_at` | |
| `generation_history` | `layer_kind`, `layer_scope`, `version`, `generator`, `added`, `updated`, `removed`, `unchanged`, `preserved`, `rejected`, `created_at` | |
| `projects` | `id`, `name`, `root`, `role`, `created_at`, `updated_at` | |
| `fingerprints` | `project_id`, `path`, `size`, `modified_unix_ms`, `sha256` | PK `(project_id, path)` |
| `selections` | `scope`, `reading`, `surface`, `count`, `last_used` | PK `(scope, reading, surface)` |

`readings` and `provenance` cascade on entry deletion (`PRAGMA foreign_keys = ON`).
Timestamps are Unix epoch milliseconds. Readings are always normalized hiragana, so a
prefix lookup is the index range `kana >= p AND kana < p || U+10FFFF`; the query uses
`CROSS JOIN` so SQLite walks that range first instead of every entry of the layers.

## Migrations

The schema version is `PRAGMA user_version`. `schema::MIGRATIONS[i]` upgrades version `i`
to `i + 1`; `SCHEMA_VERSION = MIGRATIONS.len()`.

- On open, every pending migration runs in its own `BEGIN IMMEDIATE` transaction together
  with the `user_version` bump, so a failed step leaves the previous version intact.
- A database with a newer `user_version` than this build is refused with
  `ErrorCode::Unsupported` instead of being modified.
- Migrations are append-only: never edit a released one, add `V2` and push it to
  `MIGRATIONS`. Tests in `schema.rs` cover fresh databases, pending-only execution,
  rollback of a failing step and refusal of newer databases.

## Concurrency

- File databases use `journal_mode = WAL`, `synchronous = NORMAL`, `busy_timeout = 5s`,
  `foreign_keys = ON` and `secure_delete = ON`.
- With WAL, readers are never blocked by a writer: while one `Store` (or process) runs
  `apply_generation`, another can keep calling `lookup_reading` and sees the last committed
  state. `tests/concurrency.rs` checks this both with a raw connection holding the write
  lock and with a 30k-entry generation running on another `Store`.
- Writers serialize on SQLite's write lock; every mutation uses `BEGIN IMMEDIATE`, so a
  second writer waits (up to the busy timeout) instead of failing mid-transaction.
- Multi-query reads (bulk loads, lookups) run inside a read transaction, so they see one
  consistent snapshot.
- A `Store` holds one connection behind a `Mutex`; it is `Send + Sync`. Use one `Store` per
  thread (or process) when reads and writes must overlap.

## Files and privacy

- On Unix the database is created with mode `0600` (and tightened if it is group/world
  readable); SQLite gives `-wal`/`-shm` the same mode. Missing parent directories are
  created with `0700`.
- `purge_all` deletes all rows, runs `VACUUM` and truncates the WAL; with `secure_delete`,
  deleted content does not linger in the file.
- `ProjectRecord::root` is a local absolute path and is never included in exports.

## KotoScope JSONL

```text
{"format":"kotoscope-dictionary","version":1}
{"surface":"Kotoscope","readings":[{"kana":"ことすこーぷ","source":"lexicon","confidence":0.9}],"kind":"project","layer":{"kind":"project","scope":"kotoscope"},"weight":0.8,"provenance":[...],"enabled":true,"comment":null}
```

Each line after the header is a serialized `kotoscope_core::DictEntry`. Export includes
disabled entries (to keep user rejections in backups). Import validates each line, rejects
bad ones with their line number, skips entries the user owns, and supports `dry_run`
(runs in a rolled-back transaction, so the report is exact). A newer header version is
refused with `Unsupported`.

## Performance

`cargo bench -p kotoscope-dictionary` (criterion, `benches/store.rs`) measures a fresh and an
unchanged 100k-entry `apply_generation` and prefix / exact `lookup_reading`.
`tests/perf.rs` is a coarse guard. Measured on an Apple Silicon laptop:

| Operation | release |
|---|---|
| `apply_generation`, 100k new entries | ~0.5 s |
| `apply_generation`, 100k unchanged | ~0.25 s |
| `lookup_reading` prefix (2 kana, limit 10–20) | ~60 µs |

## Testing

```sh
cargo test -p kotoscope-dictionary
cargo clippy -p kotoscope-dictionary --all-targets -- -D warnings
cargo bench -p kotoscope-dictionary
```

Property tests (`tests/properties.rs`) check that applying the same generation twice
reports everything unchanged, that results do not depend on input order, and that
export → import round-trips.
