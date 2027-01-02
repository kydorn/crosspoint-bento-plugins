# Changelog

## 0.1.2

- **No automatic check on cached launch:** opening with any valid cache (fresh
  or stale) paints the cached Installed list immediately with zero network
  and no check; automatic checking runs only on a cold start with no cache.
  Removed the 10-minute freshness auto-check (`is_fresh`/`FRESH_SECONDS`);
  cached failures, metadata retry/icon refresh and stale update discovery
  now run only on explicit Refresh. Stale-loaded scenarios updated to assert
  cached launch with no auto-check plus manual Refresh discovery.
- **Manual Refresh progress stages repainted:** check startup paints the
  shared indeterminate Checking modal (`Connecting to Wi-Fi` when needed,
  then `Checking GitHub`), splitting Wi-Fi connect and GitHub fetch across
  frames so each stage reaches the panel before the blocking call instead of
  leaving the prior frame/stage frozen. Refresh tap during a long connect
  shows the modal immediately; cold no-cache still auto-checks on the
  skeleton.
- Docs (README/TECH-SPEC) updated; tests/goldens refreshed (133 walks / 85
  goldens / 22 unit tests). Measured: asks **1,002,832 B**, code **200,060 B**,
  heap 540,136 B, stack 6,952 B; release `app.bin` **207,844 B** (sha256
  `623d7ba5b2a55353245d30d8a1f1b6196ce54f84e9000966ab4d0be19273afa5`),
  staged card folder 208,345 B.

## 0.1.1

Major root redesign plus the final 0.1.0 UI/startup/icon fixes, packaged so a
reader running 0.1.0 can self-update to 0.1.1 once the release is published.

- **Tabbed root — Installed | Updates | Available:** replaced the mixed-
  section root and section captions with the shared `dessen_ui::tabs`
  segmented pill strip below the header (56 px row, 40 px outlined pill, 4 px
  inset; active solid black/white text; default **Installed**). Touch taps,
  Left/Right keys and horizontal swipes switch tabs globally (clamped);
  Up/Down navigate content; PageUp/PageDown and vertical swipes page within
  the current tab; switching tabs resets page/focus to the first actionable
  row/button (or none/sole Refresh); details Back preserves origin
  tab/page/focus; tabs are hidden on full errors/details and blocked while
  Checking/Updating.
  - **Installed:** every installed Bento plugin (self only when a release
    exists). Up-to-date rows show just the version (`0.6.0`), no root
    checkmark/status chip; updateable rows show the full logical
    `0.5.10 -> 0.6.0` transition drawn with a crisp vector arrow glyph plus a
    short non-interactive 2 px rounded-8 stroke-only outlined **New** pill
    before the chevron (white outline/text on focused black rows, black
    outline/text on paper; not a capsule/tap target). The short pill fixes QA
    D5: the full transition and all own Bento plugin names (e.g. Bento
    Webnovels) fit at 480×800 device metrics with no ellipsis. No summary,
    Update all, all-good card or captions on this tab. After refresh/
    auto-check updates appear here as full vector-arrow transitions + New
    pills while staying on Installed; Updates populates without
    auto-switching.
  - **Updates:** only installed pending updates: summary (`N updates
    available`, checked label; full measured checked width reserved), 
    solid-black primary **Update all (N)**, rows with the full `0.5.10 ->
    0.6.0` transition drawn with the vector arrow glyph (no pill), per-tab
    footer. When none pending:
    outlined paper card with checkmark, **You are up to date** and `N Bento
    plugins · checked just now` (zero installed: **Nothing to update** /
    `No installed Bento plugins`), plus a separate full-width solid-black
    primary **Refresh** button (sole content focus stop, starts the same
    manual check/`Checking` modal) beside the plain header Refresh icon; no
    footer. Completing Update all or a single update while on Updates stays
    there → empty card + notice + Refresh.
  - **Available:** published-but-not-installed plugins with `Latest 0.2.0`
    subtitles and no Install action; empty state outlined card **No new Bento
    plugins** / full **All published Bento plugins are installed** (body
    wraps/centers complete lines at width 408, fixing QA D6 device clipping
    with no ellipsis); per-tab footer or hidden when empty.
  - **Per-tab pagination/readout:** complete 96 px cards only above the footer
    band; per-tab `shown/total plugins` readout (`5/5`, `3/3`, `2/2`, `1/1`,
    `5/8`, `8/8`, `4/8`; always plural; hidden empty tabs/errors/details);
    page switch focuses first new-page row; focus crossing flips canonical
    page; `ROW_GAP=6`, `TAB_CONTENT_GAP=12`, `TOP_BLOCK_ROW_GAP=16`; old
    root caption spacing removed.
  - **Details:** up-to-date identity line simplified to `Version 0.6.0`
    (update rows keep logical `Installed 0.5.10 -> Latest 0.6.0` drawn with
    the vector arrow glyph + Update available; not-installed keeps `Latest
    0.2.0` + Not installed); plain Back/Refresh,
    Open/Update hierarchy, self no-Open, Checking modal, origin-tab/page/focus
    return and update flows preserved.
  - **Startup/skeleton:** Boot-skeleton-first startup kept, now the immediate
    first frame is the static skeleton with real header/Back/Refresh, real
    Installed/Updates/Available tabs (Installed active), five Installed-layout
    row-card placeholders (no summary/Update all/captions), footer placeholder
    and Back disabled/input ignored during Boot; any valid cache (fresh or
    stale) loads Installed with zero network and no auto-check (Refresh runs
    the shared Checking modal and updates rows), cold no-cache stays skeleton
    and auto-checks before landing on Installed.
