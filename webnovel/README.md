# Web Novels

A native on-device companion for the CrossPoint **Web Novels** browser plugin
(`/plugins/webnovel/plugin.js`). It does not search or download new books:
it reads the plugin's `/.webnovels/library.json`, shows a RoundedRaff library
of book cards with their covers, clock/battery status, back/title header and
wrapped text, checks the supported sites for new chapters, and updates the
existing EPUBs on the card. Built for the
Xteink X4 Pro (PSRAM) on stock CrossPoint develop firmware — no patched
firmware, ABI additions or companion service are needed.

![Web Novels library](screenshots/webnovel-library.png)
![Web Novels book](screenshots/webnovel-book.png)

## What it keeps

- **Display title and site data**: the library's custom title (`title` /
  `customTitle`) is used for the rebuilt title page, OPF metadata, nav and
  `META-INF/royalroad.json`; the website title/genres/author stay in the
  library record. `siteTitle`, `genres`, `range`, `customTitle`,
  `customCover`, `thumb`, `coverUrl`, `checked` and the other plugin fields
  are preserved when writing `/.webnovels/library.json` back.
- **Cover**: the old EPUB's `OEBPS/cover.jpg`/`.png` is copied byte-for-byte
  into the rebuilt EPUB, so a custom cover (and a site/drawn cover) survives
  an update. `customCover` stays set in both `library.json` and the EPUB's
  `META-INF/royalroad.json`. If an old book somehow has no cover, the site's
  cover URL is fetched as raw JPEG/PNG when possible.
- **EPUB format compatibility**: the rebuilt book keeps the plugin's layout
  (`META-INF/royalroad.json`, `OEBPS/content.opf`, `nav.xhtml`, `toc.ncx`,
  `title.xhtml`, `ch-<id>.xhtml`, `images/…`). Old chapters and images are
  raw-copied from the old EPUB (stored or deflated entries), so the browser
  plugin can still open and update the book later. New chapters are added as
  stored ZIP entries.
- **Reading progress and highlights**: before replacing an EPUB the app reads
  the old cache's `progress.bin` and clippings, remaps the spine by chapter id
  using the plugin's `#cover?, #title, chapter ids` rule, and restores them.
  On stock develop firmware there is no mkdir/rename/stat call, so:
  1. a plain legacy `/.crosspoint/epub_<hash>` cache is updated in place and
     CrossPoint's `findCachePath` moves it to the new cache key on open;
  2. a cache directory for the new size already present is written directly;
  3. otherwise a pending record is saved and `webnovel_restore` is added to
     the book's `<book>.meta.json` sidecar. `device.json` subscribes to the
     firmware `reader.open` event with `require_meta: "webnovel_restore"` and
     `mode: launch`: after the reader creates the new cache dir this app is
     launched, writes the remapped `progress.bin`/clippings, removes the
     marker and reopens the book. If the event subscription was not loaded
     (for example `device.json` was not next to `app.bin` at boot), opening
     Web Novels manually later restores the pending position with a notice.

  Keep `device.json` beside `app.bin` in `/plugins/webnovel-updater/` on the card (the browser plugin stays in `/.crosspoint/plugins/webnovel/`);
  the app also writes one at startup if missing, but the firmware reads
  subscriptions at boot (and when the plugin list refreshes).

## Supported sources

Books whose `url`/`source` are Royal Road (`rr`), Scribble Hub (`sh`), AO3
(`ao`) or Pawchive (`pw`) are checked/updated:

- **Royal Road**: reads the chapter list from the fiction page's
  `window.chapters` script or chapter table, then fetches each new chapter
  page and strips hidden (display:none) lines.
- **Scribble Hub**: reads the series page and `?toc=N` pages, stopping at the
  first known chapter when the book covers its range.
- **AO3**: reads the work page (status/one-shot detection) and `/navigate`
  chapter list, or keeps a one-shot work as `ao-w<work>`; new chapters are
  fetched individually.
