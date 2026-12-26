# dessen-plugins — agent guide

Dessen plugins (apps) for CrossPoint Reader, written in Rust on
[XPUI](https://github.com/XPUI-Framework/xpui-framework) and built with
[dsn](https://github.com/Free-Ink/dessen-cli). Currently one plugin:
[`library/`](library/) (Library app for the Xteink X4 Pro, requires PSRAM).

Each plugin is a self-contained app folder in the `dsn new` layout: its
manifest (`app.json`) and icon, `dsn.toml`, `Cargo.toml`, `src/`, `tests/`
(scenarios, goldens, fixtures, unit tests), tools, screenshots, README and
CHANGELOG. `dsn check`, `dsn build` and `dsn test` work from inside a plugin
folder. Keep one `.github/workflows/` at the repo root (it currently runs for
`app: library`).

## References (read these before changing an app)

The upstream projects are under heavy development; read the current docs or
source on their `main`/`master` branch rather than relying on memory.

| Topic | Where |
|---|---|
| Dessen runtime, C examples, API source of truth | [Free-Ink/dessen](https://github.com/Free-Ink/dessen) · [writing-apps.md](https://github.com/Free-Ink/dessen/blob/master/docs/writing-apps.md) · [drawing-icons.md](https://github.com/Free-Ink/dessen/blob/master/docs/drawing-icons.md) · [renderer-differences.md](https://github.com/Free-Ink/dessen/blob/master/docs/renderer-differences.md) |
| Screen standards (bar, back arrow, buttons, words, layout, e-paper) | [writing-apps.md § Screen standards](https://github.com/Free-Ink/dessen/blob/master/docs/writing-apps.md#screen-standards) |
| `dsn` commands, config, installing | [dsn.md](https://github.com/Free-Ink/dessen-cli/blob/main/docs/dsn.md) · [configuration.md](https://github.com/Free-Ink/dessen-cli/blob/main/docs/configuration.md) · [installing.md](https://github.com/Free-Ink/dessen-cli/blob/main/docs/installing.md) |
| Screen tests: walks, checks, goldens, standards | [scenarios.md](https://github.com/Free-Ink/dessen-cli/blob/main/docs/scenarios.md) |
| CI action | [dessen-test action.yml](https://github.com/Free-Ink/dessen-cli/blob/main/actions/dessen-test/action.yml) |
| XPUI framework: concepts, API, writing components | [xpui-framework](https://github.com/XPUI-Framework/xpui-framework) · [docs/README.md](https://github.com/XPUI-Framework/xpui-framework/blob/main/docs/README.md) · [writing-a-component.md](https://github.com/XPUI-Framework/xpui-framework/blob/main/docs/writing-a-component.md) · [docs/reference.md](https://github.com/XPUI-Framework/xpui-framework/blob/main/docs/reference.md) |
| XPUI component skill and list/waiting patterns | [skills/xpui-components/SKILL.md](https://github.com/XPUI-Framework/xpui-framework/blob/main/skills/xpui-components/SKILL.md) · [waiting-and-lists.md](https://github.com/XPUI-Framework/xpui-framework/blob/main/skills/xpui-components/waiting-and-lists.md) |
| XPUI on dessen: backend, system calls, heap/stack, coverage | [xpui-dessen README](https://github.com/XPUI-Framework/xpui-backends/blob/main/dessen/README.md) · [system.md](https://github.com/XPUI-Framework/xpui-backends/blob/main/dessen/docs/reference/system.md) · [coverage.md](https://github.com/XPUI-Framework/xpui-backends/blob/main/dessen/docs/coverage.md) |
| XPUI chrome components/theme | [xpui-chrome docs/components.md](https://github.com/XPUI-Framework/xpui-chrome/blob/main/docs/components.md) |
| Reference XPUI apps, test setup, app guide | [dessen-apps/AGENTS.md](https://github.com/Free-Ink/dessen-apps/blob/main/AGENTS.md) · [docs/xpui-apps.md](https://github.com/Free-Ink/dessen-apps/blob/main/docs/xpui-apps.md) · [tests/xpui/README.md](https://github.com/Free-Ink/dessen-apps/blob/main/tests/xpui/README.md) |
| Our Library plugin internals (CLX1 index, fast scan, UI, screenshots) | [`library/README.md`](library/README.md) · [`library/CHANGELOG.md`](library/CHANGELOG.md) |

Reference app examples in
[dessen-apps/apps/xpui](https://github.com/Free-Ink/dessen-apps/tree/main/apps/xpui):

| App | Use it for |
|---|---|
| `hello` | smallest XPUI app; heap/stack and `main!` |
| `dice`, `lightsout`, `sudoku` | drawing, keys/touch, custom boards, unit tests |
| `nook` | the reference for screen standards, touch flows, back arrow, help screen |
| `minimal`, `home` | home launchers (`"home": true`, `App::keep_root()`) |
| `readstats` | PSRAM app, data/log parsing, network sync fixture, host unit-test workspace |
| `library` (here) | custom drawing/Node views, streaming SD reads, tabs/grouping/collapse/picker/search, PSRAM memory budget, real-firmware screenshots |

`dsn new <name>` makes a fresh XPUI app that already builds and passes `dsn
check`; use it as the baseline, then match this repo's layout (`<plugin>/` at
the root, tests and screenshots inside the plugin, one root `.github`).

## Creating a new plugin

1. **Manifest (`app.json`)**: `title`, `description`, reverse-DNS `id`,
   `version`, `authors`, `icon` (beside it), optional `website`. Add
   `"requires": ["psram"]` only if the app cannot fit/run on non-PSRAM boards,
   `"requires": ["touch"]` if it needs touch; add `"home": true` only for a
   home launcher (otherwise it is launched from Home → Plugins).
2. **Cargo layout**: each plugin has its own `[workspace]` with itself and
   `tests/unit` (see `library/Cargo.toml`), `xpui` (git `main`) and
   `xpui-dessen` (git `main`), `inspect = ["xpui/inspect",
   "xpui-dessen/inspect"]`, `unsafe_code = "forbid"`, release profile
   `opt-level = "z"`, `lto = true`, `codegen-units = 1`, `panic = "abort"`.
   Commit `Cargo.lock`; pin Rust via `rust-toolchain.toml` (1.100.1,
   `riscv32im-unknown-none-elf`, `llvm-tools`). `Cargo.toml` carries the
   memory budget under `[package.metadata.dessen.budget]`.
3. **`.cargo/config.toml`**: target `riscv32im-unknown-none-elf`, linker
   script `dessen.ld`, `--defsym=APP_MEM=...` and `APP_STACK=8192`,
   `--cfg xpui_static_host`, `--icf=all`,
   `-C llvm-args=-inline-threshold=23`. Non-PSRAM apps must fit 61,440 B;
   PSRAM apps raise `APP_MEM` (library uses 256 KiB; readstats uses 128 KiB)
   and declare `requires: ["psram"]`. Do not add `local.toml` to git.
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
   the app; a pushed screen needs a visible top-left back arrow. For a header
   back arrow in our custom views use `NavigationScreen::back_button(true)`
   and keep contextual Back (dialogs/search/collapse) before exiting. Label
   controls with `Description`/`.describe(...)` or `xpui::describe!` for
   tests.
6. **Small and fast**: no `format!` (use `xpui::join!`), avoid 64-bit division
   and per-cell interactions (use `CellGrid`), keep images small, don't dither
   large areas, cache/reuse buffers, and handle allocation failure without
   failing the screen (library hides Series or falls back to per-book reads).
   Heaps/stack must be a multiple of 256 B, at least peak + 10% and at most
   peak + 50% (measured by `dsn test --peaks`); `dsn check` enforces it.
   `dsn report --update-budget` writes the budget lines; `dsn check` fails when
   bytes grow past budget + slack.
7. **Device access**: only through `xpui_dessen::system` (`dsn_fs_read_at`,
   `dsn_fs_write`, `dsn_fs_app_dir`, `dsn_recents`, `dsn_text_input`,
   `dsn_open_book`, network, clock, device info, etc.). Storage paths for card
   data are absolute (`/.crosspoint/...`); app-local settings live in the app
   folder from `dsn_fs_app_dir`. Ranged reads (`dsn_fs_read_at`) handle files
   larger than RAM. Opening a book/other system screen ends the app.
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
   (`target = "host-tuple"` in its `.cargo/config.toml`), no renderer needed;
   cover parsing, sorting, folding, config, scanning, recents, etc. Run
   `cargo test` there. Keep lib `#![forbid(unsafe_code)]`; tests can avoid
   device APIs by keeping them in `device.rs`/views.
10. **Docs/assets**: update the plugin `README.md` (behaviour, build/test
    commands, limits) and `CHANGELOG.md`; put screenshots under
    `<plugin>/screenshots/` and link relative paths (never `/tmp`). Add the
    plugin to the root `README.md`, and update `.github/workflows/` app path
    when adding another plugin.

## Build, test and delivery

Run from the plugin folder (`cd library`):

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
`Free-Ink/dessen-cli/actions/dessen-test@main` with `app: <plugin>` and runs
formatting/clippy/unit tests per plugin.

### Real firmware on the X4 Pro emulator

`dsn run` can drive CrossPoint's firmware in `eink-qemu` with a FAT card image:

```sh
dsn run --board x4pro --firmware /path/to/crosspoint-reader/.pio/build/x4pro \
  --emulator /path/to/eink-qemu/qemu/bin/eink-qemu --card card.img \
  --headless --no-wifi ready shot:root touch:X,Y wait-screen shot:title
```

Build the card with `eink-qemu sd new` + `eink-qemu sd put`, put the plugin
folder at `/plugins/<app>/`, and set `/.crosspoint/settings.json` with
`"pluginsEnabled": 1` (and `"uiTheme": 3` for RoundedRaff). `--firmware` names
a CrossPoint build with the dessen runtime (and plugins enabled) on the host.
Launch the app from Home → Plugins. Screenshots from the emulator or dsn
goldens are copied into `<plugin>/screenshots/`; the simulator/goldens are not
a substitute for the human's hardware check.

## Platform facts and gotchas learned from Library

- **Ghosting:** Dessen's host refreshes app frames fast and XPUI/dessen exposes
  no clean/full refresh mode (`dsn_refresh` has no mode); an app cannot ask for
  a ghost-clearing refresh on unchanged firmware. Avoid persistent dithered
  fills (`Ink::Grey`): use white outlined chips/frames with bold text and solid
  black only for focus/selection/active tabs. Large solid black cards can
  still ghost; an app-only polish is a lighter selection indicator. Do not
  rely on firmware changes — plugins must run on the existing Dessen runtime.
- **Fonts:** dsn goldens render with FreeInk's real framebuffer and desktop
  fonts, which are ASCII-only; non-ASCII glyphs show as boxes in goldens while
  device fonts render them. Test accented folding/search behaviour in host
  unit tests, not by trusting golden text.
- **ASCII/device data:** CrossPoint's library index (`/.crosspoint/library.idx`,
  CLX1 v2/v4) is app-specific to `library/`; v4 is needed for Series. The
  index stores each blob length in one byte (255-byte cap). Document such
  format limits in the plugin README instead of working around them.
- **No destructive surprises:** Back on the root screen exits to Home; pickers,
  search and collapsed groups consume Back first where applicable. Long-press
  needs a touch hold/`DSN_EV_HELD`; scenario tests have no held-key event, so
  cover long-press with `@@Label` holds and emulator checks.
- **Keep references out of git:** temporary checkouts/artifacts under `/tmp`
  are not deliverables; close/link real files in the repo.