- **Final UI/startup/icon fixes carried into 0.1.1:** Boot-skeleton-first
  startup; CrossPoint native **Blocks** icon rendered from Lucide `blocks.svg`
  as crisp 64×64 1-bit black-on-white PNG (`bento-apps.png`, 208 B, sha256
  `f2bd2722b2cc1d0259d5c77b109428d76353f972ce73a518aa590b6e5ba6b404`);
  plain touch-only header Refresh/Back; outlined paper informational cards
  (never solid black) and non-interactive outline badges; details Open/Update
  and no redundant bottom status box; shared indeterminate Checking modal;
  allowlisted transactional updates with backups/rollback/commit/recovery and
  hard-protected self-update; device-safe copy. Visual version transitions
  draw a vector arrow glyph (`draw_version_line`/`draw_version_arrow`) while
  logical/inspect/accessibility strings keep ASCII `->` (no ASCII `->` or
  Unicode arrow text on screen; X4 Pro lacks U+2192).
- **No-ellipsis policy + D5/D6 audit fixes:** added the non-negotiable rule to
  DESIGN-PATTERNS §1/§7/§12 and dessen-ui README — ellipsis only for dynamic/
  user data (book/series/author titles, third-party plugin manifest titles/
  descriptions when genuinely too long); static product/UI copy and all own
  Bento plugin names must fit/wrap in full at 480×800 device metrics. Audit
  fixes: D5 full Installed transition + **New** pill; D6 Available empty body
  wrap/full sentence; Installed empty card widened to x+16/408; Updates-empty
  card x+18 checkmark/x+56 width 372 with 2-line fallback; summary reserves
  full measured checked width; error bodies wrap complete lines; combined
  notices shorten only dynamic plugin-title segment via
  `model::notice_label`; progress/button/tab/readout static copy verified.
  Verified with inspect props (`arrow="vector"|"none"`, no drawn `->` text op),
  updated goldens, unit test coverage, and 70 real final-build 480×800
  eink-qemu X4 Pro captures under `screenshots/device-*.png` (QA round 8).
- **Version bump:** `app.json`, `Cargo.toml`, `tests/unit/Cargo.toml`,
  `Cargo.lock` package version, PRD/TECH-SPEC/README/mockups updated to
  **0.1.1** (`Cargo.lock` bento-apps/bento-apps-unit 0.1.1; fixture release
  versions remain fabricated 0.2.0 for self-update tests). PRD/README note
  0.1.0 history and QA round 6 READY on the 200,596 B build; no
  QA-REPORT/REVIEW edits (QA round 8 recheck **READY**; docs/video refresh
  followed in the same run).
- **Tests/fixtures/goldens/mockups/docs:** added fixtures `many-updates` (all
  8 installed with updates; Installed 5/8→8/8, Updates 4/8→8/8, Available
  empty), `stale-updates` (stale cache initially up-to-date; auto-check finds
  updates on Installed without switching), `refresh-empty-hold-connect`/
  `refresh-empty-hold-github` (Updates-empty primary Refresh Checking modal);
  storage fixtures 58 + 12 net roots. Rewrote scenarios for tabbed root:
  **132 walks / 84 goldens** (default Installed **New** pills + full
  vector-arrow transitions/plain versions, Updates
  pending/empty/zero, Available rows/empty, touch/swipe tabs, clamps, page/
  focus reset, blocked checking, stale auto-update, per-tab pagination,
  details origin return, update stays Updates→empty/notice/Refresh, partial/
  cancel/nowifi, cached banners per tab, errors hidden tabs, recovery/icons/
  metadata/self/cold/self-only/quarantine, skeleton tabs, Boot hold ignoring
  tab/Refresh/Back taps). Removed superseded mixed-root/all-good walks/goldens.
  Regenerated/inspected mockups: 14 960×1600 PNGs (installed, updates,
  updates-empty, available, no-plugins, skeleton, progress-all/single/check,
  offline, no-location, details-update/up-to-date/available; removed old
  all-up-to-date) via updated self-contained `index.html`; mockup README
  updated. Updated PRD, accepted TECH-SPEC, DESIGN-PATTERNS (tabbed root
  pattern, vector-arrow + non-negotiable no-ellipsis rules, New pill,
  Updates-empty Refresh, per-tab readout, old section-caption root
  superseded), dessen-ui README truncation policy, README/CHANGELOG, and 14
  mockup PNGs with **New** pills + SVG vector arrows. Unit tests
  updated/expanded for transition split + dynamic notice bounds (22 pass).
