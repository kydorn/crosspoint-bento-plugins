# Changelog

## 0.6.0

- **Renamed to Bento Library:** plugin folder, package, binary, icon, manifest
  id/title and screen chrome are now `bento-library` / **Bento Library**
  (`org.example.bento-library`). Install it under `/plugins/bento-library/`.
  Bento Home accepts both the new identity and the legacy `library` one.
- Updated scenarios, goldens and documentation for the new name.

## 0.5.10

- **Visible progress for scans and Refresh:** `dessen_ui::ProgressModal` now
  accepts `percent: Option<u32>`; `None` draws an indeterminate card with only
  the stage (no `%` text or bar). Library opens Refresh (and a cold scan after
  the opening skeleton) without a percentage while checking the tree, then
  shows descriptive `Reading books done/total` / `Checking books done/total`
  percentages updated at 20% buckets, and an indeterminate `Saving catalogue`
  phase while order/group files and staged shards are written. Full rebuilds
  now use a resumable depth-first walk (`RebuildJob`) so progress yields
  between 8-book batches without re-walking the card, and unchanged-tree
  Refresh uses the same stepped `SizeRefreshJob` (including `Saving catalogue`
  when sizes changed). Painted progress frames are handed to the panel before
  the next blocking step through `dessen_ui::frame::flush_painted` (a
  clip-suppressed XPUI `Popup::show`, the only public mid-frame refresh path),
  verified on the x4pro emulator with no popup artifact. Stack lowered to
  6,656 B (4,468 B release peak / 5,524 B test-build peak) and heap kept at
  163,840 B (143,800 B peak).

## 0.5.9

- **Refresh progress even when up to date:** an unchanged-tree Refresh now
  always runs the shard-stepped check/update job (staged in place under the
  rebuild marker) instead of returning immediately after the blocking tree
  scan. Even an up-to-date refresh therefore advances the shared
  `ProgressModal` through 20/40/60/80% while checking cached EPUB sizes;
  changed books are still re-read in place during the same pass. This removes
  the double size-check walk as well (0.5.10 makes those frames reach the
  panel).
## 0.5.8

- **Skeleton matches the page:** row title/subtitle bars are left-aligned like
  real rows (no centered bars or boxes), with quiet section-heading
  placeholders (label bar + hairline rule) between row groups, matching the
  Library list hierarchy.
- **Refresh progress updates:** the targeted changed-size refresh yields a
  frame each 20% progress bucket instead of only after a 1 s time budget, so
  the shared ProgressModal advances 20/40/60/80% before closing even on fast
  cards.
## 0.5.7

- **Matching skeleton and Refresh-only size recheck:** the skeleton no longer
  boxes rows (it mirrors the unboxed rest rows with just title/subtitle bars).
  Cached opening shows the cached library directly with no EPUB size probing
  or cross-plugin marker dependency. Explicit Refresh checks cached EPUB sizes
  (one 2-byte tail read per EPUB); when only sizes changed, it updates the
  affected canonical shards and order files in place (shard-stepped progress
  modal) instead of a full staged rebuild. Added/removed/renamed paths still
  rebuild normally; size-0 slots are skipped; same-size replacement remains
  undetected without mtime/stat.

## 0.5.6

- **Loading UX:** the first opening frame is now a library skeleton (status/header
  with tab-strip and row-card placeholders) instead of a full-screen loading
  card. SD scanning and the targeted changed-size refresh use the shared
  `ProgressModal` component from Web Novel Reloaded (`Loading`/`Refreshing`/
  `Updating` · `Library`, stage, percent, progress bar); the targeted refresh
  runs shard-by-shard with a 1 s budget between frames so progress updates
  without per-shard e-ink churn.
## 0.5.5

