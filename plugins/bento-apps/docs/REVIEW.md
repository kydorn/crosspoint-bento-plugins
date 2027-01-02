# REVIEW — Bento Apps Phase 3 implementation

Independent implementation review of `plugins/bento-apps/` (update-only MVP)
against the accepted `docs/TECH-SPEC.md` (1510 lines, implementation notes),
approved PRD (`docs/design/prd/bento-apps.md`), 11 approved mockups, and
`docs/SPEC-REVIEW.md` decisions. No plugin code, tests, goldens, PRD or spec
were modified by this review; only this file was added.

## Verdict

**PASS WITH REQUIRED FIXES**

The implementation builds, passes all reported gates, keeps update-only scope,
and is generally well-structured: pure host-tested modules, fallible
allocations, bounded archive/cache parsers, checked update transaction with
`.done` validation/cleanup ordering, no install code, no unsafe, and measured
budgets within the repo's rules. Required fixes are still needed for a core
cold-start discovery bug, recovery record path validation, recovery notice
classification, metadata/icon fallback, root-list scroll/focus behavior, and
test coverage of several explicitly planned risk-matrix branches.

## Verification results (run independently from `plugins/bento-apps/`)

| Command | Actual result |
|---|---|
| `dsn check` | `0 problems, 0 warnings`; 44 walks each with golden; asks 983,680 B, code 181,368 B, heap_peak 540,840 B, stack_peak 7,104 B; `heap!` 786,432 B (**45 % over** peak, within 10–50 %); `stack!` 8,204 B (**15 % over** peak, within 10–50 %) |
| `dsn build` | Exit 0; `card 189,096 B`, `app.bin 188,704 B`, PSRAM boards ok / non-PSRAM boards rejected as declared. `build/plugin/bento-apps/` = `app.bin` 188,704 B + `bento-apps.png` 147 B + `manifest.json` 293 B (manifest content matches `app.json`); ready for later upload |
| `dsn test` | `screen tests: 44 walks, 0 failed (tolerance 1 px)`; 36 golden `.png` + 36 `.elements` counted; `build/screens.html` written |
| `dsn test --peaks` | Exit 0; max heap **540,840 B** of 786,432 B (`update-all-success @Update all (3)`), max stack **7,104 B** of 8,204 B (`progress-single`), 16,547,482 instructions in one step; per-screen maxima App 540,840/7,104, Details 16,080/2,276 |
| `dsn report` | `app.bin 188,704 B`, card 189,096 B, asks 983,680 B (960.6 KB of 4,194,304 B), code 181,368 B, constants 7,330 B, data 4 B, zeroed 786,772 B, stack 8,204 B; PSRAM boards ok, X3/X4 unsupported (requires psram) |
| `cargo fmt --check` | Exit 0 |
| `cargo clippy --release -- -D warnings` | Exit 0 |
| `cargo clippy --release --features inspect -- -D warnings` | Exit 0 |
| `(cd tests/unit && cargo fmt --check)` | Exit 0 |
| `(cd tests/unit && cargo clippy --all-targets --locked -- -D warnings)` | Exit 0 |
| `(cd tests/unit && cargo test)` | `15 passed; 0 failed` (unit tests via `#[path]` modules) |
| `dsn test --standards` | Exit 0; reports only generic `[bar]` geometry findings (`bar 34 px tall, starts y=45`, etc.) from the shared custom Bento header; consistent with existing Bento plugins using shared chrome |

No unintended files outside `plugins/bento-apps/` were changed by these runs
(only ignored `build/`/`target/` outputs inside the plugin).

## Findings

### Blocker

**B1. A successful check does not rescan installed plugins, so cold-start
self-update and newly discovered installed apps are misclassified**
- **Location:** `src/screens.rs:158-170` (apps list built only from old cache),
  `src/screens.rs:784-798` (check success rebuilds rows from stale
  `self.installed`), `src/discovery.rs:274-295` (direct own candidate requires
  `apps` to contain `bento-apps`), `src/screens.rs:519-537` (`rescan_installed`
  exists but is called only after jobs).