- **Final 0.1.1 build and gates (D5/D6/New/vector-arrow/no-ellipsis fixes):**
  release `app.bin` **207,928 B** (sha256
  `e1144b79639b5a60c458d07333ea2577b0a9951569ed55f40a6e06b7a519b60f`),
  manifest **293 B** (sha256
  `d39eed52fbb0869cf819b7ce559693e8e20f43c31238156a0873bd5f089f8f1a`),
  icon **208 B** (sha256
  `f2bd2722b2cc1d0259d5c77b109428d76353f972ce73a518aa590b6e5ba6b404`);
  `dsn` printed card **208,320 B**, actual staged card files **208,429 B**
  (app.bin 207,928 + manifest 293 + icon 208; D4 vs source `app.json` 392 B);
  asks **1,002,912 B**, code **200,144 B**, constants 7,778 B, heap peak
  **540,136 B** of `heap!(786_432)` (+45%), stack peak **6,952 B** of
  `stack!(8_204)` (+18%); `Cargo.toml` budgets synced (`asks=1002912`,
  `code=200144`, `heap_peak=540136`, `stack_peak=6952`, `slack=1024`);
  `dsn check` 0 problems / 0 warnings; `dsn build`/`dsn test` 132 walks /
  84 goldens; `dsn test --peaks` max heap 540,136 B, max stack 6,952 B;
  `cargo fmt --check`, release/inspect `clippy -D warnings`, unit clippy/tests
  (22 unit tests) clean; release strings audit free of inspect markers;
  `build/plugin/bento-apps/` refreshed. Startup timing historical 0.1.0 table
  retained in TECH-SPEC §8.2; QA round 7 found D5/D6 on the earlier 201,940 B
  0.1.1 build, both fixed here; QA round 8 recheck on eink-qemu X4 Pro passed
  **READY** (0 blockers, 0 majors, 0 new defects; carried M1/M2 non-blocking):
  D5/D6 fixed live, full vector-arrow transitions + New pills and full own
  titles, full empty-card copy, no-ellipsis audit, tabs/Updates empty Refresh
  modal/live refresh, Available rows/empty, details Version X/origin return,
  Update all staying Updates empty + notice/config kept, stale auto-check,
  offline per tab/error/quarantine/recovery, Boot skeleton tabs + timings
  (warm skeleton +249/+746 ms, loaded +1740/+1931; stale +249/+593, cached
  +1740/+2052; cold +250/+699, loaded median +9346 ms network-dependent;
  3-rep medians vs 0.1.0); 132 walks / 84 goldens / 22 unit tests; no commit,
  tag, push, release or reader upload.

