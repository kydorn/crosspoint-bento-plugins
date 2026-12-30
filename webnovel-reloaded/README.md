# Web Novel Reloaded

Web Novel Reloaded for CrossPoint is one plugin folder with two surfaces:
the **browser surface** (`plugin.js`) searches Royal Road, Scribble Hub, AO3
and Pawchive, downloads books as EPUBs, edits titles/covers/series and adds
new chapters; the **native surface** (`app.bin`) checks and updates existing
EPUBs on the reader with a RoundedRaff library of book cards, covers,
clock/battery status and driven jobs. Both share `/.webnovels/` metadata
(kept as-is). Built for the Xteink X4 Pro (PSRAM) on stock CrossPoint develop
firmware — no patched firmware, ABI additions or companion service needed.

![Web Novel Reloaded library](screenshots/webnovel-reloaded-library.png)
![Web Novel Reloaded book](screenshots/webnovel-reloaded-book.png)

## Install

**From Plugin Hub:** install *Web Novel Reloaded* from Plugin Hub's **Community Plugins** list (on the reader under **Plugins**, or in Plugin Hub on the reader's web page). Updates show up there too.

**By hand:**

1. Copy the card folder (`app.bin`, `manifest.json`, `webnovel-reloaded.png`, `device.json`, `plugin.js`, `README.md`) into `/plugins/webnovel-reloaded/` on the reader's SD card.
2. On the reader, enable **Settings → Connectivity → Plugins** (beta firmware with SD plugins).
3. Start **File Transfer** on the reader (joined to your Wi‑Fi, not hotspot mode, since it needs the internet).
4. Open the reader's web page on your phone (`http://crosspoint.local` or the IP on screen) → **Settings**. The *Web Novel Reloaded* card is there.

## Browser surface (web page)

Pick **Royal Road**, **Scribble Hub**, **AO3** or **Pawchive** next to the search box (pasted links of any of them work whatever is picked). New books are saved in the **Download folder** (default `/Books`). The plugin's metadata stays in `/.webnovels/` (kept for compatibility). Browse lists are Royal Road only. Scribble Hub asks for slow, spaced-out requests, so its downloads wait about 7 seconds between pages; updates only read the newest part of its chapter list. AO3 works download in a single request (the whole work on one page); updates fetch only the new chapters. AO3 works have no covers, so the plugin draws one (title, author, fandom and a pattern unique to each book); the same happens for any book without a cover. Works limited to logged-in AO3 users can't be downloaded.

**Pawchive** is a public archive of Patreon, Pixiv Fanbox and Discord posts, so a book there is one series of posts by one creator: the posts are its chapters. The series name is read from the post titles (*My Novel — Chapter 12* is the series *My Novel*), so a creator who titles their posts *Chapter 12 : The End* without naming the series gets one book with all of their posts in it. Pawchive has two search fields: **Author** and **Filter**. Leave Author empty to search posts by Filter; put a creator name, creator id, or creator link in Author to list that creator's series, optionally narrowed by Filter. Pawchive posts come with the text already written, so a download needs no extra page fetches — only the pictures in them, if you keep images on.

