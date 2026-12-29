# Bento Home

A standalone [dessen](https://github.com/Free-Ink/dessen) home-replacement
plugin for the Xteink X4 Pro (480×800 e-ink, PSRAM), written in Rust on
[XPUI](https://github.com/XPUI-Framework/xpui-framework). It replaces
CrossPoint's Home with one calm Bento dashboard: the current book with its
real cover (or an honest placeholder), a unified 3-zone reading-pulse strip,
Home-owned
library shelves fed read-only from the Library plugin's CAT3 cache and
firmware recents, and one agnostic balanced shortcut grid (up to 8 visible
tiles, no paging). No firmware
changes are required.

- **Launcher, not a tab bar:** Home is root and the only launcher (no bottom
  tabs). Back on Home is a no-op; firmware long-Back (1 s) or the top-left
  hold escapes to built-in Home.
- **Status bar + compact header (native-matched):** the shared top status strip
  (from repo-root `dessen-ui`) matches CrossPoint's built-in Home geometry and type: fixed Ubuntu 8
  `SMALL_FONT_ID` 1-bit clock/percent glyphs (`0-9 : %`, 12 px ink) on the
  native strip (panel top 10, height 20, 22 px side inset), 24-hour clock
  top-left, battery percentage right-aligned 4 px left of the 16×12 1 px
  square battery glyph + 2×6 nub top-right, with native floored fill and a
  charging bolt while external power is connected. Unknown battery hides both,
  unset clock leaves the left slot blank. Home, Customize and the skeleton keep
  their header below it; the pushed Reading Stats screen and the full-screen
  Home Preview put the same strip topmost with a back-arrow + title row below
  (56 px target; tap and Back key both pop/return). Customize's header also
  carries a 56×56 back arrow + "Customize" title + Done button. The Home
  header is just greeting + date (no tagline filler); greetings are **Good
  morning 05..=11**, **Good afternoon 12..=17**, **Good evening 18..=20** and
  **Good night 21..=04** (23:51 shows Good night).
- **Controls:** the top-right **sliders** button opens Bento Home's Customize
  sheet; the sheet header's back arrow, Done and Back key all close to Home;
  the deck's **Settings** entry (CrossPoint's native 32×32 gear bitmap,
  `icon_settings_32`) opens CrossPoint's native Settings.
- **Current book + real cover:** the hero shows an opened-recents current book,
  its cover (88×132 px clipped inside a 2 px frame), progress and series when
  known (formatted `Series · #N` when an index exists); 100% draws the compact
  12 px vector checkmark instead of text (inspect/accessibility descriptions
  still report `Read`). Stats uses a 64×96 cover and the full-screen Home
  Preview uses the roomy 88×132 book card; both also use the finished
  checkmark. Missing, corrupt or unsupported covers keep an honest placeholder.
- **Built-in shelves + Reading Stats:** one segmented three-segment shelf-tab
  pill (**New** (added recently), **Recent** (opened recently), **Pinned**;
  active tab solid black, 56 px hit segments) remembers the selected tab in
  the persistent BENT record (saved immediately on change, restored on cold
  launch and after returning from reader/apps; default New) and reads the
  Library plugin's CAT3 cache read-only with honest fallbacks. Each shelf is
  one **boxed list** (2 px rounded ink outline, full-width 2 px internal
  rules, no gaps) sized to max rows across shelves (0–3; active tabs draw only
  their actual rows), with plain right-floating progress on the title line for
  Recent/Pinned (percentages as `N%`, finished books as the compact 12 px
  vector checkmark; inspect descriptions still report `Read`). Every shelf row
  leads with a small 20×22 1-bit book glyph (no numeric index) and shows author
  + series when catalogue metadata is available (indices as ` · #N`; empty or
  `Standalone` series omitted cleanly). The pushed Reading Stats screen streams
  `/.crosspoint/reading_sessions.jsonl` (streak, week bars, approximate Books /
  Books' worth, empty/unavailable states).
- **Agnostic shortcut grid:** two fixed mandatory native shortcuts (Settings,
  File Transfer) are always present and reorder-only; optional shortcuts
  (Library, Reading Stats, Files, Plugins, other installed apps and
  CrossPoint `device.json` catalog plugins; all default visible) toggle and
  reorder. Every shortcut also has a user-editable display name (blank resets
  the default) persisted in a separate checksummed A/B label sidecar. Up to 8
  are visible in a balanced full-width tiled grid (one row for N≤4, two
  balanced rows for 5–8) with no More/Back paging; the Home/Preview grid has
  **no visible Shortcuts heading** (accessible `list "Shortcuts"` role only;
  Customize keeps its Shortcuts tab/module label); all retained entries (48
  cap) stay in Customize for swapping, and at 8 visible any unchecked optional
  is disabled until another is hidden. All tile/customize/preview labels keep
  the same bold weight when compacted, fitted or ellipsized.
- **Fabricated-data tests, measured budget:** 181 screen walks / 118 goldens,
  55 app unit tests + 25 `dessen-data` unit + 3 guard + 17 `dessen-ui` unit;
  heap 35,144 B of 38,912 B, stack 4,276 B of 5,124 B; measured asks/code
  202,208 B / 152,808 B within the unchanged Cargo budget (203,008 / 153,584 B
  + 256 B slack).

| Home (real device capture) | Reading Stats | Customize: Modules | Customize: Shortcuts |
|---|---|---|---|
| ![Home](screenshots/device-home-full.png) | ![Reading Stats](screenshots/device-stats-full.png) | ![Customize modules](screenshots/device-customize-modules.png) | ![Customize shortcuts](screenshots/device-customize-entries.png) |

The screenshots above are **real eink-qemu X4 Pro captures** from QA Round 12
(READY, 12/12) of the final 158,612 B build with fabricated fixture data
(`device-*.png`, 480×800); all 42 device captures were refreshed from that
build (27 changed, 15 pixel-identical re-captures; the four golden PNGs stayed
untouched). Some captures and the demo may still show the pre-polish `Added`
tab label, `Book N` series format or `Read` text until QA recaptures them; the
links remain valid. More real captures are in [Screenshots](#screenshots). The
four files `home.png`, `stats.png`, `customize-modules.png` and
`customize-entries.png` under `screenshots/` are dsn screen-test goldens over
fabricated fixtures retained as illustrative goldens, not device captures.

## Demo

https://github.com/user-attachments/assets/aba14f53-6425-43c8-805d-84cd20c80830

[Download the Bento Home 0.1.0 use-case demo](screenshots/bento-home-0.1.0-usecases.mp4)
(99 s MP4, 1080p, silent) — a real `eink-qemu` walkthrough of the final
158,612 B build: boxed shelves with plain title-line progress, Reading Stats,
Library and reader handoffs, Customize Modules + third-level Home Preview,
Shortcuts rename/reorder/hide, cold-relaunch persistence, device.json catalog +
max-8 cap, and sparse/no-Library fallbacks. Filmed with fabricated fixture data
on the release build.

## Install and use

```sh
dsn build
# stages build/plugin/bento-home/{app.bin,manifest.json,bento-home.png}
```

Copy that folder to the SD card as `/plugins/bento-home/`. On the reader enable
**Plugins** in Settings, then choose **Bento Home** as the Home Launcher
(Settings → Display → Home Launcher with Plugins enabled). It requires
CrossPoint firmware with the dessen runtime and Plugins enabled. It is a normal
plugin (`"home": true`, `"requires": ["psram"]`). The firmware Home Launcher
picker and direct `dsn_open_app` do not enforce manifest `requires`; Home
filters its own discovered plugin entries by `requires` (`psram`, `touch`,
`buttons` against board facts), which is the enforcement point for this MVP.
Non-PSRAM boards cannot give the plugin enough memory and are out of scope.
The Library plugin is optional: install it for Library shelves and the Library
entry, or leave it out and Home falls back to firmware recents with an honest
**Library data unavailable** note.

Home is the root and the only launcher (no bottom tab bar). Back on Home is a
no-op; the firmware long-Back (1 s) or top-left hold remains the escape hatch
to built-in Home. Any external destination (Settings, File Transfer, File
Explorer, Plugins, Library plugin, another plugin, a book) replaces Home and
cold-starts it on return; Home keeps no state across that.

### Shortcuts

The shortcuts are a balanced tiled grid of up to 8 visible entries, each tile
with its own icon and label:

- **Fixed (always present, forced visible, reorder-only):** Settings and File
  Transfer — mapped to the native `dsn_open_home` destinations.
- **Optional (default visible, toggleable and reorderable in Customize):**
  Library (only when the Library plugin is installed and its `app.bin` passes
  validation; opens the full Library plugin), Reading Stats (built-in pushed
  screen), Files (CrossPoint's native File Explorer), Plugins (CrossPoint's
  native Plugins picker), other installed dessen apps found in the three
  firmware plugin roots (`/.crosspoint/plugins`, `/plugins`, `/.plugins`), and
  CrossPoint `device.json` catalog plugins.

Default order: `library` (if present), Settings, File Transfer, Reading Stats,
Files, Plugins, then other plugins in deterministic discovery order. Tiling:
N≤4 draws one equal-width row of N tiles spanning the full content width;
5–8 draws two balanced rows with row1=ceil(N/2), row2=floor(N/2) (5→3+2,
6→3+3, 7→4+3, 8→4+4), equal width per row, equal gaps adjusted to fill the
content width exactly, 56 px touch height and no blank right whitespace. One
row makes Home compact by saving one tile row + gap. Visible shortcuts are
strictly capped at 8: all entries (up to 48) remain in Customize for swapping;
when 8 are visible an unchecked optional row is disabled (dashed checkbox, no
focus/tap) with the inline “Maximum 8 shortcuts” hint until one visible
optional is hidden (“Up to 8 shortcuts”). Loaded/old records with more than 8
visible entries trim deterministically to fixed entries plus the earliest
optional entries in their stored order and persist the trimmed record; new
optional entries append visible only while a slot is free, otherwise hidden.
Hidden optional entries take no tiles; order positions persist and focus
clamps whenever entries change. The grid never silently drops fixed entries.
Every entry (fixed, optional, app, catalog) has a 56×56 pencil/rename action in
Customize Shortcuts: it opens the firmware keyboard with a prompt showing the
current and default name, accepts a trimmed non-control UTF-8 name ≤ 32 bytes,
resets to the default on empty/whitespace input, ignores invalid/cancelled
input, and persists immediately; the effective label is used on Home tiles,
Customize rows, Preview tiles/placeholders and inspect descriptions. Tile and
row labels always use the bold face, including compact/word/ellipsis fallback
(never the old regular/medium fallback).

### Plugin categories: dessen apps and device.json catalogs

Plugins are discovered from the three firmware roots in priority order
(`/.crosspoint/plugins`, `/plugins`, `/.plugins`), one bounded directory
listing per root (64 dirs/root, 96 total, 43 non-Library candidates), skipping
dot-folders and folders with `.installing`. Folder names are deduplicated
across roots and duplicate/reserved ids get a `plugin:` prefix.

- **Dessen app plugin:** readable `manifest.json` ≤ 8 KiB (valid JSON object,
  title clamped/fallback to folder, optional id/version/icon, `requires` array
  of at most 8 known tokens `psram`/`touch`/`buttons` — unknown or over-limit
  manifests are rejected; decoded into bitflags, never collected) whose
  `<dir>/app.bin` passes the bounded DSN1 RV32IM validator (magic `DSN1`, API
  version 1 without the compressed-instruction bit, `mem_size` 16-aligned in
  32..=4 MiB on PSRAM or ≤ 128 KiB otherwise, entry aligned inside the image,
  payload and entry bytes readable, EOF at/past `mem_size`). A valid `app.bin`
  wins when a folder also carries `device.json`.
- **CrossPoint catalog plugin (no `app.bin`):** a readable `device.json`
  ≤ 8 KiB that is valid JSON with a non-empty string `browse.url` (unknown
  fields ignored). `device.json` `title` (clamped) beats manifest `title`,
  which beats the folder-name fallback; optional manifest `icon` (PNG/JPEG
  basename) is used when present, else the fallback glyph. A folder with
  corrupt/missing `device.json`, `plugin.js` only (web-only), event-only JSON,
  empty or non-string URL, or invalid/unsupported manifest `requires` is
  omitted. Catalog plugins are shown in the same shortcut tiles but the dessen
  ABI cannot launch a catalog directly: tapping one re-validates its bounded
  `device.json` then calls `open_home(NATIVE_PLUGINS)` to open CrossPoint's
  native **Plugins** picker (pick the plugin there to run its catalog). A
  failed probe stays on Home with an inline `Couldn't open <label>` notice
  (inspect builds also support the deterministic `.launch-fail` marker); on
  the 480 px device header subline a long catalog name ellipsizes (e.g.
  `Couldn't open Catalo...`) while the host golden asserts the full text.

Plugin metadata/strings are copied fallibly and invalid or incompatible
entries are omitted. Home re-runs the same validation (and a book file probe)
immediately before launch; a probe failure stays on Home with an inline notice
(`Couldn't open <label>` / `Couldn't open book`; long catalog names may
ellipsize on the 480 px header subline). After a passed probe the
firmware can still fall back to built-in Home on OOM, a race or a corrupt
reader target — a documented platform limitation, not preventable by a plugin.

On the device's wider Ubuntu UI fonts, narrow controls use short display labels
when the full label would not fit: deck/Customize/Preview labels “Transfer”,
“Stats”, “Files” and “Firmware”, and Preview tiles reuse the same short labels.
The three shelf tabs are the short built-in labels **New**, **Recent** and
**Pinned** (no separate “Added”/“Recently Added” alias). Every
fitted/compact/truncated label keeps the bold face (including an ellipsized
long label); no regular or medium-weight fallback exists. Full effective/custom
labels stay in inspect descriptions and wide host-font goldens; arbitrary
titles ellipsize with a bold ellipsis only if no fitting compact/word exists.

Plugin icons come from each manifest's `icon` basename (PNG/JPEG, probe
checked): lazily converted by `dsn_image_convert` to a 32 px 1-bit BMP in Home's
own app folder (`ic-<16hex>.bmp`, keyed by folder + manifest id + version +
icon name — no mtime), parsed from an uncompressed 1-bit BMP (cached read
≤ 2 KiB), and drawn with `Renderer::draw_image`. Decoded icons are capped at
32×32 px / ≤ 132 B each (128 B for 32×32); wider/taller, corrupt or truncated
BMPs are rejected and keep the built-in glyph. `PrepareIcons` decodes cached
visible icons first, skips hidden entries until shown, and bounds blocking
conversions to 8 per stage (surplus visible entries stay on the fallback
glyph). While converting or on missing/bad/error icons the tile draws a
built-in glyph. Stale cache files for old versions are not pruned.

### Current book and cover

Only a path present in opened firmware recents (`dsn_recents`) qualifies as
"Now reading"; the New shelf fallback is never used. Deleted (Library
tombstones) or missing book files are skipped. Progress comes from
`dsn_book_progress` (0..=100), falling back to the matching recent row's
percent, otherwise unknown (`—`/vector dash, no filled bar); percentages show
`N%`, and 100% draws the compact 12 px vector checkmark and a full bar (the
inspect/accessibility progress description still reports `Read`). The hero,
Reading Stats current-book strip and Home Preview share this read mark. Series
comes only from the Library CAT3 catalogue when available, formatted
`Series · #N` when an index exists, and is omitted cleanly otherwise. Tapping
the hero opens the book in the reader after a readable-file probe.

The hero cover is **88×132 px** inside a 2 px white frame on the black tile;
Stats uses **64×96 px** inside a 2 px frame and the full-screen Home Preview
shows the roomy 88×132 book card (or honest placeholder when no/current book
is unavailable). A static
placeholder frame shows immediately and the real cover loads once lazily in
`tick` via `dsn_book_cover` (`xpui_dessen::library::cover` path, PSRAM only).
Covers wider than the 2:3 frame (up to 3:4, e.g. the host test cover 99×132 /
72×96) are centred and **clipped** to the 88×132 / 64×96 slot; never scaled or
drawn outside the frame. Missing/corrupt/unsupported covers keep the honest
placeholder. Home's own code performs no card walk or EPUB/OPF parsing, and
never writes Library files. **Firmware cover exception:** the required
`dsn_book_cover` call makes firmware code extract the current EPUB's cover on
first use and cache a thumbnail BMP under `/.crosspoint`; that is the
platform pipeline exception, not a Home scan or Library write.

### Built-in library shelves

Home owns three content-filter **segmented** tabs — **New** (added recently),
**Recent** (opened recently), **Pinned** — showing up to three rows each
(last-resort layout fallback: two), with no source switch and no pin/delete
actions. Tapping a row opens that book.

- **Boxed shelf list:** the three separate row cards are replaced by one boxed
  list per active shelf: a single 2 px ink rounded outline (radius 15),
  **full-width 2 px internal ink rules reaching both side borders edge-to-edge**
  (all outer borders and separators the same 2 px thickness, no gaps between
  rows). Reserve rows = max actual rows across New/Recent/Pinned (clamped
  0..=3), so Shortcuts never moves when switching tabs; each row touch target is
  ≥56 px (device row interior 57 px, golden 56 px). Active tabs with fewer
  rows draw a box around only their actual rows; when all shelves are 0 rows
  there is no box and the active shelf's honest message uses compact message
  height (41 px device / 34 px golden). Selected rows fill solid black, clipped
  cleanly by the inner box corners (white text/glyph/progress mark), no
  grey/dither. Device box heights: **1 row 61 px, 2 rows 120 px, 3 rows
  179 px** (old 3 separate rows + 2 gaps = 191 px; saves 12 px rows + 2 px
  tighter tab-list gap + removed heading).
- **Row leading glyph:** every shelf row draws a 20×22 closed-book glyph
  (2 px rounded cover outline + spine/page strokes) in the 24 px leading
  column (20 px glyph + 4 px gap; title column unchanged at +34 px).
  Selected rows invert the glyph to white on the solid-black row; no numeric
  indices, grey or dither. Inspect builds describe it as image `Book`.
- **New:** streamed from `cat-recent-desc` in 2 KiB chunks up to
  `2 × book_count` bytes, skipping invalid/out-of-range/duplicate ordinals and
  corrupt/deleted/missing slots until 3 valid rows (bounded at 16 slot attempts
  per shelf). Subtitle = author + ` · #N` series; no progress mark.
- **Recent:** firmware `dsn_recents` opened rows newest first, first 3 valid
  non-deleted/existing (≤ 10 probes). Series is resolved read-only from the
  CAT3 catalogue for those shown rows (reusing the hero/pinned series when the
  path matches, otherwise at most three bounded slot reads after lookup);
  subtitle = author + ` · #N` series. Progress is **plain right-floating text on
  the book title's line** (no pill, border, padding or background): `37%`,
  `10%`, or the compact 12 px vector checkmark for 100, none for
  0/unknown/New. The inspect/accessibility description still reports `Read`.
- **Pinned:** Library `pins` newest first (≤ 32, cap 16,448 B), first 3 valid
  non-deleted/existing resolved through the catalogue; series comes from the
  same validated slot read. Subtitle = author + ` · #N` series, same plain
  right-floating title-line progress mark (percentage text or finished
  checkmark; API progress or matching recent percent).
- **Plain progress/title bounds:** the measured progress mark width is reserved
  on the title line (`layout::shelf_text_metrics`); the title uses the remaining
  width and ellipsizes before an 8 px gap so it never collides/overlaps/clips
  the percentage or checkmark. Long titles (New/Recent/Pinned and the hero
  title, which also reserve progress width) ellipsize cleanly; the subtitle
  author · series remains below across the full interior width. Device capture
  `long-titles` (43% on row 1): title ink ends x374, progress ink x394..442
  with 8 px right padding to interior edge x450/border x451..452 → ~19 px clear
  gap; goldens cover 37%/10%, the finished checkmark and `0/unknown` none.
- **Series formatting:** the stored series name is trimmed and shown with its
  catalogue index as `Series · #N` (unless the series text already carries a
  ` · Book …` or ` · #N` marker, which is kept without duplication); an
  empty/whitespace series or `Standalone` (any case) yields no series and no
  dangling dot. This format applies everywhere series+index is formatted:
  shelf rows, Now reading hero, Home Preview and the Stats current-book strip.
  Long author+series rows truncate with an ellipsis while retaining the `#N`
  suffix; when the source is absent/corrupt/not in the catalogue the series is
  omitted while the row still shows its honest recents/progress data.

The Library cache is read only from a discovered Library plugin whose
`app.bin` passes DSN1 validation, and is accepted only when `catalog-meta` is
exactly 32 B `CAT3` version 3 and `cat-rebuild` is absent. Rejected cache
(missing, corrupt, older/newer version, rebuild marker) disables all private
cache reads and falls back to firmware recents with the quiet inline note
**Library data unavailable**; New/Pinned show honest unavailable/empty
messages, the Library entry stays if its target itself is valid, and no series
or pins are invented. A valid cache with `book_count = 0` is a valid empty
shelf, not a degraded cache. `deleted` tombstones (same format/cap as `pins`,
read-only) hide matching paths from every shelf and from the current book;
paths failing a 1-byte existence probe are skipped. `cat-hashes` is streamed
and validated in 2 KiB chunks; when it is missing/short/corrupt/read-fails,
needed path lookups (hero series, first three shown recent rows, pins) fall
back to a bounded sequential `cat-rec-<n>` shard scan (≤ 12,800 B per 8 books,
stops when resolved or EOF).
A valid hash index with no match means "not in catalogue" (no scan). Home
never writes or prunes `pins`/`deleted`/cache files, and never reads Library
`settings` or staging files. Because the host has no mtime/stat API, a valid
but stale cache is shown as-is until the user runs Library Refresh; Home never
triggers a scan.

All visible candidates are bounded (≤ 10 recents, ≤ 16 New slot probes, ≤ 32
pin probes; only the first 3 valid pins and first 3 shown recent rows enter
path lookups, and only those recent rows not already covered by the hero or
pinned rows read a slot for series; the shard-scan fallback stops as soon as
those needed paths are resolved). The **16,448 B**
scratch buffer is shared only by `pins` and `deleted` (read sequentially in one
scope). `dsn_recents` uses a separate 10,752 B buffer, `cat-hashes`/order
streams use 2,048 B chunks, the shard-scan fallback uses 12,800 B, and one
1,600 B slot buffer stays live across lookups and the added-row stream; only
one stream/shard chunk is live alongside the slot buffer at a time.

### Reading Stats (built-in pushed screen)

Reading Stats is a pushed screen with custom native-first chrome: the shared
status strip sits at the same top coordinates as Bento Home (instead of a
`NavigationScreen` bar above it), then a 56 px header row below it carries a
3-stroke back arrow, the bold "Reading stats" title and a full-width rule.
Tapping that header target or pressing Back pops to Home; inspect builds still
report the `bar` (`pushed=yes`) and back `button` (`role=back`). It is opened
from the Reading Stats tile or either stats-strip control. It streams
`/.crosspoint/reading_sessions.jsonl` in 2 KiB ranged
reads with bounded memory (2 KB chunk + ~2.1 KB tally: 371-day ring, 64 FNV
completion hashes, saturating totals). No whole log is loaded and no EPUB or
catalogue scan happens.

- **Incremental tally cache:** Home keeps a versioned (BTS1 v1), checksummed
  2,054 B `stats.cache` in its own app folder. It stores the tally plus the log
  offset through the last complete newline, 32-byte prefix/tail FNV hashes and
  the clock day (`today`, or the no-clock marker). On startup the prefix and
  tail must match the current log (no mtime/stat API) and the clock day must
  equal the cached one; only bytes appended after the cached offset are then
  parsed and the cache is rewritten when that offset advances. Missing,
  corrupt, truncated, mismatched, clock/date-changed or read-error cases fall
  back to the full stream parse and repair the cache; empty/unavailable logs
  write no cache. The log itself is never modified.

- Per line: valid JSON object; `start` in `946_684_800..=0xf000_0000`, `secs`
  in `1..=604_800`, `tz` clamped `-720..=840`, `from`/`to` clamped `0..=10000`,
  `doc` string (64 B); malformed/missing-time lines skipped; lines >512 B
  skipped until newline; bytes after the final newline (torn line) ignored.
- Local session day `floor((start + tz*60)/86400)` using stored `tz`. Device
  date comes from `dsn_clock` via Hinnant civil/day math; future sessions
  (`day > today`) are ignored when the clock is valid. With an invalid/unset
  clock day math anchors to the newest valid session day and Stats shows the
  quiet **Device date unavailable** note with neutral labels; Home and the
  shared status strip leave the time blank (battery stays when known). Host
  screen tests use a fixed valid clock, so clock-invalid rendering is covered
  by unit tests and emulator QA with the clock unset (not a golden walk).
- **Streak:** consecutive days with reading ending today, or ending yesterday
  when today has no reading (today unread does not break); best = longest run
  in the 371-day window.
- **Minutes:** today = today's seconds / 60; this week = calendar week
  **Mon–Sun** containing today; daily average = week minutes / 7 floor,
  labelled “min per day”; seven Mon–Sun bars with values and week total.
- **Books tile:** `About N books` (ASCII text, readable on the device face)
  only when completion events exist (`to == 10000`, deduplicated by `doc`, cap
  64, overflow `About 64+ books`), with foot “estimated from reading progress”.
  Valid sessions with no completions show **Books' worth** = sum of positive
  `(to - from)` basis points / 1000 displayed in tenths (`1.6`), labelled
  “Books' worth” + the same foot.
- Removed from the mock: chapter title, time-left, pages today, goals /
  “On track”, exact finished counts/dates.

Empty/unavailable: missing log or 0 B (`dsn_fs_read_at` 0 / `DSN_ERR_IO -2`)
→ **No reading sessions yet** + “Sessions appear after you read a book.”;
`DSN_ERR_UNAVAILABLE` (-4)/other first-read negative, a mid-stream negative
read error, or a non-empty stream with no valid complete lines → **Reading
history unavailable** + “Could not read the reading history.” No fabricated
zeros/streak/numbers. The current-book strip remains if a current book exists.
The Home **unified reading-pulse strip** is one full-width outlined paper
card (2 px ink border, rounded 15) spanning the content width. Its height is
derived from real font metrics — value line (`max(body_lh, 26 px flame)`) +
caption line + 2 px border on both sides + 4 px vertical inner clearance,
never below the **56 px** touch minimum: **67 px** at device UI_12/UI_10
fonts (30/25 px), 64 px at golden fonts (34/18 px), identical in normal and
compact/degraded states. Two inset (7 px top/bottom) 2 px vertical ink rules
split it into three equal zones at 1/3 and 2/3; each zone centers its content:
- **Zone 1 STREAK:** bold numeral (e.g. `3`) + a 20×26 1-bit vector flame glyph
  immediately to its right, scaled slightly taller than the numeral's optical
  height, with the uppercase small-bold caption `STREAK` below (no
  “day”/“days” wording anywhere in the Home strip or descriptions).
- **Zone 2 TODAY / Zone 3 WEEK:** bold formatted durations via
  `Buf::duration_minutes` (`45 min` under an hour, `5h 18m`/`1h 5m` otherwise;
  exact hours `1h`), uppercase captions `TODAY` / **`WEEK`** (shortened from
  `THIS WEEK` after real-device ellipsis; STREAK/TODAY/WEEK all fit fully
  without ellipsis); zone 3 reserves symmetric right padding for the overlaid
  right-edge ink chevron (equal zone widths/centering unchanged) so text never
  collides or clips. The accessible description keeps the full words `this
  week` (`Streak N, today <duration>, this week <duration>. Open Reading
  Stats.`).
- The whole card is **one** 67 px (device) interactive entry (one `button
  "Reading pulse"` description with `opens="Reading Stats"`) and one
  keyboard focus stop; the old separate streak/pulse focus stops, taps and
  roles are removed. Focus inverts the whole card to solid black with white
  numeral/flame/dividers/chevron/captions; unfocused is paper, ink border and
  ink content. No grey/dither.
- Non-ready states show honest vector dashes in all three zones with the same
  captions (`STREAK`/`TODAY`/`WEEK`): empty (`No sessions yet. Read a book
  to begin.`), unavailable (`Stats unavailable. Could not read stats.`) and
  loading (`Loading stats.`) are exposed through the accessible description
  without fabricating numbers. Large values (e.g. 123 streak and `5h 18m`)
  fit the equal zones at device fonts with no truncation. On a real reader all
  Streak/Today/This-week/Minutes/Books values are computed from the device's
  real `/.crosspoint/reading_sessions.jsonl` and `dsn_clock`; only test
  fixtures, goldens, screenshots and demo video use fabricated session logs
  (fabricated fixture data never ships in the plugin). **Known limitation (R2-3):** on this platform `-2` is
returned both for a missing path and for some open/I-O failures (and host
directories); the first read therefore maps `-2` to the empty state, while
mid-stream failures and other negative codes map to unavailable. Mid-stream
error classification is unit-tested through `dessen-data::reading::read_log`.

### Customize

The top-right 56×56 **sliders** button opens an opaque white full-screen sheet
(no scrim, no animation): the shared structured status bar topmost, then a
56 px header row with a 56×56 **back arrow** button + **Customize** title/
eyebrow and solid **Done** button on the right; **Modules** / **Shortcuts**
use the same segmented-pill tab style as the Home shelf tabs: one 40 px
2 px-outlined outer pill centered inside the 56 px touch row, 4 px inner inset
equal segments, active segment solid black with white text, inactive segments
paper with black text (focus adds a white inset ring on active or an ink inset
ring on inactive, keeping the active tab the only black pill; hit rects keep
the full 56 px row height). The back arrow has accessible `button "Back" role=back` and the
same 3-stroke arrow look as Stats/Preview (solid black target with a white
arrow when focused); arrow tap, Done and Back key all close Customize to Home.
This sheet is separate from the shortcut grid's **Settings** entry (native
32×32 gear bitmap), which launches CrossPoint's native Settings.

- **Modules:** Current book, Reading stats strip, Built-in library optional
  toggles (checkbox + label + hint “New, Recent and Pinned”), fixed Shortcuts
  row with lock +
  “Always shown” and no toggle/switch role, left count line “X of 3 optional
  shown” (no decorative right-side counts), and a 56 px full-width **Preview**
  button opening the separate full-screen Home Preview (third level). There is
  no cramped inline preview card or chip list.
- **Shortcuts:** left count “X of N optional shown” plus the minimal inline
  hint “Up to 8 shortcuts”, or “Maximum 8 shortcuts” at the cap (on the wider
  device font the left count compacts to “X of N shown” so neither text clips);
  one row per entry in current order (60–64 px rows, clipped scroll viewport
  with auto-scroll; scrolls whenever measured content overflows): fixed rows =
  lock + icon + label + “Always shown” (no checkbox/switch role, no arrows on a
  single-entry list); optional rows = checkbox + icon + label. Every row has
  a 56×56 pencil **Rename <label>** action and only the reorder arrows that
  exist: first row shows only Down (no Up), last row only Up (no Down), middle
  rows both, single-entry row no arrows; missing arrows have no placeholder
  and no dashed-disabled style. At 8 visible, unchecked optional rows draw a
  dashed disabled checkbox and are skipped by focus/touch; hiding one visible
  optional re-enables them. Reorder moves one slot across fixed/optional and
  focuses the opposite arrow when the original arrow no longer exists
  (otherwise the same arrow). Rename opens the firmware's blocking keyboard
  (`dsn_text_input`) with prompt `Rename <current> (blank resets)` or `Rename
  <current> (blank = <default>)`; trimmed labels are 1..=32 UTF-8 bytes with no
  control characters, empty/whitespace resets to the built-in/discovered
  default, and cancel/error/invalid/too-long input leaves the label unchanged.
  The updated label applies immediately on Customize, Home, Home Preview and
  inspect descriptions and is saved immediately.

### Home Preview (third level)

Preview opens a separate opaque white full-screen preview from Customize
Modules (the Customize sheet stays open underneath with its tab/state intact).
It uses the same custom chrome as Stats: shared native status strip topmost,
then a 56 px header with 3-stroke back arrow, bold **Home preview** title and
full-width rule; inspect reports `bar "Home preview" pushed=yes` and
`button "Back" role=back`. Back arrow tap and Back key return to Customize
with the prior tab/scroll/focus state. Content is roomy and full-size in Home
order (book, stats strip, library, shortcuts): every module slot is always
shown, hidden modules as dashed placeholders with explicit labels (“Current
book hidden”, “Reading stats hidden”, “Built-in library hidden”), no book as
“No current book yet / Open a book to see it here”, and visible modules use
readable real text, the 88×132 cover/placeholder, the segmented shelf tabs and
the unified 3-zone pulse strip. Shortcuts render the current visible count/order in
the balanced full-width tile grid directly at the slot top (no visible
Shortcuts heading; bold labels, real icons/fallbacks, custom names); hidden
optional entries appear below as dashed label placeholders (up to 8 shown,
then `+N hidden`), so all 480×800 states fit without cramped text
overflow. No grey, dither or scrim is used; no controls other than Back are
active in Preview.

### Persistence and rename labels

Layout persistence remains the versioned checksummed `BENT` v1 record in the
plugin app folder alternating `settings.a` / `settings.b` (no atomic rename
API; `dsn_fs_write` truncates in place): `"BENT"`, version 1, `seq: u32`,
`modules: u8` (bit0 book, bit1 stats strip, bit2 library, bit3 entries-written
ignored, reserved 0), `count: u8` ≤ 48, **byte 11 = shelf tab** (0 New, 1
Recent, 2 Pinned; sanitized to 0 on any value > 2), then count × `{id_hash
u64, flags u8}` (bit0 visible), then FNV-1a-64 checksum over `0..12+9*count`;
total `20+9*count` ≤ 452 B. Old v1 layout records have byte 11 = 0 and remain
byte-compatible, loading as New without migration; missing/corrupt settings and
corrupt shelf-tab bytes fall back to New. Selecting New/Recent/Pinned
saves immediately (same A/B slot alternation and “Couldn't save layout” notice
path; a failed write keeps the in-memory selection). The loaded selection is
used on cold launch and after return from reader/apps (Home cold-starts and
re-reads the record), including empty or unavailable Library states as long as
the tab id is valid.

Custom display names live in a **separate** versioned checksummed A/B sidecar
`labels.a` / `labels.b` (`"BNLB"` v1): header 12 B (`magic 4`, `version u8`,
`seq u32`, `count u8`, reserved 2), count × `{id_hash u64, len u8, 1..=32
UTF-8 bytes}` keyed by stable entry id hash, footer 8 B FNV-1a-64 checksum;
maximum record `12 + 48*(9+32) + 8 = 1,988 B` (read buffer 1,989 B allocated
fallibly on heap and reused). The newer valid seq wins (tie → A), a corrupt/
missing sidecar loads defaults without failing, unknown/duplicate/removed-
plugin labels are ignored and cleaned on the next save, and old BENT records
need no migration. Reset removes the custom label entry; custom labels equal to
the default are not stored. Save happens immediately on every module/entry
toggle, move and rename (not on Done): write the other settings slot and labels
slot with `seq.next` (wrap 0→1); a failed settings or labels write keeps the
in-memory change, leaves the last good slot untouched and shows “Couldn't save
layout” in the Customize header subline or the Home header date subline (right aligned; no deck-head space). Sanitize drops
unknown/duplicates, forces the two fixed IDs (Settings, File Transfer) present
and visible, keeps hidden optional state and positions, appends missing fixed
IDs then newly discovered entries in default order (new optionals visible only
while fewer than 8 are visible, else hidden), trims loaded records over 8
visible deterministically to fixed + earliest optionals and writes the trimmed
record back, and caps at 48 (fixed/built-ins kept; extras omitted with a quiet
“Some plugins omitted” note). Both Reading Stats affordances can be hidden
together; Customize remains the recovery path.

### Hardware Home button in Customize (platform limitation)

CrossPoint's `DessenAppActivity::handleHomeGesture()` returns `homeLauncher`
and `ActivityManager` consumes the Home gesture before the dessen/xpui runtime
sees it; `xpui-dessen`'s input backend reports `was_home_gesture() = false`, so
a home-launcher plugin cannot receive the hardware Home button event. On the
X4 Pro emulator, pressing Home while Customize is open leaves the screen
pixel-identical (confirmed by identical capture hashes), while the Customize
header back arrow returns a pixel-identical Home screen. The plugin-side
equivalent is therefore the visible Customize back arrow, Done button and Back
key (all close to Home now); making hardware Home close Customize requires a
firmware change to forward/close the active home-launcher overlay — not faked
in plugin code.

## Controls, focus, accessibility

- Touch and keys reach every control; no drag-only or long-press-only action.
- Home keys: Up/Down/PageBack/PageForward walk focus stops in reading order
  (Customize, hero if present, unified reading-pulse strip if shown, shelf
  tabs, active shelf rows, visible shortcut tiles), Left/Right switch shelf
  tabs when focus is in them (otherwise prev/next), Confirm activates; Back is
  a root no-op. The pulse strip is one focus stop opening Reading Stats; a
  focused active shelf segment wears a white inset ring on its solid-black
  pill, while a focused inactive segment draws a 2 px ink inset ring on paper
  (so the active segment stays the only solid-black pill).
  Customize: Up/Down walk back arrow, tabs, module toggles + Preview (Modules)
  or entry toggle/rename/available up/down arrows (Shortcuts), then Done;
  Left/Right switch tabs when a tab is focused; Confirm activates (back arrow
  or Done closes to Home; Preview opens Home Preview; rename opens the blocking
  keyboard; arrows only exist at valid positions and move focus to the opposite
  valid arrow after reorder). Back key closes Customize/Preview. Stats: Back
  arrow/Back pops to Home. Home Preview: Back arrow/Back returns to Customize.
- Focus indicator is solid black with white text/icons for white controls, or
  a 2 px white inset ring on already-black tiles/tabs; the Customize back
  arrow is plain black unfocused and white on a solid black 56×56 target when
  focused, matching Stats/Preview's arrow. There are no dashed-disabled
  arrows. No grey, dither or scrim anywhere.
- Targets: 56 px sliders/back/Done/Preview/tabs/rename/arrows/shelf-tabs; rows
  and tiles ≥56 px.
- `inspect` builds report buttons, tabs, checkboxes, rows, icons, images,
  status texts (with `ink_height=12`) and progress for screen tests; shipped
  builds compile all reports out.

## Layout, memory and budgets

Layout is computed from `Renderer::screen_size()` and
`Font::ui()/ui_small().line_height()` (never hardcoded text heights), 20 px
side margins; the shared status strip uses fixed native CrossPoint geometry
(panel top 10, strip height 20, 22 px side inset, Ubuntu 8 label glyphs), with
the board's top safe inset subtracted so it lands at panel ink rows 14..25 on
every screen. At real device metrics (UI_12/UI_10 30/25 px, 466×788 safe area)
the full Home is **764 px** (< 788) at normal density and compacts in order:
Level 0 equal inter-module gaps **16 px**, top/bottom 8/12, inner gaps 4, hero
padding 8, metric-derived pulse strip **67 px**; Level 1 inter-gap 10 px,
top/bottom 6/8, inner gaps 3, hero padding 7, strip 67 px (degraded Home
**759 px**, still 3 shelf rows); Level 2 inter-gap 6 px, inner gaps 2, hero
padding 6, strip 67 px; only then last-resort shelf rows 3→2, keeping the
88×132 hero, segmented tabs, boxed list, shortcut grid and all required
controls. Golden metrics Home is **740 px** at Level 0 (inter-gap 16, strip
64 px). All three **visual border-to-border module gaps are equal**: hero
bottom→strip top, strip bottom→segmented tab pill top, and boxed list bottom→
first shortcut tile top (normal **16 px**, degraded Level 1 **10 px**, Level 2
**6 px**). The shelf-tab 56 px hit row is pulled up by the pill inset
(8/4 px at Level 0/1; always a 2 px non-overlapping clearance) so its visual
pill top matches the strip gap; inside the library the tabs→box visual gap is
10 px normal (8 px pill bottom inset + 2 px `SHELF_TAB_LIST_GAP` from hit-row
bottom to box). The Shortcuts heading is removed entirely (no deck-head
height; deck starts at the module slot directly, accessible `list
"Shortcuts"` role). Boxed rows use `shelf_row_h = max(56, body+small+2)`
(device 57, golden 56); box heights 1/2/3 rows are 61/120/179 px device
(60/118/176 px golden). Shortcuts rows scroll whenever measured content
exceeds the viewport (8 rows fit at reference fonts; >8 always scrolls).
Cover buffer caps are 1,720 B (height 132) and 868 B (height 96). Customize
Modules/Settings, the full-screen Home Preview (slot heights from content
height: book 96..152, stats 64/67 metric-derived, library 76..112, remaining
roam for shortcuts + hidden placeholders; no Shortcuts heading), Stats and the
Shortcuts list fit the 480×800 safe area in goldens and real captures.

Measured with `dsn test --peaks` (release build, all 181 walks, including
`stress48` with 43 non-Library plugins + Library, cached icons and missing
`cat-hashes`): `heap_peak = 35,144 B` of `heap!(38912)` (+10%),
`stack_peak = 4,276 B` of `stack!(5120)` (+19%); both multiples of 256 and
within peak+10%..+50%. Current `dsn report` measures asks 202,208 B and code
152,808 B, within the unchanged `Cargo.toml` budget (`asks = 203,008`,
`code = 153,584`, `heap_peak = 35,144`, `stack_peak = 4,276`, slack 256 B),
with `APP_MEM=262144` (256 KiB link cap; PSRAM ceiling 4 MiB) and
`stack!(5120)` matching `.cargo/config.toml` `APP_STACK=5120`. The historical
QA Round 12 release image was `app.bin` 158,612 B (sha256
`9e81f4c050b0f194ca69d5938a09bd64bdb228514aac115f7182219468f12446`), staged
`manifest.json` 301 B (`dsn report` counts the 400 B source `app.json`). The
screen suite is 181 walks over 118 480×800 goldens
(`tests/golden/bento-home/`, 118 PNG + 118 `.elements`); `overflow` stores an
old/corrupt record with 12 visible entries to exercise deterministic trim +
persist; `home-strip-focus`/`home-tab-focus`/`home-tab-focus-inactive` cover
keyboard focus on the unified strip and segmented shelf tabs; `home-large-stats`
covers 123-day streak and duration formatting; `long-titles` covers long
title/progress bounds; `shelves-two`/`shelves-one`/`shelves-none` cover boxed
list 2/1/0 row reserves and stable Shortcuts; shelf-tab persistence fixtures
(`shelf-recent`, `shelf-pinned`, `library-unavailable-pinned`,
`empty-library-pinned`, save-fail) cover cold reload and fallbacks; Preview/
rename walks cover the new third level, label sidecar, reset/cancel/write-fail/
corrupt/migration paths and omitted end arrows.

Startup loads the complete Home before its first frame: `Home::new` reads
settings/clock/status (the cold firmware battery read is ~84 ms), then
synchronously runs **LoadCore** (bounded discovery/manifests/DSN1, recents/
current/shelves/Library cache/entry merge), **LoadStats** (when the strip is
visible; a hidden strip still defers the log until Stats opens; incremental
cache hit or full parse), **LoadCover** (132 px hero when the book module is
shown) and **PrepareIcons** (cached BMP decode + at most 8 visible
conversions), then returns the ready state. Shipped builds therefore paint the
complete Home — including real cover or honest placeholder, shelves, stats and
entry tiles — as their first frame with one panel refresh and no
skeleton/loading flash; a failed stage still degrades and never loops.

Measured on eink-qemu (guest log timestamps, DessenApp entry → display commit
/ final DRF completion; 480×800 X4 Pro firmware, `--sleep off`, same cards):

| Path | QA Round 12 final 158,612 B build (display / final) |
|---|---|
| Cold warmed card (full log parse, cache write; 2 runs identical) | **611 / 1,133 ms** |
| Cold with matching `stats.cache` (2 runs identical) | **525 / 1,046 ms** |
| Return from reader (reader log unchanged, cache hit) | **442 / 1,841 ms** |
| Return from reader (real session appended, `secs:15`) | **486 / 1,884 ms** |
| Return from Library plugin | **441 / 963 ms** |
| First-use cold cover+icons (`card-raw.img`, 2 runs identical) | **1,149 / 1,670 ms** |

All QA Round 12 runs paint one final Home frame after DessenApp entry with one
DRF refresh (cold boot totals splash + logo + final Home: 3 frames, 2 panel
refreshes), no skeleton/blank/stale frame, and immediate taps work. QA Round 12
verified the final 158,612 B build **READY FOR DEVICE INSTALL/DOCS** — 12/12
PRD criteria PASS, 0 FAIL, 0 BLOCKED — with all 42 real 480×800 device captures
refreshed from that build (27 changed, 15 pixel-identical; four golden PNGs
untouched); startup timings above are from that run (max 12,565,540
instructions). Physical install and hardware-only checks remain with the lead.

- **Fixed floor:** the single UC8279 full refresh costs ~1,328 ms and
  Dessen/XPUI init before the plugin is ~58 ms, so ~1.39 s is outside Home.
  The remaining reader-return path after this pass: plugin load ~305 ms
  (discovery 49, CAT3/recents dashboard 154, reading stats 41 on cache hit or
  85 when extending one appended line, cover 20, icons 27, settings/clock 2),
  first-frame render ~56 ms, panel refresh ~1,329 ms. Before: plugin load
  ~640 ms (discovery 124, dashboard 256, stats 196 full parse, cover 20, icons
  28), render ~139 ms, init ~57 ms, refresh ~1,328 ms.
- **What changed:** JSON string decoding reserves once and borrows unescaped
  keys (full log parse 182 → ~72 ms); incremental `stats.cache` avoids reparse
  (cache hit 41 ms vs 127 ms full parse+write; appended line extend+write
  85 ms); discovery reads a 513 B manifest scratch first and allocates the
  8 KiB cap only for larger manifests, starts with 1 KiB root listings
  (retrying 8 KiB only on `DSN_ERR_TOO_BIG`), reserves only 4 plugin slots up
  front and reuses one manifest buffer; CAT3 `deleted`/`pins`/recents use the
  always-allocated 1,600 B slot buffer first (16,448/10,752 B caps only on
  overflow), progress is queried once per unique recent path, and already
  probed recents supply existence results for matching pins/added rows
  (adaptively removing ~20 KB of startup heap); Home renders rounded 2 px
  outlines as two native solid fills and uses direct raw text draws where a
  width was already measured (render 131 → 47 ms). All bounded validation
  (manifests, DSN1 header/entry/EOF, CAT3, probes) is unchanged and shipped
  startup remains one paint / one refresh.
- The inspect-only `.boot-hold` marker keeps the neutral `SkeletonView` (real
  structured status/header, placeholder shapes and “Loading...”, no
  empty-state claims) for the `home-skeleton` walk, and `.stage-hold` stops
  after LoadCore so the `home-loading` walk verifies the partial frame's
  controls and captures its golden; inspect-only blank coalescing remains
  available as a test fallback.

## Architecture and data sources

Bento Home is one plugin folder with a plugin-local Cargo workspace (`.`,
`tests/unit`). It consumes the two repo-root shared crates as path dependencies
(`../crates/dessen-data`, `../crates/dessen-ui`); source builds/tests require
the repo checkout, while a built `build/plugin/bento-home/` card folder stays
self-contained. `src/` separates the pure logic that can be host-tested
(`text`, `layout`, `settings`, `discovery`, `entries`, `icon`, `adapter`) from
the device edge (`device`, all `xpui_dessen::system` calls), the shared crates,
and the XPUI screens/views (`screen`, `views`, `stats_screen`, `stats_view`,
`status_bar`, now a thin wrapper around `dessen_ui::status`). `tests/unit`
compiles plain modules by `#[path]`; the `inspect` feature only adds test
descriptions and test hooks and is never shipped.

The repo-root `crates/dessen-data` (`dessen-data`, `no_std` + `alloc`) owns the
pure shared formats: `library` (CAT3 `catalog-meta`, 1,600 B slots,
recent-order stream, `cat-hashes`, `pins`, `deleted`), `reading` (2 KiB
streaming session-log parser, incremental BTS1 cache encode/decode,
day/streak/week math, Books / Books' worth approximations), `json` (bounded
scanner/string-array decoder plus `json::stream` ranged-read parser), and
neutral `hash`/`fmt` helpers. It is standalone (own Cargo.toml/Cargo.lock,
`.cargo/config.toml` with `target = "host-tuple"`, `rust-toolchain.toml`), has
25 host unit tests plus `tests/library_guard.rs` over copied fabricated fixture
bytes (`tests/fixtures/`, written by `tools/gen_fixtures.py` to
`../crates/dessen-data/tests/fixtures/`), and is now consumed by Bento Home,
Library (CAT3/recents/pins parsers, `push_u32`, byte guard) and Firmware
(`json::stream`) — the old plugin-local crate and any Library/Firmware
adoption-deferred notes are obsolete. `crates/dessen-ui` (`dessen-ui`, 17 unit
tests) supplies the shared UI primitives Bento adopted: status strip
(Ubuntu 8 masks/geometry/charging/unknown), shared Bento-style header,
segmented pill tabs (dynamic count/direction), generic built-in glyphs
(including the compact 12 px finished checkmark) with attribution, and
text/date/duration helpers; the dead plugin-local `status_font` shim was
removed, and the shared-crate extraction itself was pixel-identical (all 181
walks pass; latest New/Recent/Pinned, `#N` series and checkmark polish updates
goldens intentionally). Also standalone with its own lock/config/toolchain;
source builds need the sibling crates. CAT3 v3 is frozen: a format bump must
change the crate and both consumers (Home rejects mismatches and falls back;
Library rebuilds its cache). Historical PRD/TECH-SPEC/QA documents under `docs/`
remain frozen snapshots mentioning the old plugin-local crate path; current
code uses the repo-root crates above.

| Data / source | Use | Access and limits |
|---|---|---|
| Library plugin folder (`catalog-meta`, `cat-rec-<n>`, `cat-recent-desc`, `cat-hashes`, `pins`, `deleted`) | New / Recent / Pinned series, shelf rows and deleted tombstones | Read-only ranged streaming; only when the Library plugin's `app.bin` passes DSN1 validation and `catalog-meta` is exactly 32 B `CAT3` v3 with no `cat-rebuild`; never writes, prunes or scans Library files; missing/corrupt cache → **Library data unavailable** and firmware recents fallback |
| Firmware `dsn_recents`, `dsn_book_progress`, `dsn_book_cover` | Recently-opened current book, Recent shelf fallback, progress, cover | Opened recents only for "Now reading"; cover is 88×132 / 64×96 clipped; `dsn_book_cover` is a firmware API that may extract the current EPUB and cache a thumbnail under `/.crosspoint` (Home's own code does no EPUB/OPF/card walk) |
| `/.crosspoint/reading_sessions.jsonl` | Built-in Reading Stats | Streamed in 2 KiB chunks with bounded memory (2 KB chunk + ~2.1 KB tally); no whole-log load; append-only incremental `stats.cache` in Home's app folder keyed by offset/prefix/tail hashes + clock day, full-stream fallback on any mismatch/corruption; the log is never written; approximations are labelled on screen |
| Plugin roots `/.crosspoint/plugins`, `/plugins`, `/.plugins` | Optional shortcuts, icons and device catalog entries | Bounded discovery (64 dirs/root, 96 total, 43 candidates); manifest and `device.json` each ≤ 8 KiB, manifest ≤ 8 known `requires` tokens; DSN1 RV32IM validation or valid `device.json` `browse.url` catalog; catalog launch opens the native Plugins picker after a bounded re-probe; icons lazily converted to a 32×32 1-bit BMP cache |
| `dsn_clock`, battery/status | Header date/greeting, native-matched status bar, Stats day math | Invalid clock anchors Stats to the newest valid session day and shows **Device date unavailable**, with a blank status time; status bar is 24 h Ubuntu 8 time + right-aligned percent + 16×12 outline/nub glyph with charging bolt on external power (hidden when unknown); no Wi-Fi/storage/extra indicators |
| App folder from `dsn_fs_app_dir` (`settings.a`/`settings.b`, `labels.a`/`labels.b`, `ic-<16hex>.bmp`, `stats.cache`) | Layout/label persistence, icon cache, incremental stats tally | Only files Home writes (plus the firmware's own cover thumbnail cache): `BENT` v1 A/B layout records plus `BNLB` v1 A/B labels sidecar (≤1,988 B, keyed by entry id hash, 32 B labels) written immediately on change; icon cache keyed by folder + manifest id + version + icon name (no mtime); `BTS1` checksummed `stats.cache` rewritten only when the log offset advances |

**Privacy:** Bento Home is fully offline — no network calls, accounts,
telemetry or analytics. It reads only the local card paths above and writes
only its own app-folder layout record, icon cache and incremental
`stats.cache`. It never modifies Library plugin files, `pins`/`deleted`, the
reading log, firmware recents or firmware settings. All test fixtures, EPUBs, book titles and authors used by tests,
screenshots and the demo video are fabricated; no real user data ships in the
plugin.

## Data formats, caps and known limitations

- **Caps:** MAX_ENTRIES 48 (record 48), ≤ 32 pins/deleted paths each
  (16,448 B list buffers), 10 recents (10,752 B buffer), Library catalogue
  `book_count` u16 (max 65,535), slot 1,600 B (8 per 12,800 B shard),
  manifest ≤ 8,192 B and `device.json` ≤ 8,192 B with ≤ 8 known `requires`
  tokens, 8 visible shortcuts of up to 48 retained entries, custom shortcut
  labels ≤ 32 UTF-8 bytes (≤ 48 labels; sidecar ≤ 1,988 B), discovery ≤ 64 dirs
  per root / 96 total / 43 plugin candidates, manifest/device first read 513 B
  then full 8 KiB cap only when needed, icon cache read ≤ 2 KiB and decoded ≤ 32×32 /
  ≤ 132 B, reading log lines ≤ 512 B (firmware max) with torn last line
  ignored, Stats completion dedupe 64 docs (`About 64+ books`), 371-day ring
  (53 weeks), `stats.cache` fixed 2,054 B (BTS1 v1 + FNV-1a-64 checksum, 32 B
  prefix/tail fingerprints, clock-day tag).
- **Shared data crate:** the pure CAT3/reading parsers live in repo-root
  `crates/dessen-data` (`dessen-data`) with its own copied fabricated guard
  fixtures; Library and Firmware adopted the same crate (see
  [Architecture and data sources](#architecture-and-data-sources)). CAT3 v3 is
  frozen; a format bump must change the crate and both consumers (Home rejects
  mismatches and falls back; Library rebuilds).
- **No native index:** `library.idx` (CLX1) is never parsed; only the Library
  plugin's CAT3 cache/orders/slots/pins/deleted and firmware `dsn_recents` /
  `dsn_book_progress` / `dsn_book_cover` are read.
- **Platform scope:** requires PSRAM; non-PSRAM boards are unsupported and
  cannot give the plugin enough memory. The firmware Home Launcher picker and
  direct `dsn_open_app` do not enforce manifest `requires`; Home filters its
  own discovered plugin entries (`psram`, `touch`, `buttons` against board
  facts), which is the enforcement point for this MVP.
- **Stale Library cache & icons:** no mtime/stat API, so same-path replaced
  books or updated caches/icons appear as cached until Library Refresh /
  plugin version-or-icon change; Home never triggers a Library scan, shows a
  valid-but-stale cache as-is, and does not prune stale icon cache files.
- **Stats cache assumptions:** the reading log is append-only; validation
  checks cached offset/prefix/tail hashes and the clock day (no mtime). A
  same-length edit preserving the first/last 32 B could be missed; clock/date
  changes, truncation, corruption or read errors fall back to a full parse.
  Empty/unavailable logs write no cache; cache writes go only to Home's app
  folder and failures are ignored.
- **Launch guarantee (post-probe firmware fallback):** pre-launch
  probe/validation is best-effort; after a passed probe firmware OOM, race,
  corrupt target or bad instruction stream can still leave Home to built-in
  Home without an inline notice. Opening any external target ends Home and
  cold-starts it on return.
- **Cover side effect:** firmware `dsn_book_cover` extracts current-book
  EPUB/OPF metadata and caches a thumbnail under `/.crosspoint` (exception;
  Home's own code does no EPUB/OPF/card walk and no Library writes).
- **Stats date unavailable:** rendering is verified by unit tests and
  emulator QA with the clock unset (not by a golden walk; the dsn host clock is
  fixed at 2025-11-24 16:00 UTC).
- **Test-only probe-failure hook:** the `inspect` test build (feature
  `inspect`, never shipped) makes the pre-launch probe fail for targets named
  by lines in `/app/.launch-fail` (entry id or book path). This gives a
  deterministic golden for the inline “Couldn't open …” notice; shipped builds
  compile the hook out. Real removal-between-load-and-tap is verified in
  emulator QA.
- **Status bar (native Home parity):** CrossPoint's built-in Home capture on
  the same X4 Pro eink-qemu firmware/theme measured clock ink x30..68 y14..25,
  percent x396..427 y14..25, glyph body x433..448 + nub x449..450 y14..25
  (16×12 + 2×6 nub, 4 px label gap, Ubuntu 8 `SMALL_FONT_ID` label at 12 px
  ink). Bento's embedded Ubuntu 8 status glyphs and native battery glyph
  land on the same panel coordinates on Home/Customize/Stats/skeleton; its
  pixel sets match native Home exactly at 16:00 + 80%, 7% charging and 100%
  charging (545/458/577 ink pixels). Solid black/white only; unknown battery
  hides percent and glyph (no fake 0%); unset clock leaves time blank; 100%
  label + glyph fit the right edge. No Wi-Fi, IP or storage indicators exist.
- **Skeleton/loading:** shipped builds load all startup data before the first
  paint, so the first frame is the complete Home (one refresh, no skeleton or
  loading flash); the neutral `SkeletonView` (status/header + placeholder
  shapes + “Loading...”, no empty-state claims or zero counts) is retained for
  the inspect-only `.boot-hold` `home-skeleton` walk, and `.stage-hold` pauses
  after LoadCore for the `home-loading` partial-frame golden/check walk. A
  failed stage still degrades without loops.
- **Hardware-only checks:** ghosting/flicker of large black tiles on the real
  X4 Pro panel, real 2-grey cover/icon dither legibility, write-failure
  notice/power-loss A/B resilience on real FAT, non-PSRAM/`requires` filtering,
  post-probe firmware fallback, and physical Confirm/Back keys (the X4 Pro
  hardware has no dedicated Confirm/Back pins) remain hardware checks; see
  [Emulator and hardware QA](#emulator-and-hardware-qa) and
  [`docs/QA-REPORT.md`](docs/QA-REPORT.md).

## Tests and development

Fabricated fixtures and `bento-home.png` are generated by
`python3 tools/gen_fixtures.py` (never ship fixture data; tests only). The
fixtures cover: `full` (opened current book, recents, CAT3 cache with
series/added/pinned/valid hashes and a deleted tombstone, valid DSN1 plugin
apps + icons, reading log with completions/progress), `added-only`, `no-book`,
`read-current`, `no-library`, `empty-library`, `corrupt-library`,
`library-newer`, `library-rebuild`, `library-hashes-missing`,
`library-hashes-short`, `deleted-recents`, `corrupt-order`, `missing-target`,
`app-corrupt`, `manifests-bad`, `requires-filter`, `overflow` (12 entries),
`icons-bad`, `stress48` (43 non-Library plugins + Library, cached 32×32 icons
mixed with rejected wide/tall cached BMPs and invalid sources, missing
`cat-hashes`), `loading` (inspect-only `.stage-hold` after LoadCore),
`skeleton` (inspect-only `.boot-hold` before LoadCore), `probe-fail`,
`save-fail`, `saved-reordered`, `saved-fewer`, `saved-minimal`,
`saved-corrupt`, `stale-library`, `no-sessions`, `empty-sessions`,
`corrupt-sessions`, `session-books-worth`, `long-log` (1,050 sessions),
`series-labels` (indexed series, `Standalone` omitted, already-marked series
and an overlong series/author truncation), `catalog-plugins` (manifest+icon
catalog, device-only catalog, app precedence, web/event-only, empty/non-string
URL, corrupt/oversize, quarantined), `catalog-persisted`, `catalog-probe-fail`
(inline launch notice), `shortcuts-3`/`shortcuts-4`/`shortcuts-5`/`shortcuts-6`/
`shortcuts-7` (one-row and balanced 3+2/3+3/4+3 layouts), `max-eight` (8 visible
+ hidden disabled optional, swap, re-enable), `large-stats` (123-day streak,
`5h 18m` duration formatting), `long-titles` (long shelf/hero titles with
37%/10% and finished-checkmark progress), `shelves-2`/`shelves-1`/`shelves-0`
(boxed list
2/1/0 row reserves), `shelf-recent`/`shelf-pinned`/
`library-unavailable-pinned`/`empty-library-pinned` (persisted shelf-tab
selection + empty/unavailable fallbacks), `renamed` (persisted custom
labels on fixed/optional/app/plugin entries incl. a long bold-ellipsis name),
`labels-corrupt` (corrupt label sidecars fall back to defaults),
`rename-cancel` (inspect-only `.cancel-input` marker exercises keyboard
cancel), `stats-cache-valid` (matching BTS1 cache), `stats-cache-append` (cache for the log prefix before its last
line, proving incremental append), and `stats-cache-corrupt` (corrupt cache
falls back to full parse).
`tools/gen_fixtures.py` also writes the shared data crate's copied guard
fixtures under `../crates/dessen-data/tests/fixtures/`. Do not edit goldens by
hand or raise the 1 px tolerance; open every changed golden PNG before
`dsn test --update`.

Run from `bento-home/` (source builds/tests require the repo checkout for the
sibling `../crates/dessen-data` and `../crates/dessen-ui` path deps; a built
`build/plugin/bento-home/` card folder is self-contained):

```sh
dsn check                          # 0 problems, 0 warnings
dsn build                          # release app.bin + build/plugin/bento-home/
dsn test                           # all 181 walks (checks, standards, 118 goldens)
dsn test --peaks                   # release heap/stack peaks
dsn report                         # bytes on card, memory, boards, largest code
dsn report --update-budget         # budget fields in Cargo.toml
dsn check --budget
cargo fmt --check
cargo clippy --release -- -D warnings
cargo clippy --release --features inspect -- -D warnings
(cd tests/unit && cargo test --locked && cargo clippy --all-targets --locked -- -D warnings && cargo fmt --check)
# Shared crates run with each crate folder as cwd (own host-tuple config/toolchain):
(cd ../crates/dessen-data && cargo test --locked && cargo clippy --all-targets --locked -- -D warnings && cargo fmt --check)
(cd ../crates/dessen-ui && cargo test --locked && cargo clippy --all-targets --locked -- -D warnings && cargo clippy --all-targets --locked --features inspect -- -D warnings && cargo fmt --check)
```

Current release gates (2026-12-29): `dsn check` and `dsn check --budget` 0
problems / 0 warnings; `dsn test` 181 walks, 0 failed (118 PNG + 118
`.elements` goldens); `tests/unit` **55 passed**; `crates/dessen-data` **25
unit + 3 guard passed**; `crates/dessen-ui` **17 unit passed**; `cargo fmt
--check` and clippy (release and inspect, plugin/tests/shared crates) clean;
fixture generator deterministic and fixture tree unmutated by tests;
shipped-binary scan clean (no inspect markers). The earlier shared-crate
extraction was pixel-identical; the latest New/Recent/Pinned, `#N` series and
checkmark polish updates the goldens intentionally while keeping 181 walks
passing. Stack peak 4,276 B and heap 35,144 B are unchanged; measured asks/code
202,208 B / 152,808 B are within the unchanged Cargo budget (203,008 /
153,584 B + 256 B slack). Independent eink-qemu QA is recorded in
[`docs/QA-REPORT.md`](docs/QA-REPORT.md): QA Round 12 on the final 158,612 B
build (sha256 `9e81f4c050b0f194ca69d5938a09bd64bdb228514aac115f7182219468f12446`;
pre-latest-polish visuals) is **READY FOR DEVICE INSTALL/DOCS**, 12/12 PRD
criteria PASS, 0 FAIL, 0 BLOCKED, with all 42 real 480×800 device captures
refreshed from that build (27 changed, 15 pixel-identical re-captures; four
golden PNGs untouched); earlier QA Round 9 (147,064 B), Round 10 (157,240 B)
and Round 11 (157,596 B) were READY. The installed strip-fit 157,692 B build
supplied physical-device feedback; the boxed-list/title-line-progress/equal-gap
build also passes all local gates, 181 walks / 118 PNG + 118 `.elements`
goldens, and 55 app + 25 dessen-data + 3 guard + 17 dessen-ui unit tests.
Physical device install and hardware-only checks remain with the lead.

The shared crates and `tests/unit` each have a local `.cargo/config.toml` with
`target = "host-tuple"` so running Cargo from inside them does not inherit the
plugin's riscv target/rustflags; the shared crates and `bento-home/` each pin
Rust 1.100.1 in `rust-toolchain.toml` and commit their `Cargo.lock`. There is
no root workspace: run shared-crate Cargo commands with the crate folder as cwd
(`cd ../crates/dessen-data` / `cd ../crates/dessen-ui` from here, or `cd
crates/...` from the repo root); do not use `--manifest-path crates/...` from
`bento-home/` or the repo root because Cargo reads `.cargo/config.toml` from
the current directory and would inherit the riscv target/flags. Repo CI
(`.github/workflows/test.yml`) runs the `library`, `firmware`, `bento-home`
matrix with the dessen-test action plus per-plugin format, clippy and unit
steps, and a `shared-crates` lint matrix over `dessen-data` and `dessen-ui`
(working-directory `crates/${{ matrix.crate }}`); releases use per-app
`<app>-v<version>` tags (or legacy `v<version>` when unique) in
`.github/workflows/release.yml`.

`tests/unit` includes the pure app modules by `#[path]` (text, layout,
settings, discovery, entries, icon, adapter) and covers CAT3 meta/slots/
orders/pins/deleted/hashes fallback (including 3-pin cap and early shard-scan
stop), series formatting (`Series · #N`, `Standalone`/empty omitted,
existing `· Book N` / `· #N` markers kept without duplication, long labels),
series enrichment on New/Recent/Pinned (including missing catalogue slots and a
long series), read marks (`ProgressMark` none/percent/finished checkmark),
reading-log
streaming/error classification/formulas/Books fallback/overflow/clock-invalid anchor, JSON escapes/malformed/bounded string
arrays, settings encode/decode/checksum/A-B/sanitize/corrupt plus BNLB label record
roundtrip/validation/migration, entry fixed(Settings/File Transfer)/
optional/merge/max-8 trim+re-enable/cap 48, custom-label apply/reset/cancel
fallback, omitted-end-arrow action geometry, greeting boundary hours
(0,4,5,11,12,17,18,20,21,23), discovery roots/priority/
quarantine/bounded manifests/device.json catalog parser/matrix/DSN1, icon
keys/BMP palette/rows and 32×32/132 B rejection cases, layout
compaction/scroll/cover crop/caps, unified pulse-strip three-zone/dividers,
segmented shelf-tab and Customize two-tab pill/segment/hit geometry and
spacing/fits for standard/compacted/library-hidden metrics, BENT shelf-tab
roundtrip/compat/sanitize, duration formatting, and stack formatting buffers. The shared data crate runs its own
25 unit tests plus `tests/library_guard.rs` over copied fabricated CAT3 and
reading-log fixture bytes (no repo-root or `../library` paths); the shared UI
crate runs its 17 host unit tests. Screen walks
use fabricated fixtures only, with keys-only (`board=buttons`) and touch
(`board=touch`) walks, `pushed` Stats walks, golden 480×800 screens, and
`standards = taps actions`. Status checks assert `font=small ink_height=12`,
clock/percent side relations and `above` the Home/Stats header; Stats walks
also assert the `pushed` bar and `role=back` button on full/empty/worth and
other pushed states. `home-settings-focus` checks the focused Settings tile and
its white-on-black gear golden; other Home goldens cover the unfocused
black-on-paper gear and Customize's 28 px gear rows. Clock-invalid (no-date)
rendering remains unit-tested and emulator-verified rather than a golden walk
(the dsn host clock is fixed). `home-strip-focus` covers keyboard focus on the single unified reading-pulse
strip; `home-tab-focus` and `home-tab-focus-inactive` cover focus on the
active and inactive segmented shelf tabs (active remains the only black pill).

### Emulator and hardware QA

Historical QA captures and evidence below describe earlier builds before the
latest consistency/read-mark polish (`Added` tab label, `Book N` series format,
`Read` text); current UI uses New/Recent/Pinned, `#N` and the finished
checkmark, and QA is recapturing the images separately.

QA Round 12 verified the final 158,612 B build on real CrossPoint firmware in
eink-qemu: **QA Round 12 verdict READY FOR DEVICE INSTALL/DOCS — 12/12 PRD
acceptance criteria PASS, 0 FAIL, 0 BLOCKED** (one minor non-blocking long
catalog probe-notice ellipsis), with all 42 real 480×800 device captures in
`screenshots/device-*.png` refreshed from that final build (27 changed,
15 pixel-identical re-captures; the four golden PNGs untouched); full evidence,
commands and residual notes are in [`docs/QA-REPORT.md`](docs/QA-REPORT.md).
Covered on eink-qemu: boxed shelf list (one 2 px rounded outline, full-width
2 px rules, 3/2/1-row heights 179/120/61 px, 0-row 41 px honest message,
max-across reserve keeping Shortcuts fixed), plain title-line progress and
long-title ellipsis/clipping, no Shortcuts heading, equal 16/10 px module gaps,
segmented shelf/Customize tabs, 67 px strip with `WEEK` and clearances,
shelf-tab BENT byte-11 persistence across reader/Library/cold relaunch, Preview
and rename/BNLB paths, launcher selection and cold reboot, root Back no-op and
long-press escape, native Settings/Transfer/Explorer/Plugins, Library plugin
and book handoff/return, shelf book glyph and all-shelf series (including
truncated long series, Standalone omission and `#N`), native status parity,
stats-cache append/corruption/clock edge checks, Stats push/back and
empty/worth/no-date/long-log states, Customize tabs/toggles/reorder persistence
A/B, balanced shortcut grid/max-8 disabled toggle/Files/Plugins optional
toggles, device.json catalog shortcuts and native Plugins picker launch,
88×132/64×96 covers (clipped 3:4 + coverless placeholder), icon
conversion/fallback, live probe failures (removed Library/book/catalog between
load and tap), strict 2-level ink/paper screens, and one final Home frame /
one DRF refresh startup timing (table above). Physical device install and
hardware-only checks remain with the lead.

Local eink-qemu verification of the 144,996 B status/Stats build (same
CrossPoint firmware/theme/card, RoundedRaff, `--rtc 2025-11-24T16:00:00`,
fabricated fixtures) confirms the user-reported fixes: built-in Home and Bento
Home status pixels are **identical** (545 ink pixels at 16:00 + 80%, 458 at
7% + charging bolt, 577 at 100%), with ink rows y14..25 and right battery edge
x450; Stats draws the same 545 status pixels at the top, its header row
below with back arrow + "Reading stats" + rule, and tapping the new back
target (panel 42,62) returns to a pixel-identical Home; the RTC-1970 no-date
capture shows a blank clock slot, matching battery, the **Device date
unavailable** note and fits y14..788. All 71 goldens for the status/Stats
change were updated and inspected; the gear change later brought the suite to
72 goldens/124 walks, the combined Shortcuts/catalog update to 88 goldens/143
walks, and the reading-pulse alignment update to 89 goldens/145 walks.

Local eink-qemu verification of the prior 145,132 B gear build confirmed the
Settings tile uses CrossPoint's canonical 32×32 `icon_settings_32` gear:
unfocused 283 ink pixels / 741 paper pixels (0 mismatches), focused exact
white-on-black inversion (283 white pixels on black, 0 mismatches; 2-level ink
only, no dither), and the Customize Shortcuts row uses the same gear at 28 px.
The prior 146,996 B combined build was verified on 480×800 eink-qemu captures
over the fabricated full fixture card with real Plugin Hub `device.json` and a
fixture catalog: live shortcut counts N=3..8 rendered one-row N=3/4 and
balanced 3+2, 3+3, 4+3, 4+4 rows with equal full-width tiles and no clipped
labels (N=1 is unreachable live because the 2 fixed shortcuts are always visible;
the layout unit test covers N=1..8 arithmetic); max-8 Customize showed
the dashed disabled unchecked optional and the "Maximum 8 shortcuts" hint with
no clipped count (device fallback "5 of 8 shown"), a disabled tap was
pixel-identical, and hiding one visible optional re-enabled it with "Up to 8
shortcuts"; toggling Files off left a balanced 7-shortcut Home with Files
hidden; the Plugin Hub and Catalog One catalog tiles opened CrossPoint's native
Plugins picker (Plugin Hub v0.1.18 listed).

The prior 147,064 B build was verified with a real 480×800 eink-qemu capture
at the fixture clock (`--rtc 2025-11-24T16:00:00`): Home showed “4 days streak”,
“45 min today” and “45 min this week” with no clipping, streak tile = first
column, pulse tile = columns 2+3. Pixel scan of the capture (content box
x27..452, 426 px wide) measured the same border x=165 for streak.right and
Added.right, x=170 for pulse.left and Recent.left, and x=452 for pulse.right
and Pinned.right; columns are c=139 px with the 1 px integer remainder in the
pulse/third column (streak 139 px, 4 px gap, pulse 283 px). The layout unit
test asserts `c=(content_w-2*gap)/3`, pulse=`2*c+gap+remainder`, and exact
right/left alignment for 440 px golden metrics (c=144, pulse=292) and 426 px
standard/compacted metrics plus library-hidden layouts. All 89 goldens were
opened and inspected (54 changed reading-pulse PNGs plus the new focused-pulse
golden). The `screenshots/device-*.png` set was then the QA Round 9 refresh; it
was subsequently refreshed in QA Round 12 from the final 158,612 B build.

Local 480×800 eink-qemu captures of the prior 157,240 B feedback build verify:
Customize's back arrow + "Customize" + Done header and full-width 56 px Preview
button; Shortcuts rows with only valid end arrows (first row pencil+Down, last
row pencil+Up, no dashed placeholders), optional Plugins checkbox, bold
"Firmwa..." ellipsis same weight as other tiles, max-8 disabled unchecked rows;
optional Plugins toggled off leaves a balanced 6-tile 3+3 Home with `4 of 5 optional shown`; Home Preview renders roomy
book/stats/library/shortcut slots with hidden optional dashed chips and hidden
modules as dashed explicit labels; persisted renamed `Books/Prefs/Send/Notes/
SuperLong...` labels on Home/Customize/Preview; native keyboard prompt "Rename
Books (blank = Library)", empty submit resets Library on Home; 23:51 shows "Good
night"; hardware Home gesture inside Customize leaves the screen pixel-identical
(confirmed hash match) while the header back arrow returns pixel-identical Home;
Stats screen and native Plugins/catalog picker remain intact. All changed/new
goldens for that build were opened and inspected (including the renamed-fixture
reset golden).

Local 480×800 eink-qemu captures of the prior 157,596 B unified-strip /
segmented-tabs + Customize-tabs + shelf-persistence build (QA Round 11;
superseded by the final 158,612 B build below) verified the D3+C+S2B design: Home normal (8 visible
shortcuts in two rows, three shelves, all modules) shows one 426 px-wide
outlined strip at pixel box x27..452, y275..332 (58 px tall) with two inset
2 px rules at x168..169 and x310..311 (three 142 px zones) and the right
chevron clear of `THIS WEEK`; the bold numeral + 26 px flame group is centered
in zone 1 with the flame slightly taller than the numeral; `45 min` today/week
fit centered in zones 2/3. The segmented shelf tab outer pill is x27..452,
y351..390 (40 px visual height inside the 56 px touch row y343..398) with
active inner `Added` pill x31..169 and ink border; segment boundaries sit
within 0–2 px of the strip's 1/3/2/3 rules after accounting for the 4 px outer
inset. Compact/degraded state (corrupt Library cache, level 1) fits the 56 px
strip; N=5 shows balanced 3+2 two-row shortcuts with breathing room; empty and unavailable stats show vector dashes + captions with
no fabricated numbers and no clipping; the 123-day / `5h 18m` fixture fits
zone 1/2/3 with no truncation; focused strip is solid black with white flame/
text/dividers/chevron; focused active segmented tab has a white inset ring and
focused inactive `Recent` has an ink inset ring while active `Added` stays the
only black pill; Preview mirrors the unified strip and segmented tabs without
overflow. Customize's Modules/Shortcuts tabs now use the same 40 px outer pill
and equal black/paper segments inside the 56 px touch row (device capture shows
Modules active and Shortcuts active states cleanly). Shelf-tab persistence was
verified on device: fixture cards cold-launch Recent/Pinned active, tapping
Recent persisted across emulator `reset` cold boot (pixel-identical Recent
active), and opening a book from Pinned Home then pressing Home returned with
Pinned still active; unavailable/empty shelf fixtures keep Pinned selected.
All changed/new goldens for that build were opened and inspected.

Local 480×800 eink-qemu captures of the final 158,612 B build (QA Round 12)
verify the shipped boxed-list / no-Shortcuts-heading / equal-gap /
title-line-progress fixes:

- **Boxed shelf list:** one 2 px rounded outline (radius 15) around each
  active shelf with full-width 2 px internal rules meeting both side borders
  (pixel scan y420..421 top border, dividers y479..480 and y538..539, bottom
  border y597..598; divider rows span x27..452 exactly, same 2 px thickness,
  no gaps/double joins). Device box heights: 3 rows **420..598 = 179 px**,
  2 rows **420..539 = 120 px**, 1 row **420..480 = 61 px** (old 3 separate row
  cards + 2 gaps = 191 px → **12 px rows saved**; plus 2 px tighter tabs-list
  gap and removed heading space). Rows keep ≥56 px touch targets (57 px
  device interior); sparse shelves draw only actual rows; all-zero shows the
  compact no-box message (41 px device); switching Added/Recent/Pinned keeps
  the first Shortcut tile top at the same y (e.g. 2-row 556..557, 1-row
  497..498). Selected row is solid black clipped by inner box corners with
  white glyph/text/plain progress; degraded `Library data unavailable` note
  remains above the box.
- **No Shortcuts heading:** Home/Preview show no visible `Shortcuts` text;
  the grid starts directly at its module slot; accessible `list "Shortcuts"`
  role and per-tile descriptions remain, and Customize's Shortcuts tab/row
  labels remain. Notices ("Some shortcuts omitted"/"Couldn't save layout")
  move to the Home header subline right-side.
- **Equal visual module gaps:** normal device capture: hero bottom border last
  ink y270 → strip top y287 = **16 px**; strip bottom last y353 → segmented
  shelf-tab pill top y370 = **16 px**; boxed list bottom last y598 → first
  shortcut tile top y615 = **16 px**. Compact degraded (Recent tab):
  hero bottom y260 → strip top y271 = **10 px**; strip bottom y337 → tab pill
  top y348 = **10 px**; boxed list bottom y603 → first shortcut tile top y614 =
  **10 px**. Tabs→boxed list visual gap is **10 px** normal (pill bottom y409
  → box top y420); the 56 px tab hit row ends 2 px above the box with no
  overlap. Layout totals: normal **764/788**, golden **740**, degraded Level 1
  **759/788** (all 3 shelf rows); compaction levels use equal 16/10/6 px gaps.
- **Plain title-line progress:** Recent/Pinned rows have no bordered pill;
  progress is bold plain text right-floating on the title line (device
  long-title capture row 1: title ink ends x374, `43%` ink x394..442 with
  8 px right padding to interior edge x450/border x451..452 → ~19 px clear gap;
  no overlap/clipping). Goldens/scenarios cover `37%`, `10%`, `Read`,
  `0/unknown none`, long titles on Added/Recent/Pinned and selected rows; unit
  tests assert measured-width reservation and 8 px title gap.
- **Fit/quality:** 67 px strip/`WEEK` captions preserved (device caption
  clearance unchanged); normal N=8, N=5, large stats, empty/unavailable,
  sparse 2/1/0 shelves, Preview, focused strip/selected row all fit with no
  clipping/grey/dither. Every changed/new golden was opened and inspected
  after `dsn test --update`; the final tree holds **118 PNG + 118 `.elements`**
  goldens, all **181 walks pass**, and **55 app unit + 25 dessen-data + 3
  guard + 17 dessen-ui tests** pass; QA Round 12 refreshed all 42
  `device-*.png` captures from this build (27 changed, 15 pixel-identical; four
  golden PNGs untouched). Later New/Recent/Pinned, `#N` series and checkmark
  polish keeps the updated goldens passing and targets current measured
  asks/code 202,208 B / 152,808 B within the unchanged budget.

Hardware-only checks still to run on a physical X4 Pro:

- Real panel ghosting/flicker of large black tiles and legibility of the
  firmware's 2-grey cover/icon dither (eink-qemu was run without ghosting).
- Write-failure notice on real FAT and power-loss/kill A/B resilience (covered
  by the inspect `save-fail` golden, unit tests and emulator persistence; not
  repeated on real hardware).
- Non-PSRAM/`requires` filtering (the X4 Pro satisfies `psram`/`touch`/
  `buttons`; host `requires-filter` walks cover it) and the documented
  post-probe firmware fallback to built-in Home (OOM/race/corrupt target).
- The physical X4 Pro has no dedicated Confirm/Back pins; Up/Down focus is
  verified on device, while Confirm/Back activation is covered by simulated
  `board=buttons` walks and touch/edge-swipe on the emulator.

Reproduction: build a card with `/plugins/bento-home/` plus real or sample
plugins, a Library CAT3 cache, books and a reading log; set
`/.crosspoint/settings.json` `"pluginsEnabled": 1` and `"uiTheme": 3`; launch
Bento Home as the Home Launcher. The inspect-only `.launch-fail` marker
(compiled out of shipped builds) gives the deterministic golden for the inline
“Couldn't open …” probe-failure notice; real removal-between-load-and-tap is
verified in the emulator QA report.

## Screenshots

All 42 `screenshots/device-*.png` files are **real 480×800 eink-qemu X4 Pro
captures** of the final 158,612 B build from QA Round 12 (READY, 12/12) over
fabricated fixture data (27 changed, 15 pixel-identical re-captures; the four
golden PNGs untouched). Some captures and the demo may still show the
pre-polish `Added` tab label, `Book N` series format or `Read` text until QA
recaptures them; all image links remain valid. See
[`docs/QA-REPORT.md`](docs/QA-REPORT.md) for the state matrix and capture
notes. Selected captures:

| Recent shelf | Pinned shelf | Stats: Books' worth | No Library fallback |
|---|---|---|---|
| ![Recent](screenshots/device-home-recent.png) | ![Pinned](screenshots/device-home-pinned.png) | ![Books' worth](screenshots/device-stats-books-worth.png) | ![No Library](screenshots/device-home-no-library.png) |
| **Modules minimal** | **Shortcuts reordered** | **Overflow Home** | **Customize overflow list** |
| ![Modules minimal](screenshots/device-customize-modules-minimal.png) | ![Shortcuts reordered](screenshots/device-customize-entries-reordered.png) | ![Overflow Home](screenshots/device-overflow-home.png) | ![Customize overflow list](screenshots/device-overflow-page2.png) |
| **Coverless placeholder** | **Wide 3:4 cover clipped** | **No sessions yet** | **Live probe failure** |
| ![Coverless](screenshots/device-home-coverless.png) | ![Wide cover](screenshots/device-home-wide-cover.png) | ![No sessions](screenshots/device-home-no-sessions.png) | ![Probe failure](screenshots/device-probe-fail-library.png) |

All 42 real device captures in `screenshots/` (links):

- **Home/shelves:** [device-home-full](screenshots/device-home-full.png),
  [device-home-recent](screenshots/device-home-recent.png),
  [device-home-pinned](screenshots/device-home-pinned.png),
  [device-home-focus-layout](screenshots/device-home-focus-layout.png),
  [device-home-after-reader](screenshots/device-home-after-reader.png),
  [device-home-no-library](screenshots/device-home-no-library.png),
  [device-home-no-optional-plugins](screenshots/device-home-no-optional-plugins.png),
  [device-home-empty-book](screenshots/device-home-empty-book.png),
  [device-home-empty-recent](screenshots/device-home-empty-recent.png),
  [device-home-deleted-skip](screenshots/device-home-deleted-skip.png),
  [device-home-cache-rejected](screenshots/device-home-cache-rejected.png),
  [device-home-hash-fallback](screenshots/device-home-hash-fallback.png),
  [device-home-forced-fixed](screenshots/device-home-forced-fixed.png),
  [device-home-corrupt-settings](screenshots/device-home-corrupt-settings.png).
- **Stats:** [device-stats-full](screenshots/device-stats-full.png),
  [device-stats-empty](screenshots/device-stats-empty.png),
  [device-stats-unavailable](screenshots/device-stats-unavailable.png),
  [device-stats-books-worth](screenshots/device-stats-books-worth.png),
  [device-stats-no-date](screenshots/device-stats-no-date.png),
  [device-stats-long-log](screenshots/device-stats-long-log.png).
- **Customize/overflow:**
  [device-customize-modules](screenshots/device-customize-modules.png),
  [device-customize-modules-minimal](screenshots/device-customize-modules-minimal.png),
  [device-customize-entries](screenshots/device-customize-entries.png),
  [device-customize-entries-reordered](screenshots/device-customize-entries-reordered.png),
  [device-customize-entries-overflow](screenshots/device-customize-entries-overflow.png),
  [device-customize-entries-overflow-scrolled](screenshots/device-customize-entries-overflow-scrolled.png),
  [device-overflow-home](screenshots/device-overflow-home.png),
  [device-overflow-page2 (Customize overflow list)](screenshots/device-overflow-page2.png).
- **Covers/icons/empty:**
  [device-home-coverless](screenshots/device-home-coverless.png),
  [device-home-wide-cover](screenshots/device-home-wide-cover.png),
  [device-home-icon-fallback](screenshots/device-home-icon-fallback.png),
  [device-home-no-sessions](screenshots/device-home-no-sessions.png),
  [device-home-no-date](screenshots/device-home-no-date.png).
- **Launch/handoff/settings/keys/probes:**
  [device-library-plugin](screenshots/device-library-plugin.png),
  [device-reader-open](screenshots/device-reader-open.png),
  [device-settings-home-launcher-picker](screenshots/device-settings-home-launcher-picker.png),
  [device-settings-home-launcher-selected](screenshots/device-settings-home-launcher-selected.png),
  [device-builtin-home-fallback](screenshots/device-builtin-home-fallback.png),
  [device-home-focus-key-hero](screenshots/device-home-focus-key-hero.png),
  [device-home-focus-key-customize](screenshots/device-home-focus-key-customize.png),
  [device-probe-fail-library](screenshots/device-probe-fail-library.png),
  [device-probe-fail-book](screenshots/device-probe-fail-book.png).

The four older files `screenshots/home.png`, `screenshots/stats.png`,
`screenshots/customize-modules.png` and `screenshots/customize-entries.png`
are **dsn screen-test goldens** over fabricated fixtures, retained as
illustrative golden output — not device captures.

## Documentation

- [PRD](docs/PRD.md) — product requirements, states, acceptance criteria.
- [TECH-SPEC](docs/TECH-SPEC.md) — architecture, data formats, memory/layout
  and test plan.
- [SPEC-REVIEW](docs/SPEC-REVIEW.md) — independent technical specification
  review (Round 2 ACCEPT).
- [REVIEW](docs/REVIEW.md) — independent code review (Round 2 APPROVE).
- [QA-REPORT](docs/QA-REPORT.md) — QA Round 12 eink-qemu report (READY,
  12/12 PRD criteria PASS, 0 FAIL/BLOCKED on the final 158,612 B build; all 42
  captures refreshed — 27 changed, 15 pixel-identical — with the four golden
  PNGs untouched); earlier Round 9 (147,064 B), Round 10 (157,240 B) and Round
  11 (157,596 B) were READY; the installed strip-fit 157,692 B build supplied
  physical feedback. One minor non-blocking long catalog probe-notice ellipsis
  on the 480 px header subline is documented; physical install and
  hardware-only residuals remain with the lead.

## License

MIT.