- Phase 5 docs & demo refreshed for final **0.1.1** tabbed build
  (`app.bin` 207,928 B / sha256 `e1144b79…19b60f`, manifest
  `d39eed52…f8f1a`, Blocks icon 208 B `f2bd2722…`, staged 208,429 B vs
  printed 208,320 B, 132 walks / 84 goldens / **22 unit tests**,
  58 storage fixtures + 12 net roots, budgets asks 1,002,912 / code 200,144 /
  heap 540,136 / stack 6,952, QA round 8 **READY** + carried M1/M2):
  README updated to 0.1.1 everywhere (title/features/screenshot gallery/
  measured gates/startup timing/QA links) with final hashes, tabbed
  Installed/Updates/Available behaviour, full vector-arrow transitions +
  short New pills, no-ellipsis policy, outlined Updates empty + primary
  Refresh, Available rows/full empty copy, origin tab return, details
  Version X/Open/Blocks icon, Boot skeleton tabs + final startup timings
  (3-rep medians vs 0.1.0: warm skeleton +249/+746, loaded +1740/+1931; stale
  +249/+593, cached +1740/+2052; cold +250/+699, loaded median +9346);
  screenshot gallery replaced with **70** final round-8 480×800 2-color
  captures (`screenshots/device-*.png`, from
  `/tmp/opencode/bento-apps-qa/round8/best/` and listed in QA-REPORT round 8)
  covering tabbed Boot skeleton, Installed arrows/New pills/pagination/full
  titles, Updates with/empty/zero + Refresh modal/live refresh/result staying
  Updates, Available rows/full empty copy/pagination, details Version X/
  vector arrow/available/self/Open+return, Checking modals/resync/error,
  offline per tab/error/quarantine/recovery/icon; refreshed 0.1.1 use-case
  demo `screenshots/bento-apps-usecases.mp4` (**95.1 s**, 2,853 frames,
  1920×1080 @ 30 fps, silent, H.264 High/yuv420p/faststart, **12,803,109 B**,
  sha256 `ea308996f633752cde4e3368b55f4616104e1a1b0dd140e55a1a58d81c1eeddf`;
  tracked copy identical bytes) with new GitHub inline attachment
  `https://github.com/user-attachments/assets/6e72c3a8-0114-4af2-a3c4-437805e9c1ae`
  from CRF 19 copy (**7,087,380 B**, sha256
  `6477825952c2d72509acf22787d9d8341c27034a98105d3ea2e75934ecb1a9e3`,
  temporary upload issue deleted; only issue #9 remains; old 0.1.0/0.1.1
  intermediate URLs unreferenced) and updated capture/verification notes in
  `build/qa/usecases-notes.md`; removed stale `build/qa/bento-apps-0.1.0-usecases.mp4`.
  No product source/tests/goldens edited by Phase 5; no commit/tag/push/
  release/reader upload; no local network details included. Physical
  hardware-only checks and final reader install remain with lead.

## 0.1.0

- Initial update-only Bento Apps MVP for CrossPoint Reader (Xteink X4 Pro,
  480×800, PSRAM): folder `/plugins/bento-apps/`, id
  `org.example.bento-apps`, title **Bento Apps**.
- GitHub Releases discovery (one API request/check, 100-release page cap,
  24 latest apps, stable releases, exact asset preference), raw `app.json`
  metadata/icon fetch, 56×56 1-bit BMP icon cache, BNAS v1 A/B snapshot cache
  (32 KiB, validity flags for metadata/icons, 10-minute freshness, age labels,
  cached failure banners), installed discovery across the three roots with
  legacy aliases, quarantine handling, own-folder fallback and self row.
- Approved 11-screen UI: shared status/header chrome, root list with summary /
  Update all / all-good card / empty card / error cards, focused white-radius-8
  icon tile, focused Refresh/Back local white-ink drawing, Plugin details
  (56 px icon in 72 px frame, wrapped scrollable description, focused Back
  initial, Update/Up-to-date/Not-installed states), shared ProgressModal for
  Update all/single with stage milestones and cancel/swallow-Back handling,
  inspect descriptions and `.loading-hold`/`.no-wifi`/`.no-location`/
  `.hold-write`/`.fail-write` inspect-only markers.
- Safe update transaction: allowlisted ZIP32 verification (stored/deflated,
  CRC, traversal/name/case/duplicate/caps checks, DSN1 validation with
  `mem_size % 16 == 0`, authoritative title/icon checks), backups + BKUP
  record, `.installing` quarantine, manifest-last writes with existing
  `config.json` preserved, exact `b"1"` `.done` commit marker, delete-present
  cleanup ordering (`_update.zip`→backups→record→`.done` last), uncommitted
  rollback, launch recovery before scan (committed never restored; invalid/
  partial `.done` uncommitted; orphan cleanup), and hard-protected self-update.
- Independent review fixes: cold/no-cache check rescans installed plugins
  before rebuilding rows; record file-name validation on encode/decode;
  classified recovery notices with owned-folder duplicate suppression; quiet
  listing-failure notice; `.done` read errors keep records; record-first
  uncommitted cleanup; Update-all Connect failure copy
  (`Couldn't connect to Wi-Fi. Nothing was updated.`); target manifest/marker
  precheck before backups; metadata title/icon/id/version validation and
  prior display/icon fallback with icon-name-change refetch; shared root
  scroll geometry and focus-visible swipe/Page/focus behavior; details
  directional focus clamp and Back title shift; ZIP EOCD overlap/deflate
  no-progress fixes; deterministic fixture ZIP timestamps; dead-code/helper
  cleanup; root README/AGENTS and CI matrix integration.
