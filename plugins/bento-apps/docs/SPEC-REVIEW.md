# SPEC-REVIEW — Bento Apps (Phase 2, update-only MVP)

Reviewed 2027-01-01 as an independent technical-spec review of
`plugins/bento-apps/docs/TECH-SPEC.md` (1465 lines) against the approved PRD
(`docs/design/prd/bento-apps.md`), approved mockups
(`docs/design/prd/mockups/bento-apps/`), the local repository/shared crates,
the local dessen/XPUI/CrossPoint checkouts (`dessen 0a77ec1`, `xpui-framework
cc3fbe8`, `xpui-backends bd89782`, CrossPoint `develop c6c3ef2`), and the live
GitHub repository/releases. No tech spec, PRD, mockup, plugin code or shared
crate was modified.

## Verdict

**PASS WITH REQUIRED FIXES**

The architecture, update-only scope, reuse plan, transaction model and test
plan are sound and match the PRD. The implementation must **not start**
until the Blocker findings below are corrected in the tech spec (and the
doc-only PRD edits listed at the end are applied or explicitly rejected by
the lead). No architectural redesign is needed.

## Findings (sorted by severity)

### Blocker (required before implementation)

**B1. Raw icon temp filename `icon.tmp` cannot be converted by
`dsn_image_convert`**
- **Location:** §2.3 lines 320–328; §4.3 lines 584–590.
- **Evidence:** Both the device converter (`CoverToBmpConverter.cpp:10–23`)
  and the desktop test converter (`DesktopServices.cpp:374–395`) choose the
  decoder by the source filename extension (`.png`/`.jpg`/`.jpeg`; device also
  `.gif`/`.bmp`, desktop `.bmp` copy). `icon.tmp` matches none of them, so
  conversion always returns `DSN_ERR_FORMAT` / false. The firmware also
  removes an existing destination before conversion and on error
  (`CrosspointServices.cpp:348–353`; `DesktopServices.cpp:374–395`, docs:
  "on an error nothing is kept at dest, not even a file that was there
  before").
- **Impact:** Every latest/available icon fetch fails conversion; all rows
  and details fall back to the glyph, contradicting the PRD icon goal and
  mockups. (The failure also removes any same-named old cache, contrary to
  the spec's "old cache retained" claim; cross-version caches have distinct
  names, but same-name regeneration does not.)
- **Required fix:** Download raw icons to a temp path whose final extension
  is the validated source extension (e.g. `<app_dir>/rawicon.<ext>` where
  `<ext>` is `png`/`jpg`/`jpeg` from the metadata icon name, or a fixed
  `rawicon.png`/`rawicon.jpg` pair), or otherwise preserve the extension;
  delete it after conversion; never claim the old same-name BMP survives a
  failed conversion.

**B2. Focused white icon and focused white refresh glyph are not drawable
with the APIs specified**
- **Location:** §4.3 lines 591–595; §7.1 lines 941–943; §7.2 lines 976–987;
  §7.5 lines 1090–1100.
- **Evidence:** XPUI's `Renderer::draw_image` / `Pen::image` only paint
  **bit-0 ink in black** and do not scale (`xpui-framework
  src/host/canvas.rs:89–93,221–246`; `docs/reference/images.md:38–40`;
  `docs/reference/canvas-and-chrome.md:178–200`). `dessen/src/canvas.rs:221–246`
  hardcodes `DSN_BLACK`. The shared `dessen-ui` gear implementation explicitly
  documents this and works around it by scanning ink runs and drawing 1 px
  white fills (`crates/dessen-ui/src/glyph.rs:329–359`). Therefore
  `data XOR 0xFF` passed to `Renderer::draw_image` on a solid-black row
  paints the old white pixels in black on black (invisible/disappears), not
  white. Likewise `dessen_ui::glyph::draw_refresh_icon` hardcodes
  `Ink::Black` (`glyph.rs:157–194`), so the spec's "focused Refresh draws
  solid black square with white refresh glyph" cannot use the shared helper
  as-is. The focused Back visual is still left as an unresolved paragraph
  with "Define this." (§7.5 lines 1094–1100).
- **Impact:** Approved mockup focus state (inverted white icon / white
  refresh glyph) cannot be implemented as written; goldens would show a
  wrong or invisible icon/glyph.
- **Required fix:** Choose and specify a working rendering method:
  (a) white rounded tile behind the black icon (Home's proven pattern) and
  update PRD/mock wording from "inverted white icon" to white tile, or
  (b) app-local white-ink run fills from the decoded mask (same technique as
  `draw_settings_gear`, using `Renderer::fill_rect(rect,false)` or
  `fill_shape(..., Ink::White)`; precompute/cap runs per icon), plus a
  white-ink refresh glyph (local copy/parameterized helper, or use a white
  tile/outline focus treatment), and explicitly define focused Back drawing
  and details initial focus.

**B3. DSN1 `mem_size` alignment is specified as 32; it must be 16**
- **Location:** §5.2 lines 692–695.
- **Evidence:** Bento Home's `validate_dsn1_read`
  (`plugins/bento-home/src/discovery.rs:388–428`) requires
  `mem_size % 16 == 0`, `32 <= mem_size <= cap` (4 MiB with PSRAM), and
  rejects the RVC flag (`api & DSN_IMAGE_RVC != 0` fails; `api & !RVC` must
  equal `DSN_API_VERSION`). Actual release ZIPs: Bento Stats `app.bin`
  `mem_size = 72624` (mod 32 = 16), Bento Webnovels `mem_size = 3461072`
  (mod 32 = 16); Bento Firmware/Home/Library happen to be mod-32 = 0.
- **Impact:** If "aligned 32" is implemented as `% 32 == 0`, valid Bento
  Stats and Bento Webnovels packages fail verification and can never be
  updated from Bento Apps. The RVC wording is also ambiguous.
- **Required fix:** State exactly: `mem_size % 16 == 0` and
  `32 <= mem_size <= 4 MiB` (PSRAM); reject RVC flag; require
  `DSN_API_VERSION == 1`; keep the entry alignment/range/probe and EOF check.
  Add unit tests for the real Stats/Webnovels header values (mod-32 = 16).

**B4. Snapshot schema has no way to record "metadata/icon fetch failed", so
failed metadata never retries; title validation can reject valid updates**
- **Location:** §4.1 lines 516–545; §4.2 lines 559–571; §2.3 lines 303–328;
  §5.2 lines 687–691.
- **Evidence:** The BNAS entry stores `title`/`description`/`icon_name`/
  `latest_version`/`icon_cache` but no metadata-validity or fetched-version
  field. On a new-version metadata fetch failure the spec copies old
  fields/title forward and still stores the new `latest_version` (§4.2
  lines 568–571). The next check's refresh condition ("cache lacks that
  app/version metadata") sees the new version already stored and skips the
  raw fetch forever (until another release), leaving stale/fallback
  title/description/icon. Worse, §5.2 line 689 compares the package manifest
  title against "cached release metadata title if available"; a
  fallback/carried-forward title (`bento-library` or a previous version's
  title) does not match the package title (`Bento Library`), rejecting the
  valid update with `Couldn't verify...`.
- **Impact:** A transient raw-fetch failure permanently degrades available
  app metadata/icons and can make update verification permanently fail
  (`Couldn't verify Bento X package`) even though the release is valid.
- **Required fix:** Add per-entry `meta_version` (or `meta_ok`/`icon_ok`
  flags) to BNAS so only an authoritative same-version raw manifest counts
  as cached; retry missing/failed metadata and icons on every successful
  check; store/carry old fields for display only. Package verification
  should compare title only against authoritative metadata for the same
  release version when fetched; otherwise validate id + version + non-empty
  title (or canonical expected title) without using fallback/carried-forward
  titles. Bump BNAS version if the format changes (still dev, version 1 can
  absorb, but be explicit/test old rejection).

**B5. Package file acceptance is too broad: untrusted package can overwrite
local plugin data and Bento Apps' own cache/backups/archive (especially
self-update)**
- **Location:** §5.2 lines 663–672 and 699–707; §5.3 lines 711–724; §5.12
  PRD rule.
- **Evidence:** Path validation accepts any flat `<app>/<file>` matching
  `[A-Za-z0-9._-]+` (not leading dot, not `token.json`, not duplicate), and
  the write pass only skips `config.json` if it exists. This permits
  overwriting plugin-local user files whose names happen not to be
  `config.json` (e.g. `settings`, `core.cache`, `app-events.jsonl`, custom
  covers/library state) and, for self-update (target = own app folder),
  overwriting Bento Apps' own `apps-cache.a|b`, `bak-*.rec`, `bak-*-<n>`,
  `ic-*.bmp`, `meta.tmp`/`icon.tmp`, and even the `_update.zip` archive being
  read (underscore is allowed by the name regex; `_update.zip` does not start
  with `.`). A package entry named `bak-*.rec` could destroy the rollback
  record mid-update.
- **Impact:** Data loss for plugin-local settings and a self-update
  recovery/archive-corruption hole from a repo-controlled but untrusted
  package, contradicting PRD §5.12/§5.14 ("untrusted input", "no user config
  overwrite", preserve local data).
- **Required fix:** Restrict package files to an explicit allowlist of the
  files releases ship: `manifest.json`, `app.bin`, the manifest icon file
  (validated `<icon>`), `README.md`, `device.json`, `plugin.js` (or at
  minimum reject `_`/`.`-prefixed, `bak-*`, `ic-*`, `apps-cache*`,
  `_update.zip`, `*.tmp`, `*.part` and known config/data names). Reject any
  non-allowlisted file during the verify pass before any target write.
  Keep the `config.json` preservation rule and `token.json` rejection.

**B6. Transaction commit/recovery cleanup failures can silently roll back a
successful update or permanently quarantine a restored plugin**
- **Location:** §5.3 lines 725–753; §5.4 lines 755–770; §5.6 lines 788–807.
- **Evidence:** The spec does not define failure handling for cleanup calls
  (`dsn_fs_delete` returns `DSN_ERR_IO` on failure) or for the `.installing`
  marker state during recovery:
  - Success order is "remove marker (non-self); delete record and backups".
    A crash or delete failure after marker removal but while `bak-*.rec`
    remains means next launch recovery unconditionally restores the record,
    rolling back a completed update. If record deletion keeps failing, every
    launch rolls the update back after reporting success.
  - Rollback order is "remove marker; delete record/backups". If marker
    removal fails but cleanup proceeds, the plugin is permanently
    `.installing`-quarantined with no backup/record left; the spec's
    "Incomplete install" notice is all that remains.
  - Self-update has no marker, so recovery cannot distinguish an in-progress
    self record from a committed one; it always restores on next launch if
    the record survived.
  - `_update.zip` is not explicitly deleted on success (and on some
    rollback/write-failure paths), leaving stale temp files.
- **Impact:** User-visible update loss (success notice then next launch old
  version), permanent quarantine after a restore+marker-cleanup failure, and
  stale temp storage. This is the main data-integrity gap in §5.
- **Required fix:** Define and check every cleanup result:
  1. Recovery: for non-self records, restore only when the target
     `.installing` marker exists; if the marker is absent and record/backups
     exist, treat as committed leftovers and delete record/backups (do not
     roll back). For self records, add an explicit committed indicator
     (e.g. write a small `bak-*.done` marker after the manifest is written,
     or clean the record before marker semantics) and document the chosen
     order.
  2. Only delete record/backups after marker removal succeeded (non-self);
     if marker removal fails during rollback, keep the record/backups and
     report failure; recovery retries on next launch.
  3. On success, delete `_update.zip` and verify cleanup; if record deletion
     fails, do not report success/keep recovery safe.
  4. Delete `_update.zip` on every failure/cancel/rollback path and test it.

### Major (required unless marked optional)

**M1. Recovery ordering contradicts the lifecycle description**
- **Location:** §1.1 lines 175–188 vs §5.4 lines 755–770.
- **Evidence/impact:** §1.1 runs "scan installed (local)" then "load cached
  icons" then "run backup recovery", while §5.4 requires recovery before
  discovery/using plugins. Scanning first shows quarantined/incomplete rows
  and hides a recovered plugin until the next launch; recovery may also
  restore files that the scan has already skipped.
- **Required fix:** Order `new()` as: read status/facts → resolve own folder
  → load BNAS → **run recovery** → scan installed → merge releases →
  load/prepare icons → initial phase. State that recovery failures leave
  markers for next launch and surface the incomplete notice.

**M2. Installed local icon conversion schedule is missing; conversion output
size/size claim and same-name cache retention are inaccurate**
- **Location:** §4.3 lines 573–605; §4.4 lines 607–617; §1.1 lines 175–184;
  §0.2 #1 lines 48–56; §8.1 line 1143.
- **Evidence/impact:** PRD §5.9 requires installed local manifest icons
  (converted/cached, no network wait). The spec only schedules cached BMP
  load at startup and raw metadata/icon fetch after check; nothing converts
  installed local `<dir>/<icon>` for first launch (cache miss) or after an
  update (legacy folder cache key differs from raw canonical key; new
  version's installed cache name is missing). Those rows/details stay glyphs
  until a future raw fetch happens to match. Also the actual cached BMP is
  62 + 8×56 = 510 B (1-bit BMP row stride is 4-byte padded; 8 bytes/row), not
  "7 bytes/row × 56 = 392 B"; 392 B is the decoded XPUI packed buffer
  (7 bytes/row). Conversion error removes the destination before failing
  (`CrosspointServices.cpp:348–353`).
- **Required fix:** Define a bounded startup/post-job icon preparation queue
  that converts installed local manifest icons when their cache file is
  missing/invalid (and after updates for legacy/new versions), with the
  same per-tick budget as `FetchNextIcon`; correct the BMP size/row-stride
  wording and `MAX_ICON_BMP_BYTES` explanation; state that the converter
  requires a new cache name on failure (or accepts losing same-name old
  cache).

**M3. `dsn_fetch_to_sd` cannot enforce the 512 KiB archive / 64 KiB icon caps
during transfer**
- **Location:** §5.2 lines 641–649; §2.3 lines 320–324; §5.1 lines 625–633.
- **Evidence:** CrossPoint passes `maxBytes = dessen::kPending - 1` (≈2 GiB)
  to `HttpDownloader::downloadToFile`
  (`CrosspointServices.cpp:779–780`; `kPending=0x7fffffff`), so neither
  device nor desktop enforces the spec caps; only after the transfer does
  the app see `n` and reject/delete. A large/wrong asset (or huge raw icon)
  can consume SD space until the call returns; the spec's `-3 TooBig` claim
  for these caps is misleading.
- **Impact:** Bounded-size safety guarantee (PRD §5.12) is weaker than
  stated; card-fill risk on unexpected/malicious release assets (trust
  boundary fixed repo, but package input is called untrusted).
- **Required fix:** Check releases API `asset.size` against
  `MAX_ARCHIVE_BYTES` before download (reject early if reported > cap; treat
  missing size as unknown and still post-check); document that the ABI
  cannot abort mid-transfer; keep the post-download `n <= cap` check; check
  raw metadata/icon sizes after fetch and delete; consider a lower sensible
  cap aligned with current assets (currently 187,754 B max) and document
  the residual.

**M4. Host test paths cannot exercise two required states as planned**
- **Location:** §9.2 lines 1253–1299; §9.3 lines 1301–1345.
- **Evidence:**
  - Desktop `dsn_wifi_connect` always returns 0 (`DesktopServices.cpp:627`),
    so no host scenario produces the No-Wi-Fi copy
    (`No Wi-Fi connection. Join a network in Settings, then try again.`)
    used by the approved `offline.png` golden. `net=fixtures/net-error`
    yields `DSN_ERR_IO` after a successful Wi-Fi connect (maps to "Check your
    connection..."), and a missing `net=` root yields `DSN_ERR_UNAVAILABLE`
    from `netStart` (not from Wi-Fi connect). Spec plans say "no wifi
    fixture" for the offline walk.
  - Desktop `dsn_fs_app_dir` returns `/app` (fixed in `Session.cpp:46`;
    `DesktopServices.cpp:359–364`); `.installing`/self fixtures planned
    under `/plugins/bento-apps` give `own_dir=/app` and write self-update to
    `/app`. Self fixtures must put `manifest.json` (and target files) in
    `app/`; otherwise self is not found as own candidate (or is found in a
    conventional root as non-self).
  - Desktop `.stall` parks the app on its **last painted frame**; a stalled
    asset download shows `Downloading`, not `Writing files 92%`. The planned
    `progress-single` golden expecting Writing files 92% is not reachable
    with `.stall` alone (needs an inspect hold hook, or the golden must
    capture the Downloading stage/actual stage).
- **Impact:** Three planned walks/goldens are infeasible or will mismatch
  the stated copy/stage without undocumented hooks; scenario work will
  stall at M4.
- **Required fix:** Add an inspect-only `.no-wifi` marker (or explicitly map
  a chosen host fixture result to No-Wi-Fi copy and use `net` absent; document
  it), restate self fixture layout (`app/manifest.json` is own folder in
  host; do not rely on `/plugins/bento-apps` for own-dir), and either add an
  inspect hold before write or change `progress-single` expectations/golden
  to a reachable stage. Also assert `.require` headers in fixtures if desired
  (desktop supports `.require`).

**M5. Details icon size conflicts with approved PRD/mockup; header geometry
`content_top` citation is off by 2 px**
- **Location:** §0.2 #1 lines 48–56; §7 lines 929–935; §7.4 lines 1039–1047;
  PRD §5.6 lines 426–434 and §5.9 lines 541–546; mock CSS
  `.detail-icon .app-icon { width:64px; height:64px }`.
- **Evidence:** PRD/mock show a **64 px** icon in the 72 px details frame;
  spec draws the 56 px cache centred in the 72 px frame (and still states
  mock shows 64 in §0.2 #1). `header_layout` golden with `inset_top=0` gives
  `content_top = 102` (rule 90 + gap 12; `crates/dessen-ui/src/header.rs`
  test), not 104 (mock CSS `.content top:104px`).
- **Impact:** Details screen visually differs from approved mock/PRD
  (smaller icon, 2 px layout shift vs mock). Goldens will be generated from
  shared header unless deliberately offset.
- **Required fix:** Decide 56 vs 64 for details: if 56 everywhere (pragmatic,
  one cache), update PRD §5.6/§5.9 (and mock notes) from 64 to 56; if 64
  details is required, specify a second 64 px conversion/cache or scaled
  draw (no renderer scaling exists). Correct `content_top` to 102 and state
  whether layout follows shared header (recommended) or deliberately adds
  2 px to match mock; update skeleton/row y references accordingly.

**M6. Inspect/accessibility descriptions and details keyboard focus are
incomplete or conflict with the PRD**
- **Location:** §7.5 lines 1082–1134; §7.4 lines 1068–1080; PRD §6 lines
  720–734, §5.6 lines 464–469.
- **Evidence/impact:** PRD requires row descriptions exposing title,
  installed/latest version, state and `opens="Plugin details"`; spec rows
  only emit `row "<title>" subtitle="..." selected=...` plus separate `icon`
  (no `opens`, no version/state fields). PRD's details inspect example is
  `Update Bento Library` (accessible name includes title); spec emits button
  label `Update`. Details `DetailFocus` initial value is not stated, and
  focused Back rendering is left as an open "Define this" paragraph.
- **Required fix:** Add `opens="Plugin details"` and state/version fields to
  row descriptions (or update PRD if the exact schema is intentionally
  different), align Update button inspect naming (visible label `Update`,
  accessible label/target with title or document deviation), choose initial
  detail focus (Back or Action; PRD says Up/Down between Back and Update)
  and explicitly define focused Back visual (`solid black rounded square`
  behind arrow with white `draw_back_arrow`, per PRD focus rule).

**M7. Initial root focus conflicts with the updates mockup and the
`updates` walk assertion**
- **Location:** §7.5 lines 1086–1089; §9.3 lines 1306–1310; mock
  `updates.png` (`row.is-focused` on Bento Home).
- **Evidence/impact:** Spec sets initial focus to `UpdateAll` if present;
  the mock and the planned `updates` walk expect a focused row
  (`row ... selected=yes`). The walk as written would fail or need an extra
  Down key; the golden would not match the mock focus.
- **Required fix:** Align: make first Update row initial focus when Updates
  exists (UpdateAll still reachable via Up/keys/touch), or update the mock
  note/golden expectation and add an explicit navigation step to the walk.
  Define initial focus for all states (error card, all-up-to-date, empty).

**M8. Job stage/label/flush timing must be specified as one-tick-ahead**
- **Location:** §6.2 lines 847–887; §6.3 lines 889–909; §6.4 lines 911–923.
- **Evidence/impact:** XPUI's settle loop calls `app.tick()` then
  `render_if_dirty()` (`xpui-dessen run/settle`; `xpui-framework
  src/screen/runtime/input.rs:138–143`); the modal frame for the next stage is
  painted only after the previous `JobStep` update returns. If `JobStep`
  mutates the stage label/percent *inside* the blocking step and then calls
  `flush_painted()`, it flushes the previous frame's stale label/percent.
  Conversely calling `flush_painted()` unconditionally before a `system::`
  wrapper can cause an extra panel refresh when the frame was already
  refreshed on the event frame. Back cancellation during the Connect/Wi-Fi
  stage is also not covered (Wi-Fi connect does not poll Back/Home).
- **Required fix:** Spell out: each `JobStep` update advances stage/label/
  percent **after** the blocking action returns (or sets the next stage
  before returning), rendering paints it, and the next `JobStep` calls
  `flush_painted()` (for CPU verify/backup/write stages) before blocking so
  the label on the panel matches the stage about to run. For network
  stages rely on the system wrapper's owed-frame flush (or confirm the event
  frame already surfaced) to avoid duplicate refreshes. Document Back during
  Wi-Fi connect as ignored/queued (no cancellation) like check, and note
  `swallow_back_once` coverage. Also clarify how a `FetchNextIcon` stage
  interleaves after check (when the list first paints, max 2 per tick,
  cancellation/back swallow, error handling).

**M9. Back queued after raw metadata/icon fetch cancellation during check
is not swallowed; retry/notice transitions are underspecified**
- **Location:** §2.3 lines 329–334; §2.4 lines 338–358; §6.1 lines 813–827;
  §6.4 lines 911–923.
- **Evidence/impact:** `dsn_fetch_to_sd` is cancellable by Back/Home and
  firmware/desktop deliver that Back as an app event afterwards
  (`CrosspointServices.cpp:759–786`; dessen writing-apps; `Session.cpp`
  `backAfterCancel_`). The spec sets `swallow_back_once` only for update
  asset downloads. A Back that cancels a raw metadata/icon fetch during a
  check (or check with cache) would then be delivered as a root Back and
  exit the app (or pop details), contrary to §0.2 #5 "Back during checking
  is consumed/ignored". Also undefined: clearing old notices/banners when
  starting a new check/job or opening details; exact cached-list error
  banner copy for rate-limit/unexpected (only offline age template given);
  Retry from no-cache error (skeleton vs keeping error card).
- **Required fix:** Set/consume the queued Back after any cancelled
  `dsn_fetch_to_sd` during checking/icon stages (same `swallow_back_once`
  mechanism or document why Back should exit); define notice/banner clear
  points and exact cached rate-limit/unexpected banner strings; define
  no-cache Retry state (paint skeleton or keep card with disabled action).

**M10. PRD/implementation doc-only edits must be applied for the accepted
resolutions and for the icon-with-API facts**
- **Location:** PRD §5.6 line 429, §5.9 lines 533/545, §7 lines 752/755,
  A12 line 912, §5.12 lines 622–625, §5.13 lines 654/668, §8 item 10 line
  843–847, §4.2 table line 161, §5.9 re-fetch line 540; spec §0.2 lines 42–84.
- **Evidence/impact:** Without edits, PRD still contradicts the spec on:
  icon cache/display 32→56 (and details 64 vs 56), "Card full" notice
  variant, rate-limit "N minutes"/reset info, optional HTTP validator in
  snapshot (no response headers in ABI), release-zip README claim, and
  metadata fetch failure retry semantics. The lead's provisional resolutions
  are all technically correct except B2/B3/B4 caveats above; D1 needs the
  details 64→56 decision added.
- **Required fix:** See "Required PRD wording edits" below; apply or have
  the lead explicitly record decisions before implementation. (Optional
  accuracy edit for release zip README line 161.)

**M11. Memory/budget estimates are tight and undercount worst-case caps**
- **Location:** §8.1 lines 1140–1162; §8.2 lines 1164–1184; §2.1 lines
  230–237; §4.1 line 522; §9.2 lines 1253–1299.
- **Evidence/impact:** Spec's expected update peak 430–470 KiB + `heap!(512
  KiB)` is placed "within +10..50%" but 512/470 is only ~+9%, below the
  enforced +10% floor if the high estimate holds. Bento Webnovels (similar
  custom engine + JSON + zip + views) already has code 235,936 B; Bento Apps
  with engine/views+zip/json is likely ~200–250 KiB code, so `APP_MEM=768
  KiB` (512 heap + ~240 code/rodata + 8 stack ≈ 760 KiB) has very little
  margin; `dsn check` may fail or need a larger `APP_MEM` (PSRAM allows up
  to 4 MiB). Parsed releases "≤64 apps × ~small strings ~16 KiB" ignores
  descriptions/URLs duplicated between snapshot, releases, rows and
  installed apps (64 apps × ~1.5 KiB can exceed 100 KiB). BNAS 16 KiB total
  cap silently skips cache writes once many apps/descriptions are stored
  (currently 5 apps fit). The UI is not at risk with 5–6 apps, but caps 64
  are speculative for a repo with 5 plugins.
- **Required fix:** Lower caps to realistic bounds (YAGNI; e.g. 24/32 apps,
  32 releases) or make per-entry allocation/duplication minimal; budget
  measurements must drive heap/APP_MEM (expect to raise `APP_MEM` to ≥768
  KiB/1 MiB if code measures like Webnovels); define BNAS overflow behavior
  (truncate descriptions or document cap); verify `dsn test --peaks` both
  release/test builds. Mark optional to lower caps but required to validate
  budgets before implementation locks constants.

**M12. Package verify/write details need tightening for bounds and
directory entries**
- **Location:** §5.2 lines 650–698; §5.3 lines 711–721.
- **Evidence/impact:** The spec does not explicitly say to skip the real
  ZIP `<app>/` directory entry (present in all 5 release zips; method 0,
  0 bytes, CRC 0, 24-byte extra) rather than treating it as a package file;
  does not require compressed data range to stay inside the archive/central
  directory or validate local/central name consistency; central extra/comment
  lengths must be skipped (release zips carry 24-byte extra fields); path
  validator caps `<file>` at 64 B while `MAX_PACKAGE_NAME_BYTES=128` and
  backup record names cap 64 (make consistent). Title match issue covered in
  B4. `_update.zip` cleanup covered in B6.
- **Required fix:** State explicit ZIP rules: skip optional `<app>/`
  directory entry; bounds-check central offset/size, local header offset,
  name/extra lengths, compressed range within file and before central
  directory (or at least within archive), reject overlap; allow bit-3 data
  descriptors with central sizes; require local name match or document
  central authoritative; step central extra/comment; use one file-name cap
  (64) consistently; reject duplicate normalized names.

### Minor (fix or clarify; mostly docs)

- **m1. BMP size:** §0.2 #1, §4.3, §8.1 say 7 bytes/row × 56 = 392 B for
  the cached BMP; actual 1-bit BMP row stride is 4-byte padded (8 bytes/row,
  448 B + 62 B header = 510 B). 392 B is the decoded XPUI packed buffer.
  Update text/README constants; `MAX_ICON_BMP_BYTES=2048` remains adequate.
- **m2. `User-Agent` on raw/asset fetches:** §2.1 API request replaces the
  firmware default via `HttpDownloader::request`'s UA special-case
  (`HttpDownloader.cpp:179–185`), but `downloadToFile`/`runGetSecure` adds
  caller headers after `setUserAgent` (`HttpDownloader.cpp:90–108,289+`),
  producing two `User-Agent` lines for `dsn_fetch_to_sd`. GitHub currently
  accepts duplicate UA (HTTP 200 tested), but omit the `User-Agent` header
  from raw/asset requests (firmware default is valid) or document the
  duplicate.
- **m3. `content_top`:** §7 line 933 says 104; shared `header_layout` yields
  102 for `inset_top=0`; use 102 in constants/golden prose (see M5).
- **m4. Question-mark artifacts / copy:** §3.4 lines 493–496 leaves
  `Installed ? → <new>?` before choosing `unknown`; clean the spec text and
  verify singular/plural for `1 Bento plugins`/`1 updates available` vs PRD
  exact copy. Summary line says `All up to date` left while §7.2 item 9
  replaces summary with the card; clarify which state uses plain summary.
- **m5. `.installing` probe:** §3.2 lines 410–412 says probe 1 byte "if
  present"; CrossPoint quarantines on `Storage.exists` (an empty marker also
  counts). Treat `fs_read_at >= 0` as present, matching Home
  `file_exists`.
- **m6. Conversion error deletion:** §0.1 line 36 / §4.3 lines 589–590
  should mention `CrosspointServices::imageConvert` removes an existing
  `dest` before converting and desktop removes `dest` on error; "old cache
  retained" is only true if the old cache has a different name.
- **m7. Temp cleanup paths:** explicitly delete `meta.tmp`/`icon.tmp` on all
  read/parse/conversion errors and `_update.zip` on success and every
  rollback/cancel path; state stale temp names are overwritten/removed at
  job start.
- **m8. Control chars in untrusted text:** manifest/description strings are
  clamped but not sanitized for newlines/control characters before drawing,
  notices or `xpui::describe!` fields; replace controls with spaces (like
  Home shelf rows) and treat newlines in description as spaces/line breaks
  in the wrap helper. PRD §5.14 calls descriptions untrusted plain text.
- **m9. Manifest description type:** define whether a non-string
  `description` invalidates the manifest or is ignored to fallback (PRD:
  missing/empty/invalid → `No description`; rejecting the whole manifest for
  a bad optional display field seems unnecessary).
- **m10. Discovered release caps/pagination:** GitHub `per_page=100` and
  `MAX_RELEASES=64` / `MAX_APPS=64` are sufficient today (5 releases,
  34,538 B response; 128 KiB cap has headroom). Document that >100 releases
  or >128 KiB response fall back to cache/error, and that the 64-dir/root
  listing cap can omit alphabetically late plugins (Home already has the
  same limit). Optional: cut caps for heap.
- **m11. BNAS 16 KiB cap:** if cache encoding exceeds 16 KiB (many apps with
  512 B descriptions), cache write is silently skipped; document truncation
  policy or raise cap/limit descriptions so cache remains usable as the app
  count grows (5–6 apps now ~5–8 KiB fits).
- **m12. Check error mapping:** clarify `dsn_net_request` `-4` from
  desktop/no-net-root vs device network unavailable; spec says `-4` handled
  by Wi-Fi stage first, but net request can return -4; define mapping and use
  it deliberately for the host offline golden (M4). Clarify check cancelled
  copy/state and whether cached-list cancelled shows offline banner or
  nothing.
- **m13. Icon key duplicates/cleanup:** raw cache key vs installed legacy
  key differ (duplicate BMPs for legacy folders); stale icon files are not
  pruned (documented); note cache directory growth and optional cleanup at
  startup/job end within file caps.
- **m14. DSN1 API wording:** §5.2 line 693 "API version 1 / RVC flag" should
  spell out RVC is rejected (see B3); `validate_dsn1_read` also requires
  file read at `mem_size` returns 0 (short files pass; files longer fail).
- **m15. Release ZIP fact:** §5.1 lines 634–637 / PRD §4.2 table line 161
  say every zip has `README.md`; live zips show only Bento Webnovels ships
  `README.md` (plus `device.json`, `plugin.js`); the other four contain only
  `<app>/`, `app.bin`, `<app>.png`, `manifest.json`. Package parser already
  treats files generically; fix prose (and PRD table optional).
- **m16. Focus/visual polish:** mock row checkmark is 14 px while shared
  `CHECKMARK_W/H` is 12 px (shared invariant; note intentional difference);
  `chevron_right` 16×26 verified; details identity mock uses 24 px title and
  22 px description line-height; spec matches closely.
- **m17. `tests/unit` deps:** root workspace `[workspace.dependencies]` must
  include `dessen-data` (and `dessen-ui` if pure modules use it) for
  `dessen-data.workspace = true` in `tests/unit/Cargo.toml`; existing
  Webnovels workspace lacks `dessen-data` so don't copy its Cargo.toml
  blindly. Add `miniz_oxide` as specified.
- **m18. Notice/self notice precedence:** §6.2 mixed failure + self updated
  uses `Updated M · K failed.` over the reopen notice; confirm PRD accepts
  (PRD §5.11 says self notice on completion; §5.7 says counts on partial
  failure; chosen precedence is sensible, document as decision).
- **m19. Timestamp/labels:** define `is_fresh`/age behavior when clock moves
  backwards and `last_checked == 0`; spec says unknown timestamp only after
  fresh success; ensure cached list with unknown timestamp label uses
  `Last checked unknown` matching PRD wording. Verify `dsn test` fixed
  clock epoch against fixture `last_checked` values (existing fixtures use
  1763974800 for 09:00 UTC; spec says 16:00 UTC — confirm dsn's fixedNow
  before building cache fixtures).

## Verification notes (source claims checked)

Verified against local checkouts/live remote on 2027-01-01:

- **ABI/XPUI system (`xpui-backends bd89782` dessen `system.rs`; CrossPoint
  `develop c6c3ef2` `CrosspointServices.cpp`, `DessenAppActivity.cpp`,
  `HttpDownloader.cpp`, `PluginLocations.h`; dessen `0a77ec1` docs/ABI):**
  - `dsn_fs_read/read_at/write/delete/list/app_dir`: signatures and
    semantics hold. `fs_list` newline entries, trailing `/` dirs; device and
    host return `-3` on buffer too small; `fs_read_at` returns 0 at/past EOF
    and `-2` on missing; `fs_write` opens `O_RDWR|O_CREAT|O_TRUNC` and fails
    on missing parent (no mkdir; confirmed SDK `SDCardManager.cpp:685–691`);
    `fs_app_dir` returns running plugin folder on device and `/app` on
    desktop host; no mkdir/rename/install calls exist.
  - `dsn_fetch_to_sd`: `.part` staging + replace on success; 401/403 →
    `DSN_ERR_DENIED`; Back/Home cancel returns `DSN_ERR_CANCELLED`, no file
    kept, queued Back delivered as event (`stop` lambda in
    `CrosspointServices.cpp:759–786`; desktop mirrors in
    `Session.cpp`); no parent creation on current develop; max transfer
    size is ~2 GiB, not the spec caps (M3). `dsn_net_request`: buffer
    layout `{u16 status BE, u16 skip=0, body}`, return body length, any
    status answer, no response headers, no cancel polling (`request`
    without `shouldAbort`); `User-Agent` replaced for net requests but
    duplicated for `fetch_to_sd` (m2).
  - `dsn_wifi_connect`: wrapper flushes/network sign; device returns 0/-4
    (no saved cred)/-2 timeout; desktop always 0 (no failure injection, M4).
  - `dsn_image_convert`: targetWidth = height*0.6, targetHeight = height;
    square 64×64 source at height 56 gives 56×56 (also 32→32); real BMP is
    510 B due to 4-byte row padding (m1); stages `.tmp`, removes existing
    dest first and removes dest on error; converter picks decoder by
    extension (B1).
  - `dsn_time` Unix seconds (`timeNow`), `dsn_clock` 8-byte local time,
    `dsn_battery` percent + power byte, `dsn_device` inset bytes 8–9
    (matches existing Home/Stats), `dsn_keystore` exists but is unused.
  - CrossPoint plugin roots/quarantine/version rules match
    `PluginLocations.cpp/.h`; `.installing` uses `Storage.exists`.
  - `xpui-dessen run/settle` first paints frame then tick/settle; wrappers
    flush owed frames (`OWED`); `flush_painted` is Popup::show clipped, not
    owed-aware; desktop `Session` holds frame after Back-cancelled download
    and delivers Back event next (supports `swallow_back_once` design).
  - XPUI `Renderer::draw_image` bit-0-ink-only black, no scaling, no white
    ink; `Pen::image` same; `draw_settings_gear` white-run workaround
    exists; `draw_refresh_icon` hardcodes black (B2).

- **Releases/network (live `gh api` + downloads to `/tmp/opencode/review`):**
  - 5 releases, `per_page=100` response **34,538 B**, assets exactly one
    each `bento-*-bento-*-v*.zip`, sizes 37,966–187,754 B; all drafts false,
    prereleases false; tags `bento-*-v0.2.0/0.3.0/0.6.0`.
  - Raw `.../bento-home-v0.3.0/plugins/bento-home/app.json` HTTP 200 400 B;
    raw icon HTTP 200 143 B; release asset download 200 102,181 B.
  - ZIPs: top-level `<app>/` directory entry + flat files; methods 0/8; 24
    B extra fields; no encryption/ZIP64; app.bin uncompressed max 251,252 B
    (<384 KiB); all ZIPs <512 KiB. **Only Webnovels ZIP has `README.md`,
    `device.json`, `plugin.js`**; other 4 have `<app>/`, app.bin, icon,
    manifest.json (m15). App.bin header mem values: firmware 112128, home
    222016, library 360320, stats 72624 (mod32 16), webnovels 3461072
    (mod32 16), api 1, entry 16 (B3).
  - PR #4976 open (Katie), issue #9 open; repo public.

- **Shared crates/plugins:**
  - `dessen-data`: `json::parse_object`/`decode_string` (UTF-8 boundary
    clamping, 12-depth), `json::stream::{Parser, SliceRead, ReadAt}`
    (256 B chunks, 128 KiB MAX_BYTES, key 64 for caller, internal 32 for
    skipped objects; current GitHub keys max 20), gzip raw-deflate reader,
    `hash::fnv1a_update`, `fmt::push_u32` all exist as cited.
  - `dessen-ui`: `ProgressModal`/`ProgressModalData`/`ProgressStep` fields
    and eyebrow format match (`Updating · Plugin 1 of 3` from index 0,
    total>1); header geometry/`draw_header`/`MARGIN=20`/`MIN_TOUCH=56`
    match, `content_top=102` not 104; glyph `draw_refresh_icon` exists but
    no ink param; `chevron_right(rect, ink)`, `draw_checkmark` (12 px),
    `outline_rounded`, `wrap_two_lines`, `Buf`, `progress_fill`,
    `flush_painted` exist. Bento Home settings/snapshot A/B patterns,
    `parse_manifest`, `validate_dsn1_read`, `parse_folder_listing`,
    `decode_bmp`/`try_cache_name` and app icon pipeline verified.
  - `miniz_oxide 0.9.1` with `default-features=false, features=["with-alloc"]`
    is already used by Library/Webnovels; Library `series.rs` uses
    `inflate::core::{DecompressorOxide, decompress, inflate_flags}` and
    Webnovels `zip.rs` has CRC32 table pattern; raw-deflate availability
    holds.
  - Host fixture convention: `fs=fixtures/<case>` maps `<case>/app` to
    `/app` (own app dir), `<case>/plugins/<app>` to `/plugins/<app>`,
    `<case>/.crosspoint/...`, `<case>/.plugins/...`; net fixtures map
    `<host><encoded path>` with `.status` / `.require` / `.stall`; desktop
    `wifiConnectStart` always 0 (M4).

- **Not verified / limitations of this review:**
  - Did not run emulator or hardware: real Wi-Fi/TLS/GitHub rate-limit
    behavior, SD/FAT power-loss durability, e-ink focus/ghosting, actual
    device icon conversion output, and real `dsn_fetch_to_sd` maxBytes/card-
    full behavior remain implementation/emulator/hardware QA.
  - Did not build `plugins/bento-apps` (no plugin code exists yet); budget
    numbers are estimates (M11).
  - Did not independently inspect the `dsn` CLI source for its fixed test
    clock epoch; spec's stated "2025-11-24 16:00 UTC" should be confirmed
    against fixture `last_checked` values before generating cache fixtures.
  - Did not verify icon cache naming hash collisions beyond source scheme;
    FNV-1a-64 scheme matches Home.

## Required PRD wording edits (doc-only, lead to approve)

1. **Icons 32→56 and details 64→56 (or keep 64 with a second cache/draw):**
   - PRD §5.6 line 429: identity icon "64 px" → "56 px" (or change spec to
     provide 64; mock CSS currently 64).
   - PRD §5.9 lines 533–534: "32×32 1-bit BMP" → "56×56 1-bit BMP".
   - PRD §5.9 line 545: "Details uses the same icon in its 64 px frame" →
     "Details uses the same icon in its 56 px area of the 72 px frame" (if
     56 resolution accepted).
   - PRD §7 line 755: "32×32 ... ~132 B each" → "56×56 ... ~510 B BMP
     (~392 B decoded) each".
   - PRD A12 line 912: "cache 32×32 BMP" → "cache 56×56 BMP".
   - PRD §4.2 line 390 is already 56 px display from 64×64 asset; if asset
     stays 64 and cache 56, clarify "converted/cached 56×56".
   - Mock README/screenshot notes: detail icon 64→56 if accepted; note
     mockups are illustrative.
2. **Card-full notice:** PRD §5.12 lines 622–625 and §5.13 table line 668
   and §8 item 10 line 843–847: remove the special `Card full — ...` copy
   variant and "card-full/rollback path"; always use generic
   `Couldn't update Bento X. Old version kept.` (API returns `DSN_ERR_IO`
   for full and other write failures).
3. **Rate limit reset time:** PRD §5.13 line 654: remove "Try again in about
   N minutes" / reset-info alternative; use body `Try again later.` for
   403/429 (no response headers in ABI).
4. **HTTP validator:** PRD §7 lines 750–753: remove "plus optional HTTP
   validator for the releases call" (no response headers/ETag/If-None-Match
   via ABI; checks always full GET with 10-minute freshness).
5. **Metadata refresh retry wording:** PRD §5.9 lines 536–540 / §7: clarify
   that a failed raw metadata/icon fetch is a missing cache entry and is
   retried on the next successful check; cache entry includes metadata
   validity (ties to B4).
6. **Accessibility/details copy decision (if spec aligns):** PRD §6 lines
   729–734 requires rows expose versions/state + `opens="Plugin details"`
   and details Update accessible name includes title; either add those to
   the spec or adjust PRD wording. (No change needed if spec is corrected.)
7. **Optional accuracy:** PRD §4.2 table line 161 says every release ZIP
   contains `README.md` (only Webnovels currently does); update table to
   list optional files. No product behavior change.

## Strengths / completeness summary

- Correctly narrows MVP to update-only/self-update and explicitly keeps
  install code out (issue #9), avoiding speculative folder-creation APIs.
- Strong source grounding: ABI calls, update transaction, error mapping,
  JSON/cache/BMP reuse, shared chrome/modal and build conventions mostly
  match the actual codebase and live releases; the few mismatches are
  concrete and localized (found above).
- Well-specified safety direction: verify-before-write, backup/rollback,
  `.installing` quarantine, bounded ZIP parser/caps, config/token
  preservation, self-update last/no-marker/reopen notice, cached list
  fallback and no downgrades.
- Good test/QA plan (unit matrix, fixture tree, 11 mock states, inspect
  markers, emulator/hardware checklist, deterministic network/clock), with
  the host-harness feasibility gaps in M4/progress-single needing correction.
- Scope is appropriately minimal; the main over-engineering candidates are
  the high caps (64 apps/releases, 16 KiB BNAS silently disabling cache) and
  the broad arbitrary-package-file acceptance; tightening those reduces both
  memory risk and the B5 data-loss surface.

---

## Recheck (round 2)

Reviewed the revised `TECH-SPEC.md` (1344 lines), revised PRD
(`docs/design/prd/bento-apps.md`, 944 lines), revised mockup HTML/README and
re-captured PNGs. No spec/PRD/mock/code files were edited by this review.

### New verdict

**PASS WITH REQUIRED FIXES**

All six original blockers have been substantively fixed and the architecture is
implementation-ready. Two remaining required spec fixes (R1, B6 cleanup
ordering/delete semantics; R2, release-scan cap) are small localized edits and
must be applied before implementation starts; remaining items are minor
documentation/clarity edits (no re-litigation of style).

### Original findings status

| ID | Status | Recheck evidence |
|---|---|---|
| **B1** raw icon extension | **Resolved** | §2.3/§4.3 now download to `<app_dir>/rawicon.<ext>` with validated lowercase source extension, convert 56, delete on all paths; §0.1 records converter extension/removal behavior. |
| **B2** white icon/refresh/back | **Resolved** | Focused row uses white rounded tile behind black icon (§0.2 #2, §4.3, §7.2); local `draw_refresh_icon_ink(..., Ink::White)` helper (§7.1); focused Back black square + `draw_back_arrow(..., Ink::White)`; PRD §5.5/§5.9 and mock README/CSS/PNGs updated. Minor geometry/fallback-glyph clarities in R3. |
| **B3** DSN1 alignment | **Resolved** | §5.2 requires `mem_size % 16 == 0`, `32..4 MiB`, RVC rejected, `api == 1`, entry/EOF rules, and real vectors Stats 72624 / Webnovels 3461072 / Home / Firmware / Library. §9.1 tests them. |
| **B4** metadata/icon validity | **Resolved** | BNAS v1 adds `meta_version`/`meta_ok`/`icon_version`/`icon_ok` (§4.1); retry rules §2.3/§4.2; title check only with authoritative same-version metadata or non-empty rule (§5.2); PRD §7/§5.9/A12 updated. Minor icon-name condition in R4. |
| **B5** package allowlist | **Resolved** | §5.2 explicit allowlist (`manifest.json`, `app.bin`, manifest icon, optional README/device.json/plugin.js/config.json preserve-only), rejects private/cache/backup/temp/`token.json`/arbitrary; self hard-protection §5.5; PRD §5.12 allowlist updated. |
| **B6** commit/recovery/cleanup | **Partially resolved — remaining R1** | `.done` marker, marker-aware recovery, never rollback committed, `_update.zip` on all paths added (§5.3–§5.5, failure matrix). Remaining hazards: deletion ordering `.done`/record, missing-file delete semantics, partial `.done` content (R1). |
| **M1** recovery order | **Resolved** | §1.1 new() order step 4 recovery before scan; §4.4 repeats same order. |
| **M2** local icon schedule/510 B | **Resolved** | §4.3 local conversion queue after first frame/after updates for missing/invalid cache; 510 B BMP / 392 B decoded; converter dest removal acknowledged; §1.1 step 7 enqueues; PRD §5.9/A12 updated. |
| **M3** transfer caps | **Resolved** | §5.2 `asset.size` precheck + post-check with documented residual; §2.3 raw icon post-check; §0.1 kPending-1 note; PRD/§10.4 residual recorded. |
| **M4** host test hooks | **Resolved (minor test-plan gap R5)** | `.no-wifi`, `.hold-write` added §7.5/§6.2; self fixtures under `app/` §3.2/§9.2/§5.5; progress-single uses `.hold-write` §6.2/§9.3. Offline Retry same-walk marker persistence noted in R5. |
| **M5** icon 56/details/content_top | **Resolved** | PRD §5.6/§5.9/§7/A12 and mock CSS/README updated to 56 px/72 frame; §7 header states shared `content_top=102` vs mock CSS 104; detail PNGs 960×1600 inspected. Minor tile geometry mismatch in R3. |
| **M6** inspect/focus | **Resolved** | Rows include installed/latest/state/`opens="Plugin details"`; details Update describe label `"Update Bento Library"` with `label="Update"`; initial detail focus Back; focused Back visual and descriptions defined (§7.1/§7.4/§7.5). Minor PRD Confirm wording in R3. |
| **M7** initial root focus | **Resolved** | Lead decision implemented §0.2 #3, §7.5: first Update row → first navigable row → Retry → Refresh; mock `updates.png` focused first update row matches; tests updated §9.3. |
| **M8** job timing/flush/icon stages | **Resolved (minor stage-clarity R6)** | §6.2 explicit one-tick-ahead timing contract, network wrapper flush vs `flush_painted` CPU stages, `.hold-write`; §6.1 icon stages; Back during Connect noted. Stage enum vs flow wording minor in R6. |
| **M9** swallow/notices/retry | **Resolved (minor wording R3)** | Notice/banner clear rules + exact strings §1.2; Retry ColdLoading §1.2; raw fetch cancel sets `swallow_back_once` §2.3/§6.1/§6.2/§6.4. No-cache cancelled wording still has a question artifact (R3). |
| **M10** PRD/doc edits | **Resolved, with minor stale PRD text (R3)** | PRD icons 56, no card-full variant, rate-limit `Try again later.`, no validator/ETag, metadata retry, allowlist, release ZIP fact, banners, inspect rows all updated; PRD §5.12/§5.11/§6 commit/Confirm leftovers noted R3. |
| **M11** memory/caps/budget | **Resolved (new cap issue R2)** | Heap release 768 KiB / inspect 528 KiB, stack 8192, APP_MEM 1.25 MiB; caps 24/32; BNAS 32 KiB (worst-case 24×1107 B + header/footer ≈26.6 KiB fits); measurement plan retained. `MAX_RELEASES=32` new issue R2. |
| **M12** ZIP bounds/roles | **Resolved** | §5.2 skips `<app>/` directory entry, checks central/local names, extra/comment lengths, data range ≤ central offset, methods, CRC, bounds, consistent 64 B file-name cap; tests listed §9.1. |
| **m1–m19** | **All resolved or acknowledged** | m1 510/392 B; m2 no UA on raw/asset; m3 content_top 102; m4 plural/unknown/no summary duplicate; m5 `.installing >=0`; m6 converter deletion; m7 temp cleanup all paths; m8 control sanitization; m9 optional description; m10 caps/documented limits; m11 BNAS 32 KiB fit; m12 error mapping/banners; m13 stale icon keys; m14 RVC wording; m15 ZIP README fact; m16 12 px checkmark; m17 workspace dessen-data; m18 notice precedence; m19 freshness clock labels/epoch watch. |

### New findings (round 2)

**R1. B6 not fully resolved: delete semantics and committed cleanup ordering
can still roll back a committed update or stick cleanup [Major, required before
implementation]**
- **Location:** §5.3 lines 674–701; §5.4 lines 710–720; failure matrix line
  754–757; §5.2 line 583.
- **Evidence/impact:**
  1. `dsn_fs_delete` returns `DSN_ERR_IO` when the path does not exist
     (CrossPoint `Storage.remove` false; desktop `unlinkat` ENOENT -> IO).
     The revised text checks every cleanup delete (`dsn_fs_delete == 0`) on
     `_update.zip` for all paths, including precheck/download-failure paths
     where the stale zip was already deleted at job start or the download kept
     no file, and on the `.installing` marker in uncommitted recovery when a
     crash happened between record write (step 2) and marker write (step 3).
     Treating an already-absent file as a failure causes cleanup-pending/retry
     loops. Marker deletion in uncommitted recovery must probe the marker and
     treat absent as removed (committed recovery already conditions on
     presence).
  2. Committed cleanup and committed recovery list "delete record, backup
     files, `.done`, `_update.zip`" as checked deletes but do not forbid
     continuing to delete `.done` if record deletion fails. If `.done` is
     removed while a `bak-*.rec` remains, the next launch sees a record without
     `.done` and treats it as **uncommitted**, restoring old files/rolling back
     a committed update (contradicting the invariant "never roll back
     committed"). Require: delete/confirm record absent first; if record delete
     fails, keep `.done` (and stop); `.done` is deleted last (after record is
     gone), never while a record remains. Apply to both §5.3 step 7 and §5.4
     committed recovery.
  3. `.done` semantics are presence-only; a failed `.done` write in step 5
     can leave an empty/partial `.done`. If rollback then fails midway, the
     next launch sees `.done` and treats mixed/partially restored files as
     committed. Require `.done` content validation (exact `b"1"`) and deletion
     of any partial `.done` on failed write/rollback; invalid/empty `.done`
     must be treated as uncommitted.
- **Required fix:** Add the above ordering/content/absence rules to §5.3/§5.4
  (and the failure matrix bullet for cleanup), and test them in `backup`
  unit tests/fixtures (record-delete failure keeps `.done`; absent zip/marker
  delete is success; partial `.done` -> uncommitted).

**R2. `MAX_RELEASES = 32` can drop the latest release of an older app once the
repo has more than 32 releases [Major, required; one-line fix]**
- **Location:** §2.1 line 230; §2.2 line 276; §8.1 line 1061; §2.1 line 255
  wording.
- **Evidence/impact:** GitHub returns releases newest-first (`per_page=100`).
  The spec caps parsed releases at 32 (and also says ">100 releases:
  TooBig/parse caps → Unexpected error", though the request only returns 100
  and extra releases should be ignored/cached). With 6 Bento plugins releasing
  a few versions each, an app whose last release is older than the 32 newest
  releases would disappear from Updates/Available (violating PRD §5.1/§8:
  latest stable release per app; 100% of installed plugins with a newer
  stable release appear in Updates). Current repo has 5 releases, so today
  works, but this is a correctness cliff soon.
- **Required fix:** Raise/remove the release parse cap to cover `per_page=100`
  (e.g. `MAX_RELEASES=100` or stream all 100 while retaining latest per app
  ≤24/32 apps; memory impact negligible because only latest per app is
  stored). Clarify that the 100-release response cap is a page-size limit and
  extras beyond `MAX_APPS` are ignored, not an error; update cap tests.

**R3. Minor specification/PRD/mock cleanup (non-blocking but fix before docs
lock)**
- §5.3 step 4 has a wrong cross-reference: "failure → rollback (§5.4 step 4)"
  — rollback rules are in §5.3 `Rollback/commit rules`, not §5.4 step 4
  (invalid/unknown files).
- §5.3 step 7 retains an unresolved copy question ("with cleanup pending
  note? Use generic cleanup-pending notice..."), and failure matrix line 755
  has "(or self reopen + cleanup pending)". The new strings `Couldn't finish
  updating Bento X. It will finish next launch.` and `Updated Bento X. Cleanup
  pending.` are not in PRD §5.13 or §5.11. Pick exact strings/PRD wording (or
  reuse existing failure copy) and remove the question.
- §2.4 lines 336–339 still has the drafting question "no-cache returns to Idle
  error?" and introduces `Check cancelled` / `Try again.` copy not in PRD
  §5.13; clean the question and add the copy to PRD (or map to existing
  error copy).
- §7.2 lines 911–915 leave the all-good white checkmark unresolved
  ("local white strokes or shared checkmark?... use two white thick lines ...
  or draw_checkmark 12 px; spec: ... ~24 px box; mock 26"); §7.2 line 938 has
  "relative y approx 120..? (content_top + 118 first row; exact per
  constants)". Choose one deterministic geometry (e.g., local 3 px white
  checkmark in a 24/26 px box; row y = summary/button/caption/notice
  constants) so golden/layout code doesn't guess.
- Focused tile geometry is inconsistent across spec/mock: §0.2 #2 says
  "radius 8, 56×56", §4.3/§7.2 say `Rounded(6)` white fill inset -2 around
  56×56 (=60×60), mock CSS uses white `.icon` 56×56 with radius 10. Pick one
  (suggest 56×56 radius 8 matching mock placement) and specify focused
  fallback-glyph treatment (white glyph on black vs black glyph on white
  tile) so glyph rows match icon rows.
- §7.1/§7.4: focused details Back description is emitted in addition to
  shared `draw_header`'s unfocused `button "Plugin details" role=back`, and
  shared header still draws black arrow before overdraw; specify whether the
  custom HeaderChrome suppresses/replaces the shared back report or accepts a
  duplicate `focused` report.
- PRD stale commit/Confirm wording: PRD §5.12 lines 618–645 and §5.11 lines
  580–592 still describe unconditional "restore backup if backup + marker" and
  "self-update recovery restores backups when possible", and step 3
  "remove marker and delete backup" without the `.done` committed/no-rollback
  rule; update product wording to match committed-never-restored + cleanup.
  PRD §6 line 466–467 "Confirm activates Update" is stale now that details
  initial focus is Back (should say Confirm activates focused control; Back
  pops, Update starts update). PRD §5.3/§6 no-cache cancelled copy absent as
  above.
- §2.3 line 299 icon refresh condition "or `icon_name` empty" reads as
  "refresh when empty" although no icon URL exists then; it should be "and
  non-empty `icon_name`". Also state that `cached BMP missing` is checked
  against the cache key computed from the current `icon_name`/version (or
  store the icon name with validity), so a metadata icon-name change triggers
  a refetch per PRD §5.9 even when `icon_version == latest_version`.
- §6.2/§6.3 stage naming: `JobStage` includes `Commit`, but flow step 2 puts
  `.done`, marker removal/cleanup inside `Write`; define which stage owns
  `.done`/marker removal/cleanup (and thus which CPU stages call
  `flush_painted` and the `.hold-write` park point).
- §9.3 offline walk says `.no-wifi` + no cache → error + Retry "with good net
  fixture switches skeleton then list"; the `.no-wifi` fixture file (like
  `.no-location`) is not defined as consumed/one-shot, so Retry would still
  force NoWifi. Define `.no-wifi` as consumed on first forced connect/check
  (inspect-only) or split into separate error walk + recovered walk/fixture;
  §9.3 also leaves metadata/icon retry "first failure then success? use two
  forced fixtures/walks or unit" as an open question—pick unit-test approach
  or deterministic fixture pair.
- §5.3 line 662 "existing file larger than 384 KiB aborts" still needs the
  one-byte probe at offset 384 KiB (no stat API; `read_at(cap,1)!=0`) for
  local backup sizing; mention explicitly in device edge.

### PRD and mockup check

- **PRD wording edits applied:** icons 56×56 (BMP 510/392 B), focused white
  rounded tile, generic write-failure copy (no card-full variant), rate-limit
  `Try again later.` without reset time, no HTTP validator/ETag, metadata/icon
  failure retry, package allowlist, release ZIP contents (only Webnovels has
  README/device.json/plugin.js), exact cached banners, rows
  `opens="Plugin details"`, details `Update <title>` accessible label
  (`Update Bento Library` example), 56 px details frame, details initial
  focus Back/Update focus, root initial focus. No stale 32×32/64 px/card-full
  variants remain in PRD. Remaining stale PRD text for committed `.done`
  recovery and details Confirm wording listed in R3 (doc-only).
- **Mockups:** all 11 PNGs are **960×1600** (verified by header parse).
  Inspected `updates.png` and `details-update.png`: focused Bento Home row
  shows solid black card with white rounded tile behind black icon (no
  inverted/white-ink artifact), white chevron; details Bento Library shows
  56×56 icon centered in 72×72 frame with 2 px outline, title/status/versions
  and primary Update; visually sane and consistent with revised specs.
  `index.html` CSS detail icon 56 px, focused `.icon` white background; README
  notes updated. Minor CSS/spec tile radius/size difference noted in R3.

### Implementation readiness

Implementation **may start after R1 and R2 are corrected in TECH-SPEC.md**
(both are localized spec edits) and the doc/copy clarifications in R3 are
folded in or explicitly accepted. No architectural or source-verified blocker
remains; B1–B5 and M1–M12 are resolved. Host-feedback points (fixed clock
epoch, device icon conversion output, memory peaks) remain as explicitly
documented implementation watch items, not spec blockers.