- **Evidence/impact:** `new()` scans installed apps using only the cached
  snapshot's app keys. On a cold launch (no BNAS cache) or when the cache lacks
  a new release/self entry, `apps` is empty or stale:
  - the direct own candidate is skipped (`apps.iter().any(|a| a ==
    "bento-apps")` false), and root scan skips `own_dir`, so Bento Apps itself
    is not an installed row;
  - a newly published/installed Bento app not in the cached list is not
    matched by `discovery::scan` (only the hardcoded known-app list is used);
  - after `run_check` succeeds, `self.installed` is not rescanned, so
    `rebuild_rows(true)` shows self (or the new app) as **Available / Not
    installed** instead of installed/update. On the first launch of Bento Apps
    after its release exists, self-update is therefore unavailable; only a
    second launch (now cache includes `bento-apps`) works. This violates PRD
    acceptance 4 (self-update works with only Bento Apps installed; first
    launch/self row) and auto-discovery of newly installed apps.
- **Required fix:** After a successful check, set `self.cache = Some(snapshot)`
  (or pass its app keys), call `rescan_installed()` before `rebuild_rows` and
  update `self.installed`/incomplete notices/app_dir; use the same fresh scan
  for the post-check list. Add a cold/no-cache walk with only Bento Apps (and
  self release) installed, and a walk where an installed app is missing from
  the old cache.

**B2. Backup record file names are not validated on decode/recovery, allowing
writes/deletes outside the target folder**
- **Location:** `src/backup.rs:223-286` (`decode_record` accepts any non-empty
  UTF-8 `RecordFile.name` ≤64), `src/backup.rs:463-518` (`rollback`/`restorable`
  build `join(&target_dir, &file.name)`), `src/backup.rs:553-557` only checks
  `target_dir` with `valid_target_dir`.
- **Evidence/impact:** `encode_record` comes from the app, but records live on
  user SD and FNV-1a-64 is only an integrity check, not authentication. A
  crafted/corrupt record with a valid checksum and `target_dir =
  "/plugins/foo"` plus `file.name = "../../../something"` (or `/...`, `.`
  components, `.installing`, etc.) makes recovery/rollback write backup bytes
  or delete paths outside the approved target folder. This breaks the PRD's
  "never writes outside the target existing plugin folder" guarantee.
