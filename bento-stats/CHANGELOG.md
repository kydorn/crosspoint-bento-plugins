# Changelog

## 0.2.0

- Rename the plugin from Reading Stats to **Bento Stats** to avoid clashing
  with other reading-stats plugins: card folder `/plugins/bento-stats/`,
  manifest id `org.example.bento-stats`, app/package/binary `bento-stats`,
  icon `bento-stats.png`, header/screen title `Bento Stats`, inspect
  bar/back description `Bento Stats`; Bento Home discovery accepts the renamed
  identity and keeps the old `reading-stats` identity only as a legacy alias.
  Loading heading shortened to `Loading stats`, host unit package/tests and
  scenarios renamed (`tests/bento-stats.scenarios`, `tests/golden/bento-stats/`).
- **Year is now 12 monthly buckets** instead of four paginated 13-week pages
  that duplicated 3 months: one calendar year in a 4×3 tile grid (Jan–Dec,
  month name + large ink-only bucket + `N days`). Bucket levels are 0 no
  reading days / 1 1–7 / 2 8–19 / 3 20+ reading days (inspect legend
  `0 / 1-7 reading days / 8-19 reading days / 20+ reading days`). Previous/Next
  clamp to years overlapping the 371-day ring (current 2025 = 9 Reading Days
  with Oct 5 days / Nov 4 days; 2024 = 1 Reading Day in Nov); future/out-of-ring
  months show only their label. Removed the `Page N of 4` indicator.
- **Reading-days labels readable on device:** week-start date labels get an
  88 px column (was 56 px, which truncated to `Oct...`) and 3-month column gaps
  spread spare width to keep >= 48 px weekday/date pitch (no `M...`/`Tue...`
  clipping with the larger device font); layout unit tests cover golden/device
  metrics with/without the date note.
- **Overview Sessions box:** removed the `valid sessions` foot text that
  ellipsized to `valid sess...` on device; `Sessions` keeps its label + value.
- Refreshed all 17 goldens and screenshots (`bento-stats-*`), added Year bucket
  and readable-label layout host tests (13 unit tests total), regenerated
  `Cargo.lock` for the renamed workspace. Measured: `app.bin` 61,652 B, card
  62,078 B, manifest 426 B, asks 72,624 B, code 59,112 B; heap peak 4,456 B of
  `heap!(5120)` (+14%), stack peak 4,494 B of `stack!(5632)` (+25%, 5,644 B
  rounded); 32 walks / 17 goldens; `dsn check` 0 problems / 0 warnings; budget
  updated (`asks=72624`, `code=59112`, `heap_peak=4456`, `stack_peak=4494`).

## 0.1.1

- Replace the detailed heat-map/chart plugin icon with the simple bold
  three-bar vertical stats glyph (same as Bento Home's Stats shortcut glyph,
  solid black rising bars on white, no frame or secondary detail) so it stays
  legible at 32 px on e-ink.
- **Reading days dithering levels (user-requested after hardware use):**
  replace level 1 centered dot / level 2 bottom-half solid / level 3 solid
  square with ordered solid black/white 1-bit block dithering densities:
  level 0 outlined paper; level 1 ~25% sparse 2x2 black dots on a 4x4 grid;
  level 2 ~50% 2x2 black/white checkerboard; level 3 ~75% dense inverse (black
  interior with 2x2 white holes on a 4x4 grid, not a solid square). Patterns
  align to each cell's inner origin, use clipped 2x2 block fills (no per-pixel
  calls, never `Ink::Grey`/`LightGrey`/renderer grey), and the 14 px legend
  swatches draw the exact same encodings; inspect thresholds remain
  `0 / under 15 min / 15-44 min / 45+ min`. Added pure host-tested `dither.rs`
  (12 plugin unit tests total); refreshed the 10 affected Reading days goldens
  (15 walks) and screenshots after inspecting 480×800 goldens plus 466×788
  device captures; Overview/empty/loading goldens unchanged. Sizes: `app.bin`
  59,512 B, card 59,956 B, asks 70,480 B, code 56,948 B (budget updated);
  heap peak 4,456 B of `heap!(5120)` (+14%), stack 4,670 B of `stack!(5632)`
  (+20%); max 11,663,380 instructions. App version stays 0.1.1.

## 0.1.0

- Standalone **Reading Stats** plugin split out of Bento Home 0.2.0 for the
  Xteink X4 Pro (PSRAM, 480×800): owns the full Stats UI with shared
  `dessen_ui` top status strip + 56 px back/title/rule header (root plugin,
  Back/header exits from either page), top-level shared segmented tabs
  **Overview** / **Reading days** (tabs hidden in empty/loading/unavailable
  states so only the eyebrow/date + honest message card show), and empty /
  loading / unavailable states. Removed the built-in current-book strip,
  64×96 cover and progress bar completely (no “Now reading” or cover in this
  app).
- **Overview page:** `This week` eyebrow + device date or **Device date
  unavailable**, Current streak black tile with Best, Books / Books' worth
  outlined tile with estimated foot, Min today / Weekly min / Daily avg boxes,
  a Totals row (Total time / Sessions / Avg session), and a flexible Mon–Sun
  weekly minutes bars card with Week total filling to the 8 px bottom margin.
  No heat map on Overview.