- **Pawchive**: reads the creator/search HTML listing (50 post cards with
  id/title/date, ~64 KB) to discover chapters, groups/serials by the post
  title rules from the plugin, stops at the first known post on update, and
  fetches the per-post API detail only for new chapters that need content
  (check does not fetch detail). Handles picture-only posts.

## Build, test and install

From this folder (Rust 1.100.1 via `rust-toolchain.toml`):

```sh
dsn check
dsn build
dsn test
cargo fmt --check
cargo clippy --release --locked -- -D warnings
cargo clippy --release --locked --features inspect -- -D warnings
(cd tests/unit && cargo clippy --all-targets --locked -- -D warnings && cargo test --locked)
```

Install by copying the card folder (`app.bin`, `manifest.json`, `webnovel.png`,
`device.json`) into `/plugins/webnovel-updater/` on the card. Do not overwrite
`/.crosspoint/plugins/webnovel/` — that folder is the browser Web Novels
plugin. The card folder built by the release workflow includes
`device.json`; with a plain `dsn build`, copy `device.json` beside `app.bin`
before first boot for the event-based position restore.

`dsn report --update-budget` / `dsn check --budget` need a PSRAM-capable
desktop runner: the stock 0.3.0 binary embeds a 1 MiB host memory block and
cannot load this PSRAM image (asks ~3.47 MiB). CI's dessen-test action builds
dsn against current dessen master (4 MiB PSRAM host); a local scratch dsn
built the same way passes `dsn check` with 0 problems.

## Limits

- Only checks/updates books already in `/.webnovels/library.json`; no search,
  download, custom-title/cover editor, range editor or delete.
- EPUB is rebuilt in memory (cap 2,350,000 bytes) and written in one
  `dsn_fs_write`; a book larger than the free heap / cap stops with a clear
  error before replacing the old EPUB. Old entries are raw-copied (keep their
  compression); new chapters are stored uncompressed, so updates add roughly
  their raw chapter size.
- No image re-encoding on device: JPEG/PNG/GIF chapter images up to 2 MB are
  embedded raw; other formats or failed images are skipped and the chapter is
  kept. Page/chapter caps: 2.5 MB HTML page, 512 KiB Pawchive listing page
  and 1.5 MB saved chapter. Pawchive discovery uses the ~64 KB creator HTML
  listing instead of the 4.19 MB full-content API feed; each new chapter an
  update needs fetches its ~16-80 KB per-post API detail separately, so check
  makes no detail requests and typical single-chapter updates make one.
  Progress is a full-screen modal: grey scrim, centered white rounded card
  with operation, current book title/index, stage, percent and progress bar
  (jobs run as tick-driven steps, one blocking phase per frame).
  Library.json is not rewritten when a check/update leaves every record
  unchanged. Startup paints a `Loading library…` screen immediately, then
  loads `library.json` and card covers; decoded covers are cached in the app
  folder (`cover_<hash>.bin`, keyed by book path/size/height) so later opens
  skip the firmware's JPEG cover decode. Covers load in placeholders if not
  cached yet.
- No job checkpoint/resume and no atomic rename: interrupting an update
  leaves the old library record unchanged, but the EPUB write itself is an
  in-place replace. Temp files (`_tmp_*`) are cleaned before each job.
- Pawchive updates stop at the first known post and do not run the browser
  plugin's typo/gap-fill probes (`?q=Chapter N`) or its 150 ms/1 s request
  pacing; Scribble Hub's 7.5 s pacing is not applied either. A range update
  that adds many chapters makes one detail request per new chapter.
- "Check" counts chapters missing from the range based on the library/EPUB
  ids; `Update` only rebuilds when something is missing (no-op when current).
- Unit tests: 39 host tests over library/EPUB/ZIP/site parsers/progress;
  screen tests: 13 walks (39 runs at the tested sizes, with 480x800 and
  800x480 goldens) covering cards with covers, focused-card cover rendering,
  shared chrome, book detail, check/update for Pawchive, Royal Road and AO3,
  and pending restore.
