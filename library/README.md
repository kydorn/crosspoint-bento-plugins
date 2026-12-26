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
and recent pins in CrossPoint's RoundedRaff look.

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
(`"requires": ["psram"]`; the release image is about 141 KB and its heap is
192 KiB).

## Catalogue and rescan

- **Discovery:** a deterministic depth-first walk of `/` with `dsn_fs_list`:
  files at each folder in sorted order, then sorted subfolders up to depth 5.
  It skips hidden names, `System Volume Information`, `XTCache`, and the root
  resource folders (`fonts`, `dictionaries`, `plugins`, `sleep`,
  `sleep-overlay`); book files are `.epub`, `.xtc`, `.xtch`, `.txt` and `.md`
  (matching the firmware's library file filter).
- **Metadata:** EPUB title/author/series come from the OPF document inside the
  ZIP (`dc:title`, `dc:creator`, `calibre:series[_index]`, and EPUB 3
  `belongs-to-collection` / `collection-type=series` / `group-position`). The
  reader uses `dsn_fs_read_at` and bounded deflate into a fixed 32 KiB buffer;
  no whole book is loaded. Corrupt, encrypted or unsupported EPUBs fall back to
  filename metadata (empty author/series) without failing the screen.
- **File size:** the host has no stat call, so a new EPUB's length is found by
  a cached EOF probe (`dsn_fs_read_at` returning 0 at/past EOF); the size is
  stored in its slot. Sizes of unchanged paths are reused.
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
  - `cat-hashes`: sorted 10-byte records (big-endian path hash + ordinal) for
    recent-pin lookups; `cat-rebuild`: temporary marker during a rebuild.
- **Cache and rescan:** if `catalog-meta` is valid (and no interrupted-rebuild
  marker is present), startup loads the cached catalogue, current permission
  file, visible rows and pinned recents directly — no card walk and no EPUB
  reads. The startup auto-scan runs only when there is no valid cache. Tap the
  Refresh icon in the header to walk the card and compare the path-tree hash
  on demand: unchanged cards return without touching metadata; added, removed
  or renamed paths rebuild with new shards staged as `cat-new-<n>`, copied over
  the canonical shards, and `catalog-meta` written last. Unchanged paths reuse
  their cached slot (metadata and `first_seen`) by path hash; new paths get the
  next `first_seen` (newest first), deleted paths disappear. There is no mtime
  or stat API, so recently-added order is scan order and replacing a file's
  contents at the same path is not noticed until the cached catalogue files are
  removed.
- **Loading:** the first launch (or a Refresh that changes the tree) paints
  `Loading library`, then `tick` runs the blocking scan with a `Reading books
  <done>/<total> (<percent>%)` popup updated after each 8-book shard. A filled
  cache skips this screen entirely; recent pins use the small `cat-hashes` index
  instead of scanning catalogue shards (older caches build it once).
- **Sorting:** orders are built one at a time from compact 8-byte folded-key
  prefixes and a 64-bit full-key hash, reading full slots only to resolve rare
  prefix collisions and series-volume ties. Author and series ties follow title
  order. Series ascending is name, then volume number (unnumbered last in each
  group), with the `No series` group last; Series descending reverses groups
  and numbered volumes while keeping unnumbered volumes last inside each group.
- **Recents:** the firmware's recent store (`dsn_recents`, newest read first) is
  read once at launch, filtered to book files, deduplicated and capped at ten.
  On the unfiltered descending Recent shelf those opened books are pinned first
  with their catalogue rows removed; a pinned book outside the catalogue adds a
  row and opens from its store path. Ascending Recent and search stay
  catalogue-only. Any recent-store failure simply leaves the overlay off.
- **Series:** series is always available for a non-empty card; metadata-less
  or damaged books simply appear in `No series`.

## Using it

- **Tabs:** Recent, Title, Author, Series (fixed order). Tap the active tab to
  reverse its sort. Recent starts descending (newest scan first); the others
  ascending. An arrow next to the active tab shows direction.
- **Back arrow:** the header shows a back arrow beside the bold `Library` title.
  Tapping it or pressing Back exits to Home from the normal list/tab strip;
  contextual Back clears search first, expands/restores collapsed groups, or
  closes/applies the picker first. Up from the first row still moves keyboard
  focus to the tab strip.
- **Grouping:** Title headings are folded initials (`#` for numbers/other);
  Author headings are surname-first (`Melville, Herman`, `Unknown author`
  last); Series headings are folded series names. Row subtitles are
  title/author (Recent/Title), title only (Author), and
  `#<volume> · <author>` (Series). Collapsed headings and unselected headings
  are outlined chips; the selected row/group is an inverted black card.
- **Collapse / expand:** tap a heading or long-press a row in Title/Author/Series
  to collapse to group headings; tap/long-press/Confirm a collapsed group to
  expand it with its first book selected. Back restores the previous selection
  and viewport. Group starts are read from the cached group map, not rescanned.
- **Gear picker:** Visible tabs with real checkboxes; at least one enabled tab
  stays visible, unavailable Series (empty card) is disabled, Done/Back/outside
  applies and saves.
- **Search:** bar magnifier opens the firmware keyboard (`dsn_text_input`,
  prompt `Search`). One pass in the current sort order matches folded title,
  author, then series (series matches return the whole group). Query replaces
  the bar title and shows Clear; Back clears first.
- **Touch and keys:** rows, headings, tabs, gear, checkboxes, Done; swipe
  up/down pages by a screenful. Arrows/Page keys move selection; Up from first
  row moves to the tab strip; Confirm opens/selects; held Confirm is handled
  through `Input::long_pressed`. The picker uses Up/Down + Confirm to toggle and
  Back/Done to apply.
- **Persistence:** tab mask, active tab, sort directions and collapse state are
  saved in the app folder (`/plugins/library/settings` on the reader) before
  opening a book via `dsn_open_book` and whenever they change.

## Layout and code

```
src/main.rs      heap!(196,608) / stack!(6400) and the XPUI app entry
src/text.rs      fold(), search matching, headings, series group keys
src/config.rs    app-local settings: visible mask, active tab, directions, collapsed
src/catalog.rs   fixed book slots, catalogue meta, folded-key orders, groups,
                 descending/volume ordering (pure; host unit tested)
src/series.rs    ranged ZIP/OPF metadata extraction (title, author, series,
                 calibre + EPUB 3 collections; bounded inflate)
src/recents.rs   recent-store rows parsing/filtering and pinned-row arithmetic
src/device.rs    SD walk, catalogue shards/meta/orders, size probe, settings,
                 dsn_recents, keyboard and open-book calls
src/screen.rs    Library screen state, rows/groups/search, pins, input, loading
src/views.rs     PageView (RoundedRaff tabs/rows/headings/messages) and PickerView
tools/gen_fixtures.py  generated tiny EPUB fixtures, recents shelves, settings
tests/library.scenarios  102 walks / 108 walk runs (checks, standards, goldens)
tests/golden/library/    goldens at 480x800 and other panel sizes
tests/fixtures/          generated fixtures (see below)
tests/unit/              host unit tests (18)
```

Fixtures are plain SD-card EPUB trees: `full` (20 books), `v2` (6 books),
`v2-series` (20 books), `metadata-off` (EPUBs with empty metadata), recent
variants (`recent-full`, `recent-extra`, `recent-added-only`,
`recent-meta-off`), persisted settings (`config-series`, `config-collapsed`,
`config-meta-author`, `config-v2-fallback`), `no-books`, `damaged-books`
(corrupt EPUB fallback), `rescan` (stale cached catalogue with deleted/added
paths) and `large` (120 books, 24 authors). Regenerate with `python3
tools/gen_fixtures.py`.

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
(cd tests/unit && cargo test)     # 18 host unit tests
dsn build                         # build/plugin/library/
dsn report                        # bytes, memory, boards, largest functions
dsn report --update-budget        # write measured budget to Cargo.toml
cargo fmt --check
cargo clippy --release --target riscv32im-unknown-none-elf -- -D warnings
cargo clippy --release --target riscv32im-unknown-none-elf --features inspect -- -D warnings
```

Last measured: release `app.bin` 148,044 B; code 143,048 B; constants 4,992 B;
data 4 B; zeroed 196,968 B (heap 196,624 B); stack 6,408 B (`stack!(6400)`);
asks 351,424 B (link ceiling `APP_MEM=393216`, 384 KiB; PSRAM boards allow up to
4 MiB). Peaks: 157,816 B heap and 5,716 B stack (heap 24% over peak, stack 12%
over peak). `dsn check` reports 0 problems/warnings, 108 screen walk runs pass,
and 18 host unit tests pass.

The catalogue keeps memory bounded by storing fixed fields in shards and never
loading whole files: a scan holds the 48 KiB directory-listing buffer, a 12.8
KiB shard buffer and the EPUB parser's bounded 16 KiB compressed + 32 KiB XML
buffers; each sort order uses compact key arrays one order at a time. The
largest test card scan peaks at 157,816 B heap (measured by `dsn test --peaks`).
If an allocation or directory listing fails, the screen shows a scan/storage
problem instead of crashing; damaged books never fail a scan.

## Screenshots and device notes

`screenshots/` contains selected dsn goldens and X4 Pro emulator captures. The
0.2.0 build was run on the real CrossPoint develop firmware in `eink-qemu`
(card with the 20-book `full` fixture and a three-entry recent store): the
first launch showed `Loading library` with the `Reading books 0/20 (0%)`
progress popup, wrote the catalogue and order files to `/plugins/library/`,
listed the three pinned recents followed by scan-order books, opened Title
grouping and the picker, and a second launch reused the cached catalogue and
restored the saved Title tab with no popup (`r4-*.png` in `screenshots/`).
The 0.2.1 build additionally loads a filled cache without a card walk and adds
the Refresh toolbar action.
The canonical screenshots are the goldens in `tests/golden/library/`
(ASCII-only desktop test font; accented fold/search behaviour is covered by
host unit tests). Rerun on real hardware after installing a new build, since
the simulator/emulator captures are not a substitute for a hardware check.

## Known gaps / deliberate limits

- No delete, rebuild button, cover thumbnails, recent options menu or full-text
  search; recent/search long-press opens the book as before.
- Directory listings use a 48 KiB buffer: a folder whose newline-separated
  entries exceed it cannot be listed (root fails the scan; a nested folder is
  skipped). Book count is capped at 65,535 by `u16` ordinals.
- OPF metadata extraction handles ZIP stored/deflated unencrypted entries with
  compressed size ≤16 KiB and decompressed OPF ≤32 KiB; metadata fields are
  capped at 255 UTF-8 bytes (series index 24, path 511). EPUB paths must fit
  the 511-byte card path limit.
- No mtime/stat call: file sizes are probed and cached, recently-added order is
  deterministic scan order, and same-path file replacement keeps cached
  metadata until the app-folder catalogue files are deleted.
- Recent pins are read once at launch; changes made by the reader while the app
  stays open are not re-read until reopen. Pinned books outside the catalogue
  are shown/opened from the recent store.
- Key-held long-press relies on the firmware's `DSN_EV_HELD` Confirm flag; the
  scenario format has no held-key event, so long-press uses touch holds in
  scenarios. Full-text emulator keyboard taps were not automated; logic is
  covered by dsn walks with `type:` answers and host tests.
- Ghosting: Dessen exposes no clean/full refresh mode to apps; the app uses
  solid black active/selected cards and outlined heading chips to reduce it.
- PSRAM is required because the code image (136 KB) exceeds the 61,440 B
  non-PSRAM ceiling and the scan/sort heap is 192 KiB.

## License

MIT — see [LICENSE](../LICENSE).