- **Search** a title, or paste a `royalroad.com/fiction/…` link. Each result shows its cover, status (Ongoing, Completed, Hiatus…), chapter count and a short blurb. Covers load straight from Royal Road on your phone.
- **Browse** Trending, Best Rated, Rising Stars, Popular This Week, Latest Updates, Popular Ongoing or Popular Completed, optionally by genre. The status filter (Ongoing / Completed) applies to search and browse results; **Show more** loads further pages.
- **Download** saves `<Download folder>/<Title>.epub` (default `/Books/<Title>.epub`).
- **Check all** verifies every book without downloading chapters and shows "N new" on its card. For Pawchive it reads the creator's whole series (one request per 50 posts) and looks up missing chapter numbers, so it can find a post whose title has a typo below the newest chapter; on other sites it reads the novel page/light chapter list. That is why Check all is slower than Update.
- **Update** (or **Update all** under *My novels*) checks which chapters the EPUB already has and downloads only the new ones, then rebuilds the same EPUB. An up-to-date Update uses the chapter list saved in `library.json` and does not open the EPUB at all. A completed range stops at the newest post the book already has, so an update reads one page (50 posts) instead of the whole series; new posts above the range end are ignored. If you lowered the range, the range end is above the newest stored chapter, or there is a hole below the range end, it reads the series far enough to fill the range. Novels found up to date by a check in the last 10 minutes are skipped.
- **Update link**: bookmark the link it shows (or add it to your home screen). Opening it while File Transfer is on starts Update all by itself; there's a Check all link too.
- Updates keep your reading position and highlights: the plugin finds the reader's real cache folder (the size/stamp name used by this firmware, or the older plain `epub_<hash>` name), reads `progress.bin` and the highlights from it before replacing the book, and writes the mapped position into the folder the new file will use, matched to the same chapters (bookmarks are kept by the reader itself).
- **Re-download all** fetches every chapter again (use it if the author edited old chapters). Your display title and cover are kept.
- **Display title, cover and series** (under each book in *My novels*): type a title and tap **Save title**; pick a cover image or paste an image URL (decoded in the browser, re-encoded as a real JPEG up to 1200×1800, stored at `OEBPS/cover.jpg` with a 128×192 colour card thumbnail in `/.webnovels/covers/<id>.jpg`). **Series** / **Series number** write `calibre:series` / `calibre:series_index` into the EPUB and `customSeries` / `customSeriesNumber` into `library.json`; **Clear series** removes them. Saving rebuilds the EPUB, keeping the book's id, URL, file name, chapters and reading position. **Use site title** / **Use site cover** restore the site's (or drawn) cover. These fields stay in `library.json` by the book's id.
- **Download folder** (under the search box): stored in `/.webnovels/config.json`, default `/Books`. Every **new** book from every source goes there, flat. Existing books keep the folder they are already in and are not moved, even if the setting changes. The path must start with `/` and use plain characters; a bad path is refused. If two books have the same title, the second gets its id in the file name, so neither overwrites the other.
- **Chapter range** (under the search box): fill *from* and/or *to* before tapping Download or Update. The numbers are the chapter numbers the site shows (*from* 921 is *Chapter 921*), not a count of chapters, so a book whose earlier chapters aren't online any more still starts where you asked. The range is remembered for that novel. Leave *to* empty to start at a chapter and keep getting new ones on later updates; type *from* 1 with *to* empty to go back to the whole novel. Lowering a range makes the next update read the newly included older chapters.
- **Include chapter images**: on by default. Images are shrunk to grayscale JPEGs (max 480×800) for the X4. Turn it off for smaller files.
- Genres appear on the title page, in the EPUB's metadata, and on the result cards.

Keep the web page open and the reader awake while it works. Large novels take a while: the reader downloads each chapter itself, about one every 2–4 seconds. Every 50 new chapters a partial EPUB is saved, so if the page closes, the next **Update** carries on from there.

### How it works

- The reader downloads pages to `/.webnovels/tmp/` (no browser CORS issues); the phone strips ads/scripts, shrinks covers and images, builds the EPUB (cover, title page, contents) and uploads it over the File Manager WebSocket.
- The EPUB stores its chapter list in `META-INF/royalroad.json`; `/.webnovels/library.json` remembers books, `/.webnovels/config.json` the download folder. `/.webnovels/` is hidden from `/api/files` and the File Manager.
- Pawchive uses its public API (`pawchive.pw/api/v1`), paced 150 ms per API call and 1 s per image; gzip answers are decompressed in the browser when supported. **Pawchive Author** accepts a creator link, numeric id (Patreon/Fanbox profile lookup) or a name from the local `/.webnovels/authors.json` index (built once from the ~16 MB `/creators` list; **Refresh authors** rebuilds it).
### Browser limits

- A Royal Road bot check stops downloads with a clear message. Author's notes are left out; failed images are skipped while the chapter is kept.
- Pawchive series come from post titles (*My Novel 3* → *My Novel*; compact *B6C72* → series *B6C*, chapter 72); typo'd spellings join the matching series. The local author index is about 5–6 MB; deleting `/.webnovels/authors.json` rebuilds it on the next name search.
- For personal reading only; please respect the authors (Royal Road shows them ads and Patreon links you won't see here).
## Native surface (on-device app)

### What it keeps

- **Display title and site data**: the library's custom title (`title` /
  `customTitle`) is used for the rebuilt title page, OPF metadata, nav and
  `META-INF/royalroad.json`; the website title/genres/author stay in the
  library record. `siteTitle`, `genres`, `range`, `customTitle`,
  `customCover`, `thumb`, `coverUrl`, `checked` and the other plugin fields
  are preserved when writing `/.webnovels/library.json` (metadata folder kept as-is) back.
