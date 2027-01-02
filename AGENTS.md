# crosspoint-bento-plugins — agent guide

Dessen plugins (apps) for CrossPoint Reader, written in Rust on
[XPUI](https://github.com/XPUI-Framework/xpui-framework) and built with
[dsn](https://github.com/Free-Ink/dessen-cli). Six plugins under `plugins/`,
all for PSRAM boards such as the Xteink X4 Pro:
[`plugins/bento-library/`](plugins/bento-library/) (Bento Library app),
[`plugins/bento-firmware/`](plugins/bento-firmware/) (Bento Firmware),
[`plugins/bento-home/`](plugins/bento-home/) (Bento Home launcher),
[`plugins/bento-stats/`](plugins/bento-stats/) (standalone Bento Stats plugin
with Overview / Reading days pages, flexible weekly bars, Month / 3-month
calendar grids and a Year view of 12 monthly buckets),
[`plugins/bento-webnovels/`](plugins/bento-webnovels/) (Bento Webnovels) and
[`plugins/bento-apps/`](plugins/bento-apps/) (update-only Bento plugin
manager).

Each plugin is an app folder under `plugins/` in the `dsn new` layout: its manifest (`app.json`)
and icon, `dsn.toml`, `Cargo.toml`, `src/`, `tests/` (scenarios, goldens,
fixtures, unit tests), tools, screenshots, README and CHANGELOG. Shared
host-testable crates live at the repo root in `crates/dessen-data` (pure
`no_std` + `alloc` formats: CAT3 Library parser/recents/pins, reading-session
stats, shared callback-driven BTS1 cache orchestration
(`load_stats_with_cache`), saturating all-time `total_seconds` totals, BTS1
v2 cache (`2,062 B`; old v1 rejected/rebuilt), packed 371-day `ReadingDays`
heat ring, JSON slice and streaming parsers, forward-only streaming gzip
inflater, hash/fmt helpers and `ProgressMark`/`progress_mark`; 34 unit + 3
guard tests) and
`crates/dessen-ui` (shared XPUI/dessen UI primitives: status strip, Bento-style
header, generic progress modal, segmented pill tabs, generic glyphs including
the compact 12 px finished checkmark, text/date/duration/two-line-wrap helpers;
18 unit tests). Design mockups and PRDs live under `docs/design/`. There is no
root Cargo workspace: each plugin and each
shared crate is standalone with its own `Cargo.toml` and committed
`Cargo.lock`; the shared crates also have their own `.cargo/config.toml`
(`target = "host-tuple"`), `rust-toolchain.toml` (1.100.1, rustfmt + clippy)
and `.gitignore`. Those config/toolchain files apply only when Cargo runs with
the crate folder as cwd (`cd crates/dessen-data` / `cd crates/dessen-ui`; CI
uses `working-directory: crates/${{ matrix.crate }}`). Plugin folders keep
their own riscv `.cargo/config.toml`/`rust-toolchain.toml` and ignore
dependency configs; do not run `cargo --manifest-path crates/...` from a
plugin folder or the repo root (it leaks the cwd/plugin target and config).
Source builds require the full repo checkout because plugins consume the
shared crates as path deps (`../../crates/dessen-data`, `../../crates/dessen-ui`);
built card folders under `build/plugin/<app>/` remain self-contained (the
release workflow checks out the full repo and zips the card folder). `dsn
check`, `dsn build` and `dsn test` work from inside a plugin folder. Keep one
`.github/workflows/` at the repo root (test matrix: `bento-library`, `bento-firmware`,
`bento-home`, `bento-stats`, `bento-webnovels`, `bento-apps` plus a `shared-crates` lint matrix; release tags
`<app>-v<version>` or legacy `v<version>` when unique).

## References (read these before changing an app)

The upstream projects are under heavy development; read the current docs or
source on their `main`/`master` branch rather than relying on memory.

| Topic | Where |
|---|---|
| Dessen runtime, C examples, API source of truth | [Free-Ink/dessen](https://github.com/Free-Ink/dessen) · [writing-apps.md](https://github.com/Free-Ink/dessen/blob/master/docs/writing-apps.md) · [drawing-icons.md](https://github.com/Free-Ink/dessen/blob/master/docs/drawing-icons.md) · [renderer-differences.md](https://github.com/Free-Ink/dessen/blob/master/docs/renderer-differences.md) |
| Screen standards (bar, back arrow, buttons, words, layout, e-paper) | [writing-apps.md § Screen standards](https://github.com/Free-Ink/dessen/blob/master/docs/writing-apps.md#screen-standards) |
| **Repo UI design patterns (spacing, header/Back/Refresh, pagination/readout, details, icons, copy, progress, cache/update safety, QA checklist, implemented `dessen-ui` components)** | [`docs/design/DESIGN-PATTERNS.md`](docs/design/DESIGN-PATTERNS.md) |
| **Lead child-session role skills** (role selection table, boundaries, how to compose child prompts) | [`.agents/README.md`](.agents/README.md) · skills: `bento-product-designer`, `bento-tech-spec-writer`, `bento-spec-reviewer`, `bento-implementer`, `bento-implementation-reviewer`, `bento-qa-emulator`, `bento-docs-video` under `.agents/skills/<id>/SKILL.md` |
| `dsn` commands, config, installing | [dsn.md](https://github.com/Free-Ink/dessen-cli/blob/main/docs/dsn.md) · [configuration.md](https://github.com/Free-Ink/dessen-cli/blob/main/docs/configuration.md) · [installing.md](https://github.com/Free-Ink/dessen-cli/blob/main/docs/installing.md) |
| Screen tests: walks, checks, goldens, standards | [scenarios.md](https://github.com/Free-Ink/dessen-cli/blob/main/docs/scenarios.md) |
| CI action | [dessen-test action.yml](https://github.com/Free-Ink/dessen-cli/blob/main/actions/dessen-test/action.yml) |
| XPUI framework: concepts, API, writing components | [xpui-framework](https://github.com/XPUI-Framework/xpui-framework) · [docs/README.md](https://github.com/XPUI-Framework/xpui-framework/blob/main/docs/README.md) · [writing-a-component.md](https://github.com/XPUI-Framework/xpui-framework/blob/main/docs/writing-a-component.md) · [docs/reference.md](https://github.com/XPUI-Framework/xpui-framework/blob/main/docs/reference.md) |
| XPUI component skill and list/waiting patterns | [skills/xpui-components/SKILL.md](https://github.com/XPUI-Framework/xpui-framework/blob/main/skills/xpui-components/SKILL.md) · [waiting-and-lists.md](https://github.com/XPUI-Framework/xpui-framework/blob/main/skills/xpui-components/waiting-and-lists.md) |
| XPUI on dessen: backend, system calls, heap/stack, coverage | [xpui-dessen README](https://github.com/XPUI-Framework/xpui-backends/blob/main/dessen/README.md) · [system.md](https://github.com/XPUI-Framework/xpui-backends/blob/main/dessen/docs/reference/system.md) · [coverage.md](https://github.com/XPUI-Framework/xpui-backends/blob/main/dessen/docs/coverage.md) |
| XPUI chrome components/theme | [xpui-chrome docs/components.md](https://github.com/XPUI-Framework/xpui-chrome/blob/main/docs/components.md) |
| Reference XPUI apps, test setup, app guide | [dessen-apps/AGENTS.md](https://github.com/Free-Ink/dessen-apps/blob/main/AGENTS.md) · [docs/xpui-apps.md](https://github.com/Free-Ink/dessen-apps/blob/main/docs/xpui-apps.md) · [tests/xpui/README.md](https://github.com/Free-Ink/dessen-apps/blob/main/tests/xpui/README.md) |
| Shared crates (pure data formats, shared UI primitives, host tests) | [`crates/dessen-data/README.md`](crates/dessen-data/README.md) · [`crates/dessen-ui/README.md`](crates/dessen-ui/README.md) |
| Our Bento Library plugin internals (plugin-owned SD catalogue/scan, fast cache, UI, screenshots) | [`plugins/bento-library/README.md`](plugins/bento-library/README.md) · [`plugins/bento-library/CHANGELOG.md`](plugins/bento-library/CHANGELOG.md) |
| Our Bento Home internals (home launcher, CAT3 read-only adapter, reading pulse, discovery, A/B settings, device QA) | [`plugins/bento-home/README.md`](plugins/bento-home/README.md) · [`plugins/bento-home/docs/PRD.md`](plugins/bento-home/docs/PRD.md) · [`plugins/bento-home/docs/TECH-SPEC.md`](plugins/bento-home/docs/TECH-SPEC.md) · [`plugins/bento-home/docs/QA-REPORT.md`](plugins/bento-home/docs/QA-REPORT.md) |
| Our Bento Stats plugin internals (standalone Stats screen, shared status/header + page/range tabs, Overview totals/flexible bars, Reading days Month/3-month grids + Year monthly buckets, ink-only levels, states/cache v2, fixtures, screenshots) | [`plugins/bento-stats/README.md`](plugins/bento-stats/README.md) · [`plugins/bento-stats/CHANGELOG.md`](plugins/bento-stats/CHANGELOG.md) |
| Our Bento Apps plugin internals (update-only Bento plugin manager, release/check cache, metadata/icons, backup/rollback/recovery, scenarios and fixtures) | [`plugins/bento-apps/README.md`](plugins/bento-apps/README.md) · [`plugins/bento-apps/CHANGELOG.md`](plugins/bento-apps/CHANGELOG.md) · [`plugins/bento-apps/docs/TECH-SPEC.md`](plugins/bento-apps/docs/TECH-SPEC.md) · [`plugins/bento-apps/docs/QA-REPORT.md`](plugins/bento-apps/docs/QA-REPORT.md) |
| Plugin demo videos (eink-qemu captures, shared renderer, verification, GitHub inline embed) | [`.agents/skills/plugin-demo-video/SKILL.md`](.agents/skills/plugin-demo-video/SKILL.md) |

Reference app examples in
[dessen-apps/apps/xpui](https://github.com/Free-Ink/dessen-apps/tree/main/apps/xpui):

| App | Use it for |
|---|---|
| `hello` | smallest XPUI app; heap/stack and `main!` |
| `dice`, `lightsout`, `sudoku` | drawing, keys/touch, custom boards, unit tests |
| `nook` | the reference for screen standards, touch flows, back arrow, help screen |
| `minimal`, `home` | home launchers (`"home": true`, `App::keep_root()`) |
| `readstats` | PSRAM app, data/log parsing, network sync fixture, host unit-test workspace |
| `bento-library` (here) | custom drawing/Node views, streaming SD reads, tabs/grouping/collapse/picker/search, PSRAM memory budget, real-firmware screenshots |
| `bento-home` (here) | home launcher (`home: true`, `keep_root`), Customize sheet, read-only CAT3 adapter, reading-pulse strip, A/B persistence, DSN1 plugin discovery |
| `bento-stats` (here) | standalone root plugin (no `home: true`), shared status/header/tabs chrome, totals + duration format helpers, pure calendar/range/layout host tests, ink-only Month/3-month/Year calendar grid, `.no-clock`/`.loading-hold` inspect hooks |

`dsn new <name>` makes a fresh XPUI app that already builds and passes `dsn
check`; use it as the baseline, then match this repo's layout (`plugins/<plugin>/`, tests and
screenshots inside the plugin, design docs under `docs/design/`, one root
`.github`).

**Before writing or changing plugin screens, read
[`docs/design/DESIGN-PATTERNS.md`](docs/design/DESIGN-PATTERNS.md).** It is the
repo rule sheet for shared chrome, header Back/Refresh, spacing, rows/details,
pagination/readouts, focus/touch, device-safe copy, icons, progress,
cache/skeleton/update safety, the implemented `dessen-ui` components (plugins not migrated yet) and the
pre-shipping checklist.

## Lead sessions: dispatching child sessions with role skills

Before launching a child session (for design, spec, review, implementation,
QA or docs/video work), pick the matching project role skill from
[`.agents/README.md`](.agents/README.md). These are repo skills under
`.agents/skills/bento-*/SKILL.md` (not `.opencode/` agents and not global
config). Start every child prompt with an explicit instruction to load and
follow the skill with the `skill` tool before doing anything, for example:

```text
Load and follow the project skill bento-implementer with the skill tool
before doing anything. Then: <task brief>
```

If the skill tool is unavailable in the child, tell it to read and follow
`.agents/skills/<skill-id>/SKILL.md` instead.

| Work | Role skill |
|---|---|
| PRD + 480×800 mockups / design feedback | `bento-product-designer` |
| Implementation-ready TECH-SPEC (or resolving spec review) | `bento-tech-spec-writer` |
| Independent spec review | `bento-spec-reviewer` |
| Implementation / fix round | `bento-implementer` |
| Independent implementation review | `bento-implementation-reviewer` |
| Live eink-qemu X4 Pro QA | `bento-qa-emulator` |
| Final-build docs, screenshots, demo video (Phase 5) | `bento-docs-video` |

The lead keeps user questions/decisions and approval gates, final proof
checks, commit/push/tag/release and uploads to the user's physical reader
unless it explicitly delegates a step.

Every child prompt must carry: the exact skill ID and load instruction;
task/scope and paths (PRD, mockups, TECH-SPEC, reports, plugin folder);
current state and known decisions; acceptance criteria and expected
proof/commands; and constraints — read `AGENTS.md` and
`docs/design/DESIGN-PATTERNS.md` (plus the relevant PRD/TECH-SPEC), no
unrelated edits, preserve dirty user changes, do not spawn further agents, no
commit/tag/push/release/reader upload unless the lead explicitly says so,
never put local reader IP/LAN details or secrets in docs/artifacts, and
report artifacts, exact proof/commands, blockers and what remains.

## Creating a new plugin

1. **Manifest (`app.json`)**: `title`, `description`, reverse-DNS `id`,
   `version`, `authors`, `icon` (beside it), optional `website`. Add
   `"requires": ["psram"]` only if the app cannot fit/run on non-PSRAM boards,
   `"requires": ["touch"]` if it needs touch; add `"home": true` only for a
   home launcher (otherwise it is launched from Home → Plugins).
2. **Cargo layout**: each plugin has its own `[workspace]` with itself and
   `tests/unit` (see `plugins/bento-library/Cargo.toml`), `xpui` (git `main`), `xpui-dessen`
   (git `main`) and, when used, the shared crates as workspace path deps
   `../../crates/dessen-data` / `../../crates/dessen-ui` (the shared crates used by the plugins); `inspect = ["xpui/inspect",
   "xpui-dessen/inspect", "dessen-ui/inspect"]` (forward `dessen-ui/inspect`
   when the app depends on `dessen-ui`), `unsafe_code = "forbid"`, release
   profile `opt-level = "z"`, `lto = true`, `codegen-units = 1`, `panic =
   "abort"`. Commit `Cargo.lock`; pin Rust via `rust-toolchain.toml` (1.100.1,
   `riscv32im-unknown-none-elf`, `llvm-tools`). `Cargo.toml` carries the
   memory budget under `[package.metadata.dessen.budget]`. Source builds need
   the repo checkout for the sibling `../../crates/*` path deps; built card
   folders remain self-contained.
3. **`.cargo/config.toml`**: target `riscv32im-unknown-none-elf`, linker
   script `dessen.ld`, `--defsym=APP_MEM=...` and `APP_STACK=8192`,
   `--cfg xpui_static_host`, `--icf=all`,
   `-C llvm-args=-inline-threshold=23`. Non-PSRAM apps must fit 61,440 B;
   PSRAM apps raise `APP_MEM` (library uses `APP_MEM=360448` (352 KiB) with
   `heap!(163_840)` and `stack!(8192)`; readstats uses 128 KiB) and declare
   `requires: ["psram"]`. Do not add `local.toml` to git.
4. **Code**: `#![no_std] #![no_main] #![forbid(unsafe_code)]`, modules split
   as plain logic (`index`, `text`, `config`, `recents`), device edge
   (`device`) and XPUI screens/views (`screen`, `views`). Declare
   `xpui_dessen::heap!(bytes)` and `xpui_dessen::stack!(bytes)` in `main.rs`;
   enter with `xpui_dessen::main!(app)`. Do not enable xpui `engine` unless the
   app must draw custom `Node`/`View` types outside XPUI compositions
   (library does for its rows/tab strip; XPUI's `xpui-components` skill says
   prefer compositions). XPUI-dessen provides touch by default.
5. **Screen/input rules**: follow XPUI's component skill and dessen's screen
   standards. State lives in the screen; `body` only reads state and composes
   views (no I/O, no clock reads in `body` — put device calls in `update`,
   lifecycle hooks, `tick`, or service modules). Back on a root screen exits
   the app; a pushed screen needs a visible top-left back arrow. For shared
   chrome use `dessen_ui::status`/`dessen_ui::header`: a native-matched top
   status strip (24 h clock + battery, Ubuntu 8 masks/geometry) and a
   Bento-style header (30 px 3-stroke back arrow, bold title, 1 px rule) whose
   56 px back target is declared with `Trigger::Back`; this is the visual
   consistency pattern in Library, Firmware and Bento Home. Screens that keep
   XPUI's `NavigationScreen` can use `.back_button(true)`. Keep contextual
   Back (dialogs/search/collapse) before exiting. Label controls with
   `Description`/`.describe(...)` or `xpui::describe!` for tests.
6. **Small and fast**: no `format!` (use `xpui::join!`), avoid 64-bit division
   and per-cell interactions (use `CellGrid`), keep images small, don't dither
   large areas, cache/reuse buffers, and handle allocation failure without
   failing the screen (library shows a storage/scan problem or falls back to
   filename metadata).
   Heaps/stack must be a multiple of 256 B, at least peak + 10% and at most
   peak + 50% (measured by `dsn test --peaks`); `dsn check` enforces it.
   `dsn report --update-budget` writes the budget lines; `dsn check` fails when
   bytes grow past budget + slack.
7. **Device access**: only through `xpui_dessen::system` (`dsn_fs_list`,
   `dsn_fs_read_at`, `dsn_fs_write`, `dsn_fs_app_dir`, `dsn_recents`,
   `dsn_text_input`, `dsn_open_book`, network, clock, device info, etc.).
   Storage paths for card data are absolute (`/.crosspoint/...`); app-local
   settings/cache live in the app folder from `dsn_fs_app_dir`. Ranged reads
   (`dsn_fs_read_at`) handle files larger than RAM and are the only way to
   probe file size (0 at/past EOF; there is no stat/mtime call). Opening a
   book/other system screen ends the app.
8. **Screen tests**: `tests/<app>.scenarios` with `app = <name>`, optional
   `manifest = app.json` when the app has `requires`, `standards = ...`, and
   walks covering every screen/state/key/touch/error/empty path. Use fabricated
   book/author/series names only. Fixtures live in `tests/fixtures/` and are
   selected with `fs=fixtures/<name>` (host storage root; `.dessen/shelf.tsv`
   feeds recents/shelf). Goldens live in `tests/golden/<app>/`; `dsn.toml`
   sets `[test] goldens = ["480x800"]`. Never edit goldens or raise the 1 px
   tolerance; inspect changed PNGs/diffs, then `dsn test --update`. Never bless
   a golden you did not open.
9. **Unit tests**: `tests/unit` compiles plain modules by `#[path]` on the host
   (`target = "host-tuple"` in its `.cargo/config.toml`), depends on its plugin
   workspace and the shared crates, and needs no renderer; cover parsing,
   sorting, folding, config, scanning, recents, etc. Run `cargo test` there.
   Shared-crate tests run with the crate folder as cwd (`cargo test --locked`
   from `crates/dessen-data` / `crates/dessen-ui`), not via `--manifest-path`.
   Keep lib `#![forbid(unsafe_code)]`; tests can avoid device APIs by keeping
   them in `device.rs`/views.
10. **Docs/assets**: update the plugin `README.md` (behaviour, build/test
    commands, limits) and `CHANGELOG.md`; put screenshots under
    `<plugin>/screenshots/` and link relative paths (never `/tmp`). For the
    plugin use-case demo video follow `.agents/skills/plugin-demo-video/SKILL.md`
    (real eink-qemu captures, shared renderer, verified MP4 in `screenshots/`
    and an inline GitHub attachment URL in the plugin README). Add the
    plugin to the root `README.md`, and update `.github/workflows/` app path
    when adding another plugin.

## Build, test and delivery

Run from a plugin folder (`cd plugins/bento-library`, `cd plugins/bento-firmware`, `cd plugins/bento-home`, `cd plugins/bento-stats`, `cd plugins/bento-webnovels` or `cd plugins/bento-apps`):

```sh
dsn check                          # manifest, link settings, image, memory budget
dsn build                          # release app.bin + build/plugin/<app>/ for SD card
dsn test                           # all screen walks (checks, standards, goldens)
dsn test --update                  # only after opening every changed golden
dsn test --peaks                   # per-walk heap/stack peaks (release build)
dsn report                         # bytes on card, memory, boards, largest code
dsn report --update-budget         # write budget numbers to Cargo.toml
cargo fmt --check
cargo clippy --release -- -D warnings
cargo clippy --release --features inspect -- -D warnings
(cd tests/unit && cargo test)
```

`dsn check` must report 0 problems and 0 warnings; all walks and unit tests
must pass. The test build (`--features inspect`) reports components via
`dsn_describe`; shipped builds leave it off. CI uses
`Free-Ink/dessen-cli/actions/dessen-test@main` with `app: plugins/<plugin>` and runs
formatting/clippy/unit tests per plugin, plus a `shared-crates` lint job over
`dessen-data` and `dessen-ui` with `working-directory:
crates/${{ matrix.crate }}` (`cargo fmt --check`, `cargo clippy --all-targets
--locked -- -D warnings`, extra `--features inspect` for `dessen-ui`, `cargo
test --locked`). Source builds require the full repo checkout so the sibling
`../../crates/*` path deps resolve; built card folders under
`build/plugin/<app>/` stay self-contained. Shared-crate tests run from the
crate folder (own host-tuple config/toolchain and committed lock), not with
`--manifest-path` from a plugin or the repo root:

```sh
(cd crates/dessen-data && cargo fmt --check && cargo clippy --all-targets --locked -- -D warnings && cargo test --locked)
(cd crates/dessen-ui && cargo fmt --check && cargo clippy --all-targets --locked -- -D warnings && cargo clippy --all-targets --locked --features inspect -- -D warnings && cargo test --locked)
```

### Real firmware on the X4 Pro emulator

Full setup, durable paths, fixture cards, scripted steps and gotchas:
[`docs/emulator-testing.md`](docs/emulator-testing.md). On this machine the
environment and dsn global settings are already installed; quick form:

```sh
export PATH="$HOME/.cargo/bin:$HOME/.rustup/toolchains/1.100.1-x86_64-unknown-linux-gnu/bin:$HOME/.local/bin:$PATH"
export LD_LIBRARY_PATH="$HOME/.local/opt/eink-qemu/qemu/lib/x86_64-linux-gnu"
cd <plugin> && dsn run --board x4pro --headless ready shot:home
```

`dsn run` builds the release app, opens it directly as Home on a copy of a
card, and writes `shots/`, `frames/`, `log.txt` and `report.html` under
`<plugin>/build/emulator/<time>-x4pro/`. Add `--card <img>` for a fixture
card, `--no-wifi` offline, `--turbo` only for speed (not timing). Follow
`ready` directly with `shot:`; `wait-screen` right after `ready` on a static
screen waits into the 10-minute sleep screen (`CrossPoint SLEEPING`).
Screenshots from the emulator (`screenshots/device-*.png`) and dsn goldens
stay separate; the simulator/goldens are not a substitute for the human's
hardware check.

## Platform facts and gotchas learned from Library

- **Ghosting:** Dessen's host refreshes app frames fast and XPUI/dessen exposes
  no clean/full refresh mode (`dsn_refresh` has no mode); an app cannot ask for
  a ghost-clearing refresh on unchanged firmware. Avoid persistent dithered
  fills (`Ink::Grey`): use white outlined chips/frames with bold text and solid
  black only for focus/selection/active tabs. The one approved 1-bit exception
  is Reading Stats Reading days calendar cells/legend (solid black/white 2x2
  block dithering densities, user-requested after hardware use; see the
  Reading Stats split note — ghosting tradeoff). Do not rely on firmware
  changes — plugins must run on the existing Dessen runtime.
- **Library UI invariant — selections are solid black, never grey/dither:**
  selected/active tabs and selected rows (including collapsed-group rows) in
  `plugins/bento-library/` must always use a solid `Ink::Black` RoundedRaff card/pill with
  `Ink::White` text/icons. Never use grey or dithered backgrounds
  (`Ink::Grey`/`Ink::LightGrey`, dot scrims, etc.) for selected tabs, selected
  rows, or active states — they cause severe ghosting on e-ink. Unselected
  tabs/rows stay paper/white with black text; disabled/rest controls use white
  outlined frames where applicable, while Library expanded section headings
  are quiet hairline captions (no boxes) and collapsed group rows are plain
  selectable rows (solid black card only when selected). This is a fixed
  product decision: do not revert it in visual polish passes.
- **Fonts:** dsn goldens render with FreeInk's real framebuffer and desktop
  fonts, which are ASCII-only; non-ASCII glyphs show as boxes in goldens while
  device fonts render them. Test accented folding/search behaviour in host
  unit tests, not by trusting golden text.
- **No native library dependency:** `plugins/bento-library/` no longer reads CrossPoint's
  `/.crosspoint/library.idx` (CLX1 v2/v4) or relies on `buildLibraryIndex()` /
  `library.dirty`. It scans the card and owns its catalogue/metadata itself;
  `dsn_recents` is only for recently-opened pins (outside pins are kept).
- **`dsn_fs_list` is one directory at a time:** returns newline-separated
  basenames, with a trailing `/` on directories, and `DSN_ERR_TOO_BIG` if the
  caller's buffer cannot hold the whole listing (no recursive/walk API). A
  real 353-book card can have ~170 directories across `/books`; walking all of
  them on every launch cost ~5 s on hardware even with a filled cache.
- **Plugin-owned catalogue pattern (Library 0.2.x):** keep fixed 1,600 B book
  slots in 8-slot shards (`cat-rec-<n>`, 12.8 KiB writes) plus a small
  `catalog-meta` (count, next first-seen, sorted path-tree hash), cached u16
  permutations (`cat-<tab>-<asc|desc>`) and group-start maps. On launch with
  valid meta (and no rebuild marker) open the cache directly; do **not** walk
  the card or scan shards. Opening paints a Library skeleton first, then opens
  the cached catalogue directly; there is no startup EPUB size probe and no
  cross-plugin invalidation marker. Rescan only on explicit **Refresh** (or
  when no cache): walk sorted paths, compare the tree hash, check each cached
  EPUB's stored file size with one 2-byte ranged tail read, reuse unchanged
  slots by path hash (preserving metadata and `first_seen`), give new paths
  the next `first_seen`, drop deleted paths. If only EPUB sizes changed at
  unchanged paths, Refresh runs the shard-stepped in-place update of affected
  canonical shards and order files under the shared `ProgressModal`; resized
  EPUBs keep `first_seen`. Full tree changes use a resumable depth-first
  `RebuildJob` that reads/writes 8-book batches across ticks and finalizes
  after a `Saving catalogue` phase; both jobs show an indeterminate check /
  saving state and descriptive `Checking books` / `Reading books` percent at
  20% buckets. Painted progress frames reach the panel before the next
  blocking step via `dessen_ui::frame::flush_painted` (a clip-suppressed XPUI
  `Popup::show`, the only public mid-frame refresh path; replace with
  `xpui::Renderer::refresh` if XPUI exposes it). There is no mtime/stat API,
  so same-size content replacement is not detected until cached files are
  removed.
- **Rebuild safety:** stage new shards under temporary names (`cat-new-<n>`),
  copy them over canonical shards, write meta last, and keep an app-folder
  rebuild marker that is written before canonical order files are replaced
  and deleted after meta is committed. A leftover marker invalidates the cache
  on the next launch so a power loss mid-rebuild cannot be trusted.
- **Fast recent pins/cache lookups:** recent pins are prepended from
  `dsn_recents` without matching catalogue rows (a pinned book may also appear
  under RECENTLY ADDED); do not scan catalogue shards for them on startup.
  `cat-hashes` (sorted path hash + ordinal) remains for changed-Refresh old
  slot reuse; when upgrading an older cache without it, it is built once.
- **Memory budgeting for scan/cache apps:** heap peak includes the directory
  listing buffer (48 KiB here), shard buffer (12.8 KiB), and EPUB OPF parser
  buffers (fixed 32 KiB compressed + 32 KiB output + scratch). Too small a
  heap made OPF extraction fail via fallible allocations and silently fall
  back to filenames with no metadata — check `dsn test --peaks` and raise the
  heap/`APP_MEM` rather than guessing. Firmware allows up to 4 MiB app memory
  on PSRAM boards (`MAX_APP_MEMORY`); Library 0.5.10 uses
  `APP_HEAP_BYTES=163_840` (~13.9% over the 143,800 B measured heap peak),
  `stack!(6656)` (inside the 10%..50% rule for the 4,468 B release / 5,524 B
  test-build stack peaks, with `APP_STACK=6656` in `.cargo/config.toml`), and
  `APP_MEM=368640` (360 KiB, leaving 8,320 B headroom above the 360,320 B
  measured asks; code 183,036 B, within 256 B budget slack; the 32 KiB XML
  inflation buffer is reused). Keep heap/stack within peak+10%..+50% and
  update `Cargo.toml` budget with `dsn report --update-budget`.
- **EPUB metadata parsing:** read ZIP/OPF via `dsn_fs_read_at`; support stored
  and deflated unencrypted entries with a compressed cap (32 KiB) and a fixed
  bounded inflate output (32 KiB). Avoid
  `miniz_oxide::decompress_to_vec_with_limit` (Vec growth doubles memory and
  OOMs on large OPFs); use an exact-reserved output buffer and cap XML
  attributes/EPUB3 collection candidates. Invalid/corrupt EPUBs should return
  an error and fall back to filename metadata, never fail the screen.
- **Loading/refresh UX in `tick`:** paint a loading state first, then return a
  message from `tick()` to run the blocking scan/refresh; update a
  `Popup::show()` progress message per shard to give the host refresh
  boundaries. A filled cache must skip the loading/scan path entirely.
- **Testing catalogue apps:** host-test pure slot/sort/group code with
  `tests/unit` `#[path]` modules; generate tiny EPUB trees in Python for
  fixtures (no native index). Include a stale-cache fixture to verify cached
  startup, explicit Refresh, first-seen reuse, deleted/added paths. Changing a
  toolbar button changes almost every golden (icon and background), so expect
  many diffs; inspect representative PNG/diff files then `dsn test --update`.
  `cargo clippy --all-targets` in `tests/unit` also lints the included `src`
  modules: public `Result<_, ()>` APIs may need `allow(clippy::result_unit_err)`
  and visibility changes can trigger dead-code warnings in the lib target.
- **Format limits:** document caps in the plugin README instead of working
  around them (slot path 511 B, metadata fields 255 B, series index 24 B,
  65,535 u16 ordinals, 48 KiB directory listing buffer, OPF 32 KiB compressed /
  32 KiB inflated).
- **No destructive surprises:** Back on the root screen exits to Home; pickers,
  search and collapsed groups consume Back first where applicable. Long-press
  needs a touch hold/`DSN_EV_HELD`; scenario tests have no held-key event, so
  cover long-press with `@@Label` holds and emulator checks.
- **Keep references out of git:** temporary checkouts/artifacts under `/tmp`
  are not deliverables; close/link real files in the repo.
- **Shared data crate (`crates/dessen-data`):** pure `no_std` + `alloc`
  host-testable formats: CAT3 Library parser/recents/pins with byte guard
  fixtures, `reading_sessions` stats parser/math, callback-driven
  `load_stats_with_cache` BTS1 **v2** storage orchestration (Bento Home +
  Reading Stats device edges supply only log read/cache read/write callbacks;
  v2 is 2,062 B and encodes saturating all-time `total_seconds` counting every
  valid session including days older than the 371-day ring; old v1 caches are
  rejected -> full parse and rewritten; prefix/tail fingerprint + append
  behavior kept), compact packed 2-bit 371-day `ReadingDays`
  (`ReadingSummary::read_days`, `reading_level(secs)` = 0 none / 1 any
  positive reading under 15 min (including sub-minute days) / 2 15–44 min /
  3 45+ min), JSON slice helpers and `json::stream` streaming ranged-read
  parser, forward-only streaming gzip reader (`gzip::{GzipReader, ChunkSource,
  is_gzip_magic, GzipError}`; RFC 1952 header including FEXTRA/FNAME/FCOMMENT/
  FHCRC, boxed `miniz_oxide` raw-DEFLATE streaming with a 4 KiB compressed
  input buffer, 8-byte trailer skipped not CRC/ISIZE-validated; fixtures
  `tests/fixtures/gzip/`; on-VM inflate is slow so no app requests gzip),
  neutral hash/fmt helpers, and `ProgressMark
  { None, Percent, Read }`/`progress_mark(percent)` (34 unit + 3 guard tests;
  `progress_badge` keeps its `"N%"`/`"Read"` strings), no `unsafe` and no
  device calls. Bento
  Home, Reading Stats, Library and Firmware consume it via path deps; CAT3 v3
  is frozen (a format bump changes the crate and both consumers: Home rejects
  mismatches and falls back, Library rebuilds its own cache). Library's guard
  test checks shared CAT3/recents/pins bytes byte-for-byte.
- **Shared UI crate (`crates/dessen-ui`):** shared XPUI/dessen primitives:
  native-matched status strip (Ubuntu 8 masks/geometry, charging and unknown
  battery), shared Bento-style status+back+title+rule header (56 px
  `Trigger::Back` target), segmented pill tabs (dynamic visible count, 56 px
  row / 40 px pill / 4 px inset, active solid black with optional
  direction marker), generic built-in glyphs with CrossPoint/XPUI attribution
  preserved (no plugin icons; manifest-bound icons stay in apps), including
  the compact 12 px finished-book checkmark (`CHECKMARK_W`/`CHECKMARK_H=12`,
  `checkmark_strokes`, `draw_checkmark`), a presentation-only `ProgressModal`
  (`ProgressModalData`: operation, optional `ProgressStep`, title, stage,
  `percent: Option<u32>` — `Some` draws the stage/percent row and outlined bar,
  `None` draws the shorter indeterminate card with just the stage), a
  `frame::flush_painted()` helper (clip-suppressed XPUI popup refresh used by
  Library's stepped progress), and text/date/duration/two-line-wrap helpers (18
  unit tests). All four plugins use its status/header chrome; Library uses
  tabs/glyphs (including the finished checkmark), Bento uses tabs/glyphs/text,
  Reading Stats uses status/header + tabs (top-level page tabs and Reading
  days range pills) + text helpers.
- **RoundedRaff in XPUI apps:** XPUI's standard `List` uses a light-grey
  Lyra-style highlight and 16 px content inset, not RoundedRaff. Compose rows
  with `.when_focused(look)` (same layout in both looks): 4 px extra content
  inset (20 px margins), 20 px radius, 6 px gaps (Library rows use 4 px gaps
  with the shared chrome), 56 px min touch height, bold title + small
  subtitle, focused solid black card with white text. Firmware/Bento headings
  remain uppercase small bold chips in a 2 px rounded-18 outline; Library uses
  quiet hairline section captions (small bold uppercase label left + 1 px rule
  to the right margin, up to 2 lines) with plain selectable collapsed group
  rows, and wraps book/group/section titles up to two lines (ellipsis only
  beyond line 2) via `text::wrap_two_lines`. All Library book rows share one
  subtitle rule (`series_subtitle`): `#<volume> · <author>` when a series index
  is known (including recent-store entries resolved from the loaded catalogue
  by path and manually pinned catalogue entries) and author-only otherwise,
  across every tab, search and pin section (Author rows keep subtitles under
  author headings). Bento formats series as `Series · #N` and accepts existing
  `· Book N` / `· #N` markers without duplication. Finished read marks draw the
  shared compact 12 px checkmark instead of `Read` text in Library row badges
  and the action-sheet progress and in Bento shelf rows, hero and Preview
  (Reading Stats removed its current-book strip entirely); percentages stay
  `N%` and inspect/
  accessibility descriptions still report `Read`. Library's bare shared 32 px
  gear sits in the title bar (solid black rounded-square focus card) and at
  most three 56 px toolbar icons show at once; Bento's shelf tabs are
  New/Recent/Pinned. See `plugins/bento-library/src/views.rs`, `plugins/bento-firmware/src/views.rs` and
  `crates/dessen-ui`; buttons and the device-picker `Modal` stay host-themed.
- **PSRAM floor:** XPUI `Modal` + `ScrollView` + wrapped text plus
  network/JSON code measured ~85 KB of app memory in `plugins/bento-firmware/`; non-PSRAM
  boards cap apps at 61,440 B. Declare `requires: ["psram"]` when an app
  cannot fit (all six plugins — `plugins/bento-library/`, `plugins/bento-firmware/`, `plugins/bento-home/`,
  `plugins/bento-stats/`, `plugins/bento-webnovels/` and `plugins/bento-apps/` — do). `dsn report` lists the supported boards.
- **Reading Stats split / rename (Bento 0.2.0 / bento-stats 0.2.0):**
  `plugins/bento-stats/` is a standalone non-home plugin (manifest id
  `org.example.bento-stats`, folder `/plugins/bento-stats/`, title `Bento
  Stats`) owning the full Stats UI (no Current book, no "Now reading", no
  cover, no progress bar). Bento removed `stats_screen.rs`/`stats_view.rs`,
  `Target::Stats` and the internal open/present/pending stats flow, but keeps
  the Home reading-pulse strip + hero (`StatsState` lives in `views.rs`).
  Bento discovery special-cases the plugin like Library and accepts the
  renamed `org.example.bento-stats`/`bento-stats` identity plus the legacy
  `org.example.reading-stats`/`reading-stats` alias for existing fixtures/cards
  (canonical id `bento-stats`, same default order after File Transfer,
  `Glyph::Stats` fallback, `Target::PluginApp`; reserved folder with another
  id gets `plugin:`). The pulse strip links/acts as a button only when the
  installed plugin passes its pre-launch DSN1 probe; absent or probe-failed it
  stays data-driven but static (no chevron/tap/focus/stats link/notice) — see
  the plugin-availability bullet below. A failed shortcut launch still shows
  the inline `Couldn't open Reading Stats` or manifest-label notice. Two top-level pages
  via shared segmented tabs: **Overview** (tiles/boxes/totals/flexible Mon–Sun
  bars filling to the 8 px bottom margin; `Sessions` box has no foot line, so
  no `valid sess...` ellipsis) and **Reading days** (one calendar card: Month /
  3 months / Year range pills, centered title + 56 px Previous/Next chevrons
  omitted at bounds, `N Reading Days` count, Mon–Sun header, ink-only cells
  and `Less [4 swatches] More` legend). Empty/loading/unavailable states hide
  tabs and show only eyebrow/date + honest card. Month = calendar month
  containing anchor (4–6 rows, ~54–56 px cells/5 px gaps, blanks for
  outside-month/future/out-of-ring days), clamp back to the month containing
  oldest ring day (`today - 370`). 3 months = 13-week window ending current
  week, offsets clamped 0..=3 (four full 13-week windows in the 371-day ring),
  latest/oldest Sep–Nov 2025 / Dec 2024–Mar 2025. Year = **12 calendar-month
  buckets** (4×3 tile grid Jan–Dec, large ink bucket + `N days`), not a
  paginated 13-week grid; bucket levels 0 / 1–7 / 8–19 / 20+ reading days
  (inspect legend `0 / 1-7 reading days / 8-19 reading days / 20+ reading
  days`), previous/next steps years clamped to years overlapping the ring
  (0..=1: 2025 current = 9 days, 2024 = 1 day in Nov). 13-week grids are 13×7
  with week-start date labels at the left: 88 px label column, 14–24 px
  horizontal / 2 px vertical gaps with >= 48 px column pitch so weekday/date
  labels stay readable on the larger device font (no `Oct...`/`M...`
  truncation), cells 30/29 px golden normal/no-date and 28/26 px device
  normal/no-date; 26–30 px no clipping.
  Ink-only invariant (user-approved exception): Reading days calendar cells
  and legend swatches use ordered **solid black/white 1-bit block dithering**
  densities aligned to the cell interior — 0 outlined paper, 1 ~25% sparse 2x2
  dots on a 4x4 grid (any positive reading under 15 min including sub-minute
  days), 2 ~50% 2x2 checkerboard (15–44 min), 3 ~75% dense inverse black with
  2x2 white holes (45+ min, not a solid square). Legend swatches use the exact
  same encodings; inspect thresholds remain `0 / under 15 min / 15-44 min /
  45+ min`. Drawn only as clipped solid black/white 2x2 block fills, never
  `Ink::Grey`/`LightGrey`/renderer grey/dots/half fills. This is a deliberate
  user-requested exception after hardware use (clearer level contrast than
  center dot/bottom half/solid) with a known e-ink ghosting tradeoff — all
  other Reading Stats UI stays solid/outlined, and Library/Bento keep their no
  grey/dither invariants; if hardware ghosting is unacceptable, revisit only
  with user approval. Keys: Back exits from either page; Up = Overview,
  Down = Reading days; Left/PageBack and Right/PageForward step older/newer on
  Reading days (clamped) and switch pages on Overview. Stats plugin
  layout/logo: `dither.rs`/`format.rs`/`heat.rs`/`layout.rs` pure host-tested,
  `device.rs` only system calls, inspect-only `.no-clock` and `.loading-hold`
  markers for no-date/loading goldens, root Back exits via `dismiss()`. Memory
  measured: bento-stats heap 4,456 B of `heap!(5120)` (+14%), stack 4,494 B
  of `stack!(5632)` (+25%, 5,644 B rounded), `app.bin` 61,652 B, asks 72,624 B,
  code 59,112 B, 32 walks / 17 goldens / 13 unit tests;
  Bento 0.2.0 heap 35,240 B of `heap!(38912)` (+10%), stack 4,516 B of
  `stack!(5120)` (+13%), `app.bin` 141,648 B, asks 186,016 B, code 137,148 B,
  173 walks / 113 goldens / 56 unit tests. Bento `full` and
  copied fixtures include a `reading-stats` plugin stub (no icon so goldens
  keep the glyph fallback); `no-reading-stats` and `probe-fail` cover
  absence/probe-failure (pulse non-interactive data-driven). Docs: root
  README/AGENTS, Bento README/CHANGELOG/PRD/TECH-SPEC/QA-REPORT addenda and
  `plugins/bento-stats/README.md` + CHANGELOG.
- **Bento Home plugin availability (finalized 0.3.0):** the reading-pulse
  strip remains data-driven from `reading_sessions.jsonl` without Bento Stats
  (same STREAK/TODAY/WEEK values and states) but has no right chevron or
  chevron padding, no tap interaction or keyboard focus stop, a non-button
  `text` inspect description without `opens="Reading Stats"`/`Open Reading
  Stats.`, and no launch notice on tap; a launchable Bento Stats plugin
  (pre-launch DSN1 probe passes) keeps the chevron and one focus/tap
  `button "Reading pulse"` opening the plugin with its probe/launch failure
  notice. The Reading Stats shortcut is still omitted when unavailable. The
  Library module requires Bento Library (installed + DSN1-valid):
  `entries::effective_modules` treats it off while keeping the persisted BENT
  module bit untouched so reinstall restores the preference; Home hides the
  module (tabs/box/rows/focus), Customize Modules keeps its order-slot row as
  an unchecked dashed disabled checkbox skipped by focus/tap (reorder arrows
  still work) with hint `Requires Bento Library` and effective `X of 2
  optional shown` count, and Preview keeps a dashed `Requires Bento Library`
  slot placeholder. When Bento Library is installed/valid but its CAT3
  cache is missing/corrupt/wrong-version/rebuild-marked, the module stays
  enabled with the existing `Library data unavailable` degraded UI/recents
  fallback. The Library shortcut is always present in its default position
  (optional, default visible): Bento Library plugin app when installed/valid,
  else `Target::Native(NATIVE_LIBRARY=1)` (`DSN_HOME_LIBRARY=1`) native system
  library fallback with label Library/`Glyph::Library`; both states share the
  same `library` id/hash so stored order/visibility/custom rename labels
  persist across install/remove; native launch failure shows inline `Couldn't
  open Library`. Current tree: 227 walks / 148 goldens (148 PNG +
  `.elements`), 72 app unit tests; added `no-library-customize`/`-tap`/
  `-keys`/`-reorder`/`-preview`, `library-corrupt-customize`,
  `probe-fail-pulse-stats`; removed obsolete `no-library-recent`/
  `no-library-pinned` walks/goldens and old `pulse-missing-stats` golden;
  `catalog-*` fixtures drop the Reading Stats stub and snapshot fixtures
  include Library/Reading Stats candidates.
- **Bento Shortcuts Boxed / settings tabs:** Bento Home's Shortcuts settings
  level (Shortcuts row gear) has segmented **Shortcuts | Settings** tabs;
  Settings holds a ≥56 px **Boxed** checkbox (default off) persisted in BENT
  v3 byte 13 bit 6 (legacy v1/v2/v3 decode off). Boxed is a paper-filled 2 px
  rounded outer outline (radius 15) with 2 px internal tile/row dividers and
  compact interior rows, balanced rows/equal widths, focused tiles solid
  black/white (not a black card); `layout::shortcut_box_geometry` drives
  Home/Preview/skeleton/hit-testing and shortens the module total. Tabs use
  shared segmented pills; touch taps and keyboard Left/Right/Confirm + Up/Down
  work from both tabs, Back/Done close from either.