- QA fix round on X4 Pro emulator feedback (D1–D4 + UI polish): replaced
  U+2192 with device-safe ASCII `->` everywhere in app copy (versions/details);
  both Plugin Hub hints now use the full single-line
  `Use Home > Plugins > Plugin Hub.`; no-plugins caption is `AVAILABLE`;
  roomier root section spacing (`GAP_BLOCK_CAPTION=18`, `ROW_SECTION_GAP=18`,
  `CAPTION_ROW_GAP=12`); fixed bottom-right root footer count (`N plugins` /
  `1 plugin`, small regular, 4 px inside content right margin at bottom
  margin, `FOOTER_GAP=4` reserved band, hidden on errors/zero rows/details,
  fixed while scrolling) with cold-skeleton right-aligned placeholder bar;
  `single-plugin` fixture/walk for the singular count; mockups, mockup
  gallery CSS/README, PRD, TECH-SPEC and goldens regenerated/inspected.
- Tests/docs: deterministic fixture generator (`tools/gen_fixtures.py`),
  80 screen walks / 57 480×800 goldens, 48 storage fixtures + 12 net roots,
  21 host unit tests, TECH-SPEC marked Accepted with measured budget:
  release `heap!(786_432)`, inspect `heap!(655_360)`, `stack!(8_192)`,
  `APP_MEM=1_310_720`; measured release `app.bin` 195,640 B, `dsn` printed
  card 196,032 B, actual staged card files 196,080 B (app.bin 195,640 +
  staged manifest 293 + icon 147; D4 vs source app.json 392 B), asks
  990,624 B, code 188,124 B, heap peak 539,712 B, stack peak 6,912 B;
  `dsn check` 0 problems / 0 warnings.
- Physical-reader UI feedback round: details Back is always the plain shared
  arrow (no black square/focus stop/title shift); details status tick is
  vertically centered with a clear 8 px gap below the version line; redundant
  bottom Up-to-date status card removed; trailing Refresh icon added to details
  (manual check uses the shared indeterminate `Checking` / `Bento Apps` /
  `Connecting to Wi-Fi` then `Checking GitHub` ProgressModal and keeps details
  open, cached failure banner above ABOUT, Back ignored while blocking); Open
  button added for installed non-self plugins via `dsn_open_app
  <dir>/app.bin` (primary alone when up-to-date, outlined above solid Update
  when update-available; failure notice `Couldn't open Bento X.`); details
  keyboard focus is action controls only (`Refresh`, `Open`, `Update`) with
  directional clamp; root section spacing increased to
  `GAP_BLOCK_CAPTION=22`, `ROW_SECTION_GAP=22`, `CAPTION_ROW_GAP=14`,
  `ROW_GAP=6`; root list replaced continuous scrolling with true pagination
  (only fully fitting rows per page, section captions repeated per page, no
  partial rows, PageUp/PageDown + swipes switch pages, Up/Down focus crosses
  page boundaries visibly, page switch focuses first row new page) and footer
  readout changed to `shown/total plugins` (`5/5`, `5/8`, `8/8`, `1/1`,
  always plural; skeleton 80×8 placeholder aligned); new fixtures/walks
  `many-mixed`, `many-page-one/two/forward-clamp/back/back-clamp`,
  `many-focus-boundary(-up)`, `updates-page2`, `all-up-to-date-page2`,
  `refresh-hold-connect/github/back`, `details-refresh-hold/success/keys/fail`,
  `refresh-fresh-root`, `details-self`, `details-open-fail/touch-fail/launch/
  up-to-date`; mockups/PRD/TECH-SPEC/README/goldens regenerated/inspected.
- Phase 5 docs & demo shipped: independent QA round 2 recheck on the final
  195,640 B build (`e1444c63…e67554e`) verdict **READY** (D1–D4 and both UI
  polish requests resolved; 0 blockers/majors/minors; live GitHub check,
  cache/refresh, single update, Update all(3) with config preservation,
  offline/cancel and recovery verified on X4 Pro eink-qemu); README polished
  with feature list, demo embed, 33-image 480×800 device screenshot gallery
  (`screenshots/device-*.png`, final-build captures including
  progress/quarantine/recovery), measured budgets/gates and documentation
  links; historical 0.1.0 use-case demo video (superseded by the 0.1.1 refresh above)
  (76.2 s, 1920×1080 @ 30 fps, silent, H.264 High/yuv420p/faststart,
  sha256 `b73280fb…146e5f`, full copy 11,627,806 B; GitHub inline attachment
  from CRF 19 copy 6,393,966 B) with capture/verification notes in
  `build/qa/usecases-notes.md`; root README/AGENTS links updated. Physical
  hardware-only checks and final reader upload remain with the lead.