- **Cover**: the old EPUB's `OEBPS/cover.jpg`/`.png` is copied byte-for-byte
  into the rebuilt EPUB, so a custom cover (and a site/drawn cover) survives
  an update. `customCover` stays set in both `library.json` and the EPUB's
  `META-INF/royalroad.json`. If an old book somehow has no cover, the site's
  cover URL is fetched as raw JPEG/PNG when possible.
- **Series**: the browser plugin's series overrides (`customSeries` /
  `customSeriesNumber` in `library.json`) are preserved and written into the
  rebuilt EPUB's OPF as `calibre:series` / `calibre:series_index` (and as
  `series`/`seriesNumber` in `META-INF/royalroad.json`). Without a library
  override, the old EPUB's series metadata is kept.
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
     Web Novel Reloaded manually later restores the pending position with a notice.

  Keep `device.json` beside `app.bin` in `/plugins/webnovel-reloaded/` on the card (the browser surface is `plugin.js` in the same folder);
  the app also writes one at startup if missing, but the firmware reads
  subscriptions at boot (and when the plugin list refreshes).

### Supported sources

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

### Native limits

- EPUBs are rebuilt in memory (cap 2,350,000 bytes) and written in one `dsn_fs_write`; a book larger than free heap/cap stops with a clear error before replacing the old EPUB. Old entries keep their compression; new chapters are stored uncompressed.
- No image re-encoding: JPEG/PNG/GIF chapter images up to 2 MB embed raw; other or failed images are skipped and the chapter is kept. Page/chapter caps: 2.5 MB HTML page, 512 KiB Pawchive listing, 1.5 MB saved chapter. Progress uses a tick-driven full-screen modal; unchanged checks/updates skip rewriting `library.json`. Startup paints a Library skeleton (real header, button outlines and boxed card/cover placeholders) while loading library and covers; decoded covers cache in the app folder (`cover_<hash>.bin`, keyed by book path/size/height).
- No job checkpoint/resume and no atomic rename: interrupting an update leaves the old library record unchanged, but the EPUB write is an in-place replace. Temp files (`_tmp_*`) are cleaned before each job.
- Native Pawchive updates stop at the first known post and skip the browser's typo/gap-fill probes and 150 ms/1 s pacing; Scribble Hub pacing is not applied. `Check` counts missing chapters from library/EPUB ids; `Update` only rebuilds when something is missing.
- Tests: 39 host unit tests; 13 screen walks (39 runs at 480×800 and 800×480) covering cards, covers, chrome, book detail, check/update for Pawchive/Royal Road/AO3 and pending restore.

## Build, test and install

From this folder (Rust 1.100.1 via `rust-toolchain.toml`):

```sh
dsn check
dsn build
./stage-card.sh        # add device.json, plugin.js, README.md and merged manifest to build/plugin/webnovel-reloaded/
dsn test
cargo fmt --check
cargo clippy --release --locked -- -D warnings
cargo clippy --release --locked --features inspect -- -D warnings
(cd tests/unit && cargo clippy --all-targets --locked -- -D warnings && cargo test --locked)
node test_plugin.js
```

`stage-card.sh` produces the complete card folder; copy
`build/plugin/webnovel-reloaded/` to `/plugins/webnovel-reloaded/` on the
reader. The release workflow runs `stage-card.sh` and zips the same folder.
Metadata stays in `/.webnovels/`.

`dsn report --update-budget` / `dsn check --budget` need a PSRAM-capable
desktop runner: the stock 0.3.0 binary embeds a 1 MiB host memory block and
cannot load this PSRAM image (asks ~3.47 MiB). CI's dessen-test action builds
dsn against current dessen master (4 MiB PSRAM host); a local scratch dsn
built the same way passes `dsn check` with 0 problems.

## Credits

The Royal Road, Scribble Hub and AO3 parsing follows
[WebToEpub](https://github.com/dteviot/WebToEpub)'s site parsers. Pawchive
support uses Pawchive's own public API.

## License

MIT. See the repository's LICENSE.
