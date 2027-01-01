# dessen-data

Pure, host-testable data formats shared by the dessen plugins in this repo.
`#![no_std]` + `alloc` (builds on the computer for tests), `#![forbid(unsafe_code)]`
and no device calls.

## Modules

- `library`: read-only Library CAT3 catalogue helpers — 32 B `catalog-meta`
  (`CAT3` v3), 1,600 B book slots, borrowed `SlotView`, path hashing, past
  order-stream helpers, `pins`/`deleted` path lists, recent-store row
  formatting/parsing, and `ProgressMark { None, Percent, Read }` /
  `progress_mark(percent)` for shared UI read marks (1..=99 percent, 100
  finished, 0/unknown/out-of-range none; `progress_badge` keeps its existing
  `Option<String>` `"N%"`/`"Read"` strings).
- `reading`: CrossPoint `reading_sessions.jsonl` streaming parser + math —
  per-line validation, 371-day ring, streak/week formulas, saturating all-time
  `total_seconds` (counts every valid session including days older than the
  ring; future/invalid lines skipped), Books / Books' worth approximations,
  BTS1 **v2** incremental `stats.cache` encode/decode (2,062 B: tally + log
  offset + prefix/tail hashes + clock day + all-time `total_seconds`; old v1
  caches are rejected and rebuilt by full parse), first-read error
  classification, callback-driven
  `load_stats_with_cache(read_log, read_cache, write_cache, today)` storage
  orchestration shared by Bento Home and Bento Stats, and the compact packed
  2-bit 371-day `ReadingDays` heat ring (`ReadingSummary::read_days`,
  `reading_level(secs)`: 0 no reading, 1 any positive reading under 15 min
  including sub-minute days, 2 15–44 min, 3 45+ min).
- `json`: bounded slice scanner/string-array decoder (`parse_object`, `Field`)
  and `json::stream` ranged-read streaming parser (256-byte chunks over
  `ReadAt`, 128 KB cap, used by Bento Firmware).
- `gzip`: forward-only streaming gzip reader (`GzipReader`, `ChunkSource`,
  `is_gzip_magic`, `GzipError`) that parses the RFC 1952 single-member header
  (magic, CM=8, reserved/bad flags rejected, FEXTRA/FNAME/FCOMMENT/FHCRC
  consumed) and streams raw DEFLATE on demand through a boxed `miniz_oxide`
  `InflateState` with a 4 KiB compressed input buffer, without buffering the
  whole output; the 8-byte CRC32/ISIZE trailer is required and skipped, not
  validated. Available for apps that fetch compressed data; on-VM inflate is
  slow (Daily Grind 4.19 MB feed needed ~115 s vs ~20 s raw), so the Web
  Novel Updater uses Pawchive's small HTML listing and detail endpoints
  instead of requesting gzip.
- `hash` / `fmt`: FNV-1a 64-bit hashing helpers and `push_u32` decimal
  formatting without `format!`.

CAT3 v3 is frozen: a format bump must change the crate and its consumers
(Library and Bento Home; Bento rejects mismatches/rebuild markers and falls
back, Library rebuilds its own cache).

## Tests and fixtures

`cargo test` runs 34 unit tests plus `tests/library_guard.rs` (3 guard tests)
over copied fabricated CAT3/reading-log fixture bytes in `tests/fixtures/` (no
repo-root or `../library` paths). The cache-lifecycle (v2 roundtrip, v1 rejection, append/repair),
all-time totals across old-ring sessions, and packed reading-days ring tests
live in `reading.rs`. The gzip tests in `gzip.rs` use `tests/fixtures/gzip/`
(`plain.json`, `plain.json.gz`, and `fields.json.gz` with FEXTRA/FNAME/
FCOMMENT/FHCRC); regenerate them with
`python3 tests/fixtures/gzip/gen.py` from this crate folder. Regenerate the
guard fixtures with `python3 plugins/bento-home/tools/gen_fixtures.py` from the repo
root (or `python3 tools/gen_fixtures.py` from `plugins/bento-home/`); the Reading
Stats plugin regenerates its own log/cache fixtures with
`python3 plugins/bento-stats/tools/gen_fixtures.py`.

## Build, test and lint

This crate is standalone: it has its own `Cargo.toml`, committed `Cargo.lock`,
`.cargo/config.toml` (`[build] target = "host-tuple"`), `rust-toolchain.toml`
(1.100.1, rustfmt + clippy) and `.gitignore`. There is no root Cargo workspace.
Its config/toolchain apply only when Cargo runs with this folder as cwd; do not
run `--manifest-path crates/dessen-data/Cargo.toml` from a plugin folder or
the repo root (Cargo reads `.cargo/config.toml` from cwd and would inherit the
plugin's riscv target/flags). Run from this folder:

```sh
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
```

CI runs these in the `shared-crates` lint matrix with
`working-directory: crates/dessen-data`. Plugins consume this crate through
workspace path deps (`../../crates/dessen-data`), so plugin source builds require
the full repo checkout; staged card folders under `build/plugin/<app>/` stay
self-contained.
