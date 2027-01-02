# Bento Apps

Update-only Bento plugin manager for the Xteink X4 Pro (480×800 e-ink, PSRAM),
written in Rust on [XPUI](https://github.com/XPUI-Framework/xpui-framework) and
built with `dsn`. Card folder `/plugins/bento-apps/`, manifest id
`org.example.bento-apps`, title **Bento Apps**, version **0.1.2**.

Bento Apps checks GitHub Releases for the Bento plugin collection and presents
a **tabbed root** — **Installed | Updates | Available** (default Installed) —
with shared segmented pill tabs. Installed lists all installed plugins with
concise version subtitles (`0.6.0` up to date; full `0.5.10 -> 0.6.0`
transition drawn with a crisp vector arrow glyph plus a short outlined
non-interactive **New** pill for pending updates);
Updates lists pending updates with **Update all (N)**, or an outlined **You
are up to date** card + full-width primary **Refresh** button when none remain;
Available lists published-but-not-installed plugins (`Latest 0.2.0`) with no
Install action. It updates installed plugins in place (single from **Plugin
details** or **Update all**), self-updates Bento Apps from its own folder, and
preserves origin tab/page/focus when returning from details. **Brand-new
installs are not implemented** (deferred to
[kydorn/crosspoint-bento-plugins#9](https://github.com/kydorn/crosspoint-bento-plugins/issues/9)
after CrossPoint PR
[#4976](https://github.com/crosspoint-reader/crosspoint-reader/pull/4976)).
Version **0.1.2** removes cached-launch auto-checks (any valid cache opens
the Installed list with zero network; only cold no-cache launch auto-checks)
and repaints each manual Refresh stage (`Connecting to Wi-Fi` then `Checking
GitHub`) before blocking; it is newer than released 0.1.1 so self-update can
pick it up. The **0.1.1** build (`app.bin` **207,928 B**,
sha256 `e1144b79639b5a60c458d07333ea2577b0a9951569ed55f40a6e06b7a519b60f`)
passed independent QA recheck round 8 on eink-qemu X4 Pro with a **READY**
verdict (0 blockers, 0 majors, 0 new defects; carried M1–M2). It fixes QA
round-7 device copy findings D5/D6 with the short **New** pill, full vector-
arrow version transitions, complete/wrapped empty-card copy and the repo-wide
no-ellipsis policy, and keeps the 0.1.0 gains: Boot-skeleton-first startup
with real tabs, native **Blocks** icon, plain touch-only Back/Refresh,
outlined paper informational cards, details Open/Update and the Checking
modal. Device screenshots and the use-case demo below are refreshed from the
final-build QA round 8 capture set. See [`docs/QA-REPORT.md`](docs/QA-REPORT.md).

## Demo

https://github.com/user-attachments/assets/6e72c3a8-0114-4af2-a3c4-437805e9c1ae

[Download the Bento Apps 0.1.1 use-case demo](screenshots/bento-apps-usecases.mp4)
(95.1 s MP4, 1080p, silent) — a real `eink-qemu` X4 Pro walkthrough of the
final 0.1.1 build (`app.bin` 207,928 B): tabbed Boot skeleton with real
Installed | Updates | Available tabs, Installed default with full vector-arrow
version transitions + short New pills and pagination (`5/8`→`8/8`), Updates
with Update all and outlined `You are up to date` + solid primary Refresh
(Checking modal, live refresh populating one update), Available rows + full
empty-card copy, Details `Version X` / vector-arrow update / Open + Blocks
icon, Open launching Bento Library and returning via the tabbed Boot skeleton,
details Refresh resync, Update all(3) staying on Updates with outlined empty
card + notice and Installed plain after, and cached offline per tab + full
error card. Capture scripts, timings and verification notes are in
`build/qa/usecases-notes.md` (build artifact).

## Features

- **Live release check:** one uncompressed GitHub Releases API request per
  check (no token, no ETag/headers), public `kydorn/crosspoint-bento-plugins`
  releases, stable releases only, exact release asset preferred, latest per
  app retained (≤24 apps, one 100-release page), plus raw `app.json` metadata
  and 64×64 source icons fetched separately and cached as 56×56 1-bit BMPs.
- **Tabbed Installed / Updates / Available root:** shared `dessen_ui::tabs`
  segmented pills below the header (56 px touch row, 40 px outlined pill, 4 px
  inset; active solid black/white text), default Installed. Tab switching by
  touch, Left/Right keys or horizontal swipes (clamped); Up/Down navigate
  content; PageUp/PageDown and vertical swipes page within the current tab;
  switching tabs resets page/focus to the first actionable row/button; details
  Back preserves origin tab/page/focus; tabs are hidden on full errors/details
  and blocked while Checking/Updating. **Installed** shows every installed
  plugin with plain `0.6.0` subtitles up-to-date and the full `0.5.10 ->
  0.6.0` transition drawn with a vector arrow glyph + short outlined **New**
  pill for updates (no captions/summary/Update all); **Updates** shows summary
  + Update all (N) + rows with full vector-arrow transitions (no pill), or
  outlined **You are up to date** / **Nothing to update** card + focused
  solid-black primary **Refresh** button when empty; **Available** shows
  published-not-installed plugins with `Latest 0.2.0` subtitles and outlined
  **No new Bento plugins** / full **All published Bento plugins are
  installed** empty card (wraps complete lines if needed); no Install
  buttons. Per-tab footer readout `shown/total plugins` (hidden on empty
  tabs/errors/details); no root section captions.
- **Plugin details:** plain shared Back arrow (no black Back square/focus
  stop), plain touch-only trailing Refresh glyph (shared black glyph on paper,
  56×56 tap target, never a focus stop, inspect `focused="no"`), real icon,
  concise version line (logical ASCII `Version 0.3.0` up to date; `Installed
  0.5.10 -> Latest 0.6.0` update drawn on screen with the vector arrow glyph;
  `Latest 0.2.0` not installed), status with clear gap
  below version and vertically centered tick (Update available / Up to date /
  Not installed), wrapped/scrollable manifest description, and state actions:
  installed non-self gets **Open** (`dsn_open_app <dir>/app.bin`; primary alone
  when up-to-date, outlined above solid Update when update-available; failure
  notice `Couldn't open Bento X.`), self has no Open, not-installed keeps the
  static Plugin Hub hint card, and the redundant bottom Up-to-date card is
  removed. Keyboard focus stops are Open/Update only when present with
  directional clamp; initial focus is Update when update-available, else Open
  when installed non-self, else no focus stop (not-installed or self
  up-to-date, only header icons). Tapping Refresh runs a manual check with the shared
  indeterminate `Checking` modal and keeps details open (cached failure shows
  the offline/error banner above ABOUT). Release notes are not shown.
- **Single update and Update all:** updates installed plugins in place from
  Plugin details or one Update all tap; shared `ProgressModal` stages
  `Connecting to Wi-Fi` → `Downloading` 42 → `Checking package` 70 →
  `Writing files` 92 (scaled across the queue as Plugin i of N); Bento Apps
  queues itself last; Back during a stalled fetch cancels safely. Manual root
  and details Refresh/Retry/check actions show the shared indeterminate
  `Checking` modal (`Checking` / `Bento Apps` / `Connecting to Wi-Fi` only if
  connecting, then `Checking GitHub`), closing on completion/failure and
  updating the list/details (Back ignored while blocking).
- **Update safety and recovery:** allowlisted ZIP32 verification (stored and
  deflated, CRC, DSN1 validation, traversal/nested/encrypted/duplicate/caps
  rejection), backups + `BKUP` record, `.installing` marker, manifest-last
  writes with existing `config.json` preserved, exact `b"1"` `.done` commit
  marker, checked cleanup ordering, rollback for uncommitted failures and
  launch recovery before scanning; committed updates are never rolled back.
  Self-update targets `dsn_fs_app_dir` and hard-protects its own
  cache/backup/temp files.
- **Cache, skeleton and per-tab pagination:** BNAS v1 A/B cache
  (`apps-cache.a`/`.b`, 32 KiB, FNV-1a-64) with checked-age labels (no
  age-based auto-check). Every
  launch paints the aligned static skeleton as its first frame (real
  header/Back/Refresh + real Installed/Updates/Available tabs with Installed
  active + five Installed-layout row-card placeholders + footer placeholder;
  keys/swipes/taps ignored and Back disabled while `Boot`); Boot work runs
  after that frame (BNAS load, recovery-before-scan, installed scan, rows,
  cached/local icons, inspect icons, cold auto-check). Warm cache replaces the
  skeleton with the Installed list promptly without network; any valid cache
  (fresh or stale) opens Installed with zero network and checks only on
  explicit Refresh (shared Checking modal Connecting to Wi-Fi → Checking
  GitHub; discovered updates add full vector-arrow transitions + **New**
  pills and fill Updates without switching tabs); failures keep the list with
  the exact offline/rate-limit/unexpected/cancelled banner below tabs; cold
  no-cache launch auto-checks on the skeleton and lands on Installed. Device-safe copy
  (`Use Home > Plugins > Plugin Hub.`); logical version strings keep ASCII
  `->` for inspect/accessibility while the screen draws a vector arrow glyph
  (never ASCII `->` or unsupported Unicode arrow text). Each tab paginates complete 96 px rows only above the fixed
  footer band (`ROW_GAP=6`, `TAB_CONTENT_GAP=12`, `TOP_BLOCK_ROW_GAP=16`; no
  partial rows/captions) with a fixed bottom-right per-tab readout
  `shown/total plugins` (`5/5`, `3/3`, `1/1`, `5/8`, `8/8`, `4/8`, always
  plural; hidden on empty tabs/errors/details). PageUp/PageDown and swipe
  up/down switch pages (focus first row new page, clamp at ends); Up/Down
  focus crosses rows and flips page to keep focus visible; Left/Right and
  horizontal swipes switch tabs. Skeleton uses a right-aligned 80×8 placeholder
  bar for the readout.
- **No-ellipsis policy and audit (0.1.1):** ellipsis/truncation is ONLY for
  dynamic/user-provided content that can genuinely be arbitrarily long
  (book/series/author titles, long user-supplied names/descriptions,
  third-party plugin manifest titles/descriptions). Static product/UI copy
  (tabs, buttons, pills, captions, readout, hints, empty/error cards, notices,
  version/status lines, modal labels/stages, accessibility strings) must fit
  or wrap in full at 480×800 device metrics; our own Bento plugin names must
  never ellipsize. Audit fixes: short **New** pill leaves the full transition
  and all own titles un-truncated (D5); Available empty body wraps/centers
  complete lines at width 408 (D6 full sentence); Installed empty card widened;
  Updates-empty text uses width 372 with 2-line fallback; summary reserves full
  measured checked width; error bodies wrap; combined notices bound only the
  dynamic plugin-title segment via `model::notice_label`; progress/button/tab/
  readout copy fits (see `docs/design/DESIGN-PATTERNS.md` §1/§7/§12).
- **Vector arrow transitions:** `draw_version_line`/`draw_version_arrow`
  render logical `A -> B` row and Details strings as two text segments plus a
  2 px shaft + arrowhead in text ink centered on the small font; logical
  `subtitle`/Details inspect text stays `A -> B` with `arrow="vector"` or
  `"none"`. Verified in goldens (split segment text ops, no `->` drawn) and
  on eink-qemu X4 Pro device captures.
- **Deferred brand-new installs:** Available rows open details with a static
  Plugin Hub hint only; install flow is tracked in issue #9 after CrossPoint
  PR #4976 adds folder creation to `dsn_fetch_to_sd`.

## Screenshots

**70** real 480×800 **eink-qemu X4 Pro** captures from the final **0.1.1**
release build (`app.bin` **207,928 B**, sha256 `e1144b79…19b60f`; QA recheck
round 8 **READY**), fabricated fixture cards or the live public GitHub
repository only; all are 2-color, no pre-fix UI. Full set in
[`screenshots/`](screenshots/); golden test renders stay in
[`tests/golden/bento-apps/`](tests/golden/bento-apps/). Raw QA round 8 run
directories, startup measurement and curated captures (104 PNGs) are listed
in [`docs/QA-REPORT.md`](docs/QA-REPORT.md).

| | |
|---|---|
| ![Cold Boot skeleton with tabs](screenshots/device-boot-cold-skeleton.png) Cold launch first frame — skeleton with real Installed/Updates/Available tabs, row placeholders and footer bar | ![Warm Boot skeleton](screenshots/device-boot-warm-skeleton.png) Warm fresh cache still paints skeleton first (+746 ms median frame) |
| ![Warm cached list](screenshots/device-boot-warm-loaded-list.png) Warm fresh cache — Installed list after Boot (+1931 ms median), zero network lines, full arrow transitions + New pills | ![Stale cached list](screenshots/device-boot-stale-cached-list.png) Stale cache — cached Installed list after Boot before auto-check Wi-Fi/TLS |
| ![Stale Boot skeleton](screenshots/device-boot-stale-skeleton.png) Stale cache — skeleton with tabs first frame before cached list and auto-check | ![Return Boot skeleton](screenshots/device-return-boot-skeleton.png) Target plugin Back — Bento Apps relaunches skeleton with tabs first |
| ![Stale checked list](screenshots/device-boot-stale-checked-list.png) Stale auto-check finishes — Checked just now, Home `0.2.0 → 0.4.1` + New pill |  |
| ![Installed updateable rows](screenshots/device-installed-updateable.png) Installed default — full `0.2.0 → 0.3.0` vector arrows + short outlined **New** pills, own titles full | ![Installed row2 focus](screenshots/device-installed-row2-focus.png) Installed focus — Library selected black; white arrow + New pill readable on focused row |
| ![Installed all up to date](screenshots/device-installed-all-up-to-date.png) Installed all good — plain `0.3.0` / `0.6.0` / `0.2.0` versions, no root all-good card | ![Installed many page 1](screenshots/device-installed-many-page1.png) Installed many — 5/8 plugins, full version transitions + New pills, 5/8 readout |
| ![Installed many page 2](screenshots/device-installed-many-page2.png) Installed many page 2 — Stats/Weather/Webnovels full titles and versions + New pills, 8/8 | ![Installed mixed](screenshots/device-installed-many-mixed.png) Installed mixed fixture — updateable rows first + up-to-date plain versions, 5/5 |
| ![Installed self plain](screenshots/device-installed-self-plain.png) Installed self up to date — Blocks icon, plain `0.2.0`, 1/1 plugins | ![Installed self update](screenshots/device-installed-self-update.png) Installed self update — `0.1.1 → 0.2.0` vector arrow + New pill, 1/1 |
| ![Installed stale after check](screenshots/device-installed-stale-after-check.png) Stale auto-check on Installed — rows gain full arrows + New pills without switching tab | ![Installed cached offline](screenshots/device-installed-cached-offline.png) Cached offline Installed — banner below tabs, full arrows + New pills, 5/5 |
| ![Installed after Update all](screenshots/device-installed-update-all-after.png) After Update all — Installed plain versions + notice `Updated 3 plugins.`, 5/5 | ![Installed empty](screenshots/device-installed-empty.png) Zero installed — No Bento plugins installed + full Plugin Hub hint, footer hidden |
| ![Updates tab](screenshots/device-updates-tab.png) Updates with updates — summary, solid Update all (3), full arrow rows, 3/3 readout | ![Updates focus Update all](screenshots/device-updates-focus-updateall.png) Updates keyboard focus — Update all focused (prominent) |
| ![Updates row focus](screenshots/device-updates-row-focus.png) Updates row focus — Bento Home selected, full arrow transition | ![Updates many page 1](screenshots/device-updates-many-page1.png) Updates many page 1 — 8 updates available, Update all (8), 4/8 plugins |
| ![Updates many page 2](screenshots/device-updates-many-page2.png) Updates many page 2 — Stats/Webnovels etc full arrows, 8/8 plugins | ![Updates empty](screenshots/device-updates-empty.png) Updates empty — outlined You are up to date + solid primary Refresh focused |
| ![Updates refresh focus](screenshots/device-updates-empty-refresh-focus.png) Updates empty Refresh focus clamp — sole content focus stop | ![Updates zero installed](screenshots/device-updates-zero.png) Zero-installed Updates — outlined Nothing to update / No installed Bento plugins + Refresh |
| ![Cold Updates zero](screenshots/device-updates-empty-zero-cold.png) Cold live check lands on Installed; Updates tab shows Nothing to update + Refresh | ![Updates refresh modal](screenshots/device-updates-refresh-modal.png) Updates empty Refresh tap — shared Checking modal Connecting to Wi-Fi |
| ![Updates refresh after](screenshots/device-updates-refresh-after.png) Live Refresh completes on Updates — finds Home `0.3.0 → 0.4.1`, Checked just now, stays Updates | ![Updates origin refresh](screenshots/device-updates-origin-after-refresh.png) Details Refresh from Updates origin returns Updates 3/3 with Library selected |
| ![Updates back origin](screenshots/device-updates-back-origin.png) Details Back returns to Updates origin tab/focus, 3/3 readout | ![Updates stale after](screenshots/device-updates-stale-after.png) Stale auto-check populates Updates tab without auto-switch, Checked just now |
| ![Updates cached offline](screenshots/device-updates-cached-offline.png) Cached offline Updates — banner below tabs + summary/Update all/arrow rows, 3/3 | ![Updates single result](screenshots/device-updates-single-result.png) Single update stays on Updates — notice Updated Bento Library, remaining 2 updates, 2/2 |
| ![Updates update-all result](screenshots/device-updates-update-all-result.png) Update all completion stays on Updates — notice Updated 3 plugins, outlined You are up to date, solid Refresh | ![Available rows](screenshots/device-available-rows.png) Available — Bento Webnovels `Latest 0.2.0`, no install action, 1/1 plugins |
| ![Available empty](screenshots/device-available-empty.png) Available empty — outlined No new Bento plugins + full All published Bento plugins are installed | ![Available offline empty](screenshots/device-available-offline-empty.png) Cached offline Available — banner below tabs + full empty-card copy |
| ![Available many page 1](screenshots/device-available-many-page1.png) Available many page 1 — 5 full cards, Latest versions, 5/8 plugins | ![Available many page 2](screenshots/device-available-many-page2.png) Available many page 2 — 3 full cards, 8/8 plugins, Stats focused |
| ![Available focus boundary](screenshots/device-available-focus-boundary.png) Available focus boundary — Down×5 crosses to page 2, 8/8 | ![Available focus boundary up](screenshots/device-available-focus-boundary-up.png) Up crosses back to page 1, 5/8 plugins |
| ![Available mixed](screenshots/device-available-many-mixed.png) Mixed fixture Available — 3 published-not-installed rows, 3/3 plugins | ![Available no plugins](screenshots/device-available-no-plugins.png) Zero installed Available — 5/5 rows with Latest versions + real icons |
| ![Details up to date](screenshots/device-details-up-to-date.png) Details up to date — `Version 0.6.0`, centered tick, plain Back/Refresh, no bottom box, Open focused | ![Details update](screenshots/device-details-update.png) Details update — `Installed 0.5.10 → Latest 0.6.0` vector arrow, outlined Open + solid Update focused |
| ![Details update open focus](screenshots/device-details-update-open-focus.png) Details update — Up focuses Open, Refresh stays plain | ![Details available](screenshots/device-details-available.png) Details not installed — Latest 0.2.0, Not installed, full Plugin Hub hint, no focus stop |
| ![Details self current](screenshots/device-details-self-current.png) Details self up to date — Blocks icon, `Version 0.2.0`, no Open/Update/focus stop | ![Details self update](screenshots/device-details-self-update.png) Details self update — `Installed 0.1.1 → Latest 0.2.0` vector arrow, Update only |
| ![Open Library launched](screenshots/device-open-library-launched.png) Open — real Bento Library launched via `dsn_open_app` | ![Open Library return](screenshots/device-open-library-return.png) Target Back — Boot skeleton with tabs then settled Installed 4/4 plain |
| ![Icon native home](screenshots/device-icon-native-home.png) Native Home Plugins glyph — matches the Blocks icon family | ![Plugins list](screenshots/device-plugins-list.png) Firmware Plugins list — Bento Apps v0.1.1 with new description (list text-only) |
| ![Details refresh resync before](screenshots/device-details-refresh-resync-before.png) Details Refresh before — stale cached description | ![Details refresh modal](screenshots/device-details-refresh-modal.png) Details Refresh — shared Checking modal Connecting to Wi-Fi |
| ![Details refresh resync after](screenshots/device-details-refresh-resync-after.png) Details Refresh after — live description resynced in place, vector arrow preserved | ![Details refresh error banner](screenshots/device-details-refresh-error-banner.png) Details Refresh failure — offline banner above ABOUT, Open/Update intact |
| ![Update all before](screenshots/device-update-all-before.png) Update all (3) root — Updates tab before update, 3/3 | ![Update all connecting](screenshots/device-update-all-connecting.png) Update all — Connecting to Wi-Fi modal |
| ![Update all plugin 1](screenshots/device-update-all-progress-plugin1.png) Update all — Plugin 1 of 3 Checking package 23% | ![Update all plugin 2](screenshots/device-update-all-progress-plugin2.png) Update all — Plugin 2 of 3 Checking package 56% |
| ![Update all plugin 3](screenshots/device-update-all-progress-plugin3.png) Update all — Plugin 3 of 3 Writing files 97% | ![Offline error](screenshots/device-offline-error.png) Offline error card + Retry focused (no cache), tabs hidden, footer hidden |
| ![Quarantine](screenshots/device-quarantine.png) Quarantined `.installing` folder — notice below tabs + Installed empty card | ![Recovery uncommitted](screenshots/device-recovery-uncommitted.png) Recovery uncommitted — restored updates with full arrows + New pills, 5/5 |
| ![Recovery committed](screenshots/device-recovery-committed.png) Recovery committed — kept update, remaining full arrows + New pills | ![Recovery corrupt record](screenshots/device-recovery-corrupt-record.png) Recovery corrupt record — full retry notice below tabs, rows intact |
| ![Recovery self committed](screenshots/device-recovery-self-committed.png) Committed self recovery — cleanup, Installed `0.2.0` plain, 1/1 |  |

## Behaviour notes

- Shared native status strip + 56 px Bento header (`dessen_ui`), plain shared
  black refresh glyph on paper on root and details (touch-only, 56×56 tap
  target, no black focus background/tile/ring, inspect `focused="no"`), plain
  shared black Back arrow on details (no black square/focus stop), custom
  tabbed root/details views implementing the 14 approved 0.1.1 mockups +
  manual-check modal (56 px icons, 56×56 white radius-8 tile behind the black
  icon on focused rows, shared `ProgressModal`). Root tabs use
  `TAB_CONTENT_GAP=12`, `ROW_GAP=6`, `TOP_BLOCK_ROW_GAP=16`; no root section
  captions (old mixed-section root superseded). Installed updateable rows show
  the full logical `old -> new` transition rendered with vector arrow
  segments plus the outlined stroke-only **New** pill; Updates rows show the
  full transition without a pill; details update line renders `Installed old
  -> Latest new` with the same vector arrow; Updates empty shows the outlined
  `You are up to date` card + focused primary Refresh; Available shows
  `Latest` rows/no install or outlined empty card with full wrapped copy.
  Each tab paginates
  without partial rows with a fixed per-tab footer readout `shown/total
  plugins` (always plural, small regular, 4 px inside content right margin at
  bottom margin, `FOOTER_GAP=4` reserved band, viewport bottom 770 logical
  when rows exist), hidden on full errors/empty tabs/details; skeleton draws
  real tabs (Installed active) + 80×8 right-aligned placeholder bar. Details
  up-to-date version copy is `Version 0.3.0` (not repeated Installed/Latest).
- GitHub Releases discovery: one uncompressed API request per check (no token,
  no ETag/response headers), `per_page=100` full page parsed (cap 100), latest
  per app retained (cap 24), stable releases only, exact release asset
  preferred; raw `app.json` metadata and 64×64 source icons fetched from raw
  GitHub and cached as 56×56 1-bit BMPs (510 B on card, 392 B decoded).
  Release metadata is authoritative only with a non-empty title, valid
  non-empty icon name and matching `id`/`version` when present; failed
  metadata/icon keeps the prior display fields and cached icon (including
  available rows), missing-icon metadata retries next check, and an icon-name
  change invalidates the old cache key and queues the new raw fetch.
- BNAS v1 A/B cache (`apps-cache.a`/`apps-cache.b`, 32 KiB cap, FNV-1a-64
  checksum) stores release metadata, descriptions, asset URLs/sizes, metadata
  and icon validity flags, and `last_checked`. Any valid cache paints the
  list first with no automatic check; only explicit Refresh runs the staged
  Checking modal; failures with a cache keep the list with the exact
  offline/rate-limit/unexpected/cancelled banner; full error cards when there
  is no cache or no plugin location.
- Installed discovery across `/.crosspoint/plugins`, `/plugins`, `/.plugins`
  (priority order, `.installing` quarantine, legacy aliases for Library,
  Firmware, Reading Stats/Stats and Webnovel Reloaded/Webnovels, own-folder
  resolution/fallback). Only update-only actions exist; Available details
  shows the static hint `Use Home > Plugins > Plugin Hub.`.
- Update transaction: download to `_update.zip` (post-transfer 512 KiB cap +
  asset-size precheck), bounded ZIP32 verification (allowlist
  `manifest.json`/`app.bin`/icon/`README.md`/`device.json`/`plugin.js`/
  `config.json` preserve-only; reject traversal/nested/encrypted/duplicate/
  oversized; CRC + DSN1 validation with `mem_size % 16 == 0`), backups +
  `BKUP` record in Bento Apps' folder (384 KiB cap), `.installing` marker,
  write files with `manifest.json` last and existing `config.json` skipped,
  exact `b"1"` `.done` commit marker, checked cleanup order
  `_update.zip`→backups→record confirmed absent→`.done` last, rollback for
  uncommitted failures, and launch recovery before scanning (committed updates
  are never restored; uncommitted backups restore; invalid/partial `.done`
  treated uncommitted; `.done` IO errors keep records for retry;
  `remove_present` semantics treat absent deletes as success). Before
  backups/record the transaction prechecks that the target still has the
  expected manifest/version and no `.installing` marker; record decode/encode
  validates every file name as a safe single package component; uncommitted
  cleanup removes the record before backups so failures leave only orphan
  backups. Launch recovery classifies issues: genuine quarantine/leftover
  `.installing` uses the reinstall notice; committed cleanup-pending,
  marker-retry, corrupt-record and recovery-listing failures use quiet
  cleanup/retry wording (owned folders suppress duplicate scan notices).
  Self-update targets `dsn_fs_app_dir` and hard-protects its own
  cache/backup/temp files.
- Progress modal: stages `Downloading` 42 / `Checking package` 70 /
  `Writing files` 92, indeterminate `Connecting to Wi-Fi`; Update all scales
  into `((index*100)+milestone)/total`; Back during a stalled fetch cancels
  the queue with `Update cancelled.` and consumes the queued Back once;
  CPU/SD stages flush the painted frame before blocking. Root focus stops are
  content controls only (`Update all`, logical rows, `Retry` on error) and
  initial focus is first Update row/else first row/else Retry/else none;
  header Refresh/Back are touch-only. Root pagination/focus geometry is shared
  with rendering (`root_page_geometry`, `root_page_for_row`, `root_page_prev`)
  so no partial rows appear and page keys/swipes/focus moves keep focus
  visible; details focus stops are Open/Update only when present with initial
  focus Update else Open else none, and header Refresh is touch-only (plain
  glyph, no focus state). All controls ≥56 px; inspect descriptions include
  versions/state/`opens="Plugin details"`, Update and Open button labels, root
  readout text, plain `Refresh` (`style=icon focused=no`), and quiet
  cache/quarantine notices. Tapping Refresh (or Retry) shows the indeterminate
  shared Checking modal and keeps details open; cached failure
  shows the banner above ABOUT; Open failure shows `Couldn't open Bento X.`.
  Update-all Connect failure shows `Couldn't connect to Wi-Fi. Nothing was
  updated.` (single-plugin Connect failure keeps `Couldn't update Bento X. Old
  version kept.`).
- No release notes/changelog screen, no settings/search, no token, no
  signature verification, no install/delete features. (Root tabs are
  navigation, not settings.)

## Build, run, test

Run from `plugins/bento-apps/` (requires the full repo checkout for the
`../../crates/dessen-data` and `../../crates/dessen-ui` path dependencies):

```sh
dsn check
dsn build
dsn test
dsn test --peaks
dsn report
cargo fmt --check
cargo clippy --release -- -D warnings
cargo clippy --release --features inspect -- -D warnings
(cd tests/unit && cargo test)
python3 tools/gen_fixtures.py   # regenerate deterministic fixtures/goldens inputs
python3 tools/measure_startup.py --old <old-build-dir> --new build/plugin/bento-apps --reps 3
```

Tests: **132 screen walks / 84 goldens** (`tests/bento-apps.scenarios`,
`tests/golden/bento-apps/`, 480×800; 58 storage fixtures + 12 net roots) cover
all 14 approved 0.1.1 mock states plus keys/touch/back, tab switching
(touch, horizontal swipe, clamp, page/focus reset, blocked while checking),
Installed default with **New** pills + full vector-arrow transitions
(`arrow="vector"`, logical `subtitle`) and plain up-to-date versions, no
drawn `0.2.0 -> 0.3.0` text op, Updates pending/empty/zero + primary Refresh
modal, Available rows/empty, per-tab pagination/readouts,
stale cached load with no auto-check plus manual Refresh discovering updates
without switching tabs, details origin-tab
return, offline/rate-limit/unexpected/cancelled errors, cached banners per
tab, update all/single/self/partial/cancel/rollback, legacy folders, launch
recovery and notice classification (cleanup-pending, marker-failed,
record-delete, corrupt record, listing failure, absent marker/zip),
cold/no-cache self discovery, self-only/no-release, cache corrupt/old/
oversize, quarantine, metadata/icon retry and icon-name change/fallback,
config preservation, Update-all Connect failure, self-order in Update all,
details plain Back/plain unfocused touch-only Refresh/tick-gap/no up-to-date
card/`Version X` line/Open-Update focus clamps/no focus stop on
`details-available` and `details-self-current`/open failure/self no-Open/
Open launch, root focus stops/Update-all clamp (`keys-root-focus-clamp`,
`keys-update-all-down`), Updates-empty Refresh key focus, manual Refresh/Retry
Checking modals (label+hit-target taps, connect/GitHub hold, Back ignored,
root/details success and details cached failure), long-description scroll,
direct touch, per-tab pagination pages/focus boundaries/readout (`5/5`,
`3/3`, `2/2`, `1/1`, `5/8`, `8/8`, `4/8`, hidden on empty tabs/errors/
details) via `many`, `many-mixed` and new `many-updates`, skeleton
placeholder/tabs, and `boot-first-frame` (`.hold-boot` fixture: warm cache
still paints the skeleton first with real tabs and ignores keys/swipes/taps
while Boot is held); **22 host unit tests** in
`tests/unit` cover semver, release parsing/caps, manifests/aliases/DSN1
vectors, discovery/fallback/quarantine including new release app discovery,
BNAS cache/age labels, 56 px BMP icons, package ZIP/allowlist/
comment-overlap/deflate/CRC/DSN1/config policy, backup record-name
validation/commit/rollback/recovery classification, row/copy/notice/progress
model, and version-transition split + dynamic notice-label bounds. No live network tests are used (`net=fixtures/net/<root>` host
fixtures).

## Measured release / budgets / QA gates

Final **0.1.1** tabbed-root build (QA recheck round 8 **READY**) and
historical 0.1.0/0.1.1 QA rounds 1–7 (X4 Pro eink-qemu, real CrossPoint
`develop` firmware; see [`docs/QA-REPORT.md`](docs/QA-REPORT.md)):

- `dsn check`: **0 problems, 0 warnings**; asks **1,002,912 B** (= budget),
  code **200,144 B**, heap_peak **540,136 B** of `heap!(786_432)` (+45%),
  stack_peak **6,952 B** of `stack!(8_204)` (+18%); budgets match `Cargo.toml`
  (`asks=1002912`, `code=200144`, `heap_peak=540136`, `stack_peak=6952`,
  `slack=1024`).
- `dsn build`/`dsn report`: release `app.bin` **207,928 B** (sha256
  `e1144b79639b5a60c458d07333ea2577b0a9951569ed55f40a6e06b7a519b60f`),
  manifest **293 B** (sha256 `d39eed52fbb0869cf819b7ce559693e8e20f43c31238156a0873bd5f089f8f1a`),
  icon **208 B** (`bento-apps.png`, crisp 64×64 1-bit black-on-white PNG
  rendered from CrossPoint's native Lucide `blocks.svg`, sha256
  `f2bd2722b2cc1d0259d5c77b109428d76353f972ce73a518aa590b6e5ba6b404`);
  actual staged card files **208,429 B** (`207,928 + 293 + 208`) vs `dsn`
  printed **208,320 B** / `manifest.json 392 B` (D4: `dsn` prints using source
  `app.json` 392 B). `APP_MEM=1_310_720`, release `heap!(786_432)`, inspect
  `heap!(655_360)`, `stack!(8_192)`. Memory breakdown: code 200,144 B,
  constants 7,778 B, data 4 B, zeroed 786,772 B, stack 8,204 B; asks 1,002,912 B
  (979.4 KB of the 4,194,304 B PSRAM board allowance). PSRAM boards accepted;
  non-PSRAM X3/X4 rejected (`requires: ["psram"]`).
- `dsn test`: **132 walks, 0 failed** (1 px tolerance), 84 golden PNG +
  `.elements`; `dsn test --peaks` max heap 540,136 B, max stack 6,952 B;
  `cargo fmt --check`, release/inspect `clippy -D warnings`, and 22 unit
  tests all clean.
- **Startup timing (final 0.1.1 build; eink-qemu X4 Pro, 3 reps medians, no
  `--turbo`):** measured independently with `tools/measure_startup.py` from
  DessenApp entry to first app render (`displayBuffer`) / panel frame
  (`frames.json`) in guest ms (QA round 8, old = 0.1.0 200,596 B build, new =
  final 0.1.1 207,928 B build, output
  `/tmp/opencode/bento-apps-qa/round8/startup/`). First frame is always the
  skeleton with real Installed/Updates/Available tabs. Warm fresh cache: new
  skeleton +249 / **+746 ms** frame (705–778), loaded Installed list +1740 /
  **+1931 ms** (1890–2268), zero Wi-Fi/TLS/HTTP lines (old 0.1.0 skeleton
  +245 / +573, list +1718 / +2155). Stale auto-check: new skeleton +249 /
  **+593 ms** (343–682), cached Installed list +1740 / **+2052 ms**
  (1925–2162) then auto-check after Wi-Fi start (old skeleton +245 / +531,
  list +1717 / +2204). Cold no-cache: new skeleton +250 / **+699 ms**
  (551–772), loaded Installed-empty frame median **+9346 ms** (9179–15196
  network-dependent; classifier labels the low-ink empty-tab frame `other`,
  frames/log verified); old 0.1.0 skeleton +245 / +455, list ~+15671 ms
  (9635–15999 network range). Host `boot-first-frame` (`.hold-boot`) walk
  proves Up/Down/Confirm/Back, Left/Right tab keys, swipes, tab taps, Back and
  Refresh taps are ignored while Boot is held and skeleton Back is disabled
  until Boot completes. Exact ranges, scripts, cards and run IDs are in
  [`docs/TECH-SPEC.md`](docs/TECH-SPEC.md) §8.2 and QA-REPORT round 8.
- QA round 3 recheck on the pre-correction 198,464 B build (eink-qemu X4 Pro;
  predates the plain touch-only Refresh correction): verdict **READY**, 0
  blockers, 0 majors, 2 minor non-blocking modal-repaint observations (M1:
  first manual Refresh while Wi-Fi is not yet connected keeps the `Connecting
  to Wi-Fi` label through the GitHub request; a subsequent Refresh shows
  `Checking GitHub`. M2: Retry on the no-Wi-Fi error card can fail before the
  modal repaints; host walks cover the modal/success path).
  Live-verified: plain Back / no black square, details 8 px version-status gap
  + centered 12 px tick + no bottom status card, Open/Update/self/available
  actions, Open launching real Bento Library on device and failure notice,
  details Refresh modal/resync/error banner, root fresh-cache Refresh real
  network check, 22/22/14 spacing (28 px card→caption), true pagination
  (`5/8`→`8/8`, `4/8`→`8/8`, `4/5`→`5/5`, `1/1`, `4/6`, clamps, focus
  crossing, hidden readout, skeleton placeholder) and Update all(3) with
  config preservation/hashes/cleanup.
- QA round 4/5/6 rechecks (eink-qemu X4 Pro) on the successive final builds:
  round 4 verified plain touch-only Refresh (148 dark px glyph, no black focus
  background; round-3 focused Refresh was 2,268 px) and removed Refresh from
  root/details focus stops; round 5 verified the outlined paper All up to date
  card (2 px rounded-20 outline, black checkmark/title/subtitle, 89.9% white
  interior vs old 88.2% dark, not button/row/focusable/tappable via host
  assertions + device tap no-op); **round 6 on the final 200,596 B build**
  verified Boot-skeleton-first startup on warm/stale/cold (skeleton first
  frame ~0.4–0.55 s median, warm cache zero network, stale cached list before
  auto-check, cold skeleton before Wi-Fi/check; host `.hold-boot` input-ignore
  walk passes), the new native Blocks icon (64×64 1-bit PNG, no alpha/tRNS,
  208 B; renders on self row/details and Home Plugins glyph; firmware Plugins
  list is text-only), and unchanged outlined all-good/plain Back+Refresh/
  details Open+Update/Checking modals/Open launch+return/pagination
  (`5/8`→`8/8`, `4/8`→`8/8`, `4/5`→`5/5`, `1/1`, `4/6`)/offline/recovery and
  live Update all(3) with config preserved/cleanup. Verdict **READY**, 0
  blockers/majors/new defects; carried minor M1/M2 remain. Full evidence and
  65 best captures are listed in `docs/QA-REPORT.md` round 6. Live
  self-update remains untested until a `bento-apps` release
  exists; physical hardware-only checks and final reader install remain with
  the lead.

- QA round 7/8 rechecks on the tabbed **0.1.1** redesign (eink-qemu X4 Pro):
  round 7 found two major device copy-clipping defects — D5 (Installed
  updateable row transition clipped to `0.2.0 ->...` next to the long
  `Update available` pill) and D6 (Available empty-card body clipped to
  `All published Bento plugins are instal...`) — and held docs/video. Round 8
  on the final **207,928 B** build verified both fixed: Installed rows show
  full vector-arrow transitions + short outlined `New` pills with all own
  titles (including Bento Webnovels) untruncated focused/unfocused; Available
  empty card shows the full `All published Bento plugins are installed` with
  safe margins; repo-wide no-ellipsis policy checked across all static copy/
  errors/hints/notices; vector arrows on rows/details with logical `->` +
  `arrow="vector"` inspect strings and 0 U+2192/U+2794; tabs Installed/
  Updates/Available default Installed, touch/swipe/Left-Right switching,
  per-tab readouts/pagination/focus, Updates with Update all and empty
  `You are up to date`/`Nothing to update` + solid Refresh modal, live
  Update all/single staying on Updates with notice/empty/remaining rows and
  config kept, stale cache load + manual Refresh update highlight/populated Updates, origin
  tab/focus return, details `Version X`/vector arrow/Open/Refresh/Checking
  modal, Blocks icon, Boot skeleton tabs first frame + updated timings,
  offline per tab/error/quarantine/recovery; 132 walks / 84 goldens / 22 unit
  tests. Verdict **READY**, 0 blockers/majors/new defects; carried M1/M2
  remain. Full evidence and 104 best captures are in QA-REPORT round 8.

## Limits / notes

- Caps: 24 apps retained/100 releases parsed per page (no pagination beyond
  one page), 32 KiB BNAS, 256 B description, 320 B URL, 512 KiB archive,
  32 entries, 64 B zip file name, 384 KiB per file, 1 MiB total uncompressed,
  384 KiB backup cap, 8 recovery records. Manifest titles/descriptions are
  sanitized/clamped; control characters become spaces.
- ABI limits: `dsn_fetch_to_sd` cannot enforce a size cap mid-transfer (caps
  checked after return; stale `_update.zip` deleted on every path),
  `dsn_net_request` has no response headers/cancel/timeout beyond the firmware
  60 s socket; GitHub response `User-Agent` replacement is used for the API and
  raw/asset fetches omit extra headers.
- `dsn_fs_app_dir` falls back to conventional roots for `bento-apps`/
  `org.example.bento-apps`; downloads cannot create folders (why brand-new
  installs are deferred to issue #9).
- Staged card size reporting (D4): `dsn build`/`dsn report` print
  `card`/`manifest.json` using the source `app.json` (392 B), while the staged
  `build/plugin/bento-apps/manifest.json` omits `$schema` and is **293 B**.
  Actual staged card files total **208,429 B** (`app.bin` 207,928 +
  `manifest.json` 293 + `bento-apps.png` 208) versus `dsn`'s printed card
  **208,320 B** (207,928 + 392).
- Inspect-only test markers under `#[cfg(feature="inspect")]` (compiled out of
  release): `.loading-hold`, `.hold-boot` (hold Boot skeleton first frame and
  ignore input), `.no-wifi` (one-shot), `.no-location`,
  `.hold-write`, `.fail-write`, `.fail-delete` (path/leaf lines fail backup/
  cleanup deletes), `.fail-list` (fail recovery app-folder listing),
  `.fail-open` (force Open failure), `.hold-check-connecting` and
  `.hold-check-github` (hold manual-check modal at that stage). Release build
  strings audit confirms none are present. Install the inspect build with
  `dsn test`/`--features inspect` only.
- Shared-font metric deviations from the mockups (summary small bold, UI
  description line metrics, device footer ink vs golden text rect) are
  accepted; details Back is the plain shared arrow/title (no shift). Logical
  copy keeps ASCII `->` for inspect/accessibility/host checks, while visible
  version transitions draw the vector arrow glyph (no ASCII `->`/Unicode
  arrow text on screen because the X4 Pro font lacks U+2192); hints use
  ASCII `>` (`Use Home > Plugins > Plugin Hub.`).
- Carried minor observations (non-blocking, documented in QA-REPORT rounds
  3–8): the first manual Refresh/Retry from a Wi-Fi-not-yet-connected state
  keeps the `Connecting to Wi-Fi` modal stage label while the GitHub fetch
  runs (a subsequent Refresh shows `Checking GitHub`), and Retry on the
  no-Wi-Fi error card can fail before a new modal frame paints. Functional
  check/failure behavior, resync and host hold-walks are correct; the final
  0.1.1 build passed QA round 8 **READY** with 70 final-build device
  screenshots and a refreshed 0.1.1 demo.
- Hardware-only residuals still to check on a physical X4 Pro: real panel
  ghosting/flicker/legibility of focused/primary solid-black cards and the
  dithered modal scrim, true hardware timings, physical power/standby behavior,
  real FAT
  power-loss/write failures, live self-update after a `bento-apps` release is
  published, physical Page/Back keys where present (X4 Pro emulator exposes
  up/down/power/home), and the final reader install (lead handles upload).

## Documentation & links

- [PRD](../../docs/design/prd/bento-apps.md) — product requirements,
  acceptance criteria and deferred-install scope.
- [Mockups](../../docs/design/prd/mockups/bento-apps/index.html) and
  [gallery notes](../../docs/design/prd/mockups/bento-apps/README.md) — the 14
  approved 0.1.1 480×800 screens (tabbed Installed/Updates/Available, Updates
  empty + Refresh, skeleton, 3 modals, errors, 3 details; 14 PNGs).
- [TECH-SPEC](docs/TECH-SPEC.md) — architecture, data formats, update
  transaction, memory/layout and test plan.
- [QA-REPORT](docs/QA-REPORT.md) — independent eink-qemu QA round 1 findings
  (D1–D4) and rounds 2–8 recheck verdicts, including round 6 **READY** on the
  final 0.1.0 build, round 7 D5/D6 findings on the earlier 0.1.1 build, and
  **round 8 READY** on the final 0.1.1 207,928 B tabbed build, with device
  captures, startup timings, hashes and command evidence.
- [REVIEW](docs/REVIEW.md) — independent implementation review (PASS).
- [SPEC-REVIEW](docs/SPEC-REVIEW.md) — independent technical specification
  review.
- [Issue #9](https://github.com/kydorn/crosspoint-bento-plugins/issues/9) —
  brand-new plugin installs follow-up after CrossPoint
  [PR #4976](https://github.com/crosspoint-reader/crosspoint-reader/pull/4976).
- Use-case demo capture/verification notes: `build/qa/usecases-notes.md`
  (build artifact alongside the full-quality MP4).

## License

MIT.