- Latest UI-feedback build measurements/docs: 104 screen walks / 70 goldens,
  52 storage fixtures + 12 net roots, 21 host unit tests; release
  `app.bin` 198,464 B (`sha256 55bf8c3b…36c8fd9`), `dsn` printed card 198,856 B,
  actual staged card files 198,904 B (app.bin 198,464 + manifest 293 + icon
  147; D4 vs source app.json 392 B), asks 993,440 B, code 190,920 B, constants
  7,538 B, heap peak 539,712 B, stack peak 6,912 B; `dsn check` 0 problems /
  0 warnings.
- QA recheck round 3 on the final 198,464 B build: verdict **READY** (0
  blockers, 0 majors, 2 minor non-blocking modal-repaint observations M1–M2 in
  `docs/QA-REPORT.md` round 3). Live eink-qemu X4 Pro verified plain Back/no
  black square, details 8 px gap + centered 12 px tick + no bottom card,
  Open/Update/self/available states, Open launching real Bento Library and
  failure notice, details Refresh modal/resync/cached failure banner, root
  fresh-cache Refresh real network check, 22/22/14 spacing (28 px card→caption),
  true pagination (`5/8`→`8/8`, `4/8`→`8/8`, `4/5`→`5/5`, `1/1`, `4/6`, clamps,
  focus crossing, hidden readout, skeleton placeholder) and Update all(3) with
  config preservation/hashes/cleanup; 104 walks / 70 goldens / 21 unit tests,
  release strings free of inspect markers.