- **Faster stale-size checks and in-place open refresh:** the size probe reads
  two bytes at the old tail in one ranged call (0 = shrank, 1 = same, 2 = grew)
  instead of two calls; slots with stored size 0 (corrupt/unsupported) are
  skipped so they are not re-read on every open. When opening finds changed
  EPUB sizes, only the affected canonical shard is rewritten (under the
  rebuild marker) and only the sort/group files are rebuilt — no directory
  walk, no staged copy of every shard, and no long `Saving catalogue...` phase.
  The opening and first-scan loading states share the single `Loading library…`
  view instead of showing a second loading page. Explicit Refresh still
  handles added, removed, renamed or missing paths.

## 0.5.4

- **Opening checks cached EPUB sizes:** a cached launch now scans its stored
  slots (no directory walk) and verifies each EPUB's file size with two ranged
  reads; a changed size automatically runs the normal rebuild/refresh path
  under the loading view instead of requiring a manual Refresh. Missing or
  unreadable cached paths still wait for explicit Refresh (stale-tree cached
  startup stays unchanged), and added/removed/renamed books still refresh
  explicitly. Picks up series/title metadata written by Web Novel Reloaded as
  soon as Library opens, and Bento Home then reads the refreshed cache.

## 0.5.3

- **Fast-show startup loading page:** opening Library now builds only the
  initial screen state and paints a `Loading library…` / `Please wait…`
  loading view on the first frame; the following tick opens the catalogue and
  activates the cached view (or starts the first scan). Cached startup no
  longer blocks before the first paint. The inspect test build keeps the
  eager open so screen walks start on the loaded screen.
- Stack raised to 8,448 B for the deeper opening path (measured 7,548 B peak,
  ~12% headroom).

## 0.5.2

- **Changed EPUBs picked up by Refresh:** when the path tree is unchanged,
  Refresh now compares each cached EPUB's stored file size with two ranged
  reads at the old end (no stat call). A changed size re-reads that book's
  OPF metadata (title/author/series/index) while keeping its `first_seen`
  slot order; unchanged books reuse their cached slots untouched. This picks
  up series/title metadata added by the Web Novel Reloaded updater and the
  browser plugin at the same path. Same-size content replacement remains
  undetected because the host exposes no mtime/stat.

## 0.5.1

