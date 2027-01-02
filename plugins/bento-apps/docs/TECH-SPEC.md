# TECH-SPEC — Bento Apps (Phase 2, update-only MVP)

Status: **Accepted** — lead verified R1/R2/R3 and accepted this spec; Phase 3
update-only MVP implemented. Measured implementation: release
`heap!(786_432)`, inspect `heap!(655_360)`, `stack!(8_192)`,
`APP_MEM=1_310_720`, `APP_STACK=8192`; release heap peak 540,136 B (360 KiB
Library package fixture), stack 6,952 B, code 200,060 B, asks 1,002,832 B,
`app.bin` 207,844 B, `dsn` printed card 208,236 B (source `app.json` 392 B),
actual staged card files 208,345 B (app.bin 207,844 + manifest.json 293 +
icon 208), budget `slack=1024`; 133 walks / 85 goldens / 58 storage fixtures
+ 12 net roots / 22 unit tests. Boot paints the static skeleton first (real
header + real shared tabs Installed/Updates/Available with Installed active +
five Installed-layout row card placeholders + footer placeholder); BNAS load,
recovery-before-scan, scan, rows/icons and check run after that frame. Inspect
builds process pending local/raw icon work synchronously at the end of Boot
update (when no check is pending), check finish and job finish so screen-test
goldens stay single-frame; release builds keep the bounded tick stages.
Version **0.1.2** removes cached-launch automatic checks (valid cache opens
with no network; only cold no-cache auto-checks) and repaints manual Refresh
stages before blocking. Version **0.1.1** added the tabbed
Installed/Updates/Available root over the
final 0.1.0 UI/startup/icon fixes (outlined paper informational cards, plain
touch-only Refresh, Boot-skeleton-first startup, native Blocks icon) so an
installed 0.1.0 reader can self-update to 0.1.1. Final 0.1.1 refresh after
QA round 7 fixes D5/D6: full vector-arrow version transitions + short **New**
pill on Installed, full/wrapped static empty-card copy, and the no-ellipsis
policy (static copy never truncates; only dynamic third-party user data may). Omitted infrastructure not
yet built stays a no-op (no expected-state fallback).
Product source: [`docs/design/prd/bento-apps.md`](../../../docs/design/prd/bento-apps.md) (Approved; 0.1.1 tabbed-root wording applied)
Mockups: [`docs/design/prd/mockups/bento-apps/`](../../../docs/design/prd/mockups/bento-apps/) (14 screens: Installed, Updates, Updates empty, Available, Installed empty, skeleton, 3 modals, errors, 3 details; tabbed 0.1.1 updates applied)
Scope: plugin `plugins/bento-apps/` — folder `bento-apps`, manifest id
`org.example.bento-apps`, title **Bento Apps**, version `0.1.2`,
`"requires": ["psram"]`. Update-only MVP: discover releases, update installed
Bento plugins (including Bento Apps itself), self-update from its own folder,
descriptions/icons/cache/skeleton, update-only progress modal. **No install
action/code** (deferred to issue
[#9](https://github.com/kydorn/crosspoint-bento-plugins/issues/9) after
CrossPoint PR
[#4976](https://github.com/crosspoint-reader/crosspoint-reader/pull/4976)).

---

## 0. Verified platform facts, lead decisions and resolutions

### 0.1 Verified facts (checked 2027-01-01)

| Fact | Evidence |
|---|---|
| App folder is returned by `dsn_fs_app_dir`: device CrossPoint sets `appDir` to the folder containing the running `app.bin` (`/plugins/<app>`); desktop host returns `/app` (`Session.cpp:46`, `DesktopServices.cpp:359-364`). | CrossPoint `src/activities/plugins/DessenAppActivity.cpp` (`appDir = appPath.substr(0, slash)`); `CrosspointServices.cpp:330`; dessen `docs/writing-apps.md`; xpui-dessen `system.rs:18`; host fixtures map `fs=fixtures/<case>/app` to `/app`. |
| Dessen ABI exposed by `xpui_dessen::system`: `dsn_fs_read/read_at/write/delete/list/app_dir`, `dsn_image_convert`, `dsn_fetch_to_sd`, `dsn_net_request`, `dsn_wifi_connect`, `dsn_time`, `dsn_clock`, `dsn_battery`, `dsn_device`, `dsn_keystore`; no mkdir/rename/install. | `dessen/abi/freeink.api:97-104`; xpui-dessen `system.rs:1-80`; dessen `docs/writing-apps.md:230-236`. |
| `dsn_fs_write` opens with `O_RDWR|O_CREAT|O_TRUNC` and fails when the parent folder is missing (no folder creation). | CrossPoint `CrosspointServices.cpp:300-308`; `freeink-sdk/libs/hardware/SDCardManager/src/SDCardManager.cpp:685-691`; dessen `writing-apps.md:390`. |
| `dsn_fetch_to_sd` stages `<dest>.part` and replaces `<dest>` only on success; does not create missing parents on current develop; 401/403 → `DSN_ERR_DENIED`; Back/Home cancel → `DSN_ERR_CANCELLED`, no file kept; firmware/desktop pass `maxBytes = dessen::kPending - 1` (~2 GiB), so **caps cannot be enforced during transfer** and are checked only after return. | CrossPoint `CrosspointServices.cpp:759-786`; `HttpDownloader.cpp:289-352`; dessen `http.rs:176-212`; `kPending=0x7fffffff`; review verification notes. |
| `dsn_net_request` returns body length; buffer layout `{status u16 BE, skip u16 BE (0), body}`; any HTTP status is an answer; **no response headers** (no ETag/rate-limit reset); **no cancel polling**; 60 s per-socket timeout. | CrossPoint `CrosspointServices.cpp:732-757`; `HttpDownloader.cpp:21,30`; dessen `http.rs:43-47,153-171`. |
| `User-Agent`: `dsn_net_request` replaces the firmware default via `HttpDownloader::request`'s UA special case; `dsn_fetch_to_sd`/`runGetSecure` adds caller headers after `setUserAgent`, so sending a `User-Agent` to fetch would emit two lines. | `HttpDownloader.cpp:90-108,179-185,289+`; review notes. |
| `dsn_fetch_to_sd` cancellation polls hardware Back/Home while blocking; a stopping Back is delivered to the app as a Back event afterwards. Raw metadata/icon fetches use the same call, so their cancellations also queue a Back event. | CrossPoint `CrosspointServices.cpp:759-786`; desktop `Session` mirrors `backAfterCancel_`; dessen `writing-apps.md`. |
| XPUI `Renderer::draw_image` paints **bit-0 ink in black only**, never white and never scaled; `Pen::image` same. White-ink drawing requires local helpers/fills (Home gear runs workaround; `draw_refresh_icon` hardcodes black; `draw_back_arrow(square, ink)` accepts ink). | `xpui-framework src/host/canvas.rs:89-93,221-246`; `crates/dessen-ui/src/glyph.rs:157-194,329-359`; `xpui-backends dessen/src/canvas.rs:221-246`. |
| `dsn_image_convert(src,dest,height)` converts via `CoverToBmpConverter::coverFileToBmpFile`: selects decoder from the **source filename extension** (`.png`/`.jpg`/`.jpeg`; device also `.gif`/`.bmp`); `targetWidth = height*0.6`, crop=true → `scale = max(...)`, so a 64×64 source at height 56 gives 56×56; stages `<dest>.tmp`; removes existing `dest` before conversion and on error (same-name old cache is not retained). Real 1-bit 56×56 BMP is 62 B header + 8 B/row (4-byte padded) × 56 = **510 B**; decoded XPUI packed buffer is 7×56 = **392 B**. | CrossPoint `CrosspointServices.cpp:348-353`; `CoverToBmpConverter.cpp:10-75`; `BmpStreamWriter.cpp:14-30`; desktop converter matches; review notes. |
| Dessen JSON helpers: bounded slice object parser/string decoder (`json::parse_object`, `decode_string`) and streaming ranged parser (`json::stream::{Parser, SliceRead, ReadAt}`, 256 B chunks, 128 KiB cap). | `crates/dessen-data/src/json.rs:30,320`; `json/stream.rs:27,41,44,199,307,391,438`. |
| Shared UI: status strip, header (`header_layout_with_trailing`, `draw_header`, `MARGIN=20`, `MIN_TOUCH=56`; golden `content_top=102` for `inset_top=0` = rule 90 + gap 12), `ProgressModal`, glyphs (`draw_refresh_icon` black-only, `chevron_right(rect,ink)`, `draw_checkmark` 12 px, `outline_rounded`), wrap, `flush_painted` (clipped `Popup::show`; not owed-aware). | `crates/dessen-ui/src/{status,header,progress,glyph,text,frame}.rs`; review notes. |
| Plugin roots/priority/version/quarantine: `/.crosspoint/plugins`, `/plugins`, `/.plugins`; `MAJOR.MINOR.PATCH`; earlier root wins; `.installing` presence uses `Storage.exists` (an empty marker counts). | CrossPoint `src/util/PluginLocations.h:11-16,52-77`; Bento Home `discovery.rs:17,388,529`; `.installing` probe `fs_read_at >= 0`. |
| Release ZIPs (live): `<app>/` directory entry (stored, 0 bytes, CRC 0, 24 B extra) + flat files; methods 0/8; no encryption/ZIP64; only Webnovels includes `README.md`, `device.json`, `plugin.js`; other four contain `app.bin`, icon, `manifest.json`. App headers: Home mem_size 222016, Firmware 112128, Library 360320, Stats 72624 (mod32=16), Webnovels 3461072 (mod32=16), API=1, entry=16. | `unzip -l`/`unzip -v` all five zips; review notes. |
| Brand-new installs blocked on current stock develop (no folder creation ABI); PR #4976 (Katie, open/expected) adds `Storage.ensureDirectoryExists` in `Op::Fetch`; issue #9 tracks adding installs later. | CrossPoint `CrosspointServices.cpp:770-779`; `gh pr view 4976`; PRD; issue #9. |

### 0.2 PRD/API conflicts resolved (lead-approved; PRD + mockups updated)

1. **Icons = 56 px everywhere (single cache).** PRD §5.6/§5.9/§7/A12 and mock
   notes updated: cached 1-bit BMP 56×56 (510 B; 392 B decoded), rows draw
   56×56, Plugin details draws 56×56 centred in its 72×72 frame; source 64×64
   asset converted at height 56. Mock detail CSS changed 64→56; 3 detail PNGs
   re-captured.
2. **Focused row icon = 56×56 white tile radius 8 behind the black icon** (Home's
   proven pattern; no white-ink image runs/inversion). PRD §5.5 and mock
   `updates.png`/README updated: focused row solid black with a white rounded
   (`radius 8`, 56×56) tile behind the black 56×56 icon. Header **Refresh** is
   always the plain shared black `draw_refresh_icon` glyph on paper (root and
   details, touch-only, inspect `focused="no"`, 56×56 tap target); it has no
   focused background/square/ring and no white-ink helper (post-round-3
   physical-reader correction). Details **Back** is always the plain shared
   black arrow on paper (no black square/focus stop); shared dessen-ui
   untouched.
3. **Details keyboard focus:** focus stops are action controls only — `Open`
   when installed non-self and `Update` when update-available (directional
   clamp); initial focus is `Update` when update-available, else `Open` when
   installed non-self, else no focus stop (not-installed or self up-to-date,
   header Back/Refresh touch-only). **Root is tabbed (0.1.1):** shared
   segmented tabs Installed / Updates / Available below the header, default
   Installed; Left/Right (and horizontal swipes) switch tabs, Up/Down navigate
   content, PageUp/PageDown and vertical swipes page within the current tab.
   Root focus stops are content controls only: Installed/Available rows or
   none when empty; Updates has `UpdateAll` + rows when pending, or sole
   **Refresh** when empty; `Retry` on a full error. Initial focus per tab is
   the first actionable row/button (Updates with updates: first update row;
   Updates empty: Refresh; Installed/Available empty: none). Update-all is
   reachable with Up from the first row, Down returns to the first row. Tab
   switch resets page=0 and focus; details Back returns to origin tab/page/
   focus. Old mixed Updates/Up to date/Available section-caption root is
   superseded.
4. **Host test hooks (inspect-only, compiled out of release):** `.loading-hold`
   (hold cold skeleton), `.hold-boot` (hold `Phase::Boot` skeleton first frame
   and ignore input), `.no-location` (force FolderNotFound), `.no-wifi` (force
   No-Wi-Fi on the first forced connect/check only, consumed one-shot so Retry
   succeeds with the net fixture; `offline.png`), `.fail-write` (force first
   target write failure for rollback walk), `.hold-write` (park job before the
   `Write` action after `Writing files 92%` is painted, for
   `progress-single.png`). Self fixtures put `manifest.json`/target files in
   the host app folder `app/`.
5. **PRD doc-only wording applied:** icons 56; generic write-failure notice
   (no card-full); rate-limit copy `Try again later.` (no N); removed optional
   HTTP validator/ETag; metadata/icon failure retries next check; release ZIP
   contents corrected; accessibility aligned (rows expose title/versions/
   state/`opens="Plugin details"`; Update accessible label includes title).
6. **Package allowlist + commit semantics:** explicit allowlist with hard
   protection of Bento Apps' own files; explicit `.done` committed marker,
   checked cleanup, never rollback committed updates, `_update.zip` deletion
   on every path (§5).
7. **Caps/budget tightened:** 100 releases parsed/24 apps retained, 32 KiB BNAS with worst-case
   fit, larger realistic provisional heap/APP_MEM with PSRAM headroom (§8).
8. **`content_top` follows shared header = 102** for `inset_top=0` (mock CSS
   104 is a 2 px illustrative offset; all layout coordinates relative to
   `header.content_top`; goldens follow shared header).
9. **Update-all percent formula** in §6.3 (mock 42% with Plugin 1 of 3 is
   illustrative); `progress-single.png` uses `.hold-write` to capture
   `Writing files 92%`.

No remaining PRD/API blocker for update-only MVP; remaining watch items are
implementation measurements/device checks (§10.4).

---

## 1. Architecture and modules

One `no_std`/`no_main` binary, pure host-testable modules, one device edge,
custom XPUI `Node` views (Home/Webnovels pattern) + shared `dessen_ui` chrome/
modal. One root `Screen`; `Plugin details` is a mode (`detail: Option<...>`)
sharing list/cache/job/notice state (Webnovels `in_book` pattern,
`plugins/bento-webnovels/src/screens.rs`).

```
plugins/bento-apps/
  app.json                 title "Bento Apps", id org.example.bento-apps, version 0.1.1,
                           icon "bento-apps.png", requires ["psram"]
  bento-apps.png           64×64 1-bit black-on-white PNG (208 B) rendered from
                           CrossPoint's native Lucide blocks.svg Blocks icon
  Cargo.toml / Cargo.lock  workspace [".", "tests/unit"]; workspace.dependencies MUST include
                           dessen-data, dessen-ui, miniz_oxide (0.9.1 with-alloc), xpui,
                           xpui-dessen (do not copy Webnovels workspace blindly: it lacks
                           dessen-data); deps as workspace refs
  .cargo/config.toml       riscv32im-unknown-none-elf, dessen.ld, APP_MEM/APP_STACK,
                           xpui_static_host, --icf=all, -inline-threshold=23
  dsn.toml                 [test] goldens = ["480x800"]
  rust-toolchain.toml      1.100.1, riscv32im-unknown-none-elf, rustfmt, clippy, llvm-tools
  docs/TECH-SPEC.md        this file
  src/main.rs              heap!/stack! (release/inspect caps), App::new(AppsScreen::new())
                           .selection_style(SelectionStyle::none)
  src/device.rs            ONLY module with dsn_* calls: app paths, file read/write/delete/list,
                           status/clock/inset, Wi-Fi, network get_json/fetch, image convert,
                           recovery file IO, inspect markers
  src/semver.rs            pure: Version parse/compare/is_newer
  src/releases.rs          pure: GitHub parser (stream Parser over SliceRead), tag/asset rules,
                           latest-per-app, raw URL builders, caps
  src/manifest.rs          pure: manifest/app.json parser (+description), icon-name validation,
                           identity/aliases, DSN1 slice validator (mem_size %16)
  src/discovery.rs         pure: DiscoveryFs, listing parser, scan, own-folder resolution/
                           fallback, installed matching/dedupe, ordering
  src/package.rs           pure: ZIP32 reader over ReadAt, stored/deflated extraction,
                           miniz_oxide, CRC32, allowlist/path/bounds validation, manifest/
                           DSN1/verify pass, write/extract plan
  src/backup.rs            pure: BKUP record encode/decode/checksum, `.done` commit marker
                           plan, rollback/recovery plan
  src/cache.rs             pure: BNAS snapshot A/B encode/decode/select, checked-age labels,
                           meta_ok/meta_version/icon_ok/icon_version
  src/icon.rs              pure: icon cache naming, BMP decode ≤56, packed buffer copy
  src/model.rs             pure: AppRow/RowStatus/DetailData/notice/copy/plural/error strings/
                           progress math/update planning/sorting/sanitization
  src/job.rs               UpdateJob state machine (queue, one-tick-ahead stages, failure/
                           commit, calls device/package ops; progress data)
  src/screens.rs           AppsScreen state, update(), tick(), on_key/on_swipe, touch,
                           block jobs/check/icon queue, inspect markers
  src/views.rs             custom Nodes: shared header/refresh, RootTab + shared tabs,
                           per-tab root geometry/pagination/readout, rows with Installed
                           update badge, Updates empty Refresh, SkeletonView, DetailView,
                           Error/Empty cards; drawing + descriptions
  tests/unit/              host unit-test workspace (#[path], dessen-data, miniz_oxide,
                           dessen-ui only if pure modules use it; .cargo host-tuple)
  tests/fixtures/          storage/, net/, packages/ fixtures (§9)
  tests/bento-apps.scenarios, tests/golden/bento-apps/
```

No new dependencies beyond `dessen-data`, `dessen-ui`, `xpui`, `xpui-dessen`,
and `miniz_oxide = { version = "0.9.1", default-features = false, features =
["with-alloc"] }` (same as Webnovels/Library; raw DEFLATE for ZIP entries;
`dessen-data::gzip` is gzip-wrapped only).

### 1.1 State ownership, `new()` and Boot order

`AppsScreen` owns all state; no static session/background work:

```
AppsScreen {
  status, clock_time: Option<u32>, inset_top, screen_w/h,
  cache: Option<Snapshot>, installed: Vec<InstalledApp>, own_dir: Option<String>,
  rows, tab: RootTab { Installed (default), Updates, Available },
  phase, check_pending, check_modal, check_stage, check_error, banner, notice,
  recovery_notices, suppressed_folders, scan_incomplete_notice,
  detail: Option<{ app, description, lines, focus: DetailFocus, scroll }>,
  focus (None/UpdateAll/Refresh/Row(global index)/Retry), page_start (within tab),
  desc_scroll,
  job, icons (per row), icon_queue (installed local + raw latest),
  swallow_back_once, wifi_ready, just_checked, inspect markers
}
```

**`new()` is cheap chrome only:** `Renderer::screen_size()`, `inset_top`,
clock/status load (`dsn_device`/`dsn_clock`/`dsn_battery`), `now_unix`,
`loading_hold`, raw own folder (`dsn_fs_app_dir`) and `phase = Phase::Boot`.
It does no BNAS read, recovery, scan, rows, icons or network. The first frame
is always the static `SkeletonView` with real header/Back/Refresh, real shared
tabs Installed/Updates/Available with Installed active, five Installed-layout
row-card placeholders (no summary/Update all/captions) and footer placeholder
(`SkeletonView.back_enabled = false` while Boot so touch Back cannot dismiss;
`on_key`/`on_swipe` return Ignore and Boot `update` ignores all messages
except `Msg::Boot`; inspect `.hold-boot` parks Boot). Launch always lands on
`tab = Installed`; manual Refresh adds full vector-arrow transitions + `New`
pills to Installed rows and populates Updates without auto-switching tabs.

**Boot order (runs in `tick`/`update` after the first painted skeleton):**
1. Resolve own folder (`dsn_fs_app_dir`, trimmed; fallback scan for
   `bento-apps`/`org.example.bento-apps`).
2. Load BNAS A/B snapshot (corrupt/old ignored).
3. **Run backup recovery from own app folder BEFORE scanning/using plugins**
   (§5.4); recovery classifies issues (reinstall copy only for genuine
   quarantine/incomplete; quiet cleanup-pending/marker-retry/corrupt/list-retry
   copy otherwise), leaves markers/records for retry where required, and
   recovered files are visible to the following scan.
4. Scan installed plugins (including own-folder fallback).
5. Merge cached release rows with installed scan; compute sections/summary;
   build update-all queue (self last).
6. Load cached icons synchronously from `<app_dir>/ic-*.bmp`; enqueue missing
   installed-local icon conversions in bounded tick stages (§4.3).
7. Initial phase:
   - no valid cache → `ColdLoading`, `check_pending = true`; the same Boot
     update calls `run_check()` (so no extra skeleton repaint is needed before
     the blocking check);
   - valid cache (any age) → `Idle` (list painted on the next frame; no
     automatic network check until explicit Refresh);
   - `FolderNotFound` from scan → full error state;
   - inspect `.loading-hold` → `ColdLoading` with `check_pending = false`;
   - then inspect-only synchronous pending icon work runs when
     `!loading_hold && !check_pending`.
`body()` never reads clock/device; blocking only in `update()` after the
waiting frame is painted; no auto-check during update job.

### 1.2 UX/screen state machine, notices, Retry

`Phase`: `Boot` → `ColdLoading`/`Idle`/`Checking` → `Idle`; `Idle` + Update/
UpdateAll/DetailUpdate → `Updating` → `Idle` + notice. **Notice/banner rules
(fixes M9):**
- `notice` (transient job result line on root) is set on job completion/
  failure/cancel and on Open failure (`Couldn't open Bento X.`); cleared when
  a new job or check starts, when a row is opened (list→details), or on
  Back/exit. Details displays `notice` or `banner` in a reserved line above
  ABOUT when non-empty (cached check failure or Open failure), so details
  never fails silently.
- `banner` (cached-list check failure) is set on check failure with cache;
  cleared when a new check starts and on success; failed check sets the new
  banner string. Exact strings:
  - NoWifi or network/IO failure: `Offline · Showing last check <age>`
  - RateLimited: `GitHub rate limit reached · Showing last check <age>`
  - Unexpected: `Couldn't check for updates · Showing last check <age>`
  - Cancelled check: `Check cancelled · Showing last check <age>`
- `check_error` full-screen is used only when no cache (or FolderNotFound).
  Retry from no-cache error (`begin_check`) shows the manual Checking modal
  and runs check; failure returns the error view, success paints the list;
  Retry from FolderNotFound re-runs init/scan (skeleton if no cache); Retry
  with cached list runs check with cached list + `Checking…`.
- Manual Refresh (root or details) and Retry/check actions set
  `check_modal=true`, `check_stage=Connecting` when `!wifi_ready` else
  `CheckingGithub`, `phase=Checking`; body returns the shared indeterminate
  `ProgressModal` (`Checking` / `Bento Apps` / stage). `run_check` paints the
  current stage via `flush_painted`, connects if needed, switches to
  `CheckingGithub` with `check_pending=true` so the next frame paints that
  stage, then blocks on `net_releases` after flushing; completion/failure
  clears `check_modal` and closes the modal. Only cold no-cache launch runs
  an automatic check, keeping `check_modal=false` (skeleton); valid caches
  open the list with no network and check only on explicit Refresh.
- Check failure with cache keeps cached rows/update actions and details
  (with banner); detail/Update attempts reconnect. Checking from details
  preserves the open detail, synchronizes its row/description/focus after
  success, and shows the failure banner above ABOUT after cached failure.
- When a full error has no rows, layout shows error card (+ Retry) and shared
  header (refresh also triggers Retry/check where applicable).

Messages: `RunCheck`, `Refresh`, `Retry`, `UpdateAll`, `DetailUpdate`,
`DetailOpen`, `OpenRow(usize)`, `Key`, `Swipe`, `JobStep`, `IconStep`,
`SwallowBack`, `Ignore`. `update` applies state; pure functions produce rows/
copy/progress/page geometry.

---

## 2. Release discovery and network

### 2.1 Request (exactly one API call per check)

```
GITHUB_RELEASES_URL = "https://api.github.com/repos/kydorn/crosspoint-bento-plugins/releases?per_page=100"
REPO_RAW_BASE       = "https://raw.githubusercontent.com/kydorn/crosspoint-bento-plugins"
RELEASE_DOWNLOAD_PREFIX = "https://github.com/kydorn/crosspoint-bento-plugins/releases/download/"
MAX_RELEASES_BODY = 128 * 1024          // aligns with stream parser MAX_BYTES
RELEASES_BUF_CAP  = 4 + MAX_RELEASES_BODY // 131076
MAX_RELEASES = 100; MAX_APPS = 24       // parse full per_page=100 page; retain ≤24 latest apps (R2)
```
Request text to `xpui_dessen::system::dsn_net_request(&head, &[], &mut buf)`:
```
GET https://api.github.com/repos/kydorn/crosspoint-bento-plugins/releases?per_page=100
Accept:application/vnd.github+json
User-Agent:Bento-Apps
X-GitHub-Api-Version:2022-11-28
```
No spaces after `:`; `dsn_net_request` replaces the firmware UA (safe); wrapper
sets network sign and flushes owed frame. Do not use `http::Request::send`
(re-export bypasses xpui-dessen wrapper/flush). Raw/asset fetches (§2.3) use
`dsn_fetch_to_sd` **without** a `User-Agent` header (firmware default; avoids
duplicate UA headers, m2).

Response:
- negative result: `-4`/`DSN_ERR_UNAVAILABLE` → `NoWifi` copy (desktop missing
  net root, or device network unavailable; m12); `-2` → connection/IO copy;
  `-6` Cancelled → cancelled state; `-3` TooBig → Unexpected; `-1` Invalid →
  Unexpected; other negative → connection copy.
- non-negative `len`: `status = u16 BE buf[0..2]`, `skip = u16 BE buf[2..4]`,
  body `buf[4+skip .. 4+skip+len]` with bounds guard. `200` → parse; `403`
  or `429` → `RateLimited`; anything else → `Unexpected`.
- **No ETag/If-None-Match/validator:** no response headers through ABI;
  always full GET; checks run only on explicit Refresh (plus cold no-cache
  launch); one API request per check.
- Response >128 KiB: `TooBig` → Unexpected error (cached list/banner
  preserved). The request asks `per_page=100`; up to 100 releases are parsed
  (newest first) and only the latest per app is retained (≤`MAX_APPS=24`
  distinct apps; extra distinct apps beyond 24 are ignored, **not** a parse
  error). Releases beyond the first 100 are not fetched (no pagination in MVP;
  documented limit, not an error, R2/m10).

### 2.2 Parsing GitHub releases (`src/releases.rs`)

Stream `Parser` over `SliceRead(body)`: top-level `[ ... ]`, objects keyed
`tag_name` (cap 64), `draft` bool, `prerelease` bool, `assets` array of
objects (`name` cap 128, `size` u32 optional, `browser_download_url` cap 320);
skip everything else in place (bodies large; internal key cap 32 fits GitHub
keys). Release validation:
1. `draft == false && prerelease == false`.
2. Tag `<app>-v<MAJOR>.<MINOR>.<PATCH>`: last `-v` split; app
   `[a-z0-9][a-z0-9-]{0,63}`; version three `.`-separated u32 (same as
   CrossPoint `PluginLocations::parseVersion`).
3. Asset: prefer exact `<app>-<app>-v<version>.zip`, else first `.zip`; URL
   must start with `RELEASE_DOWNLOAD_PREFIX` and end `.zip`, length ≤320;
   else ignore release. `size` kept optional; if `size > MAX_ARCHIVE_BYTES`
   the release stays listed but update precheck rejects before download (§5.2;
   M3).
4. Highest valid version per app; equal duplicates keep first; malformed
   release objects ignored without error; top-level invalid → `Syntax`; zero
   valid → `NoReleases` → `Unexpected`. Parse up to `MAX_RELEASES=100` (full
   page); retain latest per app up to `MAX_APPS=24` distinct apps in first-seen
   order (newer apps beyond 24 ignored, not error); only latest-per-app entries
   remain allocated (≤24), transient release objects dropped each iteration;
   sorted by app ASCII-lowercase (deterministic). (R2)

### 2.3 Raw metadata and icons (no API rate limit)

For each app in sorted releases, after successful releases parse, refresh
metadata/icon **only if cache is not authoritative for that latest version**
(B4):
- Refresh metadata if `!meta_ok || meta_version != latest_version` or entry
  missing. Download raw
  `<REPO_RAW_BASE>/<tag>/plugins/<app>/app.json` via `dsn_fetch_to_sd` without
  `User-Agent` header (request `GET <url>\n`) to `<app_dir>/meta.tmp` (JSON
  temp, no converter extension requirement); read ranged ≤8192 B; delete
  `meta.tmp` on every success/error path. Parse with `json::parse_object`:
  `title` ≤64, `id` ≤128, `version` ≤32, `icon` validated basename
  `.png/.jpg/.jpeg` ≤64, `description` ≤256 bytes clamped/sanitized; a
  non-string/malformed optional `description` is ignored (→ fallback `No
  description`, never invalidates the manifest, m9); `requires` ignored.
  Authoritative metadata requires a non-empty title, a valid non-empty icon
  name, and any present `id` equal to the release identity (aliases accepted)
  and `version` equal to the release (missing title/icon or id/version
  mismatch is a failed fetch and retries next check). On success set `title`,
  `description`, `icon_name`, `meta_version = release.version`,
  `meta_ok = true`; on failure carry forward the old display fields
  (`title`/`description`/`icon_name`/`meta_version`) and keep `meta_ok=false`.
- Refresh icon if `icon_name` is **non-empty** AND (`!icon_ok ||
  icon_version != latest_version` OR the cached BMP for the **current**
  icon-name/version key is missing/unreadable OR the expected cache key
  computed from `(app, canonical_id(app), latest_version, icon_name)` differs
  from stored `icon_cache` (an icon-name change triggers refetch even when
  `icon_version == latest_version`, R3)). If `icon_name` is empty, skip (no
  URL exists) and mark `icon_ok=false` with fallback glyph. URL
  `<REPO_RAW_BASE>/<tag>/plugins/<app>/<icon_name>`; download to
  **`<app_dir>/rawicon.<ext>`** where `<ext>` is the validated lowercase
  source extension (`png`/`jpg`/`jpeg` from metadata icon name) so the
  converter picks the decoder (B1); request `GET <url>\n` (no UA header).
  Post-check bytes `0 < n <= MAX_ICON_RAW_BYTES (64 KiB)` (cannot abort
  mid-transfer, M3); call `dsn_image_convert(rawicon_abs, cache_bmp_abs,
  ICON_PX=56)`; delete `rawicon.<ext>` on every path. On conversion/read
  success set `icon_version = latest_version`, `icon_ok = true`,
  `icon_cache = cache name`; failure keeps prior `icon_cache`/display fields,
  sets `icon_ok=false` and retries next check; failed metadata/icon
  independently preserves the prior cached release icon for available rows
  too (`build_rows` prefers the carried cached release key/description,
  substituting the local installed icon only when the release BMP file is
  absent). An icon-name change changes the expected cache key, sets
  `icon_ok=false` and queues the new raw fetch while keeping the old BMP as
  display fallback; converter removes the destination before/on error so
  same-name regeneration can lose the old BMP.
- Fetch failures never fail the check; continue other apps. Any cancelled
  `dsn_fetch_to_sd` during metadata/icon fetch sets `swallow_back_once` (the
  queued Back event is consumed once; M9) and stops the metadata/icon queue
  for this check, preserving cache/list. Raw fetch sequential; temp files
  deleted on all paths (m7).
- `meta_version`/`meta_ok`/`icon_version`/`icon_ok` are stored in BNAS; only
  authoritative same-version metadata is used for package title validation
  (§5.2, B4).

### 2.4 Wi-Fi and error mapping

`connect_wifi()`: `system::dsn_wifi_connect()` wrapper flushes/signs; `>=0`
connected; `-4` no saved network; `-6` cancelled; other connect failure.
`wifi_ready` set true after successful connect/check; update jobs skip Connect
when true. Mapping:
- NoWifi (`-4` from wifi or net_request, including desktop no-net-root):
  title `Couldn't check for updates`; body `No Wi-Fi connection. Join a
  network in Settings, then try again.`
- Other connect/network failure: same title; body `Check your connection and
  try again.`
- RateLimited: title `GitHub rate limit reached`; body `Try again later.`
- Unexpected: title `Couldn't check for updates`; body `GitHub returned an
  unexpected answer. Try again.`
- Cancelled: cached list keeps/updates summary with banner `Check cancelled ·
  Showing last check <age>`; with no cache show error card title `Couldn't
  check for updates`, body `Check cancelled. Try again.`, Retry (chosen copy,
  added to PRD §5.13; no drafting question).
Inspect-only `.no-wifi` marker forces `NoWifi` on the **first** forced
connect/check only (in-memory consumed flag in the app session; the marker file
need not be deleted), so subsequent Retry in the same walk proceeds with the
net fixture and succeeds (desktop Wi-Fi always returns 0; M4/R3).

Connect failure during an update job ends it immediately: single-plugin update
(from details) keeps `Couldn't update Bento X. Old version kept.` (self
`Couldn't update Bento Apps. Old version kept.`), while Update all shows the
agreed copy `Couldn't connect to Wi-Fi. Nothing was updated.` without counting
rows as failed (rows stay Updates; succeeded/failed counts stay 0).

---

## 3. Installed discovery, own location, matching

### 3.1 Constants and manifest

```
ROOTS = ["/.crosspoint/plugins", "/plugins", "/.plugins"]
MAX_MANIFEST_BYTES = 8192; MAX_META_BYTES = 8192
MAX_LIST_BYTES = 32 * 1024       // grow 1 KiB -> 32 KiB once on DSN_ERR_TOO_BIG
MAX_DIRS_PER_ROOT = 64; MAX_DIRS_TOTAL = 96; MAX_BENTO_APPS = 24
MAX_TITLE_BYTES = 64; MAX_DESCRIPTION_BYTES = 256; MAX_URL_BYTES = 320
```
`Manifest { title, id, version, icon, description: Option<String>, requires }`:
extends Home's parser (`plugins/bento-home/src/discovery.rs:176`) with
optional `description` (string ≤256, sanitized/control-clamped; non-string or
malformed description is ignored → None, does **not** reject manifest, m9);
required fields/requires remain strict as Home; unknown fields ignored.
Strings sanitized: replace control chars (`<0x20`, `0x7f`, newline/tab) with
spaces and clamp UTF-8 boundaries for titles/descriptions/ids (m8).

### 3.2 Discovery FS, scan and own-location fallback

```
trait DiscoveryFs { list_dir(&mut self, dir: &str, out: &mut [u8]) -> i32;
                    read_at(&mut self, path: &str, offset: u32, out: &mut [u8]) -> i32;
                    app_dir(&mut self) -> Option<String>; }
```
`discovery::scan(fs, facts, releases) -> ScanResult`:
1. Own dir: `fs.app_dir()` trimmed; valid `/...` depth ≥1 ≤200 B; fallback
   search roots for folder `bento-apps` or manifest id
   `org.example.bento-apps`; derive `own_root`/`own_folder`.
2. For each root in `ROOTS`: list (1 KiB → 32 KiB on `-3`); parse
   newline entries ending `/`; skip empty/dot/non-UTF8/`>255`; sort ASCII CI
   + byte tie; cap 64/root, 96 total; skip duplicate folder names across
   roots (first wins). Skip `.installing` folders: probe via
   `fs.read_at(<dir>/.installing, 0, &mut [0u8;1]) >= 0` — **present even if
   empty**, matching CrossPoint `Storage.exists`/Home `file_exists` (m5); add
   incomplete candidate if folder/id matches Bento app, skip row. Read
   `<dir>/manifest.json` (513 B small → 8192 B); parse; skip invalid/non-
   Bento; record `InstalledApp { app_match, folder, root, dir, title,
   manifest_id, version, description, icon_name, is_self }`.
3. Own-location fallback: if no conventional root listable OR no Bento
   candidate found from conventional scan, and own_root distinct/listable,
   scan own_root with same bounded logic; always inspect own_dir directly and
   include own candidate (self) when readable. Self is included in rows only
   when a `bento-apps` release exists in the check result (otherwise ignored
   for rows but still fallback root). Host tests: own dir is `/app`
   (`fs=fixtures/<case>/app`), so self fixtures place `manifest.json`/files
   there; do not put self fixture under `/plugins/bento-apps` (M4).
4. Identity matching aliases table (same as before): bento-home; bento-library
   (`bento-library`,`library` / ids …, `org.example.library`); bento-firmware
   (`bento-firmware`,`firmware`); bento-stats (`bento-stats`,`reading-stats`);
   bento-webnovels (`bento-webnovels`,`webnovel-reloaded`); bento-apps
   (`bento-apps`/`org.example.bento-apps`); future app `<app>` → folder `<app>`
   or id `org.example.<app>`. Match first candidate per release app
   (self first, then root/list order); duplicates ignored; legacy folder kept
   as update target. Installed `app.bin` not required for listing (damaged
   app can be repaired); downloaded package always DSN1-validated.
5. `roots_ok` false only when none of ROOTS/own root listable and own folder
   unresolved/unreadable → `FolderNotFound`. Incomplete notice list returned.

### 3.3 Versions, rows, ordering, copy (`model.rs`)

`semver` exactly `MAJOR.MINOR.PATCH` u32; `is_newer`: invalid/missing
installed → update available (CrossPoint rule); equal/newer installed → up to
date; never downgrade; invalid latest ignored at parse.

Rows built from installed + releases:
- Updates, Up to date, Available; each sorted by app ASCII-lowercase then
  title; global row order updates → up-to-date → available; roots tabs filter
  Installed (updates + up-to-date), Updates (updates only), Available
  (available only); Update-all queue = Updates display order with `bento-apps`
  moved last; never Available. Root section captions are superseded by tabs.
- Copy/pluralization (m4, 0.1.1):
  - Updates summary `1 update available` / `N updates available`; `Checking…`;
    Updates empty outlined paper card title `You are up to date` with
    `1 Bento plugin · checked just now` / `N Bento plugins · checked just now`
    (zero installed: `Nothing to update` / `No installed Bento plugins`) and
    primary **Refresh** button (never solid info card; no root `All up to
    date` card);
  - update root subtitle logical `<old> -> <new>` (invalid empty old displays
    `unknown -> <new>`) on Installed and Updates; screen draws two text
    segments + vector arrow glyph (`draw_version_line`/`draw_version_arrow`,
    never ASCII `->` or Unicode arrow text). On Installed tab updateable rows
    add a short non-interactive 2 px outlined **New** pill before the chevron
    (`Update available` remains only the Details status line);
  - up-to-date root subtitle just `<v>` (e.g. `0.6.0`; no root checkmark);
  - available root subtitle `Latest <v>`;
  - notices: `Updated <title>.`; `Updated 1 plugin.` / `Updated N plugins.`;
    `Updated M · K failed.`; `Update cancelled.`; `Couldn't update <title>.
    Old version kept.`; `Bento Apps updated — reopen to use it.`; Installed
    empty card `No Bento plugins installed` / `Use Home > Plugins > Plugin
    Hub.` (`PLUGIN_HUB_HINT`); Available empty card `No new Bento plugins` /
    full `All published Bento plugins are installed` (wrapped complete lines,
    never ellipsized). Dynamic third-party titles in notices are bounded via
    `model::notice_label` (18 chars + `...`) only so static notice copy stays
    complete;
  - details version/status/hint copy: logical update `Installed <old> ->
    Latest <new>` rendered with the vector arrow glyph + `Update available`;
    up to date just `Version <v>` + checkmark `Up to date`; not installed
    `Latest <v>` + `Not installed`; hint card `Not installed` / `Use Home >
    Plugins > Plugin Hub.`; no bottom Up-to-date status card; Open failure
    `Couldn't open <title>.` (`open_failure_notice`);
  - `model::version_transition_parts` splits logical `A -> B` copy for the
    vector-arrow renderer while preserving `ARROW = "->"` for inspect/
    accessibility/host checks; static copy never ellipsizes (only dynamic
    user data may when genuinely too long), our own Bento plugin names fit in
    full;
  - per-tab root pagination readout `plugin_position_text(page_start,
    rows_on_page, tab_total)` = `min(page_start + rows_on_page,
    tab_total)/<tab_total> plugins` (always plural: `5/5 plugins`, `3/3
    plugins`, `1/1 plugins`, `5/8 plugins`, `8/8 plugins`, `4/8 plugins`),
    empty for tab_total 0.
- Description resolution: authoritative release metadata for latest version
  (`meta_ok && meta_version==latest`) → else carried prior cached description
  (metadata failure display fallback) → else installed manifest description
  sanitized → else `No description`; display fallback is never used for
  package validation (package checks use authoritative title/icon only).
- Notice precedence (m18/R3): if any failures in Update all → `Updated M · K
  failed.` (even if self succeeded; Connect failure uses the copy in §2.4
  instead); else if cleanup pending (R1) → self
  `Bento Apps updated — reopen to use it. Cleanup pending.` or `Updated N
  plugins. Cleanup pending.`; else if self was updated → `Bento Apps updated —
  reopen to use it.`; else `Updated N plugins.` Single update uses `Updated
  <title>.`; self `Bento Apps updated — reopen to use it.`; cleanup pending
  (`Updated Bento X. Cleanup pending.` / `Bento Apps updated — reopen to use
  it. Cleanup pending.`); marker-removal-after-commit failure (`Couldn't
  finish updating Bento X. It will finish next launch.`, single/update-all
  failure count). No draft/question strings.

---

## 4. Cache, snapshot, icons, descriptions

### 4.1 Snapshot BNAS v1 (`apps-cache.a` / `apps-cache.b`)

Flat files in `<app_dir>`; A/B checksummed like Home settings/snapshot, no
rename. Format (pre-release version 1; version mismatch rejected/tested):
```
Header: "BNAS" (4) | version u8=1 | seq u32 LE | payload_len u16 LE
Payload (total file MAX_SNAPSHOT_BYTES = 32 * 1024):
  last_checked u32 LE (Unix secs; 0 = unknown)
  app_count u8 (≤ 24 = MAX_APPS)
  per app:
    app (u8 len ≤64), title (u8 len ≤64),
    description (u16 len ≤256), icon_name (u8 len ≤64),
    latest_version (u8 len ≤32), tag (u8 len ≤64),
    asset_name (u8 len ≤128), asset_url (u16 len ≤320), asset_size u32,
    icon_cache (u8 len ≤32; BMP filename used for display; empty none),
    meta_version (u8 len ≤32; version raw metadata succeeded for),
    meta_ok u8 (0/1 authoritative metadata for latest_version),
    icon_version (u8 len ≤32), icon_ok u8 (0/1 BMP for latest_version AND
    current icon_name),
    flags/reserved u8 (0)
Footer FNV-1a-64 (8).
```
Worst-case fit: 24 apps × ~1.1 KiB = ~26.5 KiB ≤32 KiB with current caps
(description 256, URL 320, names ≤128). **Overflow policy (m11):** encode is
fallible; if encoded >32 KiB, skip cache write and keep previous valid slot
(document; cannot happen within caps). Decode validates magic/version/
lengths/UTF-8/bounds/checksum; any failure → None. A/B select: valid higher
seq (tie→A). Write other slot with `seq=last+1`; failure ignored (old slot
intact). Cache written only after successful check.

Checked-age labels (m19):
- No freshness threshold and no age-based auto-check: any valid cache opens
  directly; labels use `now.saturating_sub(last)` (clock moved backwards
  `now < last` → age 0 / `Checked just now`; avoid underflow).
- `last_checked == 0`/unknown clock: cached-list label `Last checked
  unknown`; after in-session successful check with unknown clock show
  `Checked just now` but cannot persist a meaningful age.
- Valid labels: `Checked just now`; `Last checked <N>m ago` (<60 min);
  `Last checked <N>h ago` (<24 h); `Last checked <N>d ago`.

### 4.2 Descriptions and metadata retry (B4)

- Installed manifest description available immediately from scan.
- Raw metadata fields stored with `meta_version`/`meta_ok`; only a successful
  same-version raw app.json sets `meta_ok=1`; failure leaves `meta_ok=0` (or
  old meta_version ≠ latest) with old display fields carried; next successful
  check retries because validity doesn't match latest_version; icon similarly
  `icon_version`/`icon_ok`; missing/failed icon retry next check.
- Packaging title validation uses `meta_ok && meta_version==release.version`
  only; otherwise id+version+non-empty title rule (§5.2).
- Sanitization (m8): all untrusted strings (manifest/app.json titles,
  descriptions, notices) replace control chars/newline/tab with spaces and
  clamp UTF-8 boundaries (titles 64, descriptions 256, asset strings caps);
  descriptions wrap as plain text (newlines normalized to space); inspect
  fields sanitized (no raw control chars). Missing description → `No
  description`.

### 4.3 Icons: 56 px cache, conversion, scheduling, focus (B1/B2/M2)

Constants: `ICON_PX=56`; `MAX_ICON_RAW_BYTES=64*1024`; BMP actual 510 B
(62 B header + 8 B/row padded ×56); decoded packed buffer 392 B (7×56);
`MAX_ICON_BMP_BYTES=2048` read cap. Cache name `ic-<16hex>.bmp` FNV-1a-64 of
`folder NUL id NUL version NUL icon_name` (Home `icon.rs:18`).

Pipelines:
- **Installed local icon** (`<dir>/<icon_name>`): if matching cache BMP
  missing/invalid, enqueue conversion `dsn_image_convert(local_abs, cache_abs,
  56)` in bounded stages (max 2 per tick, after first frame, before/after
  check independently of network); no network wait. After updates/relaunch
  new version (or legacy folder key) is enqueued automatically; until done
  row/details use fallback glyph or prior cached icon. Local source extension
  is the manifest icon name (validated `.png/.jpg/.jpeg`).
- **Raw latest/available icon:** download to `<app_dir>/rawicon.<ext>` (ext
  from metadata icon name; B1), convert with `dsn_image_convert(rawicon_abs,
  cache_abs, 56)`, read back ≤2048 B and decode BMP pure (`icon::decode_bmp`
  adapted from Home `icon.rs:52`: 1-bit, top/down, either palette, max side
  56, clear bit = ink). Delete `rawicon.<ext>` on all paths. Converter removes
  destination before/on error; same-name old BMP not retained (m6); cache
  keys include version/icon so cross-version old cache stays usable.
- Raw metadata/icon fetch + conversion scheduling: raw metadata fetch in
  check; raw icon fetch+convert queued (`FetchNextIcon`/`IconStep`, max 2
  fetch+convert per tick) after check list paints; failures ignored, existing
  `icon_cache`/fallback glyph; cancellation sets `swallow_back_once`.
- **Focused drawing:** focused row uses a **56×56 white tile, radius 8**
  exactly matching the icon box (same placement as mock CSS; no 60×60 inset
  -2). Fill `Rounded(8)` white tile at the icon box, then draw the black
  56×56 icon on top; if the icon is unavailable, draw the fallback glyph in
  `Ink::Black` on the same white tile (so glyph rows match icon rows). No
  white-ink image runs/inversion; `Renderer::draw_image` black-only is
  respected. Header Refresh (root and details) always uses shared
  `draw_refresh_icon` black on paper inside the 56×56 trailing tap target;
  no focus background/tile/ring and no white-ink helper. Details Back always
  uses shared `draw_header` plain black arrow on paper (no black
  square/focus/title shift). Shared dessen-ui untouched.
- Stale icon files are not pruned; legacy/canonical keys can duplicate BMPs
  (m13); documented; no cleanup in MVP (cache file count small).
- `icon_ok` false/`icon_cache` empty when cache missing/failed; icon loading
  schedule: startup cached BMPs for rows loaded synchronously; icon conversion
  stages run after first frame; after check new raw icon queue; after update
  rescan installs local icon queue.

### 4.4 Skeleton first frame, then Boot load/recovery/scan/check (order M1)

`new()` order §1.1 is chrome/status/clock/battery/size/inset only and enters
`Boot`; every launch (warm, stale or cold) first paints the static skeleton
with real header/Back/Refresh, real shared tabs with Installed active, and
footer placeholder. Boot update then runs own dir → load BNAS → **recovery**
→ scan installed → merge cached rows → load cached icons → initial phase.
With any valid cache (fresh or stale) the next frame is the **Installed**
tab (no skeleton content, no network, no automatic check; explicit Refresh
runs the staged Checking modal and updates rows without switching tabs); no
cache stays on the skeleton and runs the auto-check in the same Boot update
(wrapper/flush shows the skeleton while it runs; success lands on Installed). Keys/swipes/taps/actions are
ignored during Boot and Back on the skeleton cannot exit until Boot finishes.
Recovery before scan ensures restored plugins appear in the same launch and
quarantined folders stay hidden. eink-qemu X4 Pro measurements are in §8.2
(0.1.0 Boot-skeleton-first benchmark; tabbed 0.1.1 preserves the first-frame
skeleton contract; final 0.1.1 build awaits QA round 8 timing measurement).

---

## 5. Update transaction (no mkdir/rename)

### 5.1 Caps and package format (tightened, M3/M11/B3/M12)

```
MAX_ARCHIVE_BYTES        = 512 * 1024   // downloaded zip cap (current max 187,754)
MAX_PACKAGE_ENTRIES      = 32
MAX_PACKAGE_FILE_BYTES   = 384 * 1024   // max uncompressed file + scratch/backup cap
MAX_PACKAGE_TOTAL_BYTES  = 1024 * 1024
MAX_ZIP_NAME_BYTES       = 160          // "<app>/<file>" (file name cap 64)
MAX_PACKAGE_FILE_NAME    = 64
MAX_MANIFEST_BYTES       = 8192
```
Release zips: optional `<app>/` directory entry + flat allowlisted files
(§5.2); methods 0/8; ZIP32 only; directory entry stored 0 bytes CRC 0 (24 B
extra allowed). Max zip names/entries/caps enforced in verify; no writes until
verify passes.

### 5.2 Download, ZIP bounds, allowlist, verify (`src/package.rs`)

1. **Precheck & download:** delete stale `<app_dir>/_update.zip` and temp
   files at job start (m7); if release `asset.size` is known and
   `> MAX_ARCHIVE_BYTES`, abort before download with verify failure notice
   `Couldn't verify Bento X package. Old version kept.` (M3). Build `GET
   <asset_url>\n` (no `User-Agent`; m2); `system::dsn_fetch_to_sd` to
   `<app_dir>/_update.zip` (existing folder). Result `n`:
   `n <= 0` map negative (Cancelled→`Cancelled`; Denied/TooBig/IO→failure);
   post-check `0 < n <= MAX_ARCHIVE_BYTES` (ABI cannot abort mid-transfer;
   documented residual SD usage; M3), else delete and verify failure. Delete
   `_update.zip` on every success/failure/cancel/rollback path (checked;
   stale temp deleted at next job start; m7/B6).
1b. **Target precheck before backups/record (m5):** probe target folder (no
   `.installing` marker) and read `manifest.json` ≤8192 B validating it still
   parses as the expected target app/folder/installed version; failure aborts
   untouched with update-failure notice before any backup/record/marker write.
2. **ZIP reader:** `ZipArchive::open(reader, file_size=n)`:
   - EOCD search last ≤65,557 B in 512 B chunks, require `pos+22+comment_len
     == file_size`; reject ZIP64 sentinel values, multi-disk, entry count 0 or
     >32; central directory offset/size within file; step central extra/
     comment lengths (release zips carry ~24 B extra).
   - Entries: flags (reject encryption bit 0; allow data-descriptor bit 3
     using central sizes/CRC), method 0/8 only, CRC, comp/uncomp sizes, local
     offset. Require local header signature, local name **matches central
     name**, local name/extra lengths in bounds; data offset = local+30+
     names+extra; require `data_at + comp_size <= central_offset` and within
     file (reject overlaps/overflow); step central entry sizes safely.
   - **Entry roles (M12):** skip optional directory entry exactly `<app>/`
     (trailing `/`, zero uncompressed size, CRC 0, method 0; allow extra
     fields). All non-directory entries must be `<app>/<file>` single level
     (exact one `/`), `<app>` == release app, file name 1..64 bytes
     `[A-Za-z0-9._-]`, not `.`/`..`, not leading `.`, no `\`/control/space;
     duplicate normalized (ASCII lower + trailing dot/space trim) rejected;
     nested directories (`<app>/sub/...`), absolute/traversal names rejected.
   - **Allowlist (B5):** package file names must be in:
     `manifest.json`, `app.bin`, the package manifest's validated icon
     basename (`<file>.png/.jpg/.jpeg`; must equal release/declared icon name
     when authoritative metadata available), optional `README.md`,
     `device.json`, `plugin.js`, optional `config.json` (preserve-only; never
     overwrites an existing target config). Reject `token.json` always and
     reject everything else (including `apps-cache.*`, `bak-*`, `ic-*`,
     `_update*`, `meta.tmp`, `rawicon.*`, `*.tmp`, `*.part`, dotfiles,
     arbitrary plugin data). Require `manifest.json` and `app.bin`. Validate
     allowlist during verify before any target write. Self-update hard-
     protects own app files because private names/cache/backups are not
     allowlisted and never written; target write set is only allowlisted
     package files.
   - Sum uncompressed ≤1 MiB; each ≤384 KiB; compressed bounds; read
     compressed entry via 4 KiB input buffer through ranged reads and inflate
     raw DEFLATE with `miniz_oxide::inflate::core::{DecompressorOxide,
     decompress, inflate_flags}` (Library `series.rs:277` pattern) into
     fallibly allocated `Vec` exact `uncomp_size` (≤384 KiB); stored copies
     exact bytes. Verify `TINFLStatus::Done`, output len == uncomp_size, CRC32
     == central CRC (own IEEE table/Crc32 pattern Webnovels `zip.rs:42-70`),
     all compressed bytes consumed. Failure → Verify error (no target writes).
3. **Verify pass (before touching target):** iterate all file entries (skip
   directory): inflate/CRC/size; validate `manifest.json` (≤8 KiB) via
   `manifest.rs`: valid JSON, `manifest.id` accepted for release app (canonical
   `org.example.<app>` or known legacy aliases), `manifest.version ==
   release.version`, icon valid/allowlisted, non-empty title clamped 64;
   **title check (B4):** only if cached release metadata is authoritative for
   this version (`meta_ok && meta_version == release.version`) compare
   sanitized/title-trimmed; otherwise accept any non-empty title (never use
   fallback/carried-forward title to reject). `description` optional invalid
   type ignored; `app.bin` DSN1 validated:
   - magic `0x314e5344`; `mem_size % 16 == 0` (NOT 32; B3), `32 <= mem_size
     <= 4 MiB` (PSRAM; device facts PSRAM); `api` RVC flag (`0x80000000`) must
     be 0 and `api == DSN_API_VERSION (1)` (reject RVC); `entry` 4-aligned,
     `16 <= entry < mem_size`, 4-byte probe at entry; EOF check
     `read(mem_size)==0` (files shorter pass the read-at-EOF probe; files
     longer than mem_size fail). Real test vectors: Stats 72624 (mod32=16),
     Webnovels 3461072 (mod32=16), Home 222016, Firmware 112128, Library
     360320, API 1, entry 16.
   - Drop scratch after verify. Any failure → `Couldn't verify Bento X
     package. Old version kept.`; delete `_update.zip`; no target writes.

### 5.3 Backup, commit marker, write transaction, cleanup (B6/R1)

**Deletion semantics (R1):** `dsn_fs_delete` returns `DSN_ERR_IO` when the path
does not exist. Every cleanup delete uses a helper `remove_present(path) ->
Deleted|Absent|Failed`: probe presence with `fs.read_at(path, 0, &mut [0u8;1])
>= 0` (present even when empty); if absent return `Absent` (treated as
success); if present call `dsn_fs_delete` and require `0`, else `Failed`
(retry once; still failed => cleanup pending). Applies to `_update.zip` on
every success/failure/cancel/precheck path, `.done`, backup files, record
confirmation, and the `.installing` marker in uncommitted recovery when a
crash happened before marker write.

Flat files in `<app_dir>`:
- Backups `bak-<8hex>-<index>` raw old file bytes for each allowlisted
  package file existing in target. Scratch/backup cap 384 KiB; because there
  is no stat API, size-check an existing target file with a one-byte probe at
  offset `MAX_PACKAGE_FILE_BYTES`: `fs.read_at(path, 384*1024, &mut [0u8;1])
  != 0` means file extends past cap → abort before target writes with failure
  notice; `0`/negative (absent handled separately) means ≤cap. (R3)
- Record `bak-<8hex>.rec` (`BKUP` magic, version 1, target_dir ≤200,
  target_app ≤64, release_version ≤32, file_count ≤32, per-file name ≤64 /
  existed u8 / backup_index u8, FNV-1a-64 footer, ≤4 KiB). Validate target_dir
  on recovery is a known root + safe direct child or own_dir; reject others.
- **Commit marker `bak-<8hex>.done`** (R1): must contain **exactly one byte
  `b"1"`** (`0x31`). Only a file with length 1 and byte `b'1'` is valid and
  means the update is **committed** for both normal and self updates. Empty,
  partial, longer or different content is **invalid** and treated as
  uncommitted. A failed `.done` write (short/partial) deletes the partial
  `.done` via `remove_present` before rollback; rollback/recovery also delete
  any invalid `.done` via `remove_present` while treating the record as
  uncommitted.

Transaction order (single plugin; stage owners in §6.2):
1. Pre-check target dir still expected, no `.installing`; for self target =
   own_dir. Download + verify (§5.2) before any target change. Delete stale
   `_update.zip`/temps at job start (`remove_present`; absent success).
2. `Backup` stage: write backups + record (record last), check every write;
   failure → delete partial backups/record (`remove_present`); delete
   `_update.zip` (`remove_present`); notice failure; old untouched.
3. `Write` stage: write target `.installing` marker (non-self); failure →
   cleanup backups/record/zip; old untouched. Then write allowlisted package
   files in order with `manifest.json` last; skip existing `config.json`;
   never `token.json`; every `dsn_fs_write` result checked; failure → rollback
   (rollback/commit rules below).
4. `Commit` stage: write `.done` with exact content `b"1"` and verify readback
   content == `b"1"` (length 1); failure/partial → delete partial `.done` with
   `remove_present`, rollback. Then remove `.installing` marker (non-self)
   using `remove_present`; if Failed: update is committed (`.done` valid); keep
   marker/record/backups/.done; do NOT roll back; report exact notice
   `Couldn't finish updating Bento X. It will finish next launch.` (single;
   Update all counts it as a failed plugin → `Updated M · K failed.`); next
   launch committed cleanup removes marker and never restores. For self there
   is no marker.
5. Committed cleanup (after marker removed/self commit) — **exact ordering
   (R1):**
   1. `_update.zip`: `remove_present`; Failed → cleanup_pending flag (continue;
      stale zip also cleaned at next launch/job start).
   2. Backup files: each `remove_present`; any Failed → cleanup_pending, keep
      record + `.done`, stop cleanup (do not remove record/.done; retry next
      launch).
   3. Record: `remove_present(record)` then confirm absent via probe; if
      Failed/record remains → cleanup_pending, **keep `.done` and stop** (never
      delete `.done` while a record remains).
   4. Only after record confirmed absent: delete `.done` **last** via
      `remove_present`; Failed → cleanup_pending (record gone so no rollback
      possible; orphan `.done` cleaned next launch without restoring).
   5. Cleanup result: if no pending → normal success notice (PRD). If pending:
      - single non-self: `Updated Bento X. Cleanup pending.`
      - self: `Bento Apps updated — reopen to use it. Cleanup pending.`
      - Update all: if any failures → `Updated M · K failed.`; else if self
        updated with pending → `Bento Apps updated — reopen to use it.
        Cleanup pending.`; else `Updated N plugins. Cleanup pending.`
      Rows count as updated (move to Up to date); next launch cleans leftovers
      without restoring.
Rollback/commit rules:
- Rollback first deletes any partial/invalid `.done` with `remove_present`
  (must not be seen as committed), restores each existed=true backup (≤384 KiB;
  check write), deletes each existed=false target file with `remove_present`
  (absent success), then for non-self removes `.installing` marker **after**
  files restored via `remove_present`; marker absent counts as removed success
  (crash before marker write). Only after marker removed (or self restore
  complete) cleanup `_update.zip`, backups, record with `remove_present`
  checks; if marker removal or cleanup fails, keep marker (if present)+record+
  backups (uncommitted; `.done` absent/invalid) and report failure for
  next-launch retry. If restore itself fails, keep marker+record+backups, never
  mark `.done`; quarantine.
- Rollback never writes a valid `.done`; recovery never rolls back a valid
  `.done`-committed update or risks one when `.done` presence/content cannot
  be read safely (`DoneState::Error` keeps marker/record for retry); invalid/
  empty/partial `.done` is uncommitted. Uncommitted cleanup removes the record
  first (confirmed absent) and then backups/`_update.zip`, so a backup-delete
  failure leaves only harmless orphan backups, never a record without its
  backups.
- Record decoding/encoding validates every `RecordFile.name` with
  `valid_record_file_name`: single safe component ≤64 bytes, ASCII
  alphanumeric/`.`/`_`/`-`, no leading dot, no `.installing`, and package
  allowlist-compatible name; traversal/control/space names reject the record
  before rollback/recovery touches any path.
- `_update.zip` deletion uses `remove_present` on every path (success,
  rollback, cancel, verify failure, precheck failure, download failure where
  absent is success; stale deleted at job start); Failed sets cleanup_pending/
  retried next launch (m7/B6/R1).

### 5.4 Recovery on launch (B6/M1/R1)

Runs before scan (§1.1) from `<app_dir>` listing (16 KiB, grow once 32 KiB;
listing failure skips recovery with the quiet notice `Couldn't read update
records; will retry next launch.`):
1. Find `bak-*.rec` (cap 8), matching `.done` and backup files; validate
   record magic/version/checksum/lengths/target path (root direct child or
   own_dir) and every record file name (B2 rules above). Read `.done`
   listing-aware (1 byte): **valid iff file exists with length 1 and byte
   `b"1"`**; absent is uncommitted; empty/partial/other content is invalid and
   treated as uncommitted (delete invalid `.done` with `remove_present`;
   failure to delete does not make it committed because content validation
   fails); a read error is `UncertainCommit` and keeps `.done`/record/marker
   for retry without restoring.
2. For each valid record:
   - **Committed (valid `.done`):** never restore. For non-self, if target
     `.installing` marker is present (probe), remove via `remove_present`; if
     Failed keep marker+record+backups+done and stop (retry next launch;
     plugin remains quarantined). Then committed cleanup with R1 ordering:
     `_update.zip` `remove_present` (failure -> pending, continue); backup
     files `remove_present` (any Failed -> keep record+done, stop); record
     `remove_present` + confirm absent (Failed/remains -> keep `.done`, stop);
     only then delete `.done` last via `remove_present` (record gone; failure
     leaves orphan `.done`, cleaned next launch); leave committed files
     intact, never rollback.
   - **Uncommitted (no valid `.done`):** delete invalid `.done` if present via
     `remove_present`; restore existed=true backups and delete existed=false
     files via `remove_present` (absent success); on restore failure keep
     record/backups/marker and surface incomplete; on restore success remove
     `.installing` marker (non-self) **after** restore via `remove_present`;
     marker absent counts as removed success (crash between record and marker
     write); if marker removal Failed keep marker+record+backups for next
     launch; after marker removed/absent (or self) cleanup `_update.zip`,
     backups, record via `remove_present` checks (failure keeps record/backups
     for next launch; no valid `.done`).
3. Issue classification (`RecoveryIssueKind`): only restore failure/marker
   removal failure after uncommitted restore (`Quarantined`) and genuine
   leftover `.installing` markers without a record use `Incomplete install:
   Bento X — reinstall from Plugin Hub`; committed backup/record/zip cleanup
   failure uses `Updated Bento X. Cleanup pending.` (self `Bento Apps updated
   — reopen to use it. Cleanup pending.`; orphan cleanup uses Bento Apps);
   committed marker removal failure (`MarkerRetry`) uses `Couldn't finish
   updating Bento X. It will finish next launch.`; corrupt/invalid records
   (`CorruptRecord`) use `Couldn't read an update record; kept for retry.`
   (target label when known); unreadable `.done` (`UncertainCommit`) uses
   `Couldn't check update state for Bento X; kept for retry.`; recovery
   folders owned by issues suppress duplicate scan incomplete notices. Orphan
   `.done` with no record and orphan `_update.zip`/validated `bak-*` backup
   files with no record are removed via `remove_present` (no restore possible;
   no rollback). Invalid/unrecognized files untouched; only validated own
   naming touched; delete failures kept for next launch.

### 5.5 Self-update (hard-protected, B5/B6/R1)

Target = `own_dir` from `dsn_fs_app_dir`/fallback; `bento-apps` release
package; queued last in Update all (display order otherwise). No `.installing`
marker on own folder; use `.done` (exact `b"1"`, R1) commit marker: verify →
backups+record → write only allowlisted package files (hard-protect own
`apps-cache.*`, `bak-*`, `ic-*`, `_update.zip`, `meta.tmp`, `rawicon.*`, temp
names; allowlist rejects them; own private files never in package) → write
validated `.done` checked (partial deleted + rollback on failure) → committed
cleanup in R1 order (`_update.zip`, backups, record confirmed absent, `.done`
last; exact cleanup-pending notice above). Recovery committed valid `.done`
never restores; uncommitted (missing/invalid `.done`) restores, marker absent
does not apply. Success notice `Bento Apps updated — reopen to use it.`
(failure/cleanup pending variants above); failure `Couldn't update Bento Apps.
Old version kept.`; running old app stays usable; row updated to Up to date
after rescan. Host fixtures: own dir is `/app` with `manifest.json`/files
there (M4).

### 5.6 Failure matrix

| Failure point | Target files | Markers/backups/zip | Notice | Next launch |
|---|---|---|---|---|
| Wi-Fi connect fails | untouched | zip/temp `remove_present` (absent ok) | `Couldn't update Bento X. Old version kept.` | normal |
| `asset.size > cap` precheck | untouched | zip removed if present (absent ok) | `Couldn't verify Bento X package. Old version kept.` | normal |
| Download IO/denied | untouched | no `.part`; `_update.zip` `remove_present` | `Couldn't update Bento X. Old version kept.` | normal |
| Download cancelled (Back/Home) | untouched | `.part`/zip `remove_present`; queue stops; completed stay | `Update cancelled.`; swallow queued Back | normal |
| ZIP/bounds/allowlist/CRC/manifest/id/version/DSN1 verify fail | untouched | backups not created; zip `remove_present` | `Couldn't verify Bento X package. Old version kept.` | normal |
| Backup/record write fail | untouched | partial backups/record `remove_present`; zip removed | `Couldn't update Bento X. Old version kept.` | normal |
| Marker write fail (non-self) | untouched | backups/record/zip `remove_present` | `Couldn't update Bento X. Old version kept.` | normal |
| Package file write / `.done` write fail | restored from backups; new files deleted via `remove_present`; marker removed only after restore | partial `.done` deleted; uncommitted record/backups kept if cleanup/marker fails; zip removed | `Couldn't update Bento X. Old version kept.` | uncommitted recovery retries restore/cleanup |
| Marker removal fail after commit (valid `.done`) | new files committed | marker+record+done kept; no rollback | `Couldn't finish updating Bento X. It will finish next launch.` | committed recovery removes marker, never restores |
| Cleanup delete fail after commit/self success | committed files | record/.done kept per R1 ordering (never `.done` while record); zip absent ok | `Updated Bento X. Cleanup pending.` / `Bento Apps updated — reopen to use it. Cleanup pending.` / `Updated N plugins. Cleanup pending.` | committed cleanup retries, never restores |
| Power loss/crash mid-write | partial | marker+record (+valid done if committed) | not shown | uncommitted restore / committed cleanup |
| Self-update write/restore fail | restored; no marker | no valid `.done`; record cleaned/retried | `Couldn't update Bento Apps. Old version kept.` | uncommitted self restore |
| Update all plugin fails | that plugin old kept; others continue | cleanup per plugin; zip removed | final `Updated M · K failed.`; failed row stays Updates | normal |
| Invalid/partial `.done` | — | treated uncommitted; deleted via `remove_present` | n/a | restore/cleanup as uncommitted |
| Quarantined folder `.installing` no record | untouched | none | quiet incomplete note; row skipped | recovery/incomplete notice |

Non-destructive guarantee: no existing plugin file/config overwritten until
download+verification+backup+marker succeed; valid-`.done` committed updates
never rolled back; absent-file delete counts as success; `_update.zip` cleaned
on every path; Available plugins never downloaded/written.

## 6. Jobs, progress modal, cancellation

### 6.1 Check scheduling and icon stages (M8/M9)

- Every launch: `new()` enters `Boot`; first painted frame is the static
  skeleton with shared tabs (Installed active). `tick` returns `Msg::Boot`
  after first paint; Boot update runs BNAS load/recovery/scan/rows/cached
  icons (§1.1). No cache: `boot()` sets `ColdLoading` and runs the auto-check
  in the same update via `run_check` (wrapper/flush shows the skeleton while
  blocking); success writes snapshot/cache/rows and lands on Installed,
  failure error view. Cached (fresh or stale): next frame is Installed and
  no check runs on launch. Manual Refresh only when phase Idle runs staged
  Wi-Fi then GitHub fetch with the shared Checking modal; success refreshes
  rows while staying on the current tab (Installed rows gain full
  vector-arrow transitions + `New` pills; Updates populates); no-op while
  Checking/Updating.
- **Manual check modal (root/details Refresh + Retry):** `begin_check` sets
  `check_modal=true`, stage `Connecting` if `!wifi_ready` else
  `CheckingGithub`; `body()` returns shared `ProgressModal` with
  `operation:"Checking"`, `step:None`, `title:"Bento Apps"`, stage
  `Connecting to Wi-Fi`/`Checking GitHub`, `percent:None` (indeterminate).
  `run_check` paints stage via `flush_painted()` before `connect_wifi`, then
  defers `net_releases` one tick so the Checking GitHub frame paints before
  blocking; connect is
  skipped when `wifi_ready`; every success/error path clears the modal. Back
  is ignored/consumed while phase Checking (net request not cancellable).
  Details remains open across the check; cached failure sets the banner shown
  above ABOUT; success resyncs row/description. Inspect markers
  `.hold-check-connecting` / `.hold-check-github` hold at those stages for
  deterministic modal goldens.
- No auto-check while Update job runs; after job rescan installed/recompute
  rows from same releases (no API call).
- **Check cancellation:** releases `net_request` cannot be cancelled; Back
  consumed/ignored while blocking (up to 60 s socket timeout). Raw metadata/
  icon `fetch_to_sd` is cancellable: any Cancelled return sets
  `swallow_back_once` (consume the follow-up Back event once) and stops the
  metadata/icon queue; cached list keeps with `Check cancelled · Showing last
  check <age>` banner; no cache shows cancelled error/Retry.
- **Icon stages (M8):** after check success list paints with cached/fallback
  icons and snapshot saved; `IconStep` stages process the bounded queue (max 2
  conversions/fetches per tick): installed-local conversions (no network) and
  raw latest icon fetch+convert (network fetch via wrapper; cancellation sets
  swallow_back_once, leaves fallback). Between stages repaint; failures
  ignored/fallback; `_update`/temp cleaned. No icon stage runs during update
  job; pending queue resumes after job if needed.
- Check error mapping/copy §2.4; cached banners/clear points §1.2.

### 6.2 Update job state machine — one-tick-ahead (M8)

```
UpdateJob { queue, index, stage, current_title, stage_label, percent,
            single, started_from_detail, failed, succeeded, outcome }
JobStage: Connect | Download | Verify | Backup | Write | Commit | Next | Done
```
**Stage ownership (R3):**
- `Connect` (network): Wi-Fi; `Download` (network): asset fetch+size check.
- `Verify` (CPU, label `Checking package` 70): verify pass.
- `Backup` (CPU, label `Writing files` 92): backups + record; does not touch
  target package files yet.
- `Write` (CPU, label `Writing files` 92): `.installing` marker (non-self),
  package files manifest last; rollback on failure. **`.hold-write` park
  point:** when the next JobStep is about to execute `Write` (after the
  `Writing files 92%` frame is painted), inspect builds with `.hold-write`
  return without executing `Write` or returning further tick messages, so the
  modal stays at `Writing files 92%` with no target writes (backups+record
  exist only in the test fixture copy).
- `Commit` (CPU, label `Writing files` 92): write/validate `.done` (`b"1"`),
  remove marker (non-self), committed cleanup ordering `_update.zip` →
  backups → record confirmed absent → `.done` last; notice/commit semantics
  §5.3. `flush_painted()` is called before `Verify`, `Backup`, `Write`, and
  `Commit` (CPU/SD stages); no extra `flush_painted()` before network stages
  (wrappers flush).
**Timing contract:** each state change (stage/label/percent/target) is made
in `update()` **before returning**, never inside a blocking call before flush.
`tick()` returns `Msg::JobStep` only for a job whose next action belongs to
the already-painted stage. In `update(JobStep)`:
- For network stages (`Connect`/`Download`): execute the blocking wrapper
  (`dsn_wifi_connect`/`fetch_to_sd`); do **not** call `flush_painted()`
  (system wrapper flushes the owed frame itself, avoiding duplicate refresh).
  Back/Home cancellation only works in `Download` fetch; `Connect` Wi-Fi
  connect has no cancel polling → Back queued/ignored, consumed after return
  while job active.
- For CPU/SD stages (`Verify`, `Backup`, `Write`, `Commit`, cleanup): call
  `dessen_ui::frame::flush_painted()` before blocking so the painted label
  matches the stage about to run; then run action; check every result.
- After the action returns, set next stage/label/percent/target (or outcome)
  and return; XPUI renders the new modal frame before the next tick. Repeat.
- `.hold-write` park point is owned by the `Write` stage boundary above
  (after modal `Writing files 92%` is painted, before marker/files write).
Flow:
1. `Connect` (only if `wifi_ready == false`): label `Connecting to Wi-Fi`,
   percent `None` (indeterminate modal); failure ends job with update failure
   notice old kept; success sets wifi_ready and advances Download. Back during
   Connect ignored/queued (no cancel).
2. Per target: `Download` (label `Downloading`, percent milestone; fetch asset
   zip; Cancelled → whole job stops, current untouched, completed stay, notice
   `Update cancelled.`, set `swallow_back_once`; other failure → record
   failure, next target or end single) → `Verify` (`Checking package`; verify
   pass; failure record/cleanup zip, next) → `Backup` (`Writing files`;
   backups+record; failure cleanup) → `Write` (`Writing files`; marker
   non-self, package files manifest last; rollback on failure) → `Commit`
   (`Writing files`; `.done` (`b"1"`) validated, marker removal checked,
   committed cleanup order; cleanup-pending/commit notices §5.3) → success
   count; next.
3. `Done`: clear job, rescan installed/recompute rows, notice per §3.3
   precedence; started-from-detail returns to root list with notice; no
   auto API check.
Input while job active: `on_key`/`on_swipe` return `Some(Msg::Ignore)` (no
navigation); Back during Download is read by firmware fetch cancellation and
the following Back event swallowed once; Back during Connect/Verify/Backup/
Write/Commit ignored; Confirm/keys ignored. Home leaves app as firmware
does. `swallow_back_once` is set by **any** cancelled `dsn_fetch_to_sd`
(update asset, raw metadata, raw icon during check/icon stage) and consumed
once in `on_key`/update so app does not exit/pop twice (M9).

### 6.3 Progress mapping (stage-based monotonic, M8)

Milestones per plugin: Downloading `42`, Checking package `70`, Writing files
`92`; done/next base advances. Single plugin percent = milestone (42/70/92;
Connect `None`). Update all: `percent = ((index * 100) + milestone) / total`
(e.g. 1/3 Downloading 14%, 2/3 47%, 3/3 Writing 97%; last done briefly 100
before close). Never decreases; pure `model::progress_percent` tested. Mock
`progress-all.png` 42% at Plugin 1 of 3 is illustrative (§0.2 #9);
`progress-single.png` Writing files 92% captured via `.hold-write`.
Shared modal data:
`ProgressModalData { operation:"Updating", step: if total>1 { Some(
ProgressStep{label:"Plugin", index, total}) } else None, title: current
display title, stage: stage_label, percent: Some(p) (None for Connect) }`;
manual check uses `operation:"Checking", step:None, title:"Bento Apps",
stage:"Connecting to Wi-Fi"|"Checking GitHub", percent:None` (indeterminate
220 px card, no bar). No custom chrome/buttons; scrim is only dither. Before blocking CPU stages
call `flush_painted` after modal painted (§6.2); network wrappers flush.

### 6.4 Cancellation summary

- **Asset download:** hardware Back/Home cancels mid-transfer in firmware
  (no file kept, `DSN_ERR_CANCELLED`); app cannot cancel programmatically.
  Back → `Update cancelled.` + queue stop + `swallow_back_once`.
- **Raw metadata/icon fetch during check:** cancels the same way; set
  `swallow_back_once`, stop icon queue, keep cached list/banner/error
  handling (M9).
- **Verify/Backup/Write/Commit/Connect:** not cancellable; Back consumed/
  ignored; `flush_painted` before CPU stages; rollback on failure.
- **Releases check `net_request`:** not cancellable; Back ignored until
  response/60 s timeout.

---

## 7. UI / screen specification

Custom `Screen` + Nodes (Home/Webnovels pattern), mapping the 14 approved
0.1.1 mock screens including the manual-check modal. **All coordinates relative to `header.content_top` from shared
`header_layout`**; for `inset_top=0`, `content_top=102` (rule 90 + gap 12)
whereas mock CSS uses 104 (2 px illustrative offset; goldens follow shared
header; M5/m3). Desktop mock's y values may be +2; all row/caption geometry
below is relative.

### 7.1 Shared chrome (`views::HeaderChrome`)

Header uses shared `header_layout_with_trailing` + `draw_header` on root and
details (detail title `Plugin details`, root title `Bento Apps`). Both headers
have the trailing 56×56 Refresh tap target when trailing width is present:
shared black `draw_refresh_icon` glyph on the white header at all times
(matching Bento Firmware `HeaderChrome`), touch-only, no black rounded-square
background, white-on-black glyph, focus tile or ring; describe `button
"Refresh" style=icon focused=no`. Detail Back is always the plain shared black
arrow on paper (no black square, no focused Back report/drawing/title shift;
tap or Back key returns to list; root Back exits). Back and Refresh are not
keyboard focus stops; detail focus stops are `Open`/`Update` only (when
present).

### 7.2 Tabbed root layout, pagination and readout

Content x 20, w 440. **Constants:** `TAB_ROW_H = dessen_ui::tabs::ROW_H = 56`,
`TAB_CONTENT_GAP=12`, `SUMMARY_H=22`, `GAP_SUMMARY_BUTTON=6`, `PRIMARY_H=56`
radius 20, `EMPTY_H=92`, `CAPTION_H=16` (details ABOUT only), `ROW_H=96`,
`ROW_GAP=6`, `ROW_PITCH=102`, `TOP_BLOCK_ROW_GAP=16`, `NOTICE_BOTTOM_GAP=10`,
`BOTTOM_MARGIN=8`, `FOOTER_GAP=4`, `FOOTER_PLACEHOLDER_W=80`. Old Apps root
captions/`GAP_BLOCK_CAPTION`/`CAPTION_ROW_GAP`/`ROW_SECTION_GAP`/`ALLGOOD_H`
are removed (superseded by tabs).

**Shared tabs:** `root_tabs_rect` places a 440×56 hit row at
`header.content_top` with `dessen_ui::tabs::tabs_geometry::<3>` (40 px 2 px
outlined outer pill radius 18, 4 px inner inset, segments 144 px each, active
solid-black inner pill radius 14 with white small-bold text; inactive paper
with black text). Labels `Installed`, `Updates`, `Available`; active defaults
to Installed. Draw via `draw_tabs` + describe `tabs "<active>"
style=page focus=none`; declare each full 56 px hit rect as
`Msg::TabTap(index)`. `RootTab` (`index`/`from_index`/`step`/`matches`) and
`tab_row_indices(rows, tab)` filter global rows: Installed = installed rows
(updates first in canonical order, then up-to-date alphabetical), Updates =
installed `Update` rows, Available = `Available` rows. A per-tab Vec of
global indices maps logical tab rows to row/icon data.

Vertical flow relative to `content_top` (golden 102, mock 104 = +2):
- Tabs row `102..158` (visual outer pill `110..150`); tab content starts
  `102 + 56 + 12 = 170`.
- Notice/banner if non-empty (small bold, up to 2 lines, `NOTICE_BOTTOM_GAP`
  10) appears directly below tabs above tab content; it shifts the tab top
  block/rows down.
- **Installed tab:** no top block; rows start at content top; 5 rows fit
  (`170..674`), footer band below; 8 installed rows paginate 5 then 3
  (`5/8` → `8/8`). 0 installed: outlined card `No Bento plugins installed` /
  `Use Home > Plugins > Plugin Hub.` at content top (92 px), no footer,
  focus none.
- **Updates tab:** pending >0: summary y `170..192` (`N updates available`
  left small bold; checked label right small), gap6, Update-all solid primary
  `198..254`, `TOP_BLOCK_ROW_GAP` 16, rows start `270` (4 rows per page:
  270..672; 8 updates paginate `4/8` → `8/8`; footer `tab_total`); initial
  focus first update row, Update-all reachable via Up. Pending ==0: outlined
  paper card y `170..262` (checkmark at x+18..42, text x+56 width 372, title
  y+13 and sub y+50 for one line, or centered title y+4/sub y+36 when sub
  wraps to 2 complete lines: `You are up to date` / `N Bento plugins · checked
  just now` or `Nothing to update` / `No installed Bento plugins`), gap16,
  full-width **Refresh**
  solid primary `278..334` (`Focus::Refresh`, sole content focus stop,
  inspect `button "Refresh" style=prominent focused=yes|no` beside header
  `button "Refresh" #1 style=icon`), no footer.
- **Available tab:** rows start at content top (5 rows fit; 8 available
  paginate `5/8` → `8/8`). 0 available: outlined card `No new Bento plugins`
  / full `All published Bento plugins are installed` at content top (92 px);
  text x+16 width 408, body wrapped to complete lines and block vertically
  centered (3 px gap for 2 lines, 5 px for 1; never ellipsized), no footer,
  focus none.
- **Pagination (`root_page_geometry`):** footer band = small line height
  (18) + `FOOTER_GAP` (4) = 22 when the current tab has rows, so
  `viewport_bottom = screen_h - 8 - 22 = 770`; rows at `ROW_PITCH` while
  `row_top + ROW_H <= viewport_bottom`, guarantee at least one row on short
  viewports. No partial rows/continuous scroll. Logical indices are within
  the current tab; page_start is per tab and resets to 0 on tab switch.
- **Footer readout:** fixed at y `screen_h - BOTTOM_MARGIN - small_lh =
  774..792`, right-aligned 4 px inside content right (edge 456), small
  regular; `plugin_position_text(page_start, rows_on_page, tab_total)` =
  `min(page_start + rows_on_page, tab_total)/tab_total plugins` always plural
  (`5/5`, `3/3`, `1/1`, `4/8`, `8/8`). Hidden on empty tabs/full
  errors/details; fixed across page switches. `root_footer_rect`; skeleton
  draws 80×8 placeholder at y 779..787.
- **Row rendering:** 440×96 radius 20; focused solid black/white with 56×56
  white radius-8 icon tile and fallback glyph; sub copy from model: logical
  update `0.5.10 -> 0.6.0` drawn as two text segments + vector arrow glyph
  (up-to-date `0.6.0` no root checkmark, available `Latest 0.2.0`; no root
  status chips). Installed tab updateable rows draw the non-interactive
  **New** pill: small bold text, 2 px rounded-8 **stroke-only** outline,
  height 24 at row `y+47`, right of the row before chevron
  (`chev.x - 8 - width`), white outline/text on focused rows and black
  outline/text on paper; title keeps full width, subtitle width ends 10 px
  before pill. The short pill leaves the full transition and our own Bento
  plugin names un-truncated at device metrics; Updates rows have no pill.
  It is not a declared interaction, not a capsule, and does not trip taps
  standards. `row` describe keeps `subtitle` (logical `old -> new`), plus
  `arrow="vector"` for transitions / `"none"` otherwise, `installed`,
  `latest`, `state`, `opens="Plugin details"`, `selected=yes|no`; only rows
  on the current page are drawn/declared tappable.
- **Navigation:** touch tab hit -> `Msg::TabTap` (Idle only; ignored during
  Boot/ColdLoading/Checking/Updating); Left -> previous tab, Right -> next
  tab (clamped); SwipeDir::Left -> next tab, Right -> previous (clamped)
  globally on root Idle; tab switch sets `page_start=0` and focus to first
  actionable row/button of the tab (Updates empty -> Refresh; empty
  Installed/Available -> Focus::None). Up/Down move focus across tab
  content stops; PageUp/PageBack + swipe down previous canonical page,
  PageDown/PageForward + swipe up next page; page switch focuses first row of
  new page; focus crossing page flips `page_start` to canonical page
  containing target (`ensure_row_page`). Rebuild/refresh resets page 0 when
  rows reset or clamps (`rebuild_rows(true)`, job finish, check success,
  icon refresh). Details Back sets focus to the opened row and ensures its
  page in the unchanged origin tab. Full errors keep existing outlined error
  card + Retry at content top with tabs hidden and footer hidden.

### 7.3 Skeleton (`skeleton.png`)

Shown first in `Boot` on every launch, then `ColdLoading`/inspect
`.loading-hold` (and reused by `boot-first-frame` golden). Shared header
`Bento Apps` + back/refresh; real shared tabs below header with Installed
active (same 56 row/40 pill/4 inset geometry, `tabs "Installed" style=page
focus=none`); tab content starts `content_top+56+12`; five outlined row cards
96 h gap 6 with icon outline 56×56 radius 10, title 148×10, subtitle 112×8,
chevron 16×26 (Installed layout: no summary, Update-all or captions);
right-aligned 80×8 footer placeholder bar in the readout position; no
text/rows/focus. Back declared by `views` but `back_enabled=false` during
Boot (tap ignored; enabled after Boot); refresh no-op; tab hits not declared
on skeleton. Inspect `.hold-boot` holds Boot at this frame and checks ignored
input in `boot-first-frame`.

### 7.4 Plugin details (`details-update`, `details-up-to-date`,
`details-available`)

Header: shared `draw_header("Plugin details")` plain Back + plain shared
`draw_trailing_refresh` glyph (always unfocused/touch-only); tap Back/Back key
returns root. Content x20 w440:
- Identity top `content_top` height 84: frame 72×72 radius16 border2, 56×56
  icon; text x frame.right+16 (108): title body bold; version line small at
  top+36 (line-height 18): update logical `Installed 0.5.10 -> Latest 0.6.0`
  drawn with the vector arrow glyph (plus inspect `text` description of the
  logical string with `arrow="vector"`), up-to-date simplified `Version
  0.3.0`, not-installed `Latest 0.2.0`;
  status line at `top+36+18+8 = top+62` (clear gap below version), status
  font small bold; Up-to-date 12 px checkmark rect is vertically centered in
  the status line box (`status_y + (status_lh-12)/2`) then text x+17. Status
  copy `Update available` / checkmark + `Up to date` / `Not installed`.
- Notice line: if `notice`/`banner` non-empty, drawn small bold wrapped up to
  2 lines starting at `top+84+8`; ABOUT caption moves below it; otherwise
  ABOUT caption stays at `top+84+16 = top+100`. ABOUT + description wrap
  440 width, clip/scroll by PageUp/PageDown/swipe; bottom limit above actions
  −12 or screen bottom−20 when no bottom control; scrollbar when overflow.
  No description → `No description`.
- Bottom actions shared `detail_action_rects` (x20 w440 radius20 56h; gap12):
  - update available installed non-self: stacked **Open** outlined secondary
    above **Update** full-width solid primary (Update top 724, Open top 656,
    both y..+56); Open unfocused paper/black outline, focused solid black/
    white text+inset ring; Update solid black/white with inset ring when
    focused; labels described `Open <title>`/`Update <title>` (`label="Open"`
    style `bordered` when outlined/unfocused or `prominent` when focused/
    primary; `label="Update"` style `prominent`), focused=yes|no.
  - up to date installed non-self: one full-width primary **Open** (solid
    black/white, focused inset ring); no bottom status card/Version text.
  - installed self: no Open (recursive self-open avoided); update-available
    shows full-width primary Update; up-to-date self has no bottom action.
  - not installed: static outlined hint card 440×72 at screen_h−20−72 with
    `Not installed` / `Use Home > Plugins > Plugin Hub.`; no Open/Update.
  - `Open` calls `device::open_app_dir` → validates dir and existing
    `<dir>/app.bin`, calls `dsn_open_app(path)`; non-zero (or missing app.bin)
    sets notice `Couldn't open <title>.` and stays on details. Host inspect
    marker `.fail-open` forces failure; inspect success walk records
    `[launch app <path>]`.
- Detail focus stops: `Open` if installed non-self + `Update` if
  update-available; initial focus = Update if present else Open if present
  else none (not-installed or self up-to-date has no focus stop). Directional
  clamp: Up/Left previous, Down/Right next (no wrap); with zero stops keys do
  nothing and no focus is drawn. Confirm activates: Open→launch, Update→single
  update job. Header Refresh is touch-only (manual check modal via tap);
  Back key/tap returns list (not a focus stop); PageUp/PageDown or swipes
  scroll description. No job notice on details; details-triggered update
  returns root with notice.
- Inspect: bar `Plugin details` pushed=yes; shared unfocused `button "Plugin
  details" role=back`; `button "Refresh" style=icon focused=no`;
  `Open/Update <title>` buttons with label/style/focused; status,
  description, notice text; hint text; no Install role.

### 7.5 Focus, keys, touch, inspect summary

- Root initial focus per tab: Installed/Available → first row (or none when
  empty; Installed canonical order updates first then up-to-date); Updates
  with pending → first update row (Update-all reachable via Up); Updates empty
  → sole **Refresh**; full error → Retry. Focus stops content controls only:
  UpdateAll (N≥1) + rows on Updates, rows on Installed/Available, Refresh
  alone on Updates empty, Retry alone on full error; header Refresh/Back and
  root tabs are touch-only/not focus stops. Up/Down move focus with clamp
  (Up from first update row reaches UpdateAll; Down returns to first row); row
  focus may flip page to keep target visible; Confirm activates. Left/Right
  switch tabs globally (clamped); horizontal swipes do the same; tab switch
  resets page=0 and focus to first actionable row/button (or none/Refresh).
  PageUp/PageBack + swipe down previous page; PageDown/PageForward + swipe up
  next page within current tab (focus first row new page; clamp). Full errors
  hide tabs; cached banner/notice sits below tabs above content. Focus drawing
  per §7.2/§7.4; Retry and Updates-empty Refresh solid black + white inset
  ring; row solid black + white radius-8 icon tile; Installed **New** pill
  white outline/text on focused rows; header Refresh drawn plain black on
  paper.
- Detail focus per §7.4; Back and header Refresh never focused; no focused
  Back/Refresh report or drawing; Back returns to origin tab/page/focus; a
  details-triggered update returns to origin tab (Updates becomes empty state
  + notice + Refresh if none remain).
- During job/check: `on_key`/`on_swipe` return `Ignore` while phase
  Checking/Updating; `TabTap` ignored unless Idle and no full error/detail/job;
  queued fetch-cancel Back swallowed once; Back during blocking check ignored
  (net request not cancellable).
- Touch: tabs full 440×56 row with 3 hit rects; rows 96, buttons 56, header
  back shared, Refresh 56×56 root+details + Updates-empty primary Refresh,
  UpdateAll 56, Retry 56, Open/Update 56, pagination swipes root, description
  swipes details; taps outside no-op. Multiple Refresh buttons (header icon +
  Updates-empty primary) are distinguished in inspect by `#1` icon and `#2`
  prominent.
- Inspect/accessibility: row/icon/button/tabs descriptions as above; root
  tabs `tabs "<active>" style=page focus=none`; Installed pill text `New`
  appears as drawn text; row `arrow="vector"` and Details logical version
  text description with `arrow="vector"` verify the vector glyph; no drawn
  text element contains `->` (logical strings only); root footer readout
  drawn as text (`N/M plugins`); shared ProgressModal `progress <stage>
  percent=<n>` or indeterminate no-percent; notices/banners/description/
  status drawn as text;
  skeleton has real tabs text `Installed/Updates/Available`, no rows/focus;
  inspect-only markers (compiled out release): `.loading-hold`, `.hold-boot`
  (hold Boot skeleton first frame and ignore input), `.no-wifi`
  one-shot, `.no-location`, `.hold-write`, `.fail-write`, `.fail-delete`
  (path/leaf delete fails), `.fail-list` (recovery list fails), `.fail-open`
  (Open nonzero), `.hold-check-connecting` / `.hold-check-github` (hold
  manual check modal at that stage).
- Ink: `Ink::Black`/`Ink::White` only; no grey/dither except modal scrim;
  shared checkmark 12 px (details + Updates-empty card); Installed **New**
  pill is stroke-only rounded-8 outline, never a capsule/button; vector
  version arrow uses the text ink (2 px shaft + arrowhead, centered); no
  overlaps/static-copy clipping at 480×800 (device metrics: full transitions,
  New pill, empty card sentences, errors/notices wrap complete lines);
  tab labels centered in equal segments. Static copy never ellipsizes; only
  dynamic third-party titles/descriptions may when genuinely too long, our
  own Bento plugin names never do.

---

## 8. Memory, performance and build budget (M11)

### 8.1 Constants and provisional reservations

```
ICON_PX=56; MAX_ICON_BMP_BYTES=2048; MAX_ICON_RAW_BYTES=65536
MAX_RELEASES_BODY=131072; RELEASES_BUF_CAP=131076
MAX_APPS=24; MAX_RELEASES=100; MAX_BENTO_APPS=24  // full per_page=100 parse; retain ≤24 latest apps
MAX_SNAPSHOT_BYTES=32768; MAX_DESCRIPTION_BYTES=256; MAX_URL_BYTES=320
MAX_PACKAGE_FILE_BYTES=393216; MAX_ARCHIVE_BYTES=524288
MAX_PACKAGE_TOTAL_BYTES=1048576; MAX_PACKAGE_ENTRIES=32
MAX_LIST_BYTES=32768; MAX_MANIFEST_BYTES=8192; MAX_META_BYTES=8192
```
Implemented reservations (multiples of 256 B; measured by `dsn test --peaks`):
```
release: xpui_dessen::heap!(786_432);   // 768 KiB, 45% over measured 540,136 B peak
inspect: xpui_dessen::heap!(655_360);   // 640 KiB for the 360 KiB package fixture;
                                        // keeps test app within dessen 1 MiB desktop block
both:    xpui_dessen::stack!(8_192);    // 8 KiB, 18% over measured 6,952 B peak
.cargo/config.toml --defsym=APP_MEM=1310720 (1.25 MiB), APP_STACK=8192
```
Measured release 0.1.1: `app.bin` **207,928 B** (`sha256
e1144b79639b5a60c458d07333ea2577b0a9951569ed55f40a6e06b7a519b60f`), `dsn`
printed card **208,320 B** (uses source `app.json` 392 B), asks **1,002,912 B**,
code **200,144 B**, constants 7,778 B, heap peak 540,136 B, stack peak 6,952 B;
132 walks / 84 goldens / 58 storage fixtures + 12 net roots / 22 host unit
tests. Actual staged card files under `build/plugin/bento-apps/` total
**208,429 B** (`app.bin` 207,928 + `manifest.json` 293 + `bento-apps.png` 208, crisp 64×64
1-bit native Blocks icon sha256
`f2bd2722b2cc1d0259d5c77b109428d76353f972ce73a518aa590b6e5ba6b404`, manifest
sha256 `d39eed52fbb0869cf819b7ce559693e8e20f43c31238156a0873bd5f089f8f1a`),
because the staged manifest omits `$schema` (D4). `Cargo.toml
[package.metadata.dessen.budget]` reflects those measured absolute peaks
(`asks=996928`, `code=194168`, `heap_peak=540136`, `stack_peak=6952`,
`slack=1024`). PSRAM boards allow up to 4 MiB app block
(`CrosspointServices` MAX_APP_MEMORY 4 MiB); 1.25 MiB asks leave headroom
above the 1,002,912 B measured ask. Manifest
`requires: ["psram"]` mandatory (heap+code > 61,440 B). The inspect build raises
the heap (not lower, as first projected) because the large-package update walk
needs the same extraction headroom while staying within dessen's 1 MiB desktop
block. Inspect builds process pending icon tasks synchronously at the end of
Boot update (when no check is pending), check finish and job finish so
test-build goldens remain single-frame; release builds keep bounded tick
stages.

### 8.2 Startup timing on eink-qemu X4 Pro

Historical 0.1.0 benchmark (prior to the 0.1.1 tabbed root; the Boot-first
skeleton frame remains the first painted frame in 0.1.1; QA round 8
measures the final tabbed build). Measured on the 200,596 B 0.1.0 build against the archived old 198,372 B build
(`sha256 b0fb8438…05cc64ed`) with `tools/measure_startup.py --old <old-dir>
--new build/plugin/bento-apps --reps 3` (no `--turbo`; X4 Pro real CrossPoint
`develop` firmware, guest RTC base 2026-01-01T09:00:00, Wi-Fi on for live
stale/cold checks). Cards are built by the script from `tests/fixtures/storage`:
`updates` with BNAS `last_checked=1767257900` (warm fresh), `updates` unchanged
(stale auto-check), and `cold-self` (no cache). Guest ms below are from
`[ACT] Entering activity: DessenApp` to first app `displayBuffer` render /
`frames.json` panel frame (`P`); values are medians (range) of 3 runs:

| Scenario | Old 198,372 B first frame | Old loaded list | New 200,596 B first frame | New loaded list |
|---|---|---|---|---|
| Warm fresh cache | list +1,121 ms / +1,379 ms (1276–1576) | +1,121 / +1,379 | **skeleton +245 ms / +619 ms (574–717)** | +1,718 / +2,037 (2018–2105) |
| Stale auto-check | list +1,120 ms / +1,628 ms (1590–1648) | +1,120 / +1,628 | **skeleton +245 ms / +500 ms (376–566)** | +1,717 / +2,061 (2050–2240) |
| Cold no-cache | skeleton +333 ms / +607 ms (583–824) | +9,717 / +9,992 (9280–10452) | **skeleton +245 ms / +467 ms (392–541)** | +8,593 / +9,088 (8564–8917) |

The cold loaded list is network-bound (live GitHub check and raw metadata/icon
fetches) and varies several seconds between runs; the skeleton first-frame
improvement is deterministic. On warm/stale the new skeleton first frame is
~875 ms earlier at render (~55–70% earlier at panel frame); the loaded list
paints ~0.6 s later than old because it follows the extra skeleton refresh.
Exact 2027-01-01 run dirs under `$HOME/.cache/dsn/emulator/`:
warm old `20270101-224411-x4pro`, `224416-x4pro`, `224422-x4pro`, new
`224428-x4pro`, `224430-x4pro`, `224433-x4pro`; stale old `224436-x4pro`,
`224444-x4pro`, `224452-x4pro`, new `224500-x4pro`, `224508-x4pro`,
`224516-x4pro`; cold old `224523-x4pro`, `224536-x4pro`, `224549-x4pro`,
new `224601-x4pro`, `224613-x4pro`, `224625-x4pro`.

### 8.3 Peak drivers

- **Check:** releases response 131,076 B + retained releases (≤24 latest apps,
  ≤100 parsed with transient release objects dropped; ~20–30 KiB including
  caps) + rows/model/snapshot encode (≤32 KiB) + icons (≤24×392 B decoded +
  BMP reads) ~200–250 KiB; drop response before raw metadata/icon stages.
- **Update (dominant):** scratch extraction buffer up to 384 KiB
  (inflate/verify/write/backup) + zip metadata (~2–4 KiB) + backup record
  (~4 KiB) + 4 KiB inflate input + UI/model/snapshot/icons ~40–60 KiB; measured
  peak 540,136 B with the 360 KiB Library package fixture (heap 768 KiB gives
  45% headroom, within peak+10..50%). Tab filtering `tab_row_indices` uses
  small transient `Vec<usize>` (≤24 rows) at render/focus/page; peak remains
  dominated by update extraction. Raw zip lives on SD via `dsn_fetch_to_sd`
  (not RAM).
- **Stack:** custom views + wrap + `ProgressModal`; aim ≤7 KiB; measure
  `dsn test --peaks`; adjust stack `APP_STACK` and Cargo metadata together.
  `DecompressorOxide` boxed (heap), not stack. Measured stack 6,952 B in
  cold-self start (18% headroom).
- **BNAS overflow:** with 24 apps × worst-case caps (~1.1 KiB each) encoded
  ≤32 KiB; if encode ever exceeds 32 KiB, skip cache write (keep previous
  slot); documented/tested (m11).

Measurement commands (implementation phase):
```
cd plugins/bento-apps
dsn check
dsn build
dsn test --peaks
dsn report
dsn report --update-budget
cargo fmt --check
cargo clippy --release --locked -- -D warnings
cargo clippy --release --locked --features inspect -- -D warnings
(cd tests/unit && cargo clippy --all-targets --locked -- -D warnings && cargo test --locked)
```
Reservations within peak+10%..+50%; update AGENTS/root README/CHANGELOG with
measured numbers when implementation lands.

---

## 9. Testability and QA

### 9.1 Host unit tests (`tests/unit`)

Cargo deps: `dessen-data.workspace = true`, `miniz_oxide.workspace = true`,
and `dessen-ui.workspace = true` only if included pure modules use it. Root
workspace `[workspace.dependencies]` must declare `dessen-data`, `dessen-ui`
(if used), `miniz_oxide`, `xpui`, `xpui-dessen` (do not copy Webnovels
workspace which lacks `dessen-data`, m17). `tests/unit/.cargo/config.toml`
host-tuple; `#[path]` modules: semver, releases, manifest, discovery,
package, backup, cache, icon, model (not device/screens/views).

Tests:
- `semver`: valid/invalid/overflow, compare, invalid installed update,
  malformed latest ignored.
- `releases`: realistic 5-release fixture + draft/prerelease/malformed tags/
  missing zip/wrong host/duplicates/multiple assets/large body skip/escaped
  strings; numeric latest; exact-name asset preference; URL prefix; sorted;
  invalid/no releases; >128 KiB TooBig; full 100-release parse retaining
  latest for older app beyond first 32 (R2); >24 distinct apps ignored (not
  error); >100 releases page limit documented not error.
- `manifest`: description string/optional/non-string ignored (m9); control
  sanitization; clamps; bad icon; requires; aliases/identity; title fallback;
  package manifest id/version/title authority rules (B4).
- `discovery`: root priority/dedupe/legacy/dot/quarantine empty `.installing`
  file (`read_at >=0`, m5); own-dir/own-root fallback; only-self; no roots →
  FolderNotFound; order/self-last queue.
- `cache`: BNAS roundtrip all fields (meta_version/meta_ok/icon_version/
  icon_ok/icon_cache/desc 256), A/B select/corrupt/old version/checksum/
  bounds/overflow skip write; age labels incl. clock backwards, last=0
  "Last checked unknown" (m19).
- `icon`: naming, 56×56 BMP decode, 62+8×56=510 B header/stride, decoded
  392 B, top-down/bottom-up/palette, reject >56/corrupt/truncated, fallback;
  white 56×56 radius-8 tile/fallback black glyph (no inversion); icon-name
  change/key comparison causes refetch even at same version.
- `package`: stored/deflated zip fixtures incl. `<app>/` directory entry with
  24 B extra, bit-3 data descriptor, central extra/comment, local/central name
  mismatch, bounds/overlap/central offsets, encrypted/unsupported/ZIP64,
  traversal/nested/duplicate/normalized names, >64 names, allowlist accept/
  reject list (manifest, app.bin, icon, README, device.json, plugin.js,
  config.json preserve-only; reject token.json/cache/backups/temp/underscore/
  arbitrary), missing manifest/app.bin, manifest bad id/version/title,
  DSN1 mem_size %16 (Stats 72624/Webnovels 3461072 pass; +16/32 boundary
  cases; RVC rejected; API wrong; entry probe/EOF and longer-than-mem file
  fails; short file passes), size caps/entry count/sum, CRC.
- `backup` (R1/R3): BKUP encode/decode/checksum, target validation; `.done`
  content validation exact single byte `b"1"` vs empty/partial/extra bytes
  treated uncommitted; partial `.done` write/rollback deletes it via
  remove_present; record-delete failure keeps `.done` and stops; `.done` never
  deleted while record exists; `.done` deleted last after record confirmed
  absent; committed recovery never restores; committed cleanup ordering
  `_update.zip`→backups→record→`.done`; delete-absent (`remove_present`) is
  success for `_update.zip`, backups, marker before write, `.done`; marker
  removal failure keeps backups; self committed/uncommitted; orphan `.done`
  cleanup; local backup size probe at offset 384 KiB.
- `model`: sections/order, subtitles/unknown old, singular/plural copy,
  notice precedence, description precedence/sanitization, progress percent
  monotonic, error/banner copy.

### 9.2 Fixtures plan

`tests/fixtures/` (fabricated; generator optional):
- `net/` (`net=fixtures/net`; URL paths percent-encoded; `.status`/`.require`/
  `.stall` supported):
  - `api.github.com/repos/kydorn/crosspoint-bento-plugins/releases%3Fper_page=100`
    releases JSON (valid 5 + draft/prerelease/malformed/asset-too-large cases);
    API request uses `User-Agent:Bento-Apps`; raw/asset requests **omit**
    User-Agent (m2; fixtures need not require UA);
  - raw `app.json`/icon paths for each app/tag; icon extension preserved in
    test source files (e.g. `.png`);
  - release download `.zip` paths with tiny valid fixture packages
    (manifest.json, tiny DSN1 valid app.bin, `.png` icon, optional
    device.json/plugin.js/README); variants corrupt/traversal/wrong-version/
    DSN1-invalid/oversized/allowlist-violating; `net-error`, `net-ratelimit`
    folder labels (`403`/`429` `.status`), stall fixtures for cancel.
- `storage/<case>/` host convention: `<case>/app/` is own app dir `/app`;
  `<case>/plugins/<app>/` is `/plugins/<app>/`; `<case>/.crosspoint/...`,
  `<case>/.plugins/<app>/` similarly (Home fixtures reference). Cases:
  - `updates`, `all-up-to-date` (fixtures matching mocks), `legacy`
    (`library`,`firmware`,`reading-stats`,`webnovel-reloaded`),
    `self-only` (own `app/manifest.json` + target files + self release fixture;
    also `/plugins/...` others absent), `self-no-release` (`app/manifest.json`
    only, no bento-apps release), `no-plugins`, `single-plugin` (one
    available row for `1/1 plugins`), `self-current` (Bento Apps installed
    up-to-date: no Open/Update action or detail focus stop), `many` (8
    available rows, Available tab pages 5/8 and 8/8), `many-mixed` (5
    installed: 2 updates + 3 up-to-date; 3 available → Installed 5/5,
    Updates 2/2, Available 3/3), `many-updates` (8 installed all with
    pending updates: Installed 5/8→8/8, Updates 4/8→8/8, Available empty;
    fabricated apps use fallback glyph), `stale-updates` (stale BNAS whose
    cached latest equals installed old versions; auto-check discovers updates
    while Installed stays active and Updates populates),
  - `no-location` (empty roots + inspect `.no-location`),
  - `boot-hold` (`updates` warm cache + inspect `.hold-boot` to hold the Boot
    skeleton first frame and verify ignored input),
  - `refresh-empty-hold-connect` / `refresh-empty-hold-github` (all-up-to-date
    installed + `.hold-check-connecting`/`.hold-check-github` to verify the
    Updates-empty primary Refresh opens the shared Checking modal),
  - `no-wifi` (cached/uncached fixture + inspect `.no-wifi`, consumed one-shot;
    offline walk Retry proceeds with net fixture; separate cached-offline walk),
  - `quarantined` (folder with empty `.installing` file + valid manifest),
  - `cached-offline` (`app/apps-cache.a|b` old timestamp + installed rows;
    net error), `cache-corrupt`/`cache-old-version`/`cache-oversize`/
    `cache-meta-failed` (meta_ok=0 retry)/`cache-meta-ok`,
  - `recovery` (`app/bak-*.rec` + backups + partial target + `.installing`
    marker; committed `.done` leftovers cleanup; marker-removal failure;
    record-delete failure fixture keeping `.done`; absent-marker/absent-zip
    uncommitted crash-before-marker fixture; partial/empty `.done` treated
    uncommitted), `recovery-self` (`app/bak-*.rec` with valid `.done` committed
    / without/invalid `.done` uncommitted),
  - `icon-local-miss` (installed local icon no cache → conversion stage),
    `icon-failure-fallback`/`icon-name-change` review fixtures,
    `icon-fallback`/`icons-bad` (bad BMP/raw missing),
    `meta-failed-retry` (cache entry `meta_ok=0`/old `meta_version` +
    successful net fixture → next check fetches metadata and shows
    description) and `meta-failed-retained` (same cache + net failure → keeps
    fallback/`No description`); pure retry predicate unit-tested (R3),
    `hold-write` (valid update + inspect `.hold-write` for progress-single),
    `write-fail` (valid update + inspect `.fail-write` rollback),
    `refresh-hold-connect` / `refresh-hold-github` (inspect
    `.hold-check-connecting`/`.hold-check-github` hold the manual-check modal
    at those stages), `open-fail` (inspect `.fail-open` forces Open nonzero
    for the `Couldn't open Bento X.` notice),
  - timestamp fixtures: confirm dsn test's fixed `dsn_time` epoch before
    generating `last_checked` (existing Home reading fixtures use 1763974800 =
    2025-11-24 09:00 UTC; scenarios doc says 16:00 UTC = 1764000000; m19).
- `packages/` source zips for unit tests (stored/deflated/corrupt/traversal/
  extra fields/directory entry/bit3/oversize) generated deterministically and
  committed; tiny DSN1 app.bin vectors incl. real header mem sizes.

### 9.3 Screen walks/goldens (`tests/bento-apps.scenarios`)

`app = bento-apps`, `manifest = app.json`, `standards = taps actions`,
`sizes = 480x800`; golden states cover all 14 mock screens plus the manual-check modal:
- `installed-root`: default Installed tab on `updates` (5 installed, all fit
  `5/5 plugins`): focused Bento Home logical `0.2.0 -> 0.3.0` + `arrow=vector`
  + drawn `New` pill, Library/Stats update + `New`, Firmware `0.3.0` and
  Webnovels `0.2.0` plain up-to-date subtitles (`arrow=none`); no drawn text
  `0.2.0 -> 0.3.0`; no summary/Update all/captions; `tabs "Installed"
  style=page focus=none`.
- `updates-tab`: `@Updates` shows summary `3 updates available` / `Checked
  just now`, `Update all (3)` prominent focused=no, Home/Library/Stats rows
  full logical transitions with `arrow=vector` and no pill, footer `3/3
  plugins`; `updates-tab-page2` on `many-updates` pages `8/8` with four
  update rows.
- `updates-empty`: `@Updates` on `all-up-to-date`: outlined paper `You are up
  to date` / `4 Bento plugins · checked just now`, sole focused primary
  Refresh (`button "Refresh" #2 prominent focused=yes`) beside header icon
  `#1`, no footer; `updates-empty-zero` on `no-plugins` shows `Nothing to
  update` / `No installed Bento plugins`; primary Refresh tap opens the
  shared Checking modal (`updates-empty-refresh-connect/-github`).
- `available-rows` / `available-empty`: `@Available` shows
  `Latest 0.2.0` rows (`arrow=none`), no Install action, per-tab footer;
  `many-updates` shows `No new Bento plugins` / full `All published Bento
  plugins are installed` (device capture verifies no clipping; wrap fallback).
- `no-plugins`: Installed empty card `No Bento plugins installed` /
  `Use Home > Plugins > Plugin Hub.` with real tabs and no footer;
  `no-plugins-available` shows all 5 Available rows `5/5 plugins`.
- `installed-all-up-to-date`: Installed tab 4 plain-version rows `4/4
  plugins`, no all-good card/summary.
- `installed-many-page1/2` and `updates-tab`/`updates-tab-page2` cover
  per-tab pagination (`many-updates`: Installed 5/8→8/8; Updates 4/8→8/8) and
  Available `many` pages 5/8→8/8.
- `tabs-swipe`/`tabs-swipe-right`/`tabs-swipe-clamp-left/right`,
  `touch-tabs-roundtrip`, `tabs-reset-page-focus`, `tabs-blocked-checking`
  cover touch/horizontal swipe tab switching, clamp, page/focus reset and
  blocked tabs while Checking.
- `stale-cache-load` / `stale-cache-refresh-installed` /
  `stale-cache-refresh-updates`: stale cache opens cached rows with no
  network; manual Refresh discovers updates on Installed (full transitions +
  `New` pills appear, no auto-switch) and Updates populates `3/3`.
- `skeleton`: `.loading-hold` + no cache; real header and tabs Installed
  active, five row-card placeholders, no summary/caption/rows/focus.
- `boot-first-frame`: warm cache fixture + `.hold-boot`; asserts the first
  frame is the skeleton with real tabs Installed active and keys, swipes,
  taps (Back/Refresh/tab coordinates) are ignored while Boot is held; reuses
  `skeleton` golden.
- `progress-all`: start Update all with stall on first asset → shared modal
  `Updating · Plugin 1 of 3` / Bento Home / Downloading (actual formula 14%;
  golden updated from implementation; mock 42% illustrative). Use `.show`/
  inspect progress `stage`/`percent`.
- `progress-single`: update row → details (initial focus Update) → Confirm
  Update with `.hold-write` inspect marker → modal `Updating` / Bento
  Library / Writing files 92% golden (lead decision); no target writes held.
- `offline`: `.no-wifi` consumed on first forced connect/check + no cache →
  No-Wi-Fi error copy + Retry (tabs hidden); Retry succeeds on Installed empty
  and `@Available` shows `Latest 0.6.0` rows; separate cached-offline walks
  cover `Offline · Showing last check <age>` banner below tabs on Installed
  and Updates with per-tab readouts/Retry.
- `no-plugins`: Installed empty + `@Available` 5 rows; rows open details hint.
- `no-location`: `.no-location` marker → error card paths + Retry, tabs
  hidden.
- `details-update`, `details-up-to-date`, `details-available`: public rows
  open details; plain unfocused Back + plain unfocused touch-only Refresh
  (`button "Refresh" style=icon focused=no`); tick/gap status; up-to-date
  identity line `Version 0.3.0`; update shows stacked Open (outlined) + Update
  (primary, initially focused); up-to-date shows primary Open focused
  initially and no bottom status card; not-installed shows hint card, no
  Open/Update and no focus stop (Up/Down/Confirm no-op); icon 56; available
  row opened from Available tab.
- `details-origin-updates-back` / `details-origin-available-back`: details
  Back preserves origin tab/focus/page and returns to its tab readout.
- `update-all-success`, `update-single-from-updates-empty`, `update-all-self`:
  starting from Updates and finishing an update stays on Updates → outlined
  `You are up to date` + notice + focused primary Refresh; single update from
  Installed stays Installed with refreshed rows; `update-all-self-installed`
  switches back to Installed to assert updated plain versions.
- `update-all-partial`, `update-all-cancel`, `update-all-nowifi`: stay on
  Updates with remaining-pending summary/rows, notice and per-tab footer.
Implemented review-round fixtures/walks add `self-only`, `self-no-release`,
`cold-self` (no cache), `cold-new-app`, `quarantined`, `cache-corrupt`/
`cache-old-version`/`cache-oversize`, `config-preserve`, `long-desc`/
`long-desc-scroll`, `update-all-self`/`update-all-self-order`,
`cached-nowifi` for Update-all and single Connect failure, `refresh-activate`,
`meta-failed-retry`/`meta-failed-retained` detail assertions,
`icon-failure-fallback`/`icon-name-change`, all recovery notice variants,
touch row/back/Update/Open/Refresh/Retry taps (`@"Refresh"` inspect label tap
and `t432,62` hit-target taps), root key focus clamp/Update-all↔row
(`keys-root-focus-clamp`, `keys-update-all-down`), details focus clamps
(Open↔Update), `many-keys-bottom`, `single-count` (`1/1 plugins`),
`refresh-hold-connect`/`refresh-hold-github`/`refresh-hold-back`/
`details-refresh-hold`, `refresh-fresh-root`/`details-refresh-success`/
`details-refresh-fail`, `details-self`, `details-self-current` (Up/Down/
Confirm no-op, no Open/Update), `details-open-fail`/`details-open-touch-fail`/
`details-open-launch`/`details-open-up-to-date`, pagination walks
`many-page-one`/`many-page-two`/`many-page-forward-clamp`/`many-page-back`/
`many-page-back-clamp`/`many-focus-boundary`/`many-focus-boundary-up`/
`many-keys-bottom`/`many-open`, `many-mixed-installed`/`many-mixed-updates`/
`many-mixed-available`, `installed-many-page1/2`, `updates-tab-page2`, and
`boot-first-frame` (`.hold-boot`); total **132 walks / 84 goldens / 58 storage
fixtures / 12 net roots / 22 unit tests**. Readout walks assert per-tab
counts (`5/5 plugins`, `3/3`, `2/2`, `1/1`, `5/8`, `8/8`, `4/8`) and hidden on
empty tabs/errors/details; `skeleton` covers the placeholder bar/tabs.
Old superseded fixtures/walks `all-up-to-date-page2`, `many-mixed-page-one/two`,
`updates-page2`, old mixed `updates` root golden, and old all-good root are
removed by `dsn test --update`.
- Extra walks: key navigation/focus all states (initial focus per §7.5),
  touch rows/Update/Refresh/Retry, refresh manual check, cached first frame
  + offline/rate-limit/unexpected/cancelled banners and clear points, corrupt
  cache skeleton→check, metadata/icon failure retry next check (fixture net
  metadata/icon retry via unit tests (`meta_ok`/`icon_ok` predicates) plus
  deterministic fixture pair `meta-failed-retry`/`meta-failed-retained`
  (no open question), legacy folders update in place, self-update last +
  reopen + committed/uncommitted recovery (invalid/partial `.done`), update-all
  partial failure counts, cancel during stall (`b` → `Update cancelled.`, root
  stays, swallow Back), rollback via `.fail-write` (old version/bytes intact;
  partial `.done` deleted), committed cleanup `.done` never restores and
  record-delete failure keeps `.done` / `.done` deleted last, absent
  marker/zip cleanup success, marker removal failure recovery, cleanup-pending
  exact strings, `Couldn't finish updating Bento X. It will finish next
  launch.`, cached check cancelled banner + no-cache `Check cancelled. Try
  again.`, quarantined `.installing` empty marker incomplete note, `No
  description`, icon fallback, icon-name change refetch, local icon conversion
  after startup.
- Golden hygiene: open every changed PNG then `dsn test --update`; 480×800;
  never edit goldens/tolerance.
- **Vector-arrow/New-pill/no-ellipsis audit (0.1.1 QA round-7 fixes D5/D6):**
  row and details version transitions render `A -> B` as two drawn text ops
  separated by `draw_version_arrow` (shaft + arrowhead, 16 px advance, centered
  on the small font line); logical `row.subtitle`/`details text` descriptions
  stay `A -> B` with `arrow="vector"`, no drawn text op contains `->`, and
  goldens contain split segment elements only. Installed adds `New` (small
  bold text + 20/40 px pill) after the full transition; details and Updates
  keep the full transition. Static-copy audit fixed device-metric clipping:
  Available empty card body wraps/centers complete lines at x+16 width 408
  (never ellipsized; D6 full `All published Bento plugins are installed`),
  Installed empty card widened to x+16 width 408, Updates-empty card uses
  x+18 checkmark + x+56 text width 372 with 2-line fallback, summary reserves
  full measured checked width (no `summary.w/2` clamp), error bodies wrap,
  notices use two-line wrap with dynamic titles bounded by
  `model::notice_label`, progress/buttons/tabs/readout static labels fit
  (only third-party manifest titles/descriptions may ellipsize when genuinely
  too long; own Bento plugin names never). Verified on eink-qemu X4 Pro
  480×800 captures (saved `screenshots/device-0.1.1-*.png`): Installed full
  transitions + New pills + Bento Webnovels untruncated, Updates transitions,
  Details transition, Available empty full sentence, Updates empty full
  subtext, Installed empty full hint, offline error wrapped full copy.

### 9.4 Emulator/hardware QA (implementation phase)

Use `docs/emulator-testing.md` on X4 Pro:
```
cd plugins/bento-apps
dsn check && dsn build
dsn run --board x4pro --headless --no-wifi ready shot:offline
dsn run --board x4pro --headless --card <fixture-card> ready shot:home
```
Verify real GitHub fetch/TLS/rate-limit, raw metadata/icons (real PNG extension
+ converter output 56×56), update fixture plugin, Update all partial failure,
self-update + reopen, Back cancel real download, cache across relaunch, icons/
focused white tile, 480×800 no clipping, exit/standby. Hardware-only checks
remain with lead. Implementation docs plan: README/CHANGELOG/screenshots/demo
video per `.agents/skills/plugin-demo-video/SKILL.md`; root README/AGENTS/
CI matrix/test workflow updates at implementation; release workflow tag-driven
needs no path change.

---

## 10. Implementation plan, reuse map, risks, deferred hooks

### 10.1 Milestones

1. M1: scaffold Cargo/.cargo/dsn; pure `semver`, `manifest`, `releases`,
   `model` + tests (incl. caps/sanitization/plural).
2. M2: pure `discovery`, `icon` (56/BMP), `cache` (BNAS meta flags/32 KiB),
   `package` (ZIP bounds/allowlist/DSN1 %16), `backup` (BKUP/.done/commit),
   tests/fixtures/adversarial packages.
3. M3: `device.rs` (system wrappers/bounds/temp cleanup/inspect markers),
   `job.rs` one-tick-ahead stages/commit/rollback/recovery/self-update;
   compile/`dsn check`; preliminary peaks and budget tuning.
4. M4: `views.rs`/`screens.rs` mapping the 14 mocks (tabbed root, Updates
   empty Refresh, Installed `New` pill + vector transitions, Available,
   skeleton, modals, errors, details) with initial focus/focus visuals/
   inspect descriptions/markers; scenarios for all states + extra walks;
   inspect goldens and update.
5. M5: hardening, failure/recovery/cache/metadata retry walks, peaks/budget,
   emulator/hardware QA, README/CHANGELOG/screenshots/demo video, root/CI docs.

### 10.2 Reuse map

Same map as before: shared status/header/refresh geometry (local white-ink
refresh helper), ProgressModal, flush_painted, dessen-data stream JSON,
Home manifest/DSN1/discovery/icon/frame helpers, Library zip/deflate patterns,
Webnovels job/tick/views/skeleton/describe patterns, Home A/B cache/checksum
pattern; no shared-crate edits.

### 10.3 Deferred issue #9 hooks

No install action/state/modal/code; Available rows + details hint only.
`package.rs`/`backup.rs` can be reused after PR #4976 merges; no speculative
folder/mkdir/install paths now.

### 10.4 Risks / watch items

- Icon conversion output on device (56×56 expected from `calculateBmpOutputSize`
  crop=max; verify emulator/device; decoder accepts actual ≤56×56 centered).
- Budgets measured and updated (`heap!(786_432)` release, `heap!(655_360)`
  inspect, `stack!(8_192)`, `APP_MEM=1_310_720`); measured release peak
  540,136 B heap / 6,952 B stack (45% / 18% headroom) over the 360 KiB
  package fixture; asks 1,002,912 B / code 200,144 B / app.bin 207,928 B
  (actual staged card 208,429 B; see §8.1). PSRAM allows up to 4 MiB. Releases parse cap
  `MAX_RELEASES=100` (full page), retain ≤24 latest apps; >100 releases page
  limit documented. `dsn build`/`dsn report` print the source `app.json`
  (392 B) as `manifest.json`; actual staged manifest is 293 B (actual staged
  card sum = app.bin + 293 + icon 208; current 208,429 B vs printed
  208,320 B). Release build `strings` audit confirms no inspect marker/describe
  strings (including `.hold-boot`).
- `dsn_fetch_to_sd` caps only post-transfer (M3): asset.size precheck + post-
  size check; residual SD usage on intentionally oversized assets (fixed
  public repo trust model).
- `dsn_net_request` check not cancellable (60 s timeout); raw fetch cancels
  handled with `swallow_back_once`.
- Fixed test clock epoch confirmed: `dsn test` uses `1764000000`
  (2025-11-24 16:00 UTC), used for fixture BNAS `last_checked` timestamps
  (fresh cache `-30 s`, stale/offline checks `-2 h`).
- Commit/cleanup delete failures use `remove_present` (absent=success) and are
  retried/recovered (`B6/R1`); `.done` content validation exact `b"1"`;
  `.done` deleted last only after record confirmed absent; never rollback
  committed. Clean warnings in implementation.

---

## 11. Open questions / decisions

All lead decisions and review findings are resolved in this spec:
- 56 px icon everywhere (rows and details); focused row white tile; header
  Refresh (root/details) always plain shared black `draw_refresh_icon` on
  paper with 56×56 tap target, touch-only/no focus state (`focused="no"`, no
  black square/ring/white-ink helper); details Back always plain shared black
  arrow on paper (no black square, no Back focus stop, no focused-Back report/
  title shift).
- **0.1.1 tabbed root decision:** root tabs are Installed / Updates /
  Available (middle tab named Updates, not "Updated"), default Installed;
  active solid-black pill; touch/horizontal swipe/Left-Right switch tabs
  globally; Up/Down navigate; Page keys/vertical swipe page per tab; switch
  resets page/focus; tabs hidden on errors/details; details Back restores
  origin tab/page/focus; blocked during Checking/update. Installed rows show
  plain version up-to-date or full vector-arrow transition + short outlined
  non-interactive `New` pill (no root checkmark/status chip); Updates shows
  summary +
  Update all + rows or outlined `You are up to date` card + primary Refresh
  sole focus; Available shows `Latest` rows/no install or outlined empty card;
  per-tab `shown/total plugins` readout; no root captions (old mixed-section
  root superseded); details up-to-date copy simplified to `Version X`.
- Details focus stops `Open`/`Update` only (when present) with directional
  clamp; initial focus Update when update-available else Open when installed
  non-self else none. Root focus stops content controls only per tab
  (`UpdateAll`/rows on Updates with pending, rows on Installed/Available,
  sole Refresh on Updates empty, `Retry` on full error); root initial focus
  first actionable row/button per tab; Update-all reachable with Up from the
  first row and Down returns to the first row. Root is paginated per tab (no
  partial rows) with per-tab `shown/total plugins` footer readout; Page
  keys/swipes switch pages; focus crossing pages keeps focus visible.
- Details Refresh uses shared indeterminate Checking modal and preserves
  details; cached failure banner shown above ABOUT. Installed non-self gets
  Open (`dsn_open_app <dir>/app.bin`; failure `Couldn't open Bento X.`); self
  has no Open; not-installed keeps hint card; redundant up-to-date bottom box
  removed; tick vertically centered and gap below version line.
- Inspect-only `.loading-hold`, `.hold-boot` (hold Boot skeleton first frame /
  ignore input), `.no-wifi` (one-shot consumed on first forced
  connect/check), `.no-location`, `.fail-write`, `.hold-write` (parks before
  `Write` action after Writing files 92% painted), `.fail-delete` (path/leaf
  lines fail `DeviceIo::delete`), `.fail-list` (fail `DeviceIo::list`, for
  recovery listing-failure walks), `.fail-open` (force Open failure) and
  `.hold-check-connecting`/`.hold-check-github` (hold manual-check modal at
  that stage); compiled out of release; self fixtures in host `app/`.
- Package allowlist + own-file hard protection; DSN1 `%16` with real vectors;
  BNAS meta_version/meta_ok/icon_version/icon_ok + 32 KiB cap; valid `.done`
  exact `b"1"` commit marker, delete-if-present semantics, committed cleanup
  order (`_update.zip`→backups→record→`.done` last) and never rollback
  committed; caps 100 releases parsed/24 apps retained; budgets raised with
  PSRAM headroom; exact copy/strings in PRD §5.11/§5.13.
- PRD wording edits applied (icons 56, generic write failure, rate-limit copy,
  no validator, metadata retry, package allowlist, release ZIP fact, 0.1.1
  tabbed root); mockups updated/regenerated as **14** 960×1600 captures
  (installed, updates, updates-empty, available, no-plugins, skeleton,
  progress-all/single/check, offline, no-location, details-update/up-to-date/
  available); details up-to-date `Version 0.3.0`.
- Version **0.1.1** (app.json, Cargo.toml/Cargo.lock, PRD/TECH-SPEC/README/
  CHANGELOG) is newer than the reader's installed 0.1.0 so self-update can
  pick it up after release; no commit/tag/push/upload here (lead does after
  QA round 8).

No remaining blocker for implementation; ready for independent recheck.
