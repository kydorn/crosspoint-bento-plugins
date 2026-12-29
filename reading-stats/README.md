# Reading Stats

A standalone [dessen](https://github.com/Free-Ink/dessen) plugin for the Xteink
X4 Pro (480×800 e-ink, PSRAM), written in Rust on
[XPUI](https://github.com/XPUI-Framework/xpui-framework). It owns the full
Reading Stats screen split out of Bento Home: the shared native status strip +
back/title/rule header, two top-level pages (**Overview** and **Reading days**)
via shared `dessen_ui` segmented tabs, and a readable calendar-style Reading
days card with Month / 3 months / Year ranges. There is **no current-book
strip, cover or progress bar**; the current-book hero stays in Bento Home.

It is a normal plugin launched from **Home → Plugins** (no `"home": true`):
Bento Home also discovers it like Library and puts its **Reading Stats**
shortcut in the default order; tapping Bento's Home reading-pulse strip opens
this plugin (or shows `Couldn't open Reading Stats` when it is not installed or
fails its pre-launch probe).

![Reading Stats Overview](screenshots/reading-stats-full.png)
![Reading Stats Reading days Month](screenshots/reading-stats-reading-days-month.png)
![Reading Stats Reading days 3 months](screenshots/reading-stats-reading-days-3m.png)
![Reading Stats Reading days Year](screenshots/reading-stats-reading-days-year.png)
![Reading Stats empty](screenshots/reading-stats-empty.png)
![Reading Stats Reading days without device date](screenshots/reading-stats-reading-days-no-date.png)

The screenshots above are **dsn screen-test golden captures** over fabricated
fixtures (480×800, 1-bit), not emulator/hardware captures; additional
`reading-stats-books-worth.png`, `reading-stats-large-stats.png` and
`reading-stats-no-date.png` illustrate those states.

## Behaviour

- **Header:** shared `dessen_ui` top status strip (Ubuntu 8 clock/battery
  masks/geometry, charging bolt, unknown battery hides both, unset clock leaves
  time blank) + 56 px header with 3-stroke back arrow, bold **Reading stats**
  title and 1 px rule. Tapping the back target or pressing Back exits the root
  app from either page (tabs are not modal). `inspect` builds report
  `bar "Reading stats" pushed=yes` and `button "Reading stats" role=back`.
- **Top-level tabs:** when stats are ready, a 56 px shared `dessen_ui`
  segmented pill row switches **Overview** / **Reading days** (active solid
  black with white label, `focus=none`; hit targets span the 56 px row). Touch
  taps select a tab; keys Up/Down jump to Overview/Reading days, and Left/Right
  (or PageBack/PageForward) switch pages on Overview. Tabs are hidden in
  empty/loading/unavailable states so there is no fake or navigable empty
  calendar: only the eyebrow/date and honest message card appear.
- **Eyebrow/date:** `This week · Mon 24 Nov` when the clock is valid; with an
  invalid/unset clock the quiet **Device date unavailable** note is shown and
  day math anchors to the newest valid session day.

### Overview page

- **Tiles:** Current streak black tile (current streak in days + `Best: N days`);
  outlined Books tile shows `About N books` (completions `to == 10000`
  deduplicated by `doc`, cap 64, `About 64+ books` overflow) or
  `Books' worth` = positive `(to - from)` basis points / 1000 in tenths
  (`1.6` + `books`), with the foot `estimated from reading progress`.
- **Boxes:** `Min today`, `Weekly min` and `Daily avg` (`min per day`, week
  minutes / 7 floor) with their units.
- **Totals row:** three outlined boxes `Total time` (`all sessions`),
  `Sessions` (`valid sessions`) and `Avg session` (`per session`). Total time
  is `format::format_total_time`: saturating all-time seconds across every
  valid session including days older than the 371-day ring, shown as `0 min` /
  `<1 min` / `45 min` / `5h 18m`; Sessions is `valid_sessions`; Avg session is
  `total_seconds / sessions.max(1)` (`0 min` for no sessions, `<1 min` for
  positive sub-minute averages, otherwise floor minutes like `19 min`).
- **Weekly bars:** outlined flexible card titled `Minutes per day` with
  `Week total: N min`, seven Monday–Sunday bars with values and weekday labels
  (future days 0, bar tracks scaled to the week maximum). It consumes the
  remaining height after the fixed tiles/boxes/totals so the ready Overview
  reaches the 8 px bottom margin on 480×800 (tracks grow with the card; with
  the device-date note it shrinks by one small line while still filling to the
  bottom without clipping). There is no heat map on Overview.

### Reading days page

One outlined card fills the body below the tabs/eyebrow and holds the whole
calendar experience:

- **Range pills:** shared segmented tabs styled as a range selector with
  **Month** (default) / **3 months** / **Year**, 56 px hit row.
- **Title row:** centered bold title — calendar month (`November 2025`) for
  Month, ASCII range label (`Sep - Nov 2025`, `Dec 2024 - Mar 2025`) for the
  13-week ranges — with 56×56 outlined chevron buttons **Previous** (older) and
  **Next** (newer). A chevron is omitted at its range bound; key presses at a
  bound are clamped no-ops. Each range keeps its own offset while switching
  ranges.
- **Count line:** `N Reading Days` (`1 Reading Day`) counting level > 0 cells
  inside the displayed window/ring/non-future cells. Year also shows the right
  aligned page indicator `Page N of 4`; 3 months shows the range label only.
- **Weekday header:** Mon Tue Wed Thu Fri Sat Sun aligned over the grid columns.
- **Calendar heat grid:** large square ink-only cells, Monday-first:
  - **Month:** the real calendar month containing the anchor (`today` back 0
    months), 4–6 rows; leading/trailing days outside the month, future days and
    out-of-ring days are omitted (blank). Cells are ~54–56 px on 480×800 and
    the narrow 466 device, 5 px gaps.
  - **3 months:** a 13-week (13 row × 7 col) window ending with the current
    week; **Year:** the last 52 weeks split into four fixed 13-week pages (page
    4/4 = latest/default, page 1/4 = oldest). 13-week grids use 14 px column
    pitch gaps / 2 px row gaps with week-start date labels at the left of each
    row (`Sep 1`, `Sep 8`, …), keeping cells 30 px (29 px no-date) at golden
    480×800 and 28 px (26 px no-date) at device 466×788 without clipping;
    outside-ring and future cells stay blank.
- **Ink-only dithering levels:** every cell (and legend swatch) is outlined
  paper plus ordered **solid black/white 1-bit block dithering** across the
  interior (the same 2x2-pixel blocks aligned to each cell's inner origin;
  never `Ink::Grey`/`LightGrey`, renderer grey, dots, half fills or solid
  squares):
  - **0** no reading — outlined paper cell (no interior ink)
  - **1** any positive reading under 15 min (including sub-minute days) —
    outlined cell with ~25% sparse dither: 2x2 black dots on a 4x4 grid
  - **2** 15–44 min — outlined cell with ~50% checker: 2x2 black/white
    checkerboard blocks
  - **3** 45+ min — outlined cell with ~75% dense dither: black interior with
    2x2 white holes on a 4x4 grid (visibly dark, not a solid square)
  The same encodings render at 14 px legend swatches (12 px interior), 26–30 px
  13-week cells and ~54–56 px Month cells; clipped 2x2 block fills are the only
  drawing calls (level 3 paints the interior once then punches white holes).
  Dithering is the deliberate user-requested exception to the otherwise
  solid/outlined UI; watch e-ink ghosting on hardware. Levels come from the
  existing 371-day ring exposed compactly as
  `ReadingSummary::read_days` (`ReadingDays`, 2 bits per day) in
  `dessen_data::reading`; thresholds are 15 min and 45 min.
- **Legend:** footer `Less [4 swatches] More` centered at the bottom of the
  card, using the exact same four cell encodings; the inspect-only description
  of the legend area carries the exact thresholds
  `0 / under 15 min / 15-44 min / 45+ min`.
- **Range bounds and stepping:**
  - **Month:** Previous steps one calendar month older; Next steps one month
    newer. Clamped from the month containing the anchor back to the month
    containing the oldest ring day (`today - 370`); with the fixed test anchor
    Mon 2025-11-24 that is Nov 2024 (Next is omitted now, Previous omitted
    there; leading out-of-ring days are blank).
  - **3 months:** Previous/Next step 13-week windows, clamped 0..=3 (four full
    13-week windows inside the 371-day ring). Latest = Sep - Nov 2025, one
    back = Jun - Aug 2025, oldest = Dec 2024 - Mar 2025.
  - **Year:** Previous/Next step the four fixed 13-week pages, clamped page
    1..=4 (default 4, latest Sep - Nov 2025; page 3 = Jun - Aug 2025; page 1 =
    Dec 2024 - Mar 2025).
- **Keys:** Back exits the app from either page; Up = Overview; Down = Reading
  days; on Reading days Left/PageBack = Previous (older) and
  Right/PageForward = Next (newer), clamped at bounds. On Overview Left/Right
  switch to Overview/Reading days.
- **States:** missing/0-byte log or zero valid sessions → **No reading sessions
  yet** / `Sessions appear after you read a book.`; unreadable log, first-read
  error other than `-2`/empty, mid-stream read error or non-empty stream with no
  valid complete lines → **Reading history unavailable** / `Could not read the
  reading history.`; the loading frame shows **Loading reading stats** /
  `One moment`. No fabricated zeros or numbers.

## Data, cache and limits

- Streams `/.crosspoint/reading_sessions.jsonl` in 2 KiB ranged reads with
  bounded memory: per-line validation (`start` `946_684_800..=0xf000_0000`,
  `secs` `1..=604_800`, `tz` clamped `-720..=840`, `from`/`to` clamped
  `0..=10000`, `doc` string 64 B, malformed/missing-time lines skipped, lines
  > 512 B skipped until newline, bytes after the final newline ignored). No
  whole log is loaded; no EPUB or catalogue scan happens.
- The incremental **BTS1 v2** checksummed cache (`stats.cache`, 2,062 B in the
  plugin's own app folder) is shared through
  `dessen_data::reading::load_stats_with_cache`: the device edge only supplies
  ranged log read + app-folder cache read/write callbacks. It stores the tally
  (including saturating all-time `total_seconds` across all valid sessions,
  even older than the 371-day ring), log offset through the last complete
  newline, 32-byte prefix/tail FNV-1a hashes and clock day (or no-clock
  marker). On startup the prefix/tail and clock day must match (no mtime API);
  only appended bytes are parsed and the cache is rewritten when that offset
  advances. Missing, corrupt, truncated, mismatched, clock/day-changed,
  old v1 cache or read-error cases fall back to a full stream parse and repair
  the latest cache; empty/unavailable logs write no cache. The log itself is
  never modified. BTS1 v2 is shared with Bento Home (same format/path rules).
- **Limits:** 371-day reading-days ring (oldest Month is the month containing
  the oldest ring day; out-of-ring cells blank; 3 months / Year expose four
  full 13-week windows inside the ring); 512 B max accepted session line; 64
  capped completion hashes; append-only log assumption (no mtime/stat API);
  480×800 panel layout (the layout unit tests cover golden 480×800 and device
  466×788 metrics with/without the date note and exact Month and 13-week cell
  bounds).

## Install and build

```sh
dsn build
# stages build/plugin/reading-stats/{app.bin,manifest.json,reading-stats.png}
```

Copy that folder to the SD card as `/plugins/reading-stats/`. Enable
**Plugins** in CrossPoint Settings, then launch **Reading Stats** from
Home → Plugins (or through Bento Home's discovered Reading Stats shortcut /
reading-pulse strip when Bento Home is the active Home Launcher). It requires
PSRAM (`"requires": ["psram"]`) and the dessen runtime; no firmware changes
are required. If Bento Home is installed, installing this plugin adds its
shortcut back in the same default order/glyph/label; with it absent Bento
shows no Reading Stats tile and the pulse tap shows `Couldn't open Reading
Stats`.

### Test and verification commands

```sh
cd reading-stats
dsn check
dsn build
dsn test
dsn test --peaks
dsn report
dsn report --update-budget
cargo fmt --check
cargo clippy --release -- -D warnings
cargo clippy --release --features inspect -- -D warnings
(cd tests/unit && cargo clippy --all-targets -- -D warnings && cargo test)
```

The shared crates run from their own folders:

```sh
(cd crates/dessen-data && cargo fmt --check && cargo clippy --all-targets --locked -- -D warnings && cargo test --locked)
(cd crates/dessen-ui && cargo fmt --check && cargo clippy --all-targets --locked -- -D warnings && cargo clippy --all-targets --locked --features inspect -- -D warnings && cargo test --locked)
```

Fixtures live under `tests/fixtures/` (generated deterministically by
`python3 tools/gen_fixtures.py` alongside `reading-stats.png`):
`full` (all heat levels: earlier 10-min days `Earlier 0..4` and 2024-11-25
10-min `A Year Ago` at level 1, 20/30-min days at level 2, 45/60-min days at
level 3, empty days level 0; 4-day streak / best 5, 45 min today, 2 books,
11 sessions / 3h 35m total / 19 min average; at the fixed anchor Mon
2025-11-24: Month Nov 2025 = 4 Reading Days, Oct 2025 = 5, oldest Nov 2024 =
1; 3 months/Year latest Sep - Nov 2025 = 9 Reading Days, Jun - Aug 2025 = 0,
Dec 2024 - Mar 2025 = 0),
`session-books-worth`, large-stats (123 days, 318 min), `long-log` (1,050
sessions), `no-sessions`, `empty-sessions`, `corrupt-sessions`,
`stats-cache-valid`, `stats-cache-append` and `stats-cache-corrupt` (BTS1 v2
caches), plus
inspect-only `no-date` (`app/.no-clock`) and `loading` (`app/.loading-hold`)
markers. Shipped builds compile those marker checks out; the host screen-test
clock is fixed valid, so the no-date golden exercises the real unset-clock
render path through the inspect hook, while the clock-unset runtime path is
also covered by `load_clock`/layout unit tests and emulator/hardware checks.

### Measured size, memory and test counts

- **Screen tests:** 33 walks, 18 480×800 goldens (`tests/golden/reading-stats/`)
  — Overview (overview, books-worth, long-log, large-stats, no-date),
  states (empty-missing, corrupt, loading), and Reading days (month,
  month-prev, month-oldest, 3m, 3m-prev, 3m-oldest, year, year-prev, year-oldest,
  no-date); cache/back/board/key walks alias or share those screens; 0 failed.
- **Peaks (`dsn test --peaks`):** heap 4,456 B (`cache-append@start`) in
  `heap!(5120)` (+14%); stack 4,670 B in `stack!(5632)` (+20%);
  max 11,663,380 instructions (`long-log@start`); Reading days page step
  ~103–160k instructions with dithering.
- **`dsn report` / `dsn check`:** `app.bin` 59,512 B, card 59,956 B, manifest
  444 B, asks 70,480 B, code 56,948 B; 0 problems / 0 warnings; budget
  `asks=70480`, `code=56948`, `heap_peak=4456`, `stack_peak=4670`, slack 256 B;
  `APP_MEM=131072`, `APP_STACK=5632` (PSRAM boards accepted; X3/X4 unsupported
  as declared).
- **Host tests:** 12 plugin unit tests (`dither` ~25/50/75% ordered block
  densities, tile coherence and no-solid/empty cells at 12/22/26/30/50/52 px
  interiors; `format` total/avg durations and month/range/day/count/page
  labels; `heat` Month/3-month/Year grids, levels, counts, clamping,
  independent range state; `layout` golden/device fit with/without date note
  for Overview tabs/flexible bars, Reading days Month and 13-week grids, and
  hidden tabs in empty states; text formatting);
  shared `dessen-data` 28 unit + 3 guard tests (including v2 cache lifecycle,
  v1 rejection, totals across old-ring sessions and packed reading-days ring);
  `dessen-ui` 17 unit tests.

## Architecture

`src/` separates pure host-testable logic from the device edge:
- `device.rs`: `xpui_dessen::system` calls only — app paths, clock/battery/
  top inset, inspect markers, and the shared `load_stats_with_cache`
  callbacks (`/.crosspoint/reading_sessions.jsonl`, `stats.cache`).
- `heat.rs`: pure 371-day ring mapping, Month calendar / 13-week 3-month /
  four-page Year grids, Monday-first rows, future/outside/out-of-ring omission,
  level lookup/counts, clamped `DaysView` state (range + independent
  offsets/pages), range labels/page constants and legend thresholds.
- `dither.rs`: pure 2x2-block ordered 1-bit dithering math (~25% sparse dots,
  ~50% checker, ~75% dense inverse dots; cell-interior origin alignment and
  clipped block counts), host-tested densities/coherence.
- `format.rs`: pure Total time / Avg session duration formatting (`0 min` /
  `<1 min` / `N min` / `Nh Nm`, floor minutes), month/range/day labels,
  `N Reading Days` count wording and `Page N of 4`.
- `layout.rs`: pure rect arithmetic for header, top tabs, eyebrow/note,
  Overview tiles/boxes/totals/flexible bars filling to the 8 px bottom margin,
  empty-state card with tabs hidden, and Reading days card (range row,
  title/56 px chevrons, count, weekday, grid/row labels, legend; golden
  480×800 and device 466×788 with/without date note).
- `text.rs`: re-exports `dessen_ui` `Buf`/`Clock`/`day_word`/`Status`.
- `views.rs`: `StatsView` custom XPUI `Node` drawing (status/header via
  `dessen_ui::header`, tabs/range pills via `dessen_ui::tabs`, tiles, boxes,
  totals row, flexible bars, Reading days title/chevrons/count/weekdays/
  ink-only dithered calendar cells/legend, states, inspect descriptions); `Msg`
  for tabs/range/prev/next/keys and Back.
- `screen.rs`: root `Screen` loading stats synchronously at startup (inspect
  `.loading-hold` holds Loading), holds page + `DaysView` state, handles keys
  and Back from either page; `main.rs` sets `heap!(5120)` / `stack!(5632)` and
  `SelectionStyle::none()`.

`tests/unit` compiles `dither`, `format`, `heat`, `layout`, `text` by `#[path]` on the host; it
depends on `../crates/dessen-data` and `../crates/dessen-ui` as workspace path
deps, so source builds need the full repo checkout while
`build/plugin/reading-stats/` stays self-contained.