- **Continued section headings:** when a section (grouped Title/Author/Series
  group or Recent's `PINNED` / `RECENTLY OPENED` / `RECENTLY ADDED` section)
  continues onto the next page, its heading repeats at the top of that page.
  Goldens for the three affected paged walks updated.
- **New app icon:** four bold books on a shelf with one leaning, drawn as a
  crisp 64x64 1-bit monochrome silhouette for e-ink (no badge or circle).

## 0.5.0

- **Consistent row subtitles + checkmark read marks:** every Library book row
  (Recent sections, Title/Author/Series, search, manually pinned rows and
  `RECENTLY OPENED`) now uses `series_subtitle`: `#N · Author` when a series
  index is known, author only otherwise. `RECENTLY OPENED` entries resolve
  their series index from the loaded catalogue by path when present, pinned
  catalogue entries use their stored index, and Author rows keep subtitles
  under author headings. Finished books draw the shared compact 12 px vector
  checkmark in Library row badges and the action-sheet progress instead of
  `Read` text (percentages stay `N%`; inspect descriptions still report
  `Read`). Shared APIs: `dessen_data::library::ProgressMark`/`progress_mark`
  (`progress_badge` strings preserved) and `dessen_ui::glyph`
  `CHECKMARK_W`/`CHECKMARK_H = 12`/`draw_checkmark`. Goldens/screenshots
  updated (QA recapturing captures); 162 walk runs / 106 golden screens and 29
  host unit tests pass. Measured asks 348,736 B / code 170,232 B (budget slack
  256 B), heap peak 141,768 B / stack peak 6,668 B; `APP_MEM=360448` leaves
  1,712 B, and `heap!(163,840)` / `stack!(8192)` are ~15.6% / ~22.9% above the
  peaks.
- **Visual polish (headings, 2-line wrap, title-bar toolbar):** expanded
  section headings are now quiet hairline captions (small bold uppercase label
  at the left content margin + 1 px rule to the right margin, up to 2 lines)
  and collapsed group rows are plain selectable rows (solid black RoundedRaff
  card when selected), removing the outlined heading chips. Book titles,
  collapsed group rows and section labels wrap onto up to two lines via the new
  `text::wrap_two_lines` helper, with an ellipsis only when overflowing line 2.
  The Settings gear moved from the tab row to the title bar as a bare shared
  32 px gear (no circle; keyboard focus draws a solid black rounded-square
  card). Visible tabs 1..=4 now span the full content width with no gear slot
  (56 px row / 40 px pill / 4 px inset). The title-bar toolbar shows at most
  three 56 px icons: Refresh/Search/Gear at rest, Search/Clear/Gear while
  searching (Refresh hidden while the query is non-empty), Refresh/Gear with
  no books, Refresh only on scan error; Refresh is a vector circular arrow,
  Search a ring+handle and Clear an X. Goldens/screenshots refreshed for the
  polish; Clear search scenario taps moved to `t376,55`; 162 walk runs (156
  scenario walks, 106 golden screens) and 29 host unit tests pass. Measured
  asks 348,736 B / code 170,232 B (budget slack 256 B), heap peak 141,768 B /
  stack peak 6,668 B; `APP_MEM=360448` leaves 1,712 B, and the declared
  `heap!(163,840)` / `stack!(8192)` sit ~15.6% / ~22.9% above the peaks.
- **Shared data + shared UI visual consistency:** adopted repo-root
  `dessen-data` for CAT3 catalogue slots/meta/hash, recents/pins parsers,
  `push_u32` and byte-guard fixtures (CAT3 stays byte-for-byte compatible) and
  `dessen-ui` for the shared top status strip (clock + native battery), Bento-
  style back/title/rule header, segmented pill tabs with sort-direction marker
  and glyph helpers (final title-bar gear/toolbar layout in the polish entry
  above). Rows use 4 px gaps to preserve coverage. Goldens/screenshots changed
  intentionally for the new chrome; 162 walk runs and 106 golden screens pass,
  with 29 host unit tests. Measured asks 348,736 B / code 170,232 B, heap peak
  141,768 B / stack peak 6,668 B (`heap!(163,840)`, `stack!(8192)`,
  `APP_MEM=360448`). Source builds use the sibling `../../crates/*` path deps
  (require repo checkout; built card folder stays self-contained).

## 0.4.0

- **Sidecar series metadata:** EPUBs without embedded series now fall back to
  the sibling `metadata.opf` in the same book folder (Calibre/BookOrbit),
  filling series and volume index while embedded series still wins when
  present. The catalogue cache format is bumped to v2 (`CAT2`) so existing
  v1 caches invalidate once and rebuild with the sidecar metadata. Adds the
  fabricated `sidecar-series` fixture and Series walk plus a host sidecar
  parser test.
- **Large-OPF metadata fix:** raised the ZIP OPF compressed cap to 32 KiB
  (decompressed XML stays bounded at 32 KiB, which covers title/author/series
  in large metadata blocks) so books such as *Awakening* (stored 17.7 KiB OPF)
  and *Lord of Mysteries* (18.7 KiB compressed / 317 KiB OPF) extract their
  metadata instead of falling back to filename metadata. Heap raised to 160 KiB
  (`APP_MEM=352 KiB`) for the larger compressed buffer; cache format bumped to
  v3 (`CAT3`) so existing caches rebuild once. Added a host large-OPF test.
- **Cold-scan loading progress stack fix:** progress-popup updates called from
  inside the directory-walk recursion overflowed `stack!(6400)` for depth-3
  card paths (measured 6,668 B peak), clearing the progress indicator and
  hanging the scan. Raised the app stack to `stack!(8192)` (23% over the
  measured depth-3 peak) and added the `deep-stack` 12-book depth-3 cold-scan
  fixture/walk; verified the full 360-book cold scan completes in `eink-qemu`.
- **Book action sheet instead of scroll-misfire opening:** tapping any normal
  book row (Recent/PINNED/recents, Title/Author/Series rows and search results)
  now opens a compact RoundedRaff sheet over the page instead of immediately
  opening the book; collapsed group rows and heading chips remain direct. The
  opaque white panel (2 px black frame, no grey/dither scrim) shows a
  responsive cover (height 160/136/104 px by panel, cover + metadata
  side-by-side), bold title, author, stored series + volume (`Series #N`),
  reading progress (`Unread` / `N%` / `Read`) and actions Read/Continue (focused
  default), Pin/Unpin, Delete (catalogue book paths only) and Cancel;
  Back/outside/Cancel closes without acting. Up/Down + Confirm navigate actions.
- **Covers and progress:** covers use `dsn_book_cover(path, height, pixels)`
  (`{u16 w, u16 h}` + packed MSB-first rows with set bit = ink, inverted to
  XPUI's clear-bit-is-ink bitmap after validating the length). The sheet paints
  immediately with a loading/no-cover placeholder, then `tick` loads the cover
  once after the first frame; only the open sheet's cover is cached, and
  missing/decoding/allocation failures fall back to the placeholder. Progress
  uses `dsn_book_progress(path)` (0..=100, -1 unknown) with the firmware
  recent-store percent as fallback; no dithered progress bars. Mark as
  finished / Reset reading state are deferred because the firmware exposes no
  write/reset progress API and no fake plugin-local status is shown; action
  rows are structured to accept them later.
- **Plugin pins and PINNED Recent section:** Pin/Unpin persists validated book
  paths newest-first in `<app folder>/pins` (max 32 paths / 16 KiB). The
  unfiltered Recent shelf now shows `PINNED` at the top when pins exist, above
  `RECENTLY OPENED` (firmware store) and `RECENTLY ADDED` (catalogue), with
  duplicates across sections allowed and totals `pins + recent + book_count`.
  Pins survive rescans/restarts until unpinned or deleted; outside-catalogue
  pins stay openable by path with recent-store/filename metadata. Search stays
  catalogue-only.
- **Delete with confirmation:** Delete is offered only for a catalogue book file
  path (never directories/arbitrary paths) and opens a separate confirmation
  panel with title, book title, clear warning that the file is removed from the
  card (irreversible, no trash) and Cancel focused by default before Delete.
  Success calls `dsn_fs_delete`, removes the pin, records a deleted-path
  tombstone (`<app folder>/deleted`, max 32 paths / 16 KiB) so stale firmware
  recent entries stay hidden on this and later launches (dropped if the path
  returns to the catalogue), and self-heals the catalogue with a rescan. Failure
  shows an error and keeps the book.
- **Groups overview via grouped-tab long-press:** row long-press-to-collapse is
  removed entirely (no row `LONG_PRESS` trigger/`RowHold` behavior; Confirm
  opens the sheet). Long-press on a Title/Author/Series tab chip (same full-slot
  tab rect as tap, preserving pill inset/gap) toggles Groups <-> Books;
  long-press on an inactive grouped tab selects it and shows its Groups;
  long-press Recent is an explicit no-op. Tap behavior (select inactive, tap
  active toggles sort) and direct heading-chip taps stay. Back from a group
  entered from the Groups overview returns to that overview with the group
  selected instead of exiting; Back in the overview restores the previous
  selection/viewport, otherwise normal Back exits.
- **Tests, fixtures and docs:** fixtures add `pinned` (`app/pins` + recent
  shelf) and `stale-recent` (deleted tombstone over a stale recent entry).
  Scenarios cover sheet open/cover placeholder/ready/metadata/progress/Read/
  Continue/cancel (Back/row/outside)/search/metadata-off, pin/unpin/persistence/
  refresh/outside-catalogue section, delete confirm/back/cancel/outcome/
  failure/pinned cleanup/tombstone, long-press tab Groups/Books and inactive
  tabs, Recent no-op and overview-return Back, plus sheet/delete panel sizes at
  800x480, 552x768 and 1448x1072. 154 walks / 160 walk runs (148 golden-size
  walks, 104 golden screens) and 25 host unit tests (new pins/sheet/cover
  decode tests) pass.
- **Memory:** `heap!(147,456)` (144 KiB), `stack!(6400)` and
  `APP_MEM=327680` (320 KiB) stay within the peak+10%..+50% rule; measured
  peaks 125,224 B heap and 5,476 B stack (both 17% over peak). Release `app.bin`
  168,036 B (card 168,386 B with manifest), code 162,488 B, constants 5,544 B,
  asks 322,272 B; `dsn report --update-budget` updates the Cargo.toml budget,
  and `dsn check` reports 0 problems / 0 warnings.

## 0.3.0

- **Recent sections and progress marks:** pinned recent books now show on the
  unfiltered Recent shelf in both ascending and descending directions, always
  newest-read first under a `RECENTLY OPENED` heading, followed by the
  catalogue in the active direction under `RECENTLY ADDED`. Pinned books keep
  their catalogue rows too (duplicates across sections are allowed); totals are
  pinned + book count and search remains catalogue-only with no pins/headings.
  Pinned rows show a right-aligned badge (`1%`..`99%` for signed progress,
  `Read` for 100, none for -1/0/invalid/out-of-range), with title/subtitle
  width reserved. No match-context search subtitles were added.
- **Loading, refresh and recovery UX:** pending states use distinct initial
  (`Loading library` / `Checking the SD card once.` / `This can take a
  minute.`) and refresh (`Refreshing library` / `Checking for added or removed
  books`) copy and hide tabs/toolbar while keeping the back arrow. Scan phases
  report `Checking for changes...`, `Reading books x/y (p%)` and `Saving
  catalogue...` popups. An unchanged Refresh preserves the selected row and
  viewport; a changed Refresh resets to the top. Refresh is available from the
  scan-failure problem state and clears it on success. Empty cards show `No
  books found` / `Add books to the card, then tap Refresh.` with Search hidden
  and Refresh available.
- **Cache validation and resilience:** the v1 (`CAT1`) cache format is
  unchanged, but startup validates each loaded order/group map and Refresh
  validates every order, group and `cat-hashes` file for exact length and
  content (complete non-duplicate permutations, non-empty increasing group
  starts, sorted in-range hash records). Corrupt/missing permutations or group
  maps invalidate the app-folder cache and automatically schedule a rescan
  instead of settling into `Library data unreadable`; explicit Refresh also
  rebuilds stale or partial older caches. Changed-tree rebuilds reuse raw old
  slots via `cat-hashes` (falling back to one old-shard scan), remove extra old
  shards and keep the rebuild marker/meta-last safety; a failed rebuild drops
  `catalog-meta` (or writes the marker if deletion fails), and a failed
  group-map allocation aborts the rebuild instead of committing a zero-count
  map.
- **Performance and memory:** EPUB metadata extraction now discovers file size
  in the same pass with a 16 KiB block probe (first block, exponential + binary
  block search, tail EOCD reuse with comment-length validation, backward
  chunked fallback for long comments), reuses the 32 KiB XML buffer for
  inflation, fixes self-closing metadata tags swallowing later tags and clamps
  fields while parsing. Order building uses
  borrowed `SlotView`s, a 12.8 KiB shard cache (one read per eight slots per
  pass), cached 4 B/book series volumes, and skips/reduces volume reads in
  Series descending; search scans shards sequentially with a fallible rank map
  and keeps the same result ordering. Heap drops to `heap!(147,456)` (144 KiB;
  measured peak 125,072 B) with `stack!(6400)` (peak 5,268 B) and
  `APP_MEM=327680` (320 KiB); release `app.bin` 151,140 B, code 145,988 B, asks
  305,376 B. Practical limit: roughly 2,000 books for a changed-cache Refresh
  on this heap (format cap remains 65,535 `u16` ordinals; host order test covers
  4,096 books, screen fixtures up to 120). Corrupt EPUBs fall back to filename
  metadata with stored size 0.
- **UI polish and tests:** divider drawn under tab pills with a 2 px gap below
  vertically inset pills (full-slot tap target kept), 2 px pill inset with
  10 px direction-indicator reserve so four tabs fit 480 px, the firmware's 32x32
  settings gear bitmap (CrossPoint icon_settings_32, lucide settings) and
  rounded gear focus outline, 20 px heading text padding with heading tap area including the 6 px
  gap, filled-triangle refresh arrowhead, and right-aligned badges without
  dithered fills. Fixtures add a complete valid `rescan` cache,
  `rescan-unchanged`, `recover-cache` and `listing-too-big`; scenarios cover
  sectioned pins/duplicates/badges, both Refresh directions, unchanged
  selection preservation, cache recovery and problem retry. 112 walks / 114
  walk runs (108 golden-size walks, 73 golden screens) and 22 host unit tests
  pass; selected new goldens are copied to `screenshots/r5-*.png`.

## 0.2.1

- Open a filled cache immediately: a valid catalogue now loads directly from
  the app folder on startup without walking the SD card or rebuilding orders.
  The first launch on a card (no catalog-meta) still scans automatically with
  `Loading library` and the `Reading books <done>/<total> (…)` progress popup.
- Add a Refresh toolbar button (ring-arrow glyph) to rescan the card on demand:
  it walks the path tree, compares the tree hash, and only rebuilds/reuses
  slots when books were added, removed or renamed. Refresh runs through the
  loading state and shows the progress popup when a rebuild is needed.
- Add a sorted `cat-hashes` index (8-byte big-endian path hash + 2-byte ordinal)
  so recent pins resolve against the catalogue with one small read instead of
  scanning every catalogue shard on each launch. Old 0.2.0 caches without the
  index build it once on first launch and reuse it afterwards.
- Guard interrupted rebuilds with an app-folder `cat-rebuild` marker written
  before canonical order files are replaced and removed only after the new
  meta is written; a leftover marker makes the cache invalid on the next open.
- Toolbar/goldens refreshed for the new Refresh button; rescan fixture now
  verifies cached startup and Refresh-driven rebuild (108 walk runs).

## 0.2.0

- Remove the dependency on CrossPoint's native `/.crosspoint/library.idx`
  (CLX1 v2/v4) and on the firmware Library builder. The plugin now owns the
  whole library: it walks the SD card recursively with `dsn_fs_list`, applies
  the firmware's hidden/system/resource-folder and book-extension filters,
  probes EPUB file sizes through ranged reads (no stat ABI), and parses
  title/author/series directly from each EPUB's OPF document.
- Store the catalogue in the app folder: 1,600-byte fixed book slots in
  8-slot shards (`cat-rec-<n>`, 12.8 KiB writes), a 32-byte `catalog-meta`
  with book count, next first-seen counter and card-tree hash, cached sort
  permutations (`cat-<tab>-<asc|desc>`) and group-start maps
  (`cat-groups-<tab>-<asc|desc>`). Rebuilds stage shards as `cat-new-<n>`,
  copy them over the canonical shards, and write meta last so interrupted
  rebuilds are detected and redone.
- Rescan on every launch by comparing the sorted book-path tree hash. Unchanged
  paths keep their cached metadata and `first_seen` by path hash; new paths get
  the next `first_seen` (newest), and deleted paths are dropped. Added/removed
  paths trigger a rebuild; there is no mtime/stat call, so recently-added order
  is scan/discovery order and same-path content replacement is not detected
  until the cached catalogue is removed.
- Sorting is built one order at a time from compact 8-byte folded-key prefixes
  and a 64-bit full-key hash, reading full slots only for rare prefix
  collisions and series-volume ties. Title/Author/Series ties follow title
  order; Series descending reverses groups and numbered volumes while keeping
  unnumbered volumes last in each group. Series metadata is always present in
  the catalogue (no lazy v2 series cache or degraded flag).
- Startup paints `Loading library` and then runs the blocking scan from
  `tick`, with a `Reading books <done>/<total> (<percent>%)` progress popup
  updated after every 8-book shard when a rebuild is needed. Unchanged cards
  skip metadata reads; recents pins keep using `dsn_recents`, filtered against
  the plugin catalogue by path hash (opened books outside the catalogue still
  add pinned rows).
- Memory: heap 196,608 B (192 KiB), stack 6,400 B, link ceiling 384 KiB
  (`APP_MEM=393216`). Measured peaks are 157,816 B heap / 5,732 B stack; the
  release image is 141,344 B (`app.bin`) with 136,384 B code and asks for
  344,720 B on a PSRAM board.
- Fixtures are now plain EPUB trees with no native index; added a stale
  catalogue `rescan` fixture (deleted/added paths + preserved first-seen order),
  `damaged-books` (corrupt EPUB filename fallback), metadata-less EPUBs and a
  120-book `large` card. 101 walks / 107 walk runs and 18 host unit tests pass.

## 0.1.4

- Show progress while building the v2 series cache: the loading screen now
  opens a popup reading `Reading series <done>/<total> (<percent>%)`, updated
  after each 16-book cache shard. Each update redraws and hands the frame to
  the panel, so the count is visible during the scan and the firmware/VM gets
  a refresh boundary between shards.

## 0.1.3

- Fix the real Series-tab `out of memory: 57932 bytes` crash on large OPF
  metadata (verified with the actual device library index and
  `1 - Ar'Kendrithyst.epub`): `miniz_oxide::decompress_to_vec_with_limit`
  grows its output Vec from 28,966 to 57,932 bytes even when capped at 32 KiB.
  OPF inflation now uses `inflate_bounded` into an exactly-reserved 32 KiB
  buffer and returns the partial prefix, so the full-size metadata cannot
  double the app heap.
- Harden OPF metadata handling: attributes stay as slices, only needed fields
  are entity-decoded up to 2 KiB, and EPUB 3 collection candidates are capped
  at 8.
- Host unit test covers bounded inflation of an over-limit OPF payload; 24
  host unit tests in total.

## 0.1.2

- Add a loading experience for the first v2 Series/index build: selecting
  Series (or searching before the cache exists) paints a `Loading series`
  screen before the blocking EPUB scan runs from `tick`, then shows the
  finished series view. A partially built cache resumes from valid shards.
- Host unit tests cover huge ignored metadata attributes and EPUB 3
  collection order.

## 0.1.1

- Vanilla v2 index Series support: CrossPoint develop's real `CLX1` v2 index
  has no series fields or series permutations, so the app now reads each EPUB's
  OPF series metadata (`calibre:series`/`calibre:series_index` and EPUB 3
  `belongs-to-collection`/`collection-type=series`/`group-position`) through
  ranged ZIP/deflate reads. Series, grouped headings, volume ordering, collapse
  and series search now work on a vanilla v2 index; v4 indexes keep reading
  series directly from the index.
- The v2 metadata is cached in the plugin folder (`series-<shard>`,
  `series-asc`/`-desc`, `series-groups-asc`/`-desc`, `series-meta`): 16-slot
  fixed records keyed by path hash/file size/mtime, lazily built on the first
  Series use or search, validated by an index record-section fingerprint and
  rebuilt/refreshed for changed entries. The sort/permutation builder uses
  16 B/book keys and works up to the 4,096-book format maximum within the
  declared heap (v2-max walk peak 83,384 B).
- Added fabricated `v2-series` (vanilla index + real tiny EPUB fixtures with
  calibre and EPUB 3 series metadata) and `v2-max` (4,096-book vanilla index)
  fixtures, plus v2 picker/series/search walks; `v2` and `config-v2-fallback`
  fixtures now include small EPUBs. Heap 122,880 B (120 KiB), stack 6,144 B
  (measured peaks 83,384 B / 4,348 B; asks 249,360 B, code 115,064 B); 114
  screen-test walk runs and 22 host unit tests.

## 0.1.0

- Standalone Library app for the X4 Pro (dessen + XPUI, Rust): reads CrossPoint
  CLX1 library indexes (v2 and v4) lazily through `dsn_fs_read_at`.
- Tabs Recent / Title / Author / Series with sort directions, grouped headings
  and collapse/expand (heading tap, long-press, keys), tab visibility picker
  with real checkboxes and persistence, firmware-style search through
  `dsn_text_input`, metadata-off and no-series behaviour, and clear
  missing/unsupported/damaged index states.
- Open books via `dsn_open_book` after persisting tab/visibility/directions/
  collapse state to the app folder.
- Recent pinned overlay: the unfiltered descending Recent shelf shows recently
  opened books first (from `dsn_recents`, filtered/deduped/capped like the
  firmware store), then index arrival order with pinned books' index rows
  removed; pinned books outside the index add rows, and totals follow firmware
  count arithmetic. Ascending Recent and search stay index-only; failures fall
  back to plain index order. Pinned rows show store title/author and open store
  paths.
- Fast collapse: Title/Author/Series group starts are found with chunked
  streaming reads (2 KiB record/name-section/permutation chunks, bounded heap
  scratch, per-book 64-bit key hashes) instead of one open/read per book: on the
  600-book fixture 38 ReadAt calls for Title and 66–69 for Author/Series vs
  1,800–2,400 per book, identical group starts (host test), with a per-book
  fallback only if an allocation fails. The declared heap is now 57,344 B
  (56 KiB; link ceiling 256 KiB for the PSRAM-only build) so the chunked path
  covers the full 4,096-book index maximum: worst-case scan working set is
  45,056 B, measured max-size collapse peak 46,936 B, and a 4,096-book host
  fixture + scenario walk verify it stays on the chunked path. Rows whose
  selection stays in the visible window no longer re-read the card when moving.
- Restyled to CrossPoint's RoundedRaff theme: 20 px side padding, rounded row
  cards (radius 20, gap 6, inverted selection), full-slot 20 px radius tab pills
  in a 50 px strip where the active tab is always solid black with white label
  and direction triangle (inactive focused tab keeps its outline), gear outline
  on focus, 1 px divider, 18 px rounded picker with 2 px frame, 24 px padding,
  6 px gaps, inverted focused option and rounded Done; section headings and
  unselected collapsed group rows are paper/white outlined chips with a 2 px
  black frame and uppercase small bold text (selected group row stays black
  with white text).
- Device-feedback round 3: removed persistent dithered fills from the header
  and list (black active tab, outlined heading/group chips; the picker scrim
  is drawn only while the picker is open), added the top-left header back arrow
  (`NavigationScreen::back_button(true)`) in normal and error states, and made
  Back from the normal list/tab strip dismiss immediately to Home while keeping
  contextual Back (picker closes/applies, search clears, collapsed groups
  expand/restore, error states exit); Up still reaches the tab strip.
- New fixtures for pinned Recent (full/meta-off/added-only/extra), a 600-book
  library and a 4,096-book format-maximum library; 109 screen-test walks and
  19 host unit tests; heap 57,344 B (stack unchanged at 3,712 B; measured peaks
  46,936 B / 3,196 B; asks 144,080 B, code 79,296 B).
