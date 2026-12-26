# Library

A standalone [dessen](https://github.com/Free-Ink/dessen) app for the Xteink X4 Pro,
written in Rust on [XPUI](https://github.com/XPUI-Framework/xpui-framework) and built
with [dsn](https://github.com/Free-Ink/dessen-cli). The plugin owns the library:
it walks the SD card with `dsn_fs_list`, reads EPUB OPF metadata (title, author,
series) through ranged reads, and keeps its own cached catalogue, sort orders
and group maps in the app folder. A filled cache opens immediately from the app
folder; the Refresh button rescans the card when books were added, removed or
renamed. It does not read or need CrossPoint's native
`/.crosspoint/library.idx` or its `buildLibraryIndex()`, and requires no firmware
changes.

The UI follows the firmware Library's tabs, grouping, collapse, picker, search
and pinned Recent books in CrossPoint's RoundedRaff look. Tapping any normal
book row opens a compact book action sheet (cover, stored metadata, reading
progress, Read/Continue, Pin/Unpin, Delete with confirmation, Cancel) instead
of immediately opening the book, so a failed swipe no longer launches a book.
Long-pressing a Title/Author/Series tab chip toggles its Groups overview <->
Books list; heading chips stay directly tappable. Recent has three sections:
the plugin-owned `PINNED` list, firmware `RECENTLY OPENED` and `RECENTLY
ADDED`. Pinned rows show progress badges (`42%`, `Read`) and books may appear
in more than one Recent section.

## Demo

[![Library 0.4.0 use-case demo](screenshots/r6-usecases-poster.png)](screenshots/r6-usecases.mp4)

[Watch the Library 0.4.0 use-case demo](screenshots/r6-usecases.mp4) (93 s MP4,
1080p, silent) — a real `eink-qemu` walkthrough of cached launch, the book
action sheet, Read/Continue handoff, Pin/Unpin with `PINNED` persistence, safe
delete, tabs and long-press Groups <-> Books, Back behavior, and search to
action sheet.

## Install

```sh
dsn build
# stages build/plugin/library/{app.bin,manifest.json,library.png}
```

Copy that folder to the SD card as:

```
/plugins/library/
  app.bin
  manifest.json
  library.png
```

On the reader: **Settings → Connectivity → Plugins** on, then **Home → Plugins →
Library** (it can also be launched by a home launcher or `dsn_open_app`). The app
is a normal plugin, not a home screen launcher (`home` is absent).

Requires firmware with the dessen runtime and plugins enabled, and PSRAM
(`"requires": ["psram"]`; the release image is about 164 KB and its heap is
160 KiB).

## Catalogue and rescan

- **Discovery:** a deterministic depth-first walk of `/` with `dsn_fs_list`:
  files at each folder in sorted order, then sorted subfolders up to depth 5.
  It skips hidden names, `System Volume Information`, `XTCache`, and the root
  resource folders (`fonts`, `dictionaries`, `plugins`, `sleep`,
  `sleep-overlay`); book files are `.epub`, `.xtc`, `.xtch`, `.txt` and `.md`
  (matching the firmware's library file filter).
- **Metadata and size:** EPUB title/author/series come from the OPF document
  inside the ZIP (`dc:title`, `dc:creator`, `calibre:series[_index]`, and EPUB 3
  `belongs-to-collection` / `collection-type=series` / `group-position`). When
  the EPUB has no series, the sibling `metadata.opf` sidecar in the same book
  folder (Calibre/BookOrbit) supplies series and volume; embedded series wins
  when present. The reader uses `dsn_fs_read_at` and bounded deflate into a
  fixed 32 KiB buffer
  (the XML buffer is reused between `container.xml` and the OPF); no whole book
  is loaded. Metadata fields are clamped while parsing. The host has no stat
  call, so the same extraction discovers the file length with a 16 KiB block
  probe (first block, exponential + binary block search, EOCD reuse from the
  tail with comment-length validation, and the backward chunked EOCD fallback
  for long comments) instead of a separate size-probe pass; unchanged paths
  reuse their cached slot size.
  Corrupt, encrypted or unsupported EPUBs return an extraction error and fall
  back to filename metadata (empty author/series, stored size 0) without
  failing the screen.
- **Catalogue files in the app folder:**
  - `cat-rec-<shard>`: 8 fixed 1,600-byte book slots per 12.8 KiB shard
    (path 511 B, name/title/author/series 255 B each, series index 24 B,
    path hash, first-seen order, file size).
  - `catalog-meta`: 32 B with book count, next `first_seen` counter and a hash
    of the sorted book-path tree.
  - `cat-<tab>-<asc|desc>`: little-endian `u16` ordinals for Recent, Title,
    Author and Series.
  - `cat-groups-<tab>-<asc|desc>`: 2-byte count + `u16` group-start rows for
    Title, Author and Series.
  - `cat-hashes`: sorted 10-byte records (big-endian path hash + ordinal) used
    to reuse old slots when a changed tree is rebuilt (and kept as part of the
    validated cache format); `cat-rebuild`: temporary marker during a rebuild.
  - `pins`: plugin-owned pinned book paths, one per line newest-first, capped
    at 32 paths and 16 KiB; only validated library book file paths are kept.
  - `deleted`: plugin-deleted path tombstones (32 paths / 16 KiB) that hide
    stale firmware recent entries for files the plugin deleted.
- **Cache and rescan:** the cache format is v3 (`CAT3`; older v1/v2 caches
  invalidate once and rebuild so sidecar and large-OPF metadata are picked up). Startup
  requires a valid `catalog-meta` and no rebuild marker, and validates the
  orders and group map it loads (exact length and complete content); Refresh
  validates every order, group map and `cat-hashes` file (length and content)
  too. If `catalog-meta` is valid (and no interrupted-rebuild marker is
  present), startup loads the cached catalogue, settings, visible rows and
  pinned recents directly — no card walk and no EPUB reads. The startup
  auto-scan runs when there is no valid cache. Tap the Refresh icon in the
  header to walk the card and compare the path-tree hash on demand: unchanged
  valid caches return without touching metadata; added, removed, renamed paths
  or a stale/partial cache rebuild with new shards staged as `cat-new-<n>`,
  copied over the canonical shards, and `catalog-meta` written last. Unchanged
  paths reuse their raw cached slot (metadata, `first_seen` and file size) by
  path hash, using `cat-hashes` (or a one-off old-shard scan for older caches);
  new paths get the next `first_seen` (newest first), deleted paths disappear
  and extra old shards are removed. A corrupt or missing permutation/group map
  invalidates the cache and automatically schedules a rescan instead of
  showing a permanent error; a failed rebuild drops `catalog-meta` (or leaves
  the rebuild marker if it cannot) so the next open rescans. Refresh also works
  from the scan-failure problem state and clears the problem on success. There
  is no mtime or stat API, so recently-added order is scan order and replacing
  a file's contents at the same path is not noticed until the cached catalogue
  files are removed.
- **Loading and refresh:** the first launch paints `Loading library` /
  `Checking the SD card once.` / `This can take a minute.`; a manual Refresh
  paints `Refreshing library` / `Checking for added or removed books`. Pending
  states hide the tabs and toolbar (the back arrow stays), then `tick` runs the
  blocking scan with phase popups: `Checking for changes...`, `Reading books
  <done>/<total> (<percent>%)` updated after each 8-book shard, and `Saving
  catalogue...` during order/group writing and shard copy. A filled cache skips
  the loading screen entirely. An unchanged Refresh keeps the selected row and
  `page_start`; a changed Refresh resets to the top.
- **Sorting and search:** orders are built one at a time from compact 8-byte
  folded-key prefixes and a 64-bit full-key hash, reading full slots only to
  resolve rare prefix collisions and series-volume ties. A 12.8 KiB per-rebuild
  shard cache reads one shard per eight sequential slots per pass, borrowed
  `SlotView`s avoid String decoding, series volumes are cached (4 B/book) and
  Series descending does no repeat volume reads or volume reads for single-book
  groups. Author and series ties follow title order. Series ascending is name,
  then volume number (unnumbered last in each group), with the `No series` group
  last; Series descending reverses groups and numbered volumes while keeping
  unnumbered volumes last inside each group. Search scans the catalogue shards
  sequentially (one shard per eight books), folds title then author then series,
  maps matches through a fallible ordinal-to-rank table and sorts by the active
  order, so result ordering is unchanged with far fewer SD reads.
- **Recents, PINNED section and badges:** the firmware's recent store
  (`dsn_recents`, newest read first) is read once at launch/refresh, filtered to
  book files, deduplicated and capped at ten. The plugin's own pin list
  (`<app>/pins`, toggled by the sheet's Pin/Unpin action) is shown at the top
  of the unfiltered Recent shelf under `PINNED` (heading only when pins exist),
  above the firmware's `RECENTLY OPENED` (always newest read first) and the
  catalogue in the active Recent direction under `RECENTLY ADDED`. Duplicate
  rows across sections are allowed (a pinned book can also be in `RECENTLY
  OPENED` and `RECENTLY ADDED`); totals are `pins + recent + book_count`. A
  recent or pinned book outside the catalogue adds a row and opens from its
  stored path; its sheet metadata falls back to recent-store title/author and
  omits series/Delete. Pinned rows show a right-aligned progress badge: `1%`..
  `99%` for read progress, `Read` for 100, none for 0/negative/invalid. Search
  stays catalogue-only with no pins or section headings. Any recent-store
  failure simply leaves that section off. Pins persist across rescans/restarts
  until unpinned or deleted; deleting a file adds a `deleted` tombstone so a
  stale firmware recent entry for it is hidden now and on later launches (the
  tombstone is dropped if the path returns to the catalogue). Search
  match-context subtitles are deliberately not added.
- **Series:** series is always available for a non-empty card; metadata-less
  or damaged books simply appear in `No series`.

## Using it

- **Tabs:** Recent, Title, Author, Series (fixed order). Tap an inactive tab to
  select it; tap the active tab to reverse its sort. Recent starts descending
  (newest scan first); the others ascending. An arrow next to the active tab
  shows direction. Long-press a Title/Author/Series tab chip to toggle Groups
  (heading overview, collapsed) <-> Books (expanded list); long-press an
  inactive grouped tab to select it and show its Groups. Long-press Recent is a
  no-op. Heading chips remain directly tappable as the visible fallback.
- **Back arrow:** the header shows a back arrow beside the bold `Library` title.
  Tapping it or pressing Back exits to Home from the normal list/tab strip;
  contextual Back closes the action sheet/delete confirmation, clears search,
  returns from a group entered from the Groups overview to that overview, or
  expands/restores collapsed groups and closes/applies the picker first. Up
  from the first row still moves keyboard focus to the tab strip.
- **Grouping and sections:** Title headings are folded initials (`#` for
  numbers/other); Author headings are surname-first (`Melville, Herman`,
  `Unknown author` last); Series headings are folded series names. Recent pins
  use the `RECENTLY OPENED` and `RECENTLY ADDED` section headings, with progress
  badges right-aligned in pinned rows and title/subtitle width reserved for
  them. Row subtitles are title/author (Recent/Title), title only (Author), and
  `#<volume> · <author>` (Series). Collapsed headings and unselected headings
  are outlined chips; the selected row/group is an inverted black card.
- **Grouping overview:** in Title/Author/Series, tap a heading chip or
  long-press the active tab to collapse to group headings (Groups overview);
  tap/long-press the active tab again to return to Books. Tap/Confirm a group
  heading to expand that group with its first book selected; Back from a group
  you entered from the overview returns to the Groups overview with that group
  selected instead of exiting. Back in the overview restores the previous
  selection and viewport; otherwise normal Back exits. Group starts are read
  from the cached group map, not rescanned. Row long-press no longer collapses
  or expands anything.
- **Book action sheet:** tapping any normal book row (Recent/PINNED/recents,
  Title/Author/Series rows, search results) opens a compact RoundedRaff white
  panel (2 px black frame, no grey scrim) over the page; collapsed group rows
  and heading chips stay direct. It shows the cover, bold title, author, stored
  series and volume (`Series #N` when present), and reading progress
  (`Unread` / `N%` / `Read`), plus action rows: Read/Continue (focused default),
  Pin/Unpin, Delete (catalogue books only) and Cancel. Back, tapping outside or
  Cancel closes without acting; Up/Down moves between actions and Confirm
  activates. Opening a book saves settings and calls `dsn_open_book`.
  - **Cover and progress APIs:** covers come from `dsn_book_cover(path, height,
    pixels)` (returns `{u16 w, u16 h}` + packed MSB-first rows with a set bit
    for ink, inverted to XPUI's clear-bit-is-ink buffers before drawing; the
    firmware also returns a placeholder for coverless books). The sheet paints
    immediately with a loading/no-cover placeholder, then `tick` loads the
    cover once and fills it; only the open sheet's cover is cached. Cover height
    is responsive (160 px on large panels, 136 px on portrait, 104 px on short
    landscape) with cover and metadata side by side. Progress comes from the
    read-only `dsn_book_progress(path)` (0..=100, -1 unknown), falling back to
    the firmware recent-store percent; no dithered progress bars are drawn.
  - **Pin semantics:** Pin/Unpin persists the path in `<app folder>/pins`
    (newest first, max 32 validated book-file paths); pinned books appear at the
    top of Recent under `PINNED`, survive rescans/restarts and stay openable by
    path. Pinning an outside-catalogue recent book keeps it in the section using
    recent-store metadata.
  - **Delete:** only offered for a catalogue book file path (never directories
    or arbitrary paths) and opens a separate confirmation panel with the book
    title, a clear warning that the file is removed from the card (irreversible,
    no trash) and Cancel focused by default before Delete. On success the file
    is removed with `dsn_fs_delete`, the path is unpinned/tombstoned and the
    catalogue is rescanned; on failure an error is shown and the book stays.
  - **Deferred actions:** Mark as finished and Reset reading state are
    deliberately not offered: firmware exposes no write/reset progress API
    (`dsn_book_progress` is read-only) and the plugin does not fake a
    plugin-local status. The action rows leave room for future actions.
- **Gear picker:** Visible tabs with real checkboxes; at least one enabled tab
  stays visible, unavailable Series (empty card) is disabled, Done/Back/outside
  applies and saves.
- **Search:** bar magnifier opens the firmware keyboard (`dsn_text_input`,
  prompt `Search`). One sequential pass over the catalogue shards matches
  folded title, author, then series (series matches return the whole group);
  results are sorted by the active order. Query replaces the bar title and
  shows Clear; Back clears first. Search hides the Recent pins/section headings
  and adds no match-context subtitles.
- **Touch and keys:** rows, headings, tabs, gear, checkboxes, Done; swipe
  up/down pages by a screenful. Arrows/Page keys move selection; Up from first
  row moves to the tab strip; Confirm opens the action sheet (or expands a
  collapsed group); the sheet/confirmation use Up/Down + Confirm with Back
  cancelling. `Input::long_pressed` on a focused grouped tab toggles
  Groups <-> Books (touch long-press uses the same tab rects). The picker uses
  Up/Down + Confirm to toggle and Back/Done to apply. Heading chips pad text
  20 px and their tap area includes the 6 px gap; tab slots keep the full 50 px
  tap target with a 2 px pill inset and 10 px direction indicator reserve so
  four tabs fit 480 px (pill vertically inset 3 px above the 1 px divider); the
  gear focus outline is a rounded pill.
- **Empty/problem states:** an empty card shows `No books found` / `Add books
  to the card, then tap Refresh.` with Search hidden and Refresh available; a
  scan failure shows `Library scan failed` / `Could not read the SD card.` with
  Refresh available to retry.
- **Persistence:** tab mask, active tab, sort directions and collapse state are
  saved in the app folder (`/plugins/library/settings` on the reader) before
  opening a book via `dsn_open_book` and whenever they change; the pin list
  (`/plugins/library/pins`) and deleted-path tombstones (`/plugins/library/deleted`)
  are saved when they change.

## Layout and code

```
src/main.rs      heap!(163,840) / stack!(8192) and the XPUI app entry
src/text.rs      fold(), search matching, headings, series group keys
src/config.rs    app-local settings: visible mask, active tab, directions, collapsed
src/catalog.rs   fixed book slots, catalogue meta, folded-key orders, groups,
                 descending/volume ordering, SlotView search (pure; host tested)
src/series.rs    ranged ZIP/OPF metadata extraction (title, author, series,
                 calibre + EPUB 3 collections; integrated size probe; inflate reuse)
src/recents.rs   recent-store rows parsing/filtering and progress badges
src/pins.rs      plugin pin/tombstone path-list parsing, encoding and toggle (pure)
src/sheet.rs     book-sheet helpers: actions, progress/series wording, responsive
                 cover height and dsn cover decoding/polarity (pure)
src/device.rs    SD walk, catalogue shards/meta/orders, cache validation/rescan
                 phases, settings, pins/deleted files, dsn_recents, book
                 progress/cover, delete, keyboard and open-book calls
src/screen.rs    Library screen state, rows/groups/search, Recent sections,
                 sheet/delete flow, overview-entry Back state, pending/refresh/
                 recovery states, input
src/views.rs     PageView (RoundedRaff tabs/rows/headings/badges/messages),
                 PickerView, SheetView (book actions / delete confirmation)
tools/gen_fixtures.py  generated tiny EPUB fixtures, valid old caches, shelves, pins
tests/library.scenarios  154 walks / 160 walk runs (148 golden-size walks)
tests/golden/library/    104 golden screens at 480x800
tests/fixtures/          generated fixtures (see below)
tests/unit/              host unit tests (25; includes 4,096-book order test)
```

Fixtures are plain SD-card EPUB trees: `full` (20 books), `v2` (6 books),
`v2-series` (20 books), `metadata-off` (EPUBs with empty metadata), recent
variants (`recent-full`, `recent-extra`, `recent-added-only`,
`recent-meta-off`), persisted settings (`config-series`, `config-collapsed`,
`config-meta-author`, `config-v2-fallback`), `pinned` (persisted `app/pins`
plus a recent row), `stale-recent` (deleted-path tombstone over a stale
firmware recent entry), `deep-stack` (12 books at depth 3 for cold-scan
progress/stack headroom), `no-books`, `damaged-books` (corrupt EPUB fallback),
`rescan` (full valid stale cache over a changed tree), `rescan-unchanged`
(matching cache for cached startup + unchanged Refresh), `recover-cache`
(corrupt cached permutation auto-rescan), `listing-too-big` (root listing over
48 KiB for scan problem/retry), and `large` (120 books, 24 authors). Regenerate
with `python3 tools/gen_fixtures.py`.

## Build and test

Requirements: `dsn` 0.3.0 (dessen 0.2.0) from
[Free-Ink/dessen-cli](https://github.com/Free-Ink/dessen-cli), `rustup` with the
pinned `rust-toolchain.toml` (Rust 1.100.1, `riscv32im-unknown-none-elf`,
`llvm-tools`) and `python3` only to regenerate fixtures.

```sh
python3 tools/gen_fixtures.py     # optional; fixtures are checked in
dsn check                         # manifest, link settings, memory budget
dsn test                          # all walks (checks, standards, goldens)
dsn test --peaks                  # heap/stack peaks on the release build
dsn test --update                 # only after inspecting changed goldens/diffs
(cd tests/unit && cargo test)     # 25 host unit tests
(cd tests/unit && cargo clippy --all-targets -- -D warnings)
dsn build                         # build/plugin/library/
dsn report                        # bytes, memory, boards, largest functions
dsn report --update-budget        # write measured budget to Cargo.toml
cargo fmt --check
cargo clippy --release --target riscv32im-unknown-none-elf -- -D warnings
cargo clippy --release --target riscv32im-unknown-none-elf --features inspect -- -D warnings
```

Last measured: release `app.bin` 169,536 B (card 169,886 B with manifest);
code 163,976 B; constants 5,556 B; data 4 B; zeroed 164,200 B (heap 163,856 B
declared as `heap!(163,840)`); stack 8,200 B (`stack!(8192)`); asks 341,936 B
(link ceiling `APP_MEM=360448`, 352 KiB; PSRAM boards allow up to 4 MiB).
Peaks: 141,608 B heap and 6,668 B stack (15% and 22% over peak). `dsn check`
reports 0 problems/warnings, 162 screen walks pass, and 27 host unit tests
pass.

The catalogue keeps memory bounded by storing fixed fields in shards and never
loading whole files: a scan holds the 48 KiB directory-listing buffer, a 12.8
KiB shard buffer and the EPUB parser's bounded 32 KiB compressed + 32 KiB XML
buffers (inflate reuses the XML buffer instead of a second 32 KiB allocation;
the integrated size probe reuses one 16 KiB block). Each sort order uses
compact key arrays one order at a time plus the 12.8 KiB rebuild slot cache and
4 B/book cached series volumes. The largest test card scan peaks at 125,224 B
heap (measured by `dsn test --peaks`); the open sheet keeps only its metadata
strings and one responsive cover buffer (~2.3 KB at 136 px) and releases them
when closed. If an allocation or directory listing
fails, the screen shows a scan/storage problem instead of crashing; damaged
books never fail a scan.

## Screenshots and device notes

`screenshots/` stores only the latest release QA run: selected current goldens,
X4 Pro emulator captures (`r6-*.png`) and the 0.4.0 use-case demo
(`r6-usecases.mp4`, poster `r6-usecases-poster.png`); old-version screenshot
folders/files are not kept. The canonical state goldens are in `tests/golden/library/`
(ASCII-only desktop test font; accented fold/search behaviour is covered by
host unit tests).

The 0.4.0 build is exercised in `eink-qemu` on the real CrossPoint develop
firmware (cached/full fixture cards with recents/progress and covers): the
emulator QA covers the book action sheet (cover/placeholder, metadata,
progress, Read/Continue, Pin/Unpin, Delete), the delete confirmation, the
`PINNED` section, long-press tab Groups <-> Books and Back returning to the
Groups overview, with guest timings for cached open/sheet/close/pin/open/delete.
QA report, screenshots and MP4 evidence live under `build/qa/`
(`build/qa/qa-report.md`, `build/qa/qa-evidence.mp4`,
`build/qa/library-0.4.0-usecases.mp4`), with the use-case demo linked above
kept at `screenshots/r6-usecases.mp4`. Rerun on real hardware
after installing a new build, since simulator/emulator captures are not a
substitute for a hardware check. Selected tabs and rows are always solid black
with white text/icons (RoundedRaff) — never grey/dithered — and new modals use
an opaque white panel with a 2 px black frame (no grey scrim) — to limit e-ink
ghosting.

## Known gaps / deliberate limits

- No Mark as finished / Reset reading state actions: firmware exposes no
  write/reset progress API (`dsn_book_progress` is read-only) and no fake
  plugin-local status is shown; action rows leave room for them later. No
  cover-grid thumbnails, recent options menu, full-text search or search
  match-context subtitles.
- Pins are capped at 32 paths (16 KiB file) and tombstoned deleted paths at 32
  (16 KiB); only validated library book paths are stored. The firmware recent
  store is read-only, so a path deleted outside the plugin (or deleted by
  another tool) is not tombstoned; plugin deletes hide stale firmware recents
  through `<app>/deleted`. A pinned outside-catalogue book shows recent-store
  metadata (or its filename) and has no Delete action; its series metadata and
  cover appear once the path is in the catalogue.
- Directory listings use a 48 KiB buffer: a folder whose newline-separated
  entries exceed it cannot be listed (root fails the scan; a nested folder is
  skipped). Book count is capped at 65,535 by `u16` ordinals; practically the
  144 KiB heap limits very large cards: a changed-cache Refresh holds a 10
  B/book old-hash index during the scan (~2,000 books is a safe ceiling at the
  measured 125,224 B peak) and order rebuilds scale at roughly 24–26 B/book
  plus the 12.8 KiB slot cache (host unit tests build 4,096-book orders; the
  largest screen fixture is 120 books). Oversized refresh attempts fail with
  the scan problem rather than crashing.
- OPF metadata extraction handles ZIP stored/deflated unencrypted entries with
  compressed size ≤32 KiB and reads the first 32 KiB of decompressed XML
  (enough for title/author/series in large OPFs); sibling `metadata.opf`
  sidecars are read up to the same 32 KiB XML cap; metadata fields are
  clamped while parsing and capped at 255 UTF-8 bytes (series index 24, path
  511). EPUB paths must fit the 511-byte card path limit.
- No mtime/stat call: file sizes are discovered during metadata extraction and
  cached (corrupt/unsupported EPUBs store size 0), recently-added order is
  deterministic scan order, and same-path file replacement keeps cached
  metadata until the app-folder catalogue files are deleted.
- Firmware recents are read once at launch/refresh; changes made by the reader
  while the app stays open are not re-read until reopen/Refresh. Pinned books
  outside the catalogue are shown/opened from the recent store or their stored
  path.
- Key-held long-press relies on the firmware's `DSN_EV_HELD` Confirm flag; the
  scenario format has no held-key event, so long-press uses touch holds in
  scenarios. Cover decoding first happens through `dsn_book_cover` after the
  sheet paints (placeholder until then) and can be slow on a book's first
  decode; only the open sheet's cover is held in memory.
- Ghosting: Dessen exposes no clean/full refresh mode to apps; the app uses
  solid black active/selected cards and outlined heading chips to reduce it,
  and new modals avoid grey/dithered scrims.
- PSRAM is required because the code image (162 KB) exceeds the 61,440 B
  non-PSRAM ceiling and the scan/sort heap is 144 KiB.

## License

MIT — see [LICENSE](../LICENSE).
