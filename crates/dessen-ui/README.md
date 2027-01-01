# dessen-ui

Small shared XPUI/dessen UI primitives for the plugins in this repo, lifted
from Bento Home's shared pieces. `#![no_std]` + `alloc`, `#![forbid(unsafe_code)]`,
no device calls, solid ink/paper only (never grey/dither).

## Modules

- `frame`: `flush_painted()`, which hands the frame already painted to the
  panel mid-work through a clip-suppressed XPUI `Popup::show`.
- `geometry`: neutral `RectI`/rect helpers and three-zone column split.
- `glyph`: solid-ink drawing helpers (`draw_text`, rounded outlines, back
  arrow, pencil, flame, chevrons, sliders, lock, book, settings gear, refresh
  icon and the compact 12 px finished-book checkmark:
  `CHECKMARK_W`/`CHECKMARK_H = 12`,
  `checkmark_strokes` and `draw_checkmark`). Built-in glyphs only;
  manifest-bound plugin icons and icon caches stay in the apps.
- `header`: shared Bento-style pushed/root header — top status strip, 30 px
  3-stroke back arrow in a 56 px `Trigger::Back` target, bold title, 1 px rule,
  trailing-control reservation (`header_layout_with_trailing`) and
  `draw_header` inspect descriptions.
- `progress`: generic presentation-only `ProgressModal` (`Node`/`View` over
  any message type) with `ProgressModalData` (operation, optional
  `ProgressStep`, title, stage, optional percent): full-screen scrim, centred
  rounded white card, eyebrow with optional step counter, two-line wrapped
  title, stage/percent row and outlined progress bar when a percent is given,
  or a shorter indeterminate card with just the stage when `percent` is `None`,
  plus inspect `progress` description.
- `status` / `status_font`: native CrossPoint-matched top status strip
  (panel top 10, height 20, 22 px inset): 24-hour clock, battery percent +
  16×12 glyph with 2×6 nub, floored fill and charging bolt; unknown battery
  hides both, unset clock leaves the time blank. Ubuntu 8 `SMALL_FONT_ID`
  masks are embedded from CrossPoint's `ubuntu_8_regular.h`.
- `tabs`: segmented pill tab geometry/drawing — 56 px touch row, 40 px
  2 px-outlined outer pill, 4 px inner inset, dynamic visible count (1..=4),
  active solid black inner pill with white text, optional active
  `TabDirection` ascending/descending triangle, solid ink/paper focus rings.
- `text`: `Clock`, date/greeting labels, `Buf`, duration/count/progress
  wording, `progress_fill`, the shared two-line `wrap_two_lines`/`TwoLines`
  title wrap with ellipsis, and `push_u32` (re-exported from `dessen-data`).

Attribution: sources are Bento Home/CrossPoint/XPUI shared primitives; each
module preserves its CrossPoint/XPUI attribution comments. No plugin icons
are defined here. The crate depends on `dessen-data` (path `../dessen-data`)
and `xpui` (git `main`, `engine` feature); the `inspect` feature forwards
`xpui/inspect` and plugin manifests forward `dessen-ui/inspect` into their
test builds.

## Build, test and lint

This crate is standalone: it has its own `Cargo.toml`, committed `Cargo.lock`,
`.cargo/config.toml` (`[build] target = "host-tuple"`), `rust-toolchain.toml`
(1.100.1, rustfmt + clippy) and `.gitignore`. There is no root Cargo workspace.
Its config/toolchain apply only when Cargo runs with this folder as cwd; do not
run `--manifest-path crates/dessen-ui/Cargo.toml` from a plugin folder or the
repo root (Cargo reads `.cargo/config.toml` from cwd and would inherit the
plugin's riscv target/flags). Run from this folder (18 host unit tests):

```sh
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo clippy --all-targets --locked --features inspect -- -D warnings
cargo test --locked
```

CI runs these in the `shared-crates` lint matrix with
`working-directory: crates/dessen-ui`. Plugins consume this crate through
workspace path deps (`../../crates/dessen-ui`), so plugin source builds require
the full repo checkout; staged card folders under `build/plugin/<app>/` stay
self-contained.
