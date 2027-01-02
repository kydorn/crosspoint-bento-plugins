# dessen-ui

Small shared XPUI/dessen UI primitives and opinionated components for the
plugins in this repo, lifted from Bento Home's shared pieces. `#![no_std]` +
`alloc`, `#![forbid(unsafe_code)]`, no device calls, solid ink/paper only
(never grey/dither). Solid black is reserved for interaction emphasis
(focused/selected rows, primary action buttons, selected tabs); non-interactive
status/info cards use paper cards with a 2 px rounded outline and black
icon/text. Plugin screens are not migrated to the new opinionated components
yet (`docs/design/DESIGN-PATTERNS.md` §14 records the migration map).

## Text truncation policy

Several shared primitives can cut text when given a width: `draw_text` /
`draw_truncated` (single line + ellipsis), `draw_centered` /
`draw_centered_padded` / `draw_centered_x`, `wrap_two_lines` (two-line + ellipsis),
`SectionCaption` (up to two wrapped lines, ellipsis beyond), `ProgressModal`
(eyebrow/stage via `draw_truncated`, title via two-line wrap), `ListRow`
(title/subtitle via `draw_text`), `ActionButton` (label via `draw_text` with
`width - 8`), and the pager footer width clamp. Truncation is **only** for
dynamic/user-provided content that can genuinely be arbitrarily long (book
titles, series, authors, long user-supplied names/descriptions, third-party
plugin manifest titles/descriptions). Static product/UI copy (tabs, buttons,
pills/badges, captions, footer/readout, hints, cards, notices, version/status
lines, modal labels/stages, accessibility strings) must fit or wrap in full at
480×800 device metrics; our own Bento plugin names must never ellipsize. If
static copy would truncate, fix the layout or copy — see
`docs/design/DESIGN-PATTERNS.md` §1/§7/§12 for the non-negotiable rule.

## Modules

- `button`: `ActionButton`/`ActionKind::{Primary, Outline}` — 56 px pill
  (radius 20), solid black/white Primary vs paper/black Outline, focused inset
  ring, disabled outlined state, centered bold label, `action_rect`, and
  inspect `button` metadata (`label`, accessible label, `style`, `focused`,
  `disabled`). Solid-black Primary is for interactive primary actions only.
- `detail`: `detail_status_y`, `detail_status_tick_rect`,
  `draw_detail_status` (12 px tick centered in status line, 8 px gap below
  version), `detail_action_layout`/`DetailActionLayout` (Open outlined +
  Update solid, full-width primary Open, self Update only, no actions for self
  current, static not-installed hint card only), and `draw_detail_hint`.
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
  `draw_header` inspect descriptions. Also `HeaderChrome` (`Node`/`View`) and
  `HeaderAction`: shared status+header+Back plus up to 4 optional plain
  trailing icon actions (`.refresh(message)` built-in black `draw_refresh_icon`
  glyph, or `.plain(label, message, draw)`), each a 56 px touch target that
  declares `Trigger::Message`, inspects as `button "<label>" style=icon
  focused=no`, and never draws a focus background or enters keyboard focus.
- `list`: `ListRhythm`/`BENTO_RHYTHM` (22/16/14/6/22 spacing, 28 effective
  row-bottom→caption), `SectionCaption` (quiet uppercase small-bold hairline
  caption, 1 px rule, multi-line `TwoLines` safe, ellipsis beyond two lines
  only for dynamic labels — static headings must fit/shorten; `heading`
  inspect), plus
  `ListRow`/`RowDescribe` and 96 px icon-row primitives (`ROW_H`, radius 20,
  56×56 white radius-8 focus tile behind the black icon, 12 px checkmark,
  chevron, `draw_list_row`, `fill_row_card`, `fill_icon_focus_tile`,
  `row_icon_box`, `row_text_box`, `row_chevron_rect`). Solid-black focused
  cards are only for interactive rows; non-interactive status cards stay
  outlined paper.
- `pager`: `Pager`/`PageWindow`, `position_text` (`shown/total <plural noun>`,
  always plural, hidden for total 0), `fixed_page_capacity` (complete rows
  only), `page_for_row` (focus crossing), `page_forward`/`page_back` (canonical
  page walk + clamp), footer helpers (`footer_band_height`, `viewport_bottom`,
  `footer_rect`, `footer_placeholder_rect`, `draw_footer_position`,
  `draw_footer_placeholder`).
- `progress`: generic presentation-only `ProgressModal` (`Node`/`View` over
  any message type) with `ProgressModalData` (operation, optional
  `ProgressStep`, title, stage, optional percent): full-screen scrim, centred
  rounded white card, eyebrow with optional step counter, two-line wrapped
  title (ellipsis for dynamic third-party plugin titles only; static
  operation/stage/percent copy must fit in full), stage/percent row and
  outlined progress bar when a percent is given, or a shorter indeterminate
  card with just the stage when `percent` is `None`, plus inspect `progress`
  description.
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
plugin's riscv target/flags). Run from this folder (32 host unit tests; 37
with `--features inspect`, including inspect-metadata tests via XPUI's
`testing` host):

```sh
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo clippy --all-targets --locked --features inspect -- -D warnings
cargo test --locked
cargo test --locked --features inspect
```

CI runs these in the `shared-crates` lint matrix with
`working-directory: crates/dessen-ui`. Plugins consume this crate through
workspace path deps (`../../crates/dessen-ui`), so plugin source builds require
the full repo checkout; staged card folders under `build/plugin/<app>/` stay
self-contained.
