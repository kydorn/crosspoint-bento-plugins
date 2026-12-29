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
  per-line validation, 371-day ring, streak/week formulas, Books / Books'
  worth approximations, BTS1 incremental `stats.cache` encode/decode and
  first-read error classification.
- `json`: bounded slice scanner/string-array decoder (`parse_object`, `Field`)
  and `json::stream` ranged-read streaming parser (256-byte chunks over
  `ReadAt`, 128 KB cap, used by the Firmware Downloader).
- `hash` / `fmt`: FNV-1a 64-bit hashing helpers and `push_u32` decimal
  formatting without `format!`.

CAT3 v3 is frozen: a format bump must change the crate and its consumers
(Library and Bento Home; Bento rejects mismatches/rebuild markers and falls
back, Library rebuilds its own cache).

## Tests and fixtures

`cargo test` runs 25 unit tests plus `tests/library_guard.rs` (3 guard tests)
over copied fabricated CAT3/reading-log fixture bytes in `tests/fixtures/` (no
repo-root or `../library` paths). Regenerate those fixtures with
`python3 bento-home/tools/gen_fixtures.py` from the repo root (or
`python3 tools/gen_fixtures.py` from `bento-home/`).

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
workspace path deps (`../crates/dessen-data`), so plugin source builds require
the full repo checkout; staged card folders under `build/plugin/<app>/` stay
self-contained.
