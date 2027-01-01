# Changelog

## 0.2.0

- **Renamed to Bento Webnovels:** plugin folder, package, binary, icon,
  browser manifest name, manifest id/title and native chrome are now
  `bento-webnovels` / **Bento Webnovels** (`org.example.bento-webnovels`).
  Install it under `/plugins/bento-webnovels/`; the `/.webnovels/` library
  storage is unchanged.
- Updated scenarios, goldens and documentation for the new name.

## 0.1.7

- Renamed the display title from *Web Novel Reloaded* to **Webnovels
  Reloaded** (plugin id, folder and `/.webnovels/` storage unchanged).
- Fixed keyboard focus moving past the last book into an empty selection;
  added a six-book fixture and screen walks for paging, swipe/key clamping,
  focus crossing pages, opening/returning from a second-page book and
  landscape two-card paging.
- Native library renders an `X/Y books` page-progress readout bottom-right
  (last visible book / total, so four books on one page read 4/4), hidden
  while empty or behind a two-line notice.

## 0.1.6

- **Royal Road and Pawchive only:** removed Scribble Hub and AO3 support from
  the browser plugin, native app, fixtures, tests and docs. Legacy Scribble
  Hub/AO3 entries in `library.json` are skipped. Added Royal Road regression
  coverage for status/source parsing, cached up-to-date Update all without an
  EPUB, and browser helper source/id checks.

## 0.1.5

- **Cached Update all:** `UpdateTask` now uses the saved `ids`/`chNums`/
  `hasMeta` chapter list from `/.webnovels/library.json` for the up-to-date
  check instead of unconditionally opening the EPUB in its Open stage. The
  EPUB is opened only when missing chapters actually need downloading and
  rebuilding. Progress shows "Using library cache" for cached books (also in
  Check), and a regression fixture with no EPUB file proves an up-to-date
  Update all succeeds from cache.

## 0.1.4

- **Library skeleton on startup:** the loading screen now mirrors the real
  library instead of showing a centered "Loading library…" card: real
  status/back/title/rule header, outlined Update all / Check all button
  placeholders with centered label bars, and boxed RoundedRaff card
  placeholders (outlined cover boxes plus left-aligned title/subtitle/meta
  bars) sized by the same layout as the loaded library. Back still exits.

## 0.1.3

- Renamed the plugin to Web Novel Reloaded (`webnovel-reloaded`); the shared
  metadata folder stays `/.webnovels/`.
- Moved the browser plugin source (`plugin.js`), JS helper tests and browser
  docs into this mono-repo app folder; `stage-card.sh` now stages the complete
  two-surface card folder (merged manifest, `plugin.js`, `device.json`, README).
- Preserves the browser plugin's series overrides (`customSeries` /
  `customSeriesNumber` in `library.json`) and writes them into rebuilt EPUBs
  as `calibre:series` / `calibre:series_index` OPF metadata plus
  `series`/`seriesNumber` in `META-INF/royalroad.json`. Books with no library
  override keep the old EPUB's series fields. 39 host unit tests.

## 0.1.2

- Pawchive discovery now reads the creator/search HTML listing (~64 KB, 50
  post cards with id/title/date) instead of the 4.19 MB API page that embeds
  every chapter's HTML, and fetches the per-post API detail only for new
  chapters an update needs (~16-80 KB each). Check makes no detail requests;
  Daily Grind check/update no longer downloads or parses the 4.19 MB page.
- Progress is a full-screen modal (grey scrim + centered rounded white card)
  with operation, book title/index, stage, percent and progress bar, driven
  by tick-based job steps; unchanged checks/updates skip rewriting
  `library.json`.
- Startup now paints a `Loading library…` screen immediately and loads the
  library/restore work after it; card covers are cached in the app folder
  keyed by book path/size/height. Temp files are cleaned before each job
  instead of on startup. New book-and-download-arrow app icon.
- 39 host unit tests, 13 screen walks.

## 0.1.1

- RoundedRaff UI matching the other dessen apps: shared status strip with
  clock/battery, back/title/rule header on every screen (root Back exits,
  Book Back returns to the library), prominent/outlined RoundedRaff buttons,
  and book cards with EPUB covers and wrapped titles/subtitles/meta.
- Fixed Pawchive updates apparently hanging in "Reading Pawchive posts":
  the large feed page no longer decodes content/excerpt HTML for posts that
  are not new chapters, and duplicate User-Agent headers no longer confuse
  Cloudflare. Added per-page and per-chapter progress messages.
- Fixed the out-of-memory crash on 4 MB+ Pawchive feed pages (e.g. The Daily
  Grind): the saved feed is streamed from the card through the parser's
  32 KiB window instead of being read whole into a Vec. Also stopped the
  partial-feed online count from double-counting chapters already seen by a
  Check.
- Kept custom titles/covers and progress remapping; pending restore notice
  is shown in the Book screen with a shorter footer message.
- 37 host unit tests, 13 screen walks.

## 0.1.0

- Native on-device check/update app for books managed by the CrossPoint Web
  Novels browser plugin (`/.webnovels/library.json`).
- Supports Royal Road, Scribble Hub, AO3 and Pawchive library entries.
- Preserves custom display titles and covers, and remaps reading progress and
  clippings across EPUB updates on stock develop firmware (direct cache write
  or `reader.open` sidecar/event fallback).
- Rebuilds EPUBs in the plugin's `META-INF/royalroad.json` layout, raw-copying
  old chapters/images/cover and adding new chapters.
- Screen tests (30 walks, 480x800 + 800x480 goldens) and 35 host unit tests.
