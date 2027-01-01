# Changelog

## 0.3.0

- **Renamed to Bento Firmware:** plugin folder, package, binary, icon,
  manifest id/title and screen chrome are now `bento-firmware` / **Bento
  Firmware** (`org.example.bento-firmware`). Install it under
  `/plugins/bento-firmware/`; copy an existing `/plugins/firmware/config.json`
  there to keep saved settings.
- Updated scenarios, goldens and documentation for the new name.

- **Progress modal for version checks:** checking updates now runs in the
  shared `dessen_ui::ProgressModal` with each channel as a step (`Version 1 of
  3` Stable, `2 of 3` Release candidate, `3 of 3` Nightly) at 33% increments;
  Wi-Fi connection shows a 0% "Connecting to Wi-Fi" stage.
- **Refresh icon button:** replaced the root **Check Versions** button with the
  shared refresh icon button inline in the header beside the title (matching
  Library; the glyph now lives in `dessen_ui::glyph`).
- **Refreshed docs and demo:** updated screenshots (root, Stable, Nightly,
  saved, plus the 33% progress modal), README, and the 60 s use-case demo video
  with the new modal check flow and refresh icon.
- **Detail skeleton:** opening a channel paints a header skeleton with
  placeholder metadata and action-button shapes before the full detail
  content, flushed to the panel first via `dessen_ui::frame::flush_painted`;
  the Nightly skeleton also includes description and changelog placeholders.
- **Faster Nightly scrolling:** the Nightly summary and changelog entries are
  pre-wrapped once into line spans with measured widths during detail
  preparation (matching XPUI's word wrap) and drawn by a lightweight
  `views::TextLines` node; scroll frames no longer re-wrap paragraphs or call
  font measurement per line. Measured eink-qemu swipe-to-refresh gap dropped
  from ~460 ms to ~100 ms (the panel refresh itself is unchanged); rendered
  screens and goldens match.

## 0.2.0

- **Shared data + shared UI chrome:** adopted repo-root `dessen-data`'s
  streaming JSON parser (`src/json.rs` removed; 256-byte ranged reads through
  `dessen_data::json::stream`) and `dessen-ui`'s shared status strip and
  Bento-style back/title/rule header on the root and pushed channel screens,
  plus a dedicated bottom hint-line layout reserving the host button-hint band.
  Goldens and screenshots were refreshed intentionally for the new chrome; 32
  screen walks and 11 host unit tests pass. Budget: measured asks 96,176 B /
  code 75,272 B (budget 96,160 / 75,256 + 256 B slack), heap peak 9,952 B /
  stack peak 2,040 B (`heap!(12,288)`, `stack!(2,816)`, `APP_MEM=131072`).
  Source builds use sibling `../../crates/*` path deps (need repo checkout; built
  card folder stays self-contained).
- **Automatic device detection:** the plugin identifies the reader model from
  dessen device facts (panel size, safe-area insets, touch/PSRAM and
  frontlight warm/cool channels) and applies the matching site id without the
  Device row or picker. X4 Pro, X4 Classic, Paper Mono, Picco, EEGO A4,
  WS397 and OnePage are detected directly (the `x4` X4/X3 id is mapped for
  its panel profile; non-PSRAM X4/X3 boards remain excluded by the manifest).
  Sticky vs Metalio E-Ink 4 (identical to the plugin runtime) and unknown
  boards use a saved `config.json` device or a one-time picker fallback.
- **Nightly summary:** parses the top-level `summary` from
  `/api/build/latest` (capped at 4 KiB) and displays it above the CHANGELOG
  heading on the Nightly screen. Heap raised to 12,288 B for a full live
  summary; budgets updated.
- **Root back arrow:** the root title bar now shows the same top-left back
  arrow as Library; tapping it leaves the plugin to Plugins (plain Back still
  exits too). Raised the stack to 2,816 B for the bar's back-arrow path.
- **Demo video:** added the 68 s 1080p `eink-qemu` use-case walkthrough to
  `README.md` (inline GitHub attachment plus
  `screenshots/firmware-0.2.0-usecases.mp4`).

## 0.1.0

- Native dessen + XPUI Bento Firmware replacing the old web plugin:
  on-device Wi-Fi, Stable / Release candidate / Nightly channels, device
  picker for all ten site ids, editable download folder with the old
  `config.json` shape, direct downloads to the SD card with progress/error/
  cancel states, streaming metadata parsing, and the scrollable Nightly
  changelog.
- RoundedRaff-matched screen styling: solid black rounded-20 selected row
  cards with white text, 20 px side margins, 6 px row gaps, bold titles,
  clean white rows, an uppercase outlined Nightly changelog heading chip and
  small-face changelog text.
- Screen walks with fabricated network fixtures, goldens, and host unit tests
  for the pure parsing/config rules.
- Verified on the X4 Pro emulator with the RoundedRaff theme and live HTTPS:
  channel checks, the Nightly changelog (including scrolling), and a real
  nightly download saved to `/firmware/crosspoint-20261225-bc9d22c-x4pro.bin`
  (5,336,224 bytes). Emulator screenshots are in `screenshots/`.