- **Reading days page:** one outlined calendar card with shared range pills
  **Month** / **3 months** / **Year**, centered title (`November 2025` or
  range label like `Sep - Nov 2025`) with 56×56 outlined Previous/Next chevron
  buttons omitted at bounds, `N Reading Days` count (`1 Reading Day`), `Page
  N of 4` indicator only for Year, Mon–Sun weekday header, large square
  ink-only calendar heat grid and `Less [4 swatches] More` legend (inspect
  description thresholds `0 / under 15 min / 15-44 min / 45+ min`).
  - **Month:** real calendar month containing the anchor, 4–6 Monday-first
    rows, ~54–56 px cells/5 px gaps; blanks for outside-month, future and
    out-of-ring days. Previous/Next step months, clamped from the anchor month
    back to the month containing the oldest ring day (`today - 370`); leading
    out-of-ring days blank.
  - **3 months:** 13-week window ending the current week, 13 rows × 7 cols with
    week-start date labels at the left (`Sep 1`, Sep 8, …), 14 px horizontal /
    2 px vertical gaps so cells stay 26–30 px on golden/device/no-date; four
    full 13-week windows inside the 371-day ring (offsets clamped 0..=3;
    latest Sep–Nov 2025, oldest Dec 2024–Mar 2025). No page indicator.
  - **Year:** last 52 weeks split into four fixed 13-week pages (latest page
    4/4 default, oldest page 1/4), same row-labelled 13-week grid, Previous/
    Next step pages clamped at ends, `Page N of 4` shown.
  - **Ink-only:** levels 0 outlined paper, 1 outline + dot (any positive
    reading under 15 min including sub-minute days), 2 outline + bottom half
    (15–44 min), 3 solid black (45+ min); never grey/dither. Shares the
    existing 371-day ring through
    `dessen_data::reading::ReadingSummary::read_days` (`ReadingDays`, packed
    2-bit/day levels).
  - **Keys/touch:** touch tabs/range pills/chevrons; Back exits from either
    page; Up = Overview, Down = Reading days; Left/PageBack and
    Right/PageForward step older/newer on Reading days (clamped at bounds) and
    switch pages on Overview.
- **Totals + BTS1 v2:** `Tally`/`ReadingSummary` expose saturating all-time
  `total_seconds` counting every valid session (including older than the
  371-day ring; future/invalid lines skipped), and the shared BTS1 cache bumped
  to **v2** (2,062 B) encoding `total_seconds`; old v1 caches are rejected ->
  full parse and rewritten, with prefix/tail fingerprint and append behavior
  kept. Reading Stats adds the outlined `Total time` (`0 min` / `<1 min` /
  `45 min` / `5h 18m`), `Sessions` and `Avg session` (`0 min` for none,
  `<1 min` for positive sub-minute, floor minutes) row with pure `format.rs`
  helpers + host unit tests. Shared storage API `load_stats_with_cache` still
  supplies ranged log read + cache read/write callbacks for both Bento Home and
  Reading Stats; added dessen-data tests for totals across old-ring sessions,
  v2 roundtrip and v1 rejection. Fixtures/generators emit BTS1 v2 caches
  (`stats-cache-valid/append/corrupt` validate/append/fallback in both apps).
- Layout/format verified for both 480×800 golden and 466×788 device metrics
  with/without the device-date note: Overview tabs + flexible bars reach the
  8 px bottom margin, and Reading days Month/3-month/Year cards fit without
  clipping/scrolling.
- Tests/assets: 33 screen walks over fabricated fixtures (`full`,
  `session-books-worth`, `large-stats`, `long-log`, `no-sessions`,
  `empty-sessions`, `corrupt-sessions`, `stats-cache-valid/append/corrupt`,
  inspect `no-date` `.no-clock` and `loading` `.loading-hold`), covering
  Overview, tabs touch/keys, Reading days Month + arrows/oldest clamp,
  3-month latest/prev/oldest, Year pages/ends/next, no-date, empty/corrupt/
  loading and Back exits; 18 480×800 goldens; 11 host unit tests
  (`format`/`heat`/`layout`/text). Generated 64×64 monochrome
  bars icon and refreshed golden screenshots under `screenshots/`
  (Overview, Reading days Month/3 months/Year/no-date, empty, Books' worth,
  large stats, no-date). Measured: `app.bin` 59,336 B, card 59,780 B, manifest
  444 B, asks 70,304 B, code 56,772 B; heap peak 4,456 B of `heap!(5120)`
  (+14%), stack peak 4,670 B of `stack!(5632)` (+20%); `APP_MEM=131072`,
  `APP_STACK=5632`; `dsn check` 0 problems / 0 warnings.
- Bento Home 0.2.0 discovers the standalone plugin by manifest id
  `org.example.reading-stats` or folder `reading-stats` (same default order,
  `Reading Stats` label and Stats glyph fallback; launches via
  `Target::PluginApp(dir)`) and its reading-pulse strip opens it (or shows
  `Couldn't open Reading Stats` when absent/failing its probe).