- **Required fix:** Validate every record file name in `decode_record` (safe
  single-component package file name matching the allowlist/name rules,
  rejecting `/`, `\`, `.`/`..`, leading dot, control/space, >64) and reject the
  record if any entry is invalid; test traversal/control/dot names.

### Major

**M1. Recovery failures/cleanup-pending are reported as "Incomplete install —
reinstall from Plugin Hub"**
- **Location:** `src/screens.rs:141-156` maps every `recover().failed` entry to
  `model::incomplete_notice`; `src/backup.rs:569,575,582,598` push
  `rec.target_app` for committed marker/cleanup failures and corrupt records
  as `"record"`; `src/model.rs:389-394` hardcodes the reinstall copy.
- **Evidence/impact:** A committed update whose cleanup delete fails (or whose
  marker removal fails on recovery) is fully committed and, once marker is
  gone, appears usable/Up to date, yet `new()` displays `Incomplete install:
  Bento X — reinstall from Plugin Hub`. A corrupt record shows `Incomplete
  install: plugin update — reinstall from Plugin Hub`. This is misleading and
  contradicts spec §5.4 (only leftover `.installing` with no valid record is
  an incomplete install; committed cleanup never rolls back). Scenario
  `recovery-committed` has no failure and does not catch it.
- **Required fix:** Make `RecoveryResult` distinguish restored/quarantined
  incomplete installs from committed cleanup-pending/marker-retry states (and
  corrupt records); only genuine incomplete/quarantined plugins use the
  reinstall copy; cleanup-pending should stay quiet or use the cleanup-pending
  wording; use target app/folder label when known. Add walks for
  cleanup-pending/marker-removal-failure/corrupt-record startup.

**M2. Update-all Wi-Fi connect failure produces `Updated 0 · N failed.` instead
of the specified failure notice**
- **Location:** `src/job.rs:314-333` (`run_connect` for `!single` sets
  `failed = self.total(); succeeded = 0; finish_done()`), `src/model.rs:328-342`
  (`update_all_notice` emits `Updated 0 · N failed.` when `failed > 0`).
- **Evidence/impact:** Spec failure matrix row `Wi-Fi connect fails` requires
  `Couldn't update Bento X. Old version kept.`; stage flow says Connect failure
  ends job with update failure notice. From a cached offline list (check
  failed, `wifi_ready=false`), tapping Update all with no saved Wi-Fi shows
  `Updated 0 · 3 failed.` — no explanation, and counts plugins as failed even
  though nothing was attempted. No walk/fixture covers Update-all Connect
  failure (desktop Wi-Fi always succeeds; `.no-wifi` only uncached single
  error). 
- **Required fix:** On Connect failure for Update all, use the failure notice
  (single target title if one, or generic `Couldn't update … Old version
  kept.` / an agreed Update-all Connect copy), keep failures/succeeded counts
  consistent with rows, and add a cached-offline `.no-wifi` Update-all test.

**M3. Metadata/icon failures lose prior cached display data and can mark
incomplete metadata authoritative**
- **Location:** `src/model.rs:195-215` (`Row.icon_cache`/`description`
  selection ignores preserved `cached.icon_cache`/old description when
  `icon_ok`/`meta_ok` false), `src/screens.rs:686-721,745-778` (metadata parse
  accepts missing title/icon, sets `meta_ok=true`, `icon_name` can become
  empty; old `icon_cache` retained in snapshot but unused by `build_rows`),
  `src/screens.rs:326-368` (`enqueue_raw_icons` skips empty icon name).
- **Evidence/impact:** PRD §5.9/spec require keeping a previous cached icon if
  a new fetch/conversion fails, and carrying old display fields on metadata
  failure. On a new version whose raw icon fetch fails (or whose metadata has
  no icon), `build_rows` sets `release_icon=false` and falls back only to a
  local installed cache (available apps lose their previous cached release
  icon and show the glyph); old cached release description is ignored when
  `meta_ok=false`; a valid JSON metadata object with `{"title":"X"}` (no icon)
  sets `meta_ok=true` with empty `icon_name`, so later checks consider metadata
  authoritative and never retry/refetch the icon. Raw metadata `id` is also
  not checked against the release app; if title/icon were wrong, package title
  validation uses it.
- **Required fix:** Require/validate title + icon (and matching id) before
  marking metadata authoritative, otherwise preserve prior `icon_name`/
  `icon_ok=false` so retry occurs; fall back to a readable prior cached icon
  and carried description when `icon_ok=false`/`meta_ok=false`; add unit tests
  for icon-failure fallback, missing-icon metadata retry, and old icon-name
  change.

**M4. Root list scrolling can move the focused row off-screen (focus not
always visible; `many-scroll` golden shows clipped focus)**
- **Location:** `src/screens.rs:437-470` (`scroll_limit`/`ensure_row_visible`
  use a fixed `screen_h - 288` and row index * pitch ignoring header/
  caption/notice offsets), `src/screens.rs:1007-1015` (Page keys scroll without
  moving focus), `src/screens.rs:1265-1278` (swipes scroll without focus),
  `src/views.rs:572-580,843-855` (viewport clip); `tests/golden/bento-apps/
  many-scroll.png` / `.elements`.
- **Evidence/impact:** `many-scroll` after two swipes shows a partial/clipped
  row fragment under the empty card while the focused first row (Bento Clock)
  is off-screen, so focus is not visible. PRD §6/§7.5 require visible focus
  and list scrolling; `ensure_row_visible` isn't used for scroll actions and
  its viewport math does not match the rendered layout (captions/notices/
  empty card/list viewport).
- **Required fix:** Keep focus visible while scrolling (move focus with swipes/
  Page keys, or clamp scroll to keep the focused row fully inside the actual
  laid-out viewport), reuse the rendered layout geometry instead of fixed
  `screen_h - 288`, and add walk assertions for focused-row visibility/clip.

**M5. Test coverage is materially short of the accepted risk matrix and spec
§9.2/§9.3**
- **Location:** `tests/bento-apps.scenarios` (44 walks), `tests/fixtures/`
  (26 storage cases, 9 net roots), `tools/gen_fixtures.py`, unit suite
  (15 tests). Evidence of missing planned coverage:
  - No cold/no-cache walk with self release/installed plugins (would catch B1);
    no `self-only`, `self-no-release`, `quarantined` fixture, no
    `cache-corrupt`/`cache-old-version`/`cache-oversize` launch walks despite
    spec §9.2/§9.3 listing them; `config.json` preservation has no job walk
    (only package parse unit check); no cleanup-pending / marker-removal-
    failure / record-delete-failure / absent-marker/absent-zip walk or golden
    (only pure `backup` unit tests, not `screens` notices; catches M1);
    no icon-name-change refetch or icon-failure-fallback walk; metadata retry
    walks only assert `3 updates available`, not updated metadata/description
    (would pass if metadata stayed stale); no refresh activation walk
    (`keys-refresh` only focuses Refresh); no direct touch-row/button/back
    taps except root back-arrow; no long-description scroll test; no Update-all
    Connect failure (M2); no self-in-Update-all ordering walk (pure model test
    only).
  - `tests/unit/src/tests.rs` has duplicate `verify(ZIP_STORED)` assertion;
    no unit tests for `job.rs`/`screens.rs` transaction/notice branch behavior.
- **Impact:** Several real bugs above passed all gates; regression safety for
  critical recovery/update/UI paths is incomplete.
- **Required fix:** Add the missing fixtures/walks/assertions above (cold
  self/no-cache, planned storage/cache/quarantine/cleanup-pending/recovery
  fixtures, config preservation, icon/metadata retry assertions, refresh
  activation, touch/scroll/long-description, Update-all Connect failure) and
  unit tests for job/notice branches; keep inspect-only hooks release-free.

**M6. Repo integration/documentation is incomplete for a new plugin**
- **Location:** `.github/workflows/test.yml:32,45` app matrix omits
  `bento-apps`; root `README.md`/`AGENTS.md` plugin lists/docs do not mention
  it; `plugins/bento-apps/screenshots/` absent; `README.md`/`CHANGELOG.md`
  say screenshots/demo/root docs are Phase 5. (Release workflow is tag-driven
  and needs no path change.)
- **Impact:** CI does not run `dsn check`/tests for the new plugin on PRs/pushes;
  repo docs don't list it. AGENTS.md instructs adding a new plugin to root
  README/AGENTS and `.github/workflows/` app matrix.
- **Required fix:** Add `bento-apps` to `.github/workflows/test.yml` app/test
  matrices and update root README/AGENTS (and Phase 5 screenshots/demo when
  due); acceptable to keep Phase 5 visual docs deferred only if lead explicitly
  accepts the merge split, but CI matrix/root plugin list should land with the
  plugin.

### Minor

- **m1. ZIP EOCD scan misses 13-byte bands for some valid comment lengths**
  (`src/package.rs:161-224`): each 520-byte chunk searches only
  `0..=len-22` while advancing chunks by 512, leaving 13-byte gaps where a
  valid EOCD (comment length ~491–503 and periodic variants) is skipped and
  the package wrongly rejected as malformed. Read an overlap ≥21 bytes or
  re-read candidate EOCD at absolute offset; add a commented-ZIP test.
- **m2. `inflate_entry` zero-progress loop risk** (`src/package.rs:441-463`):
  `TINFLStatus::FailedCannotMakeProgress if more => {}` can loop forever if
  `consumed==0 && written==0` while unread input remains in the current
  buffer; reject no-progress when `in_pos < in_len` (or any non-Done/NeedsMore
  status) and add a malformed-deflate test.
- **m3. Recovery treats `.done` read error as Absent** (`src/backup.rs:303-313`):
  a negative `read_at` (transient SD error) returns `DoneState::Absent`, which
  recovery treats as uncommitted and restores old files (rolling back a
  committed update). Distinguish IO error and keep the record/marker for retry
  or fail safely.
- **m4. Uncommitted cleanup deletes backups before record** (`src/backup.rs:435-447`):
  if deleting backup #1 fails after backup #0 was removed, the record stays
  without its backups; next recovery attempts restore, fails, and surfaces
  incomplete. After restore/marker removal, delete the record first (or make
  backup cleanup failure preserve a recoverable record); orphan backups are
  already cleaned safely.
- **m5. `run_backup` lacks the spec transaction precheck** (`src/job.rs:400-412`):
  no explicit check that the target plugin directory/manifest is still the
  expected target and no `.installing` marker before writing backups/record;
  add probe before touching target/job state.
- **m6. Recovery listing failure drops the required incomplete notice**
  (`src/screens.rs:142-156`): `backup::recover` returning `None` is silently
  ignored; spec §5.4 says failure skips with incomplete notice. Surface a
  quiet notice/retry state.
- **m7. Metadata raw `id` not validated** (`src/screens.rs:684-702`): a raw
  app.json with mismatched `id` is accepted as authoritative metadata/title;
  validate `meta.id` matches release app (when present) before `meta_ok=true`.
- **m8. Details Up/Down wraps instead of clamping** (`src/screens.rs:953-968`):
  both Up and Down toggle Back↔Update regardless direction (Up from initial
  Back moves to Update, Down from Update wraps to Back), unlike root
  Up/Down clamp semantics; implement directional move with clamp and test both.
- **m9. UI fidelity / polish vs mockups:** summary left label uses
  `small_bold` (`src/views.rs:720-728`) while mock `summary-main` is 17 px
  bold; focused details Back 48×48 square starts at x=11 and reaches x=59
  while title starts x=58 (`views.rs:329-340`); description uses
  `Font::ui()` which renders larger than the mock's 15 px/22 line; details
  checkmark/mock differences are accepted shared 12 px. Not blocking, but
  worth aligning or documenting as font-metric differences.
- **m10. App-code convention/dead code:** `alloc::format!` in
  `src/views.rs:1166` (AGENTS says prefer `join!`/push helpers); empty
  placeholder `start_check_job_frame` (`src/screens.rs:580-582`); unused
  helpers/blocks (`manifest::requires_psram_only`, `folder_for_app`,
  `discovery::own_dir_from_fs`, `icon::raw_icon_name`,
  `device::raw_icon_download_limit`, `screens.rs:171-176`) should be removed or
  used; `#![allow(dead_code)]` in main hides them.
- **m11. Fixture generator is not byte-deterministic** (`tools/gen_fixtures.py`,
  `make_package_zip`): Python `zipfile.writestr` uses current local timestamps
  for generated net/package zips (only `build_zip` fixes DOS date), despite
  spec/README "deterministic fixtures" claim; set fixed `ZipInfo.date_time`
  and regenerate once to keep fixtures reproducible.
- **m12. `read_done`/backup warnings and test quality:** duplicate
  `verify(ZIP_STORED...)` call in `tests/unit/src/tests.rs:897-898`; metadata
  retry/retained walks assert only row counts (not metadata/description/
  fallback), and there is no `fail-write` assertion that old target file bytes
  are restored (only row subtitle/copy). Add assertions.

## Spec / PRD / mockup conformance

- **Conformance holds:** update-only MVP with no install action/code; no
  unsafe/no_std/no_main; pure modules + device edge; shared
  `dessen_ui` status/header (`content_top=102`), local white refresh helper,
  focused Back black square/white arrow, focused row white tile, 56 px detail
  icon in 72 px frame, shared `ProgressModal` only dither/scrim, no grey
  fills; exact copy for banners/notices/rate-limit/verify/update-failure;
  legacy aliases, root priority, `.installing` (empty marker present), own
  folder fallback, self-update last/no self-marker, exact `b"1"` `.done`,
  remove-present semantics, committed-never-restored ordering, allowlist +
  self hard-protect, DSN1 `%16` with real Stats/Webnovels headers, rawicon
  extension preservation, no ETag/validator, 100-release parse / ≤24 latest
  apps, BNAS A/B 32 KiB with meta/icon validity flags.
- **Mockup check:** all 11 states have goldens and text checks; inspected
  `updates`, `all-up-to-date`, `skeleton`, `progress-all`, `progress-single`,
  `offline`, `no-location`, `no-plugins`, `details-update`,
  `details-up-to-date`, `details-available`, `update-rollback`, `many-scroll`
  — visual layout is coherent, white focus tile works, 56 px detail icon
  correct, no text overlap/clipping on the 11 mock states (ASCII `□` boxes for
  `→`/`·` are the expected desktop-golden font artifacts). Issues: `many-scroll`
  clipped/off-screen focus (M4); summary/description font-size deviations
  (m9). Goldens are 480×800 and pass tolerance; no evidence of blind blessing
  except the clipped `many-scroll` state itself being accepted.

## Test / golden coverage assessment

Verified counts match claims: 44 walks, 36 golden PNGs + 36 `.elements`, 15
unit tests. Unit coverage is good for pure parsers/cache/discovery/icon/
backup/package logic (including real DSN1 vectors and remove-present/.done
semantics), and screen walks cover all 11 mock states, keys, offline/
rate-limit/unexpected/cancel, update success/partial/self/rollback/cancel,
legacy, recovery, icons, metadata and scrolling. However M5 lists concrete
missing/weak risk-matrix branches; the passing gates did not catch B1/B2/M1/
M2/M3. Fixture generator determinism claim is inaccurate (m11); several
planned fixtures/walks from spec §9.2/§9.3 are absent.

## Deviations / documentation assessment

- **Inspect heap `heap!(655_360)` (640 KiB):** justified by the 360 KiB
  Library package fixture; inspect build stays within dessen's 1 MiB desktop
  test block (dsn test/peaks pass), release keeps `heap!(786_432)`, measured
  release peak 540,840 B gives 45 % headroom (within 10–50 %), stack 8,204 vs
  7,104 (15 %), APP_MEM 1,310,720 fits PSRAM; **accepted**. Cargo budget,
  TECH-SPEC and README/CHANGELOG numbers match measured output.
- **Inspect-only synchronous icon processing:** release retains bounded tick
  `IconStep` stages; inspect uses sync only for single-frame test determinism;
  acceptable deviation, but release tick scheduling has no direct golden/unit
  walk coverage beyond `--peaks` runs (note for emulator QA).
- **`.no-location` forced marker not one-shot:** inspect-only hook; no release
  behavior; Retry from forced FolderNotFound cannot recover in inspect and no
  walk covers recovery from it; acceptable for the error golden, documented as
  forced state (minor).
- **Docs:** plugin README/CHANGELOG accurately describe behavior, limits,
  budgets, inspect markers and test counts; `build/plugin/bento-apps/` is ready
  for upload; `.gitignore` excludes `target/`, `build/`, `local.toml`;
  `Cargo.lock` present. Missing root README/AGENTS and CI matrix updates (M6)
  and Phase 5 screenshots/demo video are explicitly deferred in README/CHANGELOG.

## Must wait for live firmware / emulator QA

- Real Wi-Fi connect/TLS/GitHub Releases API/raw metadata/icon/asset
  redirect/download and rate-limit statuses (host fixtures do not test TLS,
  DNS, real GitHub, or `dsn_fetch_to_sd` cancellation timing on device).
- Real hardware Back/Home cancellation during blocked fetch and queued Back
  swallow; 60 s socket/read timeout behavior.
- SD/FAT durability of `dsn_fs_write`/`remove_present`, real disk-full/write/
  delete failures, power-loss recovery on launch, and `dsn_image_convert`
  actual 56×56 output/ghosting.
- Live device fonts/ellipsis/wrapping for long titles/descriptions and details
  scroll; emulator screenshots for all 11 states and e-ink focus/ghosting;
  hardware verification of memory peaks/standby/exit as spec §9.4/§10.4 states.

## Implementation recheck (round 2)

Independent focused recheck of the implementation owner's fixes against the
round-1 findings. No plugin code, tests, goldens, PRD or spec were modified by
this recheck; only this section was appended to `REVIEW.md`.

### Verdict

**PASS** — implementation accepted. All round-1 blockers, majors and minors
are resolved or explicitly accepted/documented; no new blocking or major
findings remain. Hardware/emulator QA and Phase 5 docs/screenshots/video work
may proceed.

### Verification results (re-run independently from `plugins/bento-apps/`)

| Command | Actual result |
|---|---|
| `dsn check` | `0 problems, 0 warnings`; 79 walks each with its golden mapping; asks 990,144 B, code 187,580 B, heap_peak 539,712 B, stack_peak 6,912 B; `heap!` 786,432 B (45 % over peak, within 10–50 %); `stack!` 8,204 B (18 % over peak, within 10–50 %) |
| `dsn build` | Exit 0; card 195,556 B, `app.bin` 195,164 B, `manifest.json` 392 B; PSRAM boards ok / non-PSRAM rejected as declared |
| `dsn test` | `screen tests: 79 walks, 0 failed (tolerance 1 px)`; 56 unique golden `.png` + 56 `.elements`; all 79 walks mapped in `tests/golden/bento-apps/walks.txt` (identical end screens share goldens) |
| `dsn test --peaks` | Exit 0; max heap **539,712 B** of 786,432 B (`update-all-success @Update all (3)`), max stack **6,912 B** of 8,204 B (`progress-single @Update`), 16,615,553 instructions in one step |
| `dsn report` | `app.bin 195,164 B`, card 195,556 B, asks 990,144 B (966.9 KB of 4,194,304 B), code 187,580 B, constants 7,578 B, data 4 B, zeroed 786,772 B, stack 8,204 B; PSRAM boards ok / X3, X4 rejected |
| `cargo fmt --check` | Exit 0 (plugin and `tests/unit`) |
| `cargo clippy --release -- -D warnings` | Exit 0 |
| `cargo clippy --release --features inspect -- -D warnings` | Exit 0 |
| `(cd tests/unit && cargo clippy --all-targets --locked -- -D warnings)` | Exit 0 |
| `(cd tests/unit && cargo test --locked)` | `21 passed; 0 failed` |
| `dsn test --standards` | Exit 0; only the same generic `[bar]` geometry deviations from the shared custom Bento chrome (`bar 34/18 px tall`, starts y=45/y=0, no bar 3 walks) |

Fixture determinism: regenerated `tools/gen_fixtures.py` in a temporary copy of
`plugins/` and compared every generated file hash against the committed
`tests/fixtures/`: **0 differences** (including all ZIP timestamps/bytes).
Repo hygiene: `.github/workflows/test.yml` adds `bento-apps` to both app/test
and lint matrices; root `README.md`/`AGENTS.md` additions are additive and
correct (the pre-existing Bento Home/AGENTS dirty changes, `plugins/bento-home/**`
modifications, `.openchamber/`, PRD and mockups remain present and were not
reverted). Only ignored build/test outputs changed.

### Original finding status

| Finding | Status | Evidence rechecked |
|---|---|---|
| **B1** Check rescans installed plugins | **Resolved** | `screens.rs:810-817` sets the new snapshot then calls `rescan_installed()` before `rebuild_rows` and icon queue; cold no-cache `cold-self` golden shows Bento Apps `Installed 0.1.0 → 0.2.0` selected with `Update all (1)`; stale-cache `cold-new-app` shows newly discovered Library update + Home up-to-date. |
| **B2** Backup record file-name validation | **Resolved** | `backup.rs:220-253` `valid_record_file_name` rejects empty/overlong, dot/leading-dot, separators/traversal/controls/spaces/reserved temp/cache names; `decode_record` rejects invalid names and `encode_record` refuses them; unit test `backup_record_file_name_validation_rejects_traversal` covers bad traversal/control/reserved and good package names. |
| **M1** Recovery notice classification | **Resolved** | `RecoveryIssueKind` now distinguishes Quarantined / CleanupPending / MarkerRetry / CorruptRecord / UncertainCommit (`backup.rs:66-86,664-784`); `screens.rs:1158-1168` maps each to appropriate copy; `suppressed_folders` suppresses duplicate scan notices for owned folders; recovery-list failure emits `RECOVERY_LIST_FAILED`; walks/goldens `recovery-absent`, `recovery-cleanup-pending`, `recovery-record-delete`, `recovery-marker-failed`, `recovery-corrupt-record`, `recovery-list-fail` plus unit test `recovery_issue_classification_cleanup_marker_corrupt_io` verify wording and commit safety (committed files never restored). |
| **M2** Update-all Wi-Fi connect notice | **Resolved** | `job.rs:294-308` sets zero counts and `connect_failure_notice(update_all,…)`; `model.rs:370-381` yields `Couldn't connect to Wi-Fi. Nothing was updated.` for Update all and old `Couldn't update Bento X. Old version kept.` for single; goldens/walks `update-all-nowifi` and `update-single-nowifi` verify rows stay Updates and old copy is not shown. |
| **M3** Metadata/icon fallback and validity | **Resolved** | `manifest.rs:264-283` requires non-empty title, valid icon, matching id (when present) and version (when present); `model.rs:468-546` preserves prior title/description/icon on metadata failure, carries prior icon cache with `icon_ok=false` on new version/icon-name change; `build_rows` uses carried description/icon fields; `enqueue_raw_icons` retries changed/missing icon; unit test `metadata_validation_merge_and_row_fallback`, goldens/walks `icon-fallback`, `icon-name-change`, `meta-retry-detail`, `meta-retained-detail`. |
| **M4** Root scroll/focus visibility | **Resolved** | `views.rs:184-285` shared `root_scroll_geometry` is used by both layout and `screens.rs` focus/scroll logic; `scroll_list_action` clamps scroll and moves focus to a fully visible row, `ensure_row_visible` uses real list top/viewport; `many-scroll` golden has focused Bento Home fully visible and `many-keys-bottom` has focused Bento Webnovels fully visible (normal partial row clipped at viewport edge only). |
| **M5** Test/fixture coverage gaps | **Resolved** | 79 walks / 56 goldens / 21 unit tests present and passing; added planned fixtures/walks for cold self/no-cache, stale-cache new app, self-only/self-no-release, quarantined, corrupt/old/oversize cache, config-preserve, icon-name-change/fallback, metadata retry/retained detail assertions, refresh activation, recovery notice variants, Update-all/single Connect failure, Update-all self ordering, rollback detail bytes, details directional clamps, long-description scroll, direct touch row/back/update/refresh/retry, and focused bottom scroll; unit duplicate verify removed, ZIP comment overlap/deflate and notice wording added. |
| **M6** Repo integration/docs | **Resolved** | `.github/workflows/test.yml` app matrices include `bento-apps`; root `README.md`/`AGENTS.md` plugin list/commands/PSRAM notes updated additively; plugin README/CHANGELOG reflect 79/56/21 and measured budgets. |
| **m1** ZIP EOCD overlap | **Resolved** | `package.rs:164-227` uses 544 B buffer with 512 B step (32 B overlap ≥21); `valid_comment_500.zip` and unit test verify accepted; invalid EOCD rejected. |
| **m2** Inflate no-progress loop | **Resolved** | `package.rs:444-465` only accepts Done/NeedsMoreInput/HasMoreOutput, returns Malformed for unexpected status, and breaks/errors when no progress is possible; `invalid_deflate.zip` unit test passes. |
| **m3** `.done` read error | **Resolved** | `DoneState::Error` returned on `read_at < 0`; `rollback` refuses restore and returns pending; recovery classifies `UncertainCommit` and keeps marker/record/done; unit test covers `fail_read` on `.done`. |
| **m4** Uncommitted cleanup order | **Resolved** | `remove_cleanup` deletes/confirm-absent record first, then backups and zip; backups failure leaves harmless orphan backups; unit test checks record absent + backup retained after injected delete failure. |
| **m5** Transaction precheck | **Resolved** | `job.rs:391-411` probes target `.installing` absent and validates target `manifest.json` matches expected app/folder/installed version before backups/record/marker; helper `target_manifest_matches` unit-tested. |
| **m6** Recovery listing failure notice | **Resolved** | `screens.rs:167-171` surfaces `RECOVERY_LIST_FAILED` on `recover() == None`; `recovery-list-fail` golden/walk verify copy while list still renders from cache. |
| **m7** Metadata raw id validation | **Resolved** | `validate_release_metadata` checks id (when present) via `manifest::id_matches` and rejects mismatches; unit test covers wrong id. |
| **m8** Details Up/Down direction | **Resolved** | `screens.rs:979-997` Up selects Back, Down selects Update only when it exists (directional clamp); `details-up-clamp`/`details-down-clamp` walks verify focus states. |
| **m9** UI font/geometry polish | **Accepted/documented** | Focused Back title shifted right of back square (`views.rs:445-456`); shared-font metric deviations documented in README/TECH-SPEC; not re-litigated per lead decision. |
| **m10** Convention/dead code | **Resolved** | `alloc::format!` removed from `views.rs` (inspect describe uses existing helper string); placeholder/dead helpers removed (`grep` finds only intentional `#[allow(dead_code)]` on public key/label helpers). |
| **m11** Fixture determinism | **Resolved** | `make_package_zip` fixed DOS timestamps; temporary regeneration diff is empty for every fixture file. |
| **m12** Test quality | **Resolved** | Duplicate `verify(ZIP_STORED)` removed; metadata retry/retained detail walks assert visible descriptions; rollback-detail walk asserts old description/version; recovery/cleanup unit tests assert file retention and bytes. |

### New findings

None blocking or major.

Non-blocking residual notes (no fix required this round):

- `config-preserve` is a smoke walk (update succeeds; golden shows Up to date)
  because scenario text checks cannot inspect fixture files directly; the
  preservation decision itself is covered by `should_write_target_file` and
  the job skip path (`job.rs:412-420`). Optional future hardening: assert the
  file bytes if the scenario harness gains file checks.
- `long-desc`/`long-desc-scroll` use handcrafted BNAS descriptions containing
  newlines to exercise the details scroll/clip logic; production metadata
  sanitization converts newlines to spaces and caps descriptions at 256 B, so
  the details scroll is effectively defensive/future-proof. It still validates
  scrolling mechanics correctly; optional future cleanup is to exercise it with
  a synthetic long wrapped description without bypassing sanitization.

### Golden / visual recheck

Opened and inspected round-2 changed/new PNGs (480×800): `many-scroll` (focused
Bento Home fully visible; no clipped focus), `many-keys-bottom` (focused bottom
row fully visible), `cold-self` (self update row selected, Update all (1)),
`cold-new-app` (Library update + Home up-to-date), `quarantined` (incomplete
install notice + available row), `recovery-cleanup-pending`, `recovery-marker-failed`,
`recovery-corrupt-record`, `recovery-list-fail`, `update-all-nowifi`,
`update-single-nowifi`, `update-all-self-order`, `update-rollback-detail`,
`details-update` (focused Back title shifted right, no overlap), `meta-retained-detail`,
`icon-fallback`, `icon-name-change`, `long-desc`/`long-desc-scroll`,
`config-preserve`, `quarantined`. Layout is coherent, no text overlap/clipping;
ASCII `□` boxes for `→`/`·` remain expected desktop-golden font artifacts.
Counts match the owner's claim: 79 walk definitions, 56 golden PNG + 56
`.elements`, 21 passing unit tests. Accepted deviations (inspect-only 640 KiB
heap, inspect sync icon processing, forced non-one-shot `.no-location`, shared
font metrics, Phase 5 docs/screenshots/demo video/live emulator QA) remain
documented and are not blockers.
