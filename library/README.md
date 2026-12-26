# Library

A standalone [dessen](https://github.com/Free-Ink/dessen) app for the Xteink X4 Pro,
written in Rust on [XPUI](https://github.com/XPUI-Framework/xpui-framework) and built
with [dsn](https://github.com/Free-Ink/dessen-cli). It reads CrossPoint's existing
CLX1 library index (`/.crosspoint/library.idx`, formats v2 and v4) directly from
the SD card through the runtime's ordinary file calls (`dsn_fs_read_at`) and
shows it with the firmware Library's tabs, grouping, pinned recently-opened
books, tab picker and search, in CrossPoint's RoundedRaff look. It needs no
firmware changes.

## Install

Build the plugin folder (or use the delivered one):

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

Prerequisites and limits:

- Firmware with the dessen runtime (CrossPoint develop `a7821a29` or newer) and
  plugins enabled. Built against dessen API 1, dessen 0.2.0.
- **PSRAM required** (`"requires": ["psram"]` in the manifest): the release image
  alone is about 79 KB of code (over the 61,440 B non-PSRAM ceiling) and the app
  asks for about 140.7 KiB (144,080 B) in total: a 56 KiB heap for the
  4,096-book fast group scan plus code, stack and runtime state. The link
  ceiling in `.cargo/config.toml` is 256 KiB for this PSRAM-only build. X4 Pro,
  Picco, EEGO A4 and other PSRAM boards meet this; X3 and X4 do not.
- A v4 index for the **Series** tab. A v2 index (current develop) works with
  Recent/Title/Author only; Series is hidden and disabled in the picker. A v4
  index with `CLIX_FLAG_SERIES_DEGRADED` hides Series the same way. Any other
  format version shows an "Unsupported library index" message; a missing,
  truncated or damaged index shows a clear error message (there is no rebuild in
  this v1: open the reader's Library once to build `/.crosspoint/library.idx`).
- Opening a book hands its path to the firmware via `dsn_open_book`; on success
  that ends the app and opens the reader, and closing the book returns to the
  Home/previous screen. The app saves its tab, visible-tab mask, sort directions
  and collapse state in its own folder (`/plugins/library/settings`) before
  handing off, so reopening it comes back to the same tab/state.

## Using it

- **Tabs:** `Recent`, `Title`, `Author`, `Series` (fixed order). Tap the active
  tab again to reverse its sort. `Recent` starts descending (newest first); the
  others ascending. An arrow next to the active tab shows the direction
  (up = ascending, down = descending). The active tab is always the solid black
  RoundedRaff pill with a white bold label and white direction triangle, whether
  the tab strip or the list has focus; inactive tabs are plain black text (a
  keyboard-focused inactive tab gets a 2 px outline, and the focused gear gets
  its outline).
- **Back arrow:** the header shows a top-left back arrow beside the bold
  `Library` title (including the empty/error states). Tapping the arrow or
  pressing Back returns to Home immediately from the normal list or tab strip;
  Up from the first row still moves keyboard focus to the tab strip. Contextual
  Back still runs first: the picker closes/applies, an active search clears, and
  collapsed groups expand/restore; Back from problem/error states exits.
- **Recent pins:** the unfiltered descending `Recent` shelf shows recently
  opened books first (the reader's recent store, newest read first), then the
  index arrival order newest first with each pinned book's own index row
  removed, so nothing appears twice. The store is read once through
  `dsn_recents`, filtered like the firmware's library (hidden/system/resource
  folders and non-book extensions skipped), deduplicated and capped at the
  store's ten entries; pinned rows show the store's title/author and open the
  store's path. A pinned book the index does not hold adds a row; the total is
  index count + pins − indexed pins. If recent data or its lookup is unavailable
  the shelf falls back to plain index order. Ascending `Recent` and search
  results are index-only and show no pins (as in the firmware).
- **Theme:** the screen follows CrossPoint's RoundedRaff metrics: 20 px side
  padding, rounded 20 px row cards with 6 px gaps and an inverted black
  selection card, a 50 px tab strip with full-slot 20 px-radius pills (the
  active tab is always solid black with white label and direction triangle,
  1 px divider, 2 px gear outline on focus), and an 18 px-radius picker with a
  2 px frame, 24 px inner padding, 6 px item gaps, inverted focused option and
  rounded Done button. Section headings and unselected collapsed group rows are
  paper/white outlined rounded chips with a 2 px black frame and small bold
  uppercase text (no dithered fills); the selected collapsed group row is the
  solid black card with white text, so headings never read as book titles. The
  app draws its own RoundedRaff look and does not change the firmware's
  `uiTheme` setting. `NavigationScreen`'s bar rule is turned off to approximate
  RoundedRaff's no-underline header (XPUI's bar metrics are kept, plus the
  header back arrow).
  **Ghosting:** in-app ghosting is reduced by removing persistent dithered
  fills from the header and list — the active tab and selected cards are solid
  black, heading/group chips are white outlined, and the dithered picker scrim
  is drawn only while the picker is open. On the unchanged Dessen runtime frames
  refresh fast and the app cannot request a clean/full refresh, so large solid
  areas can still ghost on the panel; no firmware changes are required.
- **Gear button** in the tab strip opens **Visible tabs**: four real checkboxes
  (Recent/Title/Author/Series; Series hidden by default as in the firmware). At
  least one enabled tab always stays visible (the last checked row becomes
  disabled/grey); an unavailable Series row is disabled. Close with **Done**,
  **Back**, or a tap outside the panel; the change is applied and saved. If the
  active tab is hidden, the first remaining tab becomes active.
- **Grouping:**
  - Headings are uppercase chips (see Theme) and collapsed group rows reuse
    the chip style.
  - `Title`: heading per folded first letter (`#` for numbers/other).
  - `Author`: heading per author, surname first (`Melville, Herman`; empty
    author is `Unknown author`, sorted last ascending).
  - `Series`: heading per folded series name, then volume number ascending
    (`0.1, 1, 2, 3, 3.5, 4`...), unnumbered volumes last within a group, and the
    `No series` group last ascending / first descending. Row subtitles read
    `#<volume> · <author>` (unnumbered: `<author>`; the dot is drawn as a small
    shape so it renders on every font). In a v4 index with metadata disabled the
    Series view is title-ordered under one `No series` heading.
  - Rows follow firmware conventions: Recent/Title = title + author subtitle;
    Author = title only (heading names the author); metadata-off titles fall back
    to the filename with no author subtitle.
- **Collapse / expand:** in Title, Author and Series, tap a group heading (or
  long-press any book row) to collapse the list to its group headings; the group
  containing that row is selected. Tap or long-press a collapsed heading (or
  press Confirm) to expand that group with its first book selected. Back while
  collapsed expands and restores the previous selection/viewport. In Recent and
  in search results, long-press opens the book (the firmware's options/delete
  menu is out of scope for v1). Collapsing uses a chunked streaming scan instead
  of one open/read per book: Title scans the fixed 128-byte records in 2 KiB
  chunks (no blobs or permutation); Author/Series hash each book's group key
  through a 2 KiB name-section window into a compact per-book `u64` array and
  walk the sort permutation in chunks. On the 600-book fabricated fixture that
  is 38 `ReadAt` calls for Title and 66–69 for Author/Series, versus
  1,800–2,400 for the old per-book walk (host test asserts identical group
  starts for Title/Author/Series ascending and descending). The 56 KiB heap
  covers the full 4,096-book format maximum with headroom (worst-case scan
  working set 45,056 B; measured max-size collapse peak 46,936 B), and the
  host test checks the 4,096-book fixture stays on the chunked path; if an
  allocation still fails, it falls back automatically to the per-book walk.
- **Search:** the magnifier in the bar calls the firmware's own keyboard
  (`dsn_text_input`, prompt "Search"). One streaming pass in the current sort
  order matches each book's folded title first, then folded author, then folded
  series name; matching series names therefore return the whole series group.
  The query replaces the bar title (`"query"`) and a **Clear** (X) button appears;
  Back also clears the search first. Confirm/activation opens the selected book.
- **Touch and keys:** tap rows, headings, tabs, gear, checkboxes, Done; swipe
  up/down pages by a screenful. Keys: Up/Down (or Left/Right/Page) move the list
  selection; Up from the first row moves focus to the tab strip; on the strip
  Up/Down/Left/Right move across the visible tabs and the gear, Confirm selects
  the tab (or toggles direction if it is already active) and returns to the list,
  and Confirm on the gear opens the picker. Confirm in the list opens the book or
  expands a group; a held Confirm (firmware-marked) gives the long-press group
  action. Back (or the header back arrow) clears search first, expands/restores
  collapsed groups first, closes/applies the picker first, and otherwise exits
  to Home immediately — from the list or the tab strip; Up still moves focus
  from the first row to the tab strip. In the picker: Up/Down move, Confirm
  toggles the focused checkbox, Back/Done applies and closes.
- Empty/error states: "No books found / on the SD card", "No books match / this
  search", "Search unavailable / Not enough memory", missing index, unsupported
  format version (e.g. format v3), stale fold version, damaged/truncated index.
  The header back arrow stays visible and returns Home (as does Back).

## Layout and code

```
src/main.rs      heap!/stack! (57,344 B / 3,712 B) and the XPUI app entry
src/text.rs      fold(), search matching, series group keys, headings (ported from LibraryText.cpp)
src/config.rs    app-local settings: visible mask, active tab, directions, collapsed
src/index.rs     CLX1 v2/v4 reader over the ReadAt trait: header validation, permutations,
                 128-byte records, ranged blob reads, folder path reconstruction, chunked
                 group-start scans and recent path-hash lookup
src/recents.rs   recent-store rows: parsing/filtering, overlap row mapping
src/device.rs    the only device calls: dsn_fs_read_at, dsn_fs_app_dir, dsn_fs_write,
                 dsn_recents, dsn_text_input, dsn_open_book
src/screen.rs    Library screen state, pinned Recent overlay, streaming rows/groups/search,
                 input, persistence
src/views.rs     PageView (RoundedRaff tab strip, heading chips, rows, messages) and PickerView
                 (checkbox dialog) as XPUI Nodes; bar glyphs
tools/gen_fixtures.py   builds the fabricated CLX1 fixtures (never real books/authors)
tests/library.scenarios 109 walk runs (107 walks; one runs at three panel sizes) with checks
tests/golden/library/   their goldens
tests/fixtures/         generated SD-card fixtures (v4 full, v2, metadata-off, series-degraded,
                        no-books, unsupported, damaged, bad-magic, empty, persisted settings,
                        recent-full/recent-added-only/recent-meta-off/recent-extra, large 600
                        books, max 4096 books)
tests/unit/             host unit tests (19: fold, config, reader, fast scan call counts and
                        reference equality, 4096-book heap budget, recent parsing/filtering/overlap)
```

The index reader is isolated behind `index::ReadAt` and `device::DeviceReader`:
the app never loads the whole index into RAM. The header is validated (magic,
version 2/4, fold version 5, counts, section offsets, exact file size via two
1-byte end probes since the file ABI has no stat call); drawing a page reads only
its visible rows (permutation entry + 128-byte record + one bounded blob read),
search scans once in the current sort order, and a book's path is walked from the
folder records only when opening it. Group collapse uses the chunked scans
described above: 4 KiB of heap scratch is reused across chunks, a per-book hash
array (8 B/book) and a `u16` group-start map (2 B/book) — 45,056 B worst case
at 4,096 books, inside the 57,344 B declared heap with measured peak 46,936 B —
with a fallback to the old per-book walk if an allocation fails. The recent
overlay reads the
store into a bounded 10,752 B buffer once at launch, drops the buffer, then
matches pinned paths in one chunked pass over record path hashes and the arrival
permutation; any failure or allocation refusal simply leaves the overlay off.
A future library-query host ABI can replace `device::DeviceReader` (and later
`index.rs`) without touching the UI.

## Build and test

Requirements: `dsn` 0.3.0 (dessen 0.2.0) from
[Free-Ink/dessen-cli](https://github.com/Free-Ink/dessen-cli), `rustup` with the
pinned `rust-toolchain.toml` (Rust 1.100.1, `riscv32im-unknown-none-elf`,
`llvm-tools`) — `dsn` installs it on the first build if missing. `python3` only
to regenerate fixtures.

```sh
# regenerate fixtures (optional; they are checked in)
python3 tools/gen_fixtures.py

# static checks, manifest, memory budget and peaks
dsn check

# screen tests: 109 walk runs, each with checks; goldens at 480x800
dsn test
dsn test --peaks          # heap/stack peaks on the release build (57,344 B / 3,712 B set aside)
dsn test --update         # only after looking at intended golden changes

# host unit tests: fold, config, reader, fast scan counts/reference, recents
cd tests/unit && cargo test && cd ../..

# release plugin folder and report
dsn build
dsn report
```

Last measured by `dsn report` / `dsn check`: release image `app.bin` 82,664 B
(manifest.json 251 B, library.png 183 B), memory asked 144,080 B (code 79,296 B,
constants 3,364 B, data 4 B, zeroed 57,696 B with the 57,344 B heap, stack
3,712 B; measured peaks 46,936 B heap / 3,196 B stack), budget in `Cargo.toml`
written by `dsn report --update-budget`. `dsn check` reports 0 problems, 0
warnings; `dsn test` runs 109 walks with all checks, standards and goldens
passing; 19 host unit tests pass (including the 600-book fast-scan comparison,
38/66–69 `ReadAt` calls vs 1,800–2,400 per-book, and the 4,096-book fixture
using the chunked path within the declared heap).

### On the X4 Pro emulator (eink-qemu)

The app was also run on the real CrossPoint develop firmware (`a7821a29`, with
the dessen runtime) built at `crosspoint-reader/.pio/build/x4pro`, using the
`eink-qemu` CLI 0.12.2 (xtensa-softmmu) and a FAT card image made with
`eink-qemu sd new` + `eink-qemu sd put` holding `/.crosspoint/library.idx` from
`tests/fixtures/full`:

```sh
dsn run --board x4pro \
  --firmware /path/to/crosspoint-reader/.pio/build/x4pro \
  --emulator /path/to/eink-qemu \
  --card /path/to/card-full.img --headless --no-wifi \
  ready shot:root touch:230,109 wait-screen shot:title
```

That first run produced the `fw-*.png` screenshots: tabs, picker, Series view,
long-press collapse, settings saved on the card (`/plugins/library/settings` →
`v1 15 3 1 1`), collapse restored on the next launch, heading-tap expand, and
the firmware search keyboard opening for the Search action.

The follow-up build was run the same way on two new cards (firmware rebuilt at
`dessen-library-fw/.pio/build/x4pro`, identical to the delivered
`firmware-x4pro.bin`, sha256 `fb078da6…`), both with the card's
`/.crosspoint/settings.json` set to `"uiTheme": 3` (ROUNDEDRAFF) and
`"pluginsEnabled": 1`; the firmware log confirmed `Using RoundedRaff theme`:

- card image with the 20-book `full` fixture plus a
  `/.crosspoint/recent.json` with three opened books (The Glass Tide, Night
  Orchard, Lantern Coast Stories). Captured `r2-recent-pins` (three pins first,
  `1/20 books`), `r2-title-headings`, `r2-title-collapsed`, `r2-picker`,
  `r2-picker-series`, `r2-recent-four-tabs`, `r2-series-view`,
  `r2-series-collapsed`; app settings persisted on the card as `v1 15 3 1 1`.
- card image with the 600-book `large` fixture plus three opened
  books in `recent.json` (Zero of the Beacon 599, Echo of the Willow 100, the
  remarkably long book 000). Captured `r2-large-recent-pins` (`1/600 books`),
  `r2-large-author-view`, `r2-large-author-collapsed` (`1/24 groups` via the
  chunked fast scan), `r2-large-title-view`, `r2-large-title-collapsed`,
  `r2-large-picker`.

The round-3 build (black active tab, outlined heading/group chips, header back
arrow) was run on the same two cards and captured `r3-recent-arrow`,
`r3-title-outlined`, `r3-title-collapsed`, `r3-picker` and
`r3-after-back-arrow` (tapping the header arrow at panel `35,35`; the firmware
log shows `Exiting activity: DessenApp` followed by
`Entering activity: Home`), plus `r3-large-recent-arrow`,
`r3-large-author-outlined` and `r3-large-author-collapsed` from the 600-book
card. No firmware code was changed for these runs; the app runs on the
unchanged Dessen runtime (whose host refreshes app frames in fast mode).

Commands used: `dsn run --board x4pro --firmware … --emulator
<eink-qemu> --card <img> --headless --no-wifi ready shot:… touch:X,Y
wait-screen shot:…` (touch coordinates are panel pixels; `eink-qemu`'s bundled
`lib/x86_64-linux-gnu` supplies `libslirp`).

## Screenshots

Final PNGs are in [`screenshots/`](screenshots/):

- `01`–`43`: copies of `dsn test` goldens at 480x800, rendered by dsn's dessen
  runtime with FreeInk's framebuffer target and its desktop fonts, plus golden
  states for other panel sizes from `build/screens/library/` (`layout-*.png`).
  Goldens are ASCII-only in display text (the desktop test font is ASCII only;
  a non-ASCII glyph appears as a box there, while the reader's fonts on device
  render it — accented fold/search behaviour is covered by host unit tests).
- `fw-01`–`fw-11`: first-version real firmware screenshots from eink-qemu on
  CrossPoint X4 Pro (480x800 panel, real Ubuntu fonts), kept for comparison.
- `r2-*`: follow-up real firmware screenshots from the two cards above
  (RoundedRaff theme, pinned Recent rows, heading chips, collapsed groups,
  picker, and the 600-book Author/Title collapse), plus a few follow-up dsn
  goldens copied as `r2-golden-*.png`.
- `r3-*`: round-3 real firmware screenshots (header back arrow with the
  `Library` title, black active tab, outlined heading and collapsed-group
  chips, picker, and the large-card Author view/collapse), plus key updated dsn
  goldens copied as `r3-golden-*.png`.

## Known gaps / deliberate simplifications

- No delete, rebuild, "recent opened only", cover icons, or recent-book options
  menu (v1 scope); Recent/search long-press opens the book instead of showing
  the firmware's option menu.
- The fast collapse scan's chunk buffers and per-book hash array need at most
  45,056 B at the 4,096-book format maximum, covered by the 57,344 B declared
  heap with headroom (measured peak 46,936 B). If an allocation still fails
  (e.g. under unusual extra pinned-recent memory pressure) it falls back to the
  original per-book walk; an allocation failure never fails the screen.
- The recent store is read once at launch; changes made by the reader while the
  app stays open are not re-read until it is reopened.
- Author metadata is harmonised by the index builder; the app trusts the stored
  author/title/series fields, matching `LibraryListActivity`'s read path.
- Key-held long-press relies on the firmware's `DSN_EV_HELD` Confirm flag (the
  XPUI backend turns it into `Input::long_pressed`); the scenario format has no
  held-key event, so long-press is covered by scenarios through touch holds and
  verified on the emulator.
- Full-text search of typed text on the emulator's on-screen keyboard was not
  automated (eink-qemu taps on the firmware keyboard did not register in the
  test run); the keyboard prompt opens and the search logic itself is covered by
  the dsn walks with `type:` answers.
- The app reads `/.crosspoint/library.idx` only; if that file is absent the app
  cannot build one (no rebuild in v1) and says so.
- Requires PSRAM because the code image exceeds the 61,440 B non-PSRAM ceiling
  (the app asks for 144,080 B in total, with a 56 KiB heap); it makes no use of
  PSRAM beyond its ordinary heap.
- `foldVersion` must be 5 (the firmware's current fold); older folds are reported
  as needing a rebuild. The fold table covers Latin plus the explicit letters
  the firmware maps; other scripts pass through as letters and match exactly.

## License

MIT — see [LICENSE](../LICENSE).
