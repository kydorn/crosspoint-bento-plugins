# Changelog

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