- Phase 5 docs & demo refreshed for the final UI-feedback build: README updated
  with final build/gates/QA round 3 links, plain Back/Refresh/Open/modal,
  22/22/14 spacing and pagination behaviour notes; screenshot gallery replaced
  with **47** final-build 480×800 2-color captures (`screenshots/device-*.png`,
  from `/tmp/opencode/bento-apps-qa/round3/best/` and listed in QA-REPORT round
  3) covering paginated root pages/readout (`4/5`→`5/5`, `5/8`→`8/8`,
  `4/8`→`8/8`, `1/1`, `4/6`), focus crossing, details up-to-date/update/
  available/self/focus/Refresh/resync/error, root Refresh modals/result, Open
  launch/return/failure, Update all progress/result, offline/cached, skeleton,
  no-plugins, quarantine and recovery; historical 0.1.0 use-case demo
  `screenshots/bento-apps-usecases.mp4` (**91.2 s**, 1920×1080 @ 30 fps,
  silent, H.264 High/yuv420p/faststart, **13,153,611 B**, sha256
  `fab92ba5…a701d3`; full copy) with new GitHub inline attachment
  (superseded by the final round-6 attachment listed below)
  from CRF 19 copy (**7,615,981 B**, sha256 `88bb3728…debd`, temporary issue
  #12 deleted; only issue #9 remains); capture/verification notes updated in
  `build/qa/usecases-notes.md`. Physical hardware-only checks and final reader
  upload remain with the lead; no commit, no reader upload.
- Post-QA-round-3 physical-reader Refresh correction (pending QA recheck):
  header Refresh on BOTH root and Plugin details is now always the plain shared
  black `draw_refresh_icon` glyph on the white header, matching Bento Firmware
  `HeaderChrome` — no solid black rounded-square background, no white-on-black
  focused glyph, no focus tile/ring; 56×56 tap target, `Trigger::Message(Refresh)`
  and inspect `button "Refresh" style=icon focused=no` kept; removed the
  now-unused local `draw_refresh_icon_ink`/white helper. Removed Refresh from
  keyboard focus stops: root `Focus` is content controls only (`None`,
  `UpdateAll`, `Row`, `Retry`; Up reaches Update all from first row, Down
  returns to first row and clamps) and `DetailFocus` is `None`/`Open`/`Update`
  only; details initial focus is Update when update-available, else Open when
  installed non-self, else no focus stop (not-installed or self up-to-date has
  only header icons; Up/Down/Confirm no-op). Refresh remains tap-only on both
  screens and still opens the shared indeterminate `Checking` ProgressModal
  (`Connecting to Wi-Fi` only if connecting, then `Checking GitHub`), preserving
  details and cached-failure banner. Tests/scenarios updated: removed
  `keys-refresh` and `details-focus-refresh`; added `keys-root-focus-clamp`,
  `keys-update-all-down`, `details-self-current` fixture/walk (`self-current`,
  53 storage fixtures) and no-focus key assertions on `details-available`/
  `details-self-current`; plain/unfocused Refresh checks on root/details and
  label-tap (`@"Refresh"`) + hit-target (`t432,62`) modal walks; goldens
  regenerated/inspected (104 walks / 69 goldens / 21 unit tests); mockups
  regenerated/inspected (12 PNGs) and PRD/TECH-SPEC/mockup README/plugin README
  updated. Refresh-correction build measurements: release `app.bin` **198,400 B**
  (`sha256 9ef1fe440e83fe71f344d0d8ed86b1cfc149374e8e76959b13f2e348c3eb967d`),
  `dsn` printed card 198,792 B, actual staged card files 198,840 B (app.bin
  198,400 + manifest 293 + icon 147; D4 vs source app.json 392 B), asks
  993,376 B, code 190,856 B, constants 7,538 B, heap peak 539,712 B, stack peak
  6,912 B; `dsn check` 0 problems / 0 warnings; budgets synced in Cargo.toml;
  release `strings` free of inspect markers. Device screenshots/demo remain
  from the pre-correction QA round 3 build and await lead refresh; no commit,
  no reader upload.
- Root all-up-to-date card changed from solid black to an outlined paper
  informational status card (2 px black rounded-20 outline, black 24 px
  checkmark + black bold title and small subtitle, same 92 px
  dimensions/layout/position/footer/pagination geometry, no focus/tap target)
  so solid black is reserved for interactive focused/selected rows and primary
  buttons; was also updated in mockup HTML/CSS (`all-up-to-date.png`
  regenerated, other 11 mockup PNGs unchanged), PRD/mockup README/TECH-SPEC/
  plugin README, and the 6 affected root all-good goldens (`all-up-to-date`,
  `all-up-to-date-page2`, `update-all-success`, `update-single-self`,
  `recovery-self-committed`, `update-all-self`), regenerated and inspected
  with no clipping/overlap in 4/5 plugins, 5/5 plugins, 1-plugin, 4/6 and
  update-result states. Build measurements: release `app.bin` **198,372 B**
  (`sha256 b0fb8438e59b0068d2876505e55dbae5129fdaa638bfc619fa06056e05cc64ed`),
  `dsn` printed card 198,764 B, actual staged card files 198,812 B (app.bin
  198,372 + manifest 293 + icon 147; D4 vs source app.json 392 B), asks
  993,360 B, code 190,828 B, constants 7,538 B, heap peak 539,712 B, stack
  peak 6,912 B; `dsn check` 0 problems / 0 warnings, budgets synced in
  Cargo.toml, 104 walks / 69 goldens / 21 unit tests, fmt/clippy release+
  inspect clean, `build/plugin/bento-apps/` refreshed; no commit, no upload;
  device screenshots/demo remain from the pre-correction QA round 3 build and
  await lead refresh after QA recheck.
- Boot-skeleton-first startup + native Blocks icon:
  - `AppsScreen::new()` now only reads cheap chrome/status/clock/battery/size/
    inset and enters `Phase::Boot`; the first painted frame on every launch
    (warm, stale, cold) is the static skeleton with real header/Back/Refresh/
    footer placeholder. Boot work runs in `tick`/`update` after that frame:
    raw/resolved own folder, BNAS A/B load, recovery before scan, installed
    scan, rows, cached/local icons, inspect synchronous icon completion and
    (for no cache) the auto-check in the same Boot update. Fresh cache paints
    the list then skips network; stale cache paints the cached list then auto-
    checks in `tick`; no cache stays `ColdLoading` to the check result. Boot
    ignores keys/swipes/taps/actions/check messages, holds Back disabled on
    the skeleton (`SkeletonView.back_enabled=false`), preserves page/focus and
    recovery/update safety after Boot. Added inspect-only `.hold-boot` marker,
    `boot-hold` fixture (`updates` + `.hold-boot`, 54 storage fixtures) and
    `boot-first-frame` walk (105 walks / 69 goldens, reuses `skeleton`).
  - Replaced `bento-apps.png` with CrossPoint's native **Blocks** icon
    rendered from `freeink-sdk/libs/assets/Icons/lucide/icons/blocks.svg`
    (crisp 64×64 1-bit black-on-white PNG, 208 B, sha256
    `f2bd2722b2cc1d0259d5c77b109428d76353f972ce73a518aa590b6e5ba6b404`);
    documented as the Lucide Blocks source geometry, inspected upscaled and
    in the icon contact sheet. `tools/gen_fixtures.py` regenerated fixture
    icons/ZIPs/net metadata; 8 self-row/detail goldens (`update-single-self`,
    `recovery-self-uncommitted`, `recovery-self-committed`, `cold-self`,
    `self-only`, `update-all-self`, `details-self`, `details-self-current`)
    updated after inspecting the diffs.
  - Added `tools/measure_startup.py` (builds deterministic warm/stale/cold
    cards from fixtures, runs old/new app folders on eink-qemu X4 Pro without
    `--turbo`, parses DessenApp-entry→displayBuffer/panel frames and loaded
    list). 3-rep medians (render / panel frame, guest ms): warm fresh old
    list +1,121 / +1,379 vs new **skeleton +245 / +619** then list
    +1,718 / +2,037; stale old list +1,120 / +1,628 vs new **skeleton +245 /
    +500** then cached list +1,717 / +2,061; cold old skeleton +333 / +607
    then network list +9,717 / +9,992 vs new **skeleton +245 / +467** then
    list +8,593 / +9,088 (cold list network-dependent; ranges and exact
    `$HOME/.cache/dsn/emulator/` run dirs in TECH-SPEC §8.2). Updated
    DESIGN-PATTERNS startup/skeleton rule, PRD §5.4/§5.9, plugin README,
    TECH-SPEC §1/§4/§6/§7/§8/§9/§10; did not edit QA-REPORT/REVIEW.
  - Final build/gates: release `app.bin` **200,596 B** (sha256
    `8498e97e317720a2b0696e2aadb32a95b74a1dc09d4cf94841368df94136cdd5`),
    `dsn` printed card 200,988 B, actual staged card files **201,097 B**
    (app.bin 200,596 + manifest 293 + icon 208; D4 vs source app.json 392 B),
    asks **995,584 B**, code **193,008 B**, constants 7,582 B, heap peak
    **540,272 B** of `heap!(786_432)` (+45%), stack peak **6,952 B** of
    `stack!(8_204)` (+18%), `Cargo.toml` budgets synced (`asks=995584`,
    `code=193008`, `heap_peak=540272`, `stack_peak=6952`, `slack=1024`);
    `dsn check` 0 problems / 0 warnings (clean 1-bit icon has no tRNS);
    `dsn test` 105 walks / 69 goldens / 54 storage fixtures / 21 unit tests;
    `dsn test --peaks` max heap 540,272 B, max stack 6,952 B; fmt + release/
    inspect clippy + unit tests clean; release strings audit free of
    `.hold-boot`/all inspect markers; `build/plugin/bento-apps/` refreshed.
    No commit, no reader upload; QA round 6 recheck **READY** (0 blockers,
    0 majors, 0 new defects; carried minor M1–M2 non-blocking) with
    independent Boot first-frame/loaded timing verification (new skeleton
    median +245 / +467 warm, +245 / +407 stale, +245 / +549 cold; loaded
    +1718 / +2070 warm, +1717 / +2133 stale cached, +8565 / +9054 cold),
    warm zero-network log check, host `.hold-boot` walk pass, icon
    64×64 1-bit no-tRNS device check, outlined all-good/plain Refresh/details/
    pagination/Open/Update-all regression; 65 round-6 best captures.
- Phase 5 docs & demo refreshed for the final Boot-skeleton-first / native
  Blocks-icon build: README updated with final build 200,596 B / sha256
  `8498e97e…41368df9`, icon 208 B Blocks, staged 201,097 B vs printed
  200,988 B, 105 walks / 69 goldens / 21 unit tests, budgets/gates
  (asks 995,584 / code 193,008 / heap 540,272 / stack 6,952), QA round 6
  READY + carried M1/M2, independent startup old-vs-new timings and Boot
  behavior/network gating, plain Back/Refresh, details Open/Refresh/Checking
  modal, pagination shown/total, 22/22/14 spacing, outlined paper status card
  and Blocks icon; screenshot gallery replaced with **56** final-build
  480×800 2-color captures (`screenshots/device-*.png`, from
  `/tmp/opencode/bento-apps-qa/round6/best/` and listed in QA-REPORT round 6)
  covering Boot skeleton first/warm/stale/cold, outlined all-up-to-date,
  details/icon, modals/resync/error, Open launch+return, pagination pages/
  focus/readouts, Update all progress/result, offline, no-plugins, quarantine
  and recovery; historical 0.1.0 use-case demo (superseded by 0.1.1 refresh above)
  (**88.7 s**, 2,661 frames, 1920×1080 @ 30 fps, silent, H.264
  High/yuv420p/faststart, **12,717,192 B**, sha256
  `643b22e806d0c3d9a359ea396b60366c12dfa61f133fe1fb257abb1bd799d826`; full
  copy identical bytes) with new GitHub inline attachment
  (GitHub inline attachment superseded by the 0.1.1 upload below)
  from CRF 19 copy (**7,492,900 B**, sha256 `78c2fad1…4b705b`, temporary issue
  #13 deleted; only issue #9 remains) and updated
  capture/verification notes in `build/qa/usecases-notes.md`. No product
  source/tests/goldens edited by Phase 5; no commit; no reader upload;
  physical hardware-only checks and final reader install remain with lead.
