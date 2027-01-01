## 0.4.1

- **Second-level Done height and focus semantics.** Done is a 44 px radius-20
  solid-black primary pill centered in its 56×56 px header touch target (6 px
  clear of the 1 px title rule) at all times; focus only adds the white inset
  ring. Focus styling now separates importance/state from focus: checked
  boxes, on toggles, the active tab and primary Done stay solid black
  independent of focus, while focused outlined rows/buttons/icon buttons keep
  their paper fill and black content and gain a 2 px inner focus ring inset
  4 px (2 px paper gap) inside the normal 2 px outline — no focus inversion.
  Preview stays outlined with a focus ring. Focus is input-aware: touch entry
  to Customize/Hero settings/Shortcuts settings (and touch Back/Done returns)
  shows no focus ring, keeping only active-tab/check/toggle states; keyboard
  entry/navigation focuses the first content control and shows the ring, with
  tabs remaining explicit keyboard stops. Scenarios/checks updated, 42
  second-level goldens changed (`keys-open-customize` added; two duplicate
  touch-return goldens dropped; 147 PNG + 147 `.elements` total), all 6
  eink-qemu second-level screenshots refreshed, README/PRD/TECH-SPEC updated.
  Current: 227 walks / 147 goldens / 72 unit tests, `dsn check` 0 problems /
  0 warnings, `dsn test` 0 failed, asks **221,632 B**, code **168,536 B**,
  heap 37,432 B, stack 5,620 B, release `app.bin` **173,668 B**, card
  174,068 B.

## 0.4.0

- **Second-level chrome consistency (Customize / Hero settings / Shortcuts
  settings / Home Preview).** Replaced the hand-rolled status/back/title/Done
  headers on Customize, Hero settings and Shortcuts settings with the shared
  `dessen_ui::header` layout/drawing (`header_layout_with_trailing`,
  `draw_header`): 20 px margins, 30 px plain black back arrow, bold title, 1 px
  edge-to-edge rule at `header.bottom()`, content at `content_top = rule + 12`,
  and the Done button (56 px, radius 20, body-bold label) in the reserved
  trailing slot. Subtitles (“Modules & shortcuts”, “Module settings”,
  “Couldn't save layout”) are kept as the first content subline left-aligned
  at the content margin below the rule (8 px before the next block) instead of
  stacking inside the header. Preview now also draws through the shared
  header, so all four report `bar <title> pushed=yes` and
  `button <title> role=back` (Preview back is now `button "Home preview"`).
  Back is plain and touch-only on all second-level screens: removed the
  `*Back` keyboard focus stops/black focus squares, kept the 56 px tap target,
  and confirmed Back key/touch still closes. Default focus is consistent with
  the first content focus stop: Customize opens on the Hero settings gear,
  Hero settings on Greeting, Shortcuts settings on the Shortcuts tab; Preview
  has no focus stops (Back key/touch only); touch tab taps still clear focus.
  Unified the Preview action button (radius 20/body-bold/bordered-or-prominent
  inspect style), list row gaps to 6 px (Hero settings 8→6, Shortcuts entry
  list 4→6, Preview button gap 8→6), Shortcuts fixed-row “Always shown” to
  regular small text, and moved the Shortcuts | Settings tab's Boxed row up to
  8 px below the tabs (no reserved empty count line). Updated scenarios,
  43 changed golden PNGs + `.elements` (`hero-settings-back` golden removed as
  identical to `customize-modules`), 6 refreshed eink-qemu second-level
  screenshots (Preview capture unchanged), README/TECH-SPEC/PRD addendum.
  Current: 227 walks / 148 goldens / 72 unit tests, `dsn check` 0 problems /
  0 warnings, `dsn test` 0 failed, asks **222,160 B**, code **169,064 B**,
  heap 37,432 B, stack 5,620 B, release `app.bin` **174,196 B**, card
  174,596 B; code shrank ~730 B by reusing the shared header.
- **Plugin availability finalized (Reading pulse / Library module / Library
  shortcut).** The reading-pulse strip remains data-driven from
  `reading_sessions.jsonl` (same STREAK/TODAY/WEEK values and states) when
  Bento Stats is absent or fails its pre-launch DSN1 probe, but is now
  non-interactive without it: no right-edge chevron or chevron padding, no tap
  interaction or keyboard focus stop, non-button `text` inspect description
  without `opens="Reading Stats"` / `Open Reading Stats.`, and no launch
  notice on tap. With a launchable Bento Stats plugin it keeps the existing
  chevron, one focus/tap `button "Reading pulse"` launching the plugin and
  probe/launch notice; the Reading Stats shortcut is still omitted when
  unavailable. The Library module now requires Bento Library (installed +
  DSN1-valid): when unavailable `entries::effective_modules` treats it off so
  Home hides tabs/box/rows/focus without clearing the persisted BENT module
  bit; Customize Modules keeps the Library row in its order slot with an
  unchecked dashed disabled checkbox (skipped by focus/tap, reorder arrows
  still work), the hint `Requires Bento Library`, and the "X of 2 optional
  shown" count counts effective shown optionals; Home Preview shows a dashed
  `Requires Bento Library` placeholder for the slot. When Bento Library is
  installed/valid but its CAT3 cache is missing/corrupt/unsupported/rebuild-
  marked, the module stays enabled and the existing `Library data unavailable`
  degraded UI/recents fallback remains. The Library shortcut is always present
  in its default position (optional, default visible): Bento Library app when
  installed/valid, else native system library via
  `Target::Native(NATIVE_LIBRARY=1)` (`DSN_HOME_LIBRARY=1`), label Library,
  `Glyph::Library`; both states
  share the same `library` id/hash so order/visibility/custom rename labels
  persist across install/remove, and launch failure shows the inline
  `Couldn't open Library` notice. Fixtures/tests/goldens updated: added
  `no-library-customize`, `-customize-tap`, `-customize-keys`, `-reorder`,
  `-preview`, `library-corrupt-customize`, `probe-fail-pulse-stats`; removed
  obsolete `no-library-recent`/`no-library-pinned` walks/goldens and old
  `pulse-missing-stats` golden; `catalog-*` fixtures drop the Reading Stats
  stub to stay within the shortcut cap; snapshot fixtures include Library and
  Reading Stats candidates. Current tree: **227 walks / 148 480×800 goldens**
  (148 PNG + 148 `.elements`), **72 app unit tests**, `dsn check` 0 problems /
  0 warnings, `dsn test` 0 failed, fmt/clippy clean; heap **37,432 B** of
  `heap!(41216)` (+10%), stack **5,620 B** of `stack!(6400)` (+14%), asks
  **222,160 B**, code **169,064 B** (Cargo budget updated), release `app.bin`
  **174,196 B**, card 174,596 B (supersedes the earlier 0.3.0 figures below).

## 0.3.0

- **Bento Stats plugin rename compatibility.** The standalone stats plugin is
  now **Bento Stats** (`bento-stats/`, manifest id `org.example.bento-stats`,
  title `Bento Stats`); discovery gives its valid app the canonical
  `bento-stats` id, `Glyph::Stats` fallback and default order after File
  Transfer, while the legacy `org.example.reading-stats` / folder
  `reading-stats` identity stays accepted for existing fixtures/cards. Pulse
  launch now uses the discovered plugin's id/label for its probe/notice;
  `Bento Stats` compacts to `Stats` on narrow labels.
- **Single mandatory Hero module.** Removed the separate Home header row; the
  fixed-first Hero now owns optional Greeting (default **off**), optional
  Date (default **on**), the 56×56 white-outlined sliders **Customize** corner
  button, the always-shown **157×236** 2:3 cover in a 2 px frame (buffer cap
  updated to **5,432 B**; heap/APP_MEM/budget updated), the book details,
  centered percent above the progress bar, and the new content order Greeting
  → Date → solid white 2 px separator → “Now reading” → title → series →
  author → centered percent → bar. Title wraps to at most 2 lines; the Hero series is shown flipped as
  `#N · Series` on a single ellipsized line (library shelf rows likewise show `Author · #N · Series`);
  author is a separate single ellipsis line; at 100% read the legend/check
  above the progress bar is hidden and the full bar carries the state; the
  separator ends 8 px before the corner button when present and the title's
  first line starts at least 8 px below the corner button bottom in every
  header state (including Greeting+Date off). The no-current-book Hero is a
  compact solid-black card with the existing two-line empty copy centered
  below the header/button block (≥8 px button clearance) and modules flow up.
  Cover and title behavior are no longer settings (always shown / max 2 lines).
- **Hero settings screen.** The Hero row's 56×56 gear (same CrossPoint/lucide
  `BuiltinGlyph::Settings`/settings gear as Settings, not sliders) opens a
  Hero screen (Back + Done, 56 px targets, immediate persistence) with exactly
  Greeting, Date, **Series** (no secondary description; the old “wrap up to
  2 lines” text was removed), Author (no secondary description),
  Progress and Boxed toggles (Boxed default on; off draws the Hero contents
  on paper with dark ink and no box). **Shortcuts
  settings screen:** Customize is now Modules-only with no tabs; the Shortcuts
  row gains a matching 56×56 `Shortcuts settings` gear (leftmost trailing
  action icon, left of its reorder arrows) opening a Back + Done level titled “Shortcuts” / “Module
  settings” with the existing entry toggle/rename/reorder list, count/hint and
  scroll. The Shortcuts row's “Always shown” caption sits below its title,
  clear of the arrows/gear.
- **Shortcuts settings tabs + Boxed grid.** The Shortcuts settings level now
  has shared segmented **Shortcuts | Settings** tabs (40 px pill in a 56 px
  hit row; touch tab taps and keyboard tab focus with Left/Right or Confirm,
  Up/Down over stops, Back/Done from either tab, scroll reset/clamped on tab
  switch). The Shortcuts tab keeps the existing entry toggle/rename/reorder
  list, count/hint and scroll; the Settings tab holds a full-row ≥56 px
  **Boxed** toggle (checkbox + “One outline, internal dividers” hint; inspect
  `checkbox "Boxed"` state/focus) ready for future settings. Boxed (default
  off) replaces the individual Home/Preview shortcut tile outlines and gaps
  with one paper-filled 2 px rounded outer outline (radius 15), 2 px vertical
  dividers between tiles in a row and a full-width 2 px rule between rows,
  keeping the balanced row counts/equal tile widths and solid-black focused
  tiles; compact interior rows (`shortcut_box_row_h`) shrink the module total
  (device 67/132 px vs tiled 69/146 for 1/2 rows; golden 60/118 vs 64/136).
  `layout::shortcut_box_geometry` drives box/tile/dividers, Home layout deck
  height, skeleton spec, hit-testing and Preview, and hidden chips shift up.
- **Home modules & reordering.** Modules are Hero (always shown, fixed first),
  Reading pulse (optional), Library (optional), Shortcuts (always shown).
  Reading pulse, Library and Shortcuts reorder after Hero with 56×56 up/down
  buttons (boundary arrows omitted; no arrows on Hero); list order equals Home
  stack order with hidden rows keeping their slot; Modules count is
  “N of 2 optional shown”; Preview retained and reflects order/hero settings.
- **Customize entry point.** Added a toggleable **Customize** shortcut in
  Customize → Shortcuts (default toggled out/off, appended hidden for existing
  records). The Hero corner button is shown iff the Customize shortcut is
  hidden; showing the tile hides the corner button and vice versa (exactly one
  entry point; normal 8-slot grid/overflow/reorder rules, no locked forced
  tile).
- **Persistence (BENT v3).** 14-byte header adds byte 12 packed movable-module
  order and byte 13 Hero settings bits (bit5 Hero Boxed, bit6 Shortcuts
  Boxed default off; default `0x3e`; v1/v2/v3 legacy records decode Shortcuts
  Boxed off and v2 defaults Hero Boxed on); records decode/migrate without
  loss (legacy Hero-hidden bit ignored), existing shortcut order/names/pins
  are preserved, and BNLB labels stay byte-compatible. Shortcuts Boxed saves
  immediately through the same A/B settings slot path.
- **Series display corrections.** Hero and library-module shelf rows (New/Recent/Pinned) display series number-first as `#N · Series` (shelf subtitles `Author · #N · Series`); hero series is limited to one ellipsized line; at 100% read the legend/check above the progress bar is hidden (full bar only); the progress bar/percent zone gets an extra 8 px right inset (`HERO_PROGRESS_RIGHT_PAD`) so the bar clears the rounded bottom-right corner and looks centered.
- **Layout & ink.** Base inter-module gap is 10 px; standard device Home fits
  **761/788 px** at Level 0 with the 157×236 cover, golden Home **754 px**;
  the status strip→Hero gap is **4 px** (`STATUS_HERO_GAP`, flush under the
  clock) and the unboxed Hero uses 4 px less card padding (Hero 248 px vs
  256 px boxed);
  the shelf-tab pill sits closer to its boxed list (6 px Level 0 / 7 px
  compact) than the Home module separation (10 px / 9 px compact);
  `SHELF_TAB_LIST_GAP=0` and the 56 px tab hit row starts at the previous
  module's bottom. The Shortcuts row's settings gear is the leftmost trailing
  action icon (left of its up/down arrows), and the Customize shortcut tile
  draws the same sliders glyph as the Hero corner button centered in its icon
  box;
  compact levels, degraded notice and 3→2 shelf fallback remain for large
  fonts/tall content. Solid black/white only, no grey/dither, 56 px touch
  targets throughout.
- **Startup snapshot cache (`core.cache`) + duplicate progress fix.** Added
  `src/snapshot.rs` and app-folder `core.cache` (BHCS v1, ≤12 KiB, FNV-1a-64
  checksum, bounded/fallible projection of discovery fields entries/launch
  use, dashboard current/shelves, and pulse-strip stats fields). A valid
  snapshot paints cached Home as the first frame (hero cover/icons still
  loaded synchronously) and sets a one-shot `fresh_pending` latch; XPUI's
  settle `tick` then loads fresh discovery/dashboard/stats, encodes the same
  canonical projection and compares the fingerprint: equal state returns no
  message (no repaint/refresh, no snapshot rewrite), changed state applies
  one `RefreshCore` update, replaces state, reloads changed cover/icons
  synchronously, rewrites the snapshot and repaints once. Missing/corrupt/
  wrong-version/truncated/trailing/oversize snapshots keep the synchronous
  full load before first paint and write a fresh cache; decode/encode are
  bounded/fallible and never panic. Settings/labels are re-read and merged
  into cached discovery on every launch, so they are not stale; stale
  snapshot data self-corrects after the first frame (tradeoff: a changed
  fresh state needs one extra panel refresh). `adapter::load_home_data` now
  reuses the live percent already returned by `dsn_recents` for current/
  Recent rows and only calls `dsn_book_progress` for pins/other paths absent
  from recents, removing duplicate `progress.bin` lookups. Inspect fixtures/
  walks cover cached first frame (`.snapshot-hold` + `snapshot-hold` golden),
  fresh changed repaint (`snapshot-refresh`), fresh equal no-repaint probe
  (`snapshot-same`), corrupt and absent fallback/readback recovery
  (`snapshot-corrupt`/`snapshot-absent`), with a non-interactive inspect-only
  `Snapshot probe` image element reporting miss/pending/hold/equal/changed/
  recovered.
- **Fixtures/tests/docs.** New fixtures for greeting/date states, long
  title+series wrapping, Hero settings/off, Customize shortcut on/off, module
  reorder, no-book-no-header, no-clock `no-date` and startup snapshot
  hold/refresh/same/corrupt/absent; new walks/goldens cover all header states,
  Hero settings screen/toggles/persisted results, reordered modules,
  Customize tile/corner toggle, long title/series, empty-no-header, no-date,
  Preview reflections, keyboard navigation and snapshot cache paths; every
  changed/new golden inspected. Suites: **223 walks / 146 480×800 goldens**
  (146 PNG + 146 `.elements`), **71 app unit tests** (new settings/migration/
  order/customize entry/Hero geometry/wrapping/clearance/cover/boxed-shortcut,
  snapshot encode/decode/corrupt/overlimit/canonical-hash and duplicate-
  progress adapter tests; new snapshot module included in host tests), `dsn
  check` 0 problems / 0 warnings, `dsn test` 0 failed, fmt/clippy clean.
  Measured `dsn test --peaks`: heap **37,432 B** of `heap!(41216)` (+10%),
  stack **5,604 B** of `stack!(6400)` (+14%); `dsn report --update-budget`
  asks **221,680 B**, code **168,620 B** (budget updated), release `app.bin`
  **173,724 B**, card 174,124 B, `APP_MEM=266240`, `APP_STACK=6400`, manifest
  **0.3.0**; README updated with snapshot format/behavior/limits and current
  eink-qemu measurements (warmed reader return first frame 557→352 ms,
  entry→DRF complete 1,955→1,751 ms, equal fresh state no extra repaint);
  stale 0.1.0 PNG captures and demo MP4 replaced by 15 fresh 0.3.0 eink-qemu
  captures in `screenshots/device-*.png` (Hero with real 37% progress and
  cover, Hero settings/Boxed off, module reorder/Preview, Shortcuts settings/
  Customize tile, empty Hero, Recent/Pinned shelves) and the 77.5 s
  `screenshots/bento-home-0.3.0-usecases.mp4` use-case demo.

# Changelog

## 0.2.0

- **Reading Stats split into a standalone plugin (`reading-stats/` 0.1.1).**
  Removed Bento Home's built-in pushed Reading Stats screen
  (`stats_screen.rs`, `stats_view.rs`), `Target::Stats`, the internal
  open/present/pending-stats flow, and its current-book/64×96-cover/progress
  strip; Bento keeps the Home reading-pulse strip and the Home current-book
  hero. Deleted stale built-in Stats walks/goldens and
  `screenshots/device-stats-*.png` / `screenshots/stats.png`.
- **Discovered Reading Stats entry + pulse launch.** Discovery special-cases the
  standalone plugin like Library (manifest id `org.example.reading-stats` or
  no-id folder `reading-stats`; first valid wins; invalid `app.bin` omitted;
  reserved folder with another id still gets the `plugin:` prefix). Its
  entry keeps the same default order (after File Transfer, before File
  Explorer), `Reading Stats` label, `reading-stats` id and `Glyph::Stats`
  fallback, and launches via `Target::PluginApp(dir)` with the DSN1 probe and
  `Couldn't open Reading Stats` notice on failure. The Reading pulse strip
  now launches the installed standalone plugin (same probe/notice); when the
  plugin is absent it shows `Couldn't open Reading Stats` and no Reading Stats
  shortcut entry is invented. Bento still reads the reading log/cache for the
  Home pulse strip.
- **Shared stats storage API + BTS1 v2.** Moved Bento's `stats_from_load`/
  `cached_stats`/`log_fingerprint`/`write_stats_cache`/`load_stats` logic into
  `dessen_data::reading::load_stats_with_cache(read_log, read_cache,
  write_cache, today)`: Bento and Reading Stats device edges only supply
  ranged-read/cache callbacks. Added saturating all-time `total_seconds` to
  `Tally`/`ReadingSummary` (all valid sessions including older than the
  371-day ring; future/invalid skipped) and bumped the checksummed cache to
  **BTS1 v2** (2,062 B encoding `total_seconds`; old v1 caches are rejected ->
  full parse and rewritten; prefix/tail fingerprint + append behavior kept).
  `ReadingSummary` also carries a compact packed 2-bit 371-day `read_days`
  (`ReadingDays`) heat ring for the new plugin's calendar reading-days grid
  and totals.
- **Tests/fixtures/docs:** `full` and its copied fixtures include a
  `reading-stats` plugin folder (valid DSN1 stub, no icon so goldens keep the
  built-in Stats glyph); new `no-reading-stats` fixture; `probe-fail` fixture
  also fails `reading-stats`; new/renamed pulse and plugin launch/absence/
  probe-fail walks; removed built-in Stats-screen walks. BTS1 v2 cache
  fixtures regenerated in both generators; Bento pulse goldens unchanged.
  Tree is **173 walks / 113 480×800 goldens** (113 PNG + 113 `.elements`),
  56 app unit tests + 28 dessen-data unit + 3 guard + 17 dessen-ui unit +
  12 reading-stats unit (33 walks / 18 goldens); every changed/new Bento golden inspected; no
  grey/dither. `dsn check` 0 problems / 0 warnings; `dsn test --peaks` heap
  **35,240 B** of `heap!(38912)` (+10%), stack **4,516 B** of `stack!(5120)`
  (+13%), max 1,917,098 instructions; `dsn report` asks **186,016 B**, code
  **137,148 B** (budget updated), `app.bin` **141,648 B**, card 142,048 B,
  `APP_MEM=262144`, `APP_STACK=5120`; manifest `0.2.0`.
- Historical entries below describe the 0.1.x built-in-Reading-Stats
  behaviour and readings; the 0.2.0 split above supersedes them.

## 0.1.0

- Consistency + read marks: shelf tabs renamed to **New** (added recently),
  **Recent** (opened recently) and **Pinned** (no more “Added”/“Recently
  Added” labels; Library's own RECENTLY ADDED heading is unchanged). Series
  formatting is `Series · #N` everywhere `series_text` formats series+index
  (shelf rows, Now reading hero, Home Preview, Stats current-book strip),
  accepting existing `· Book N` and `· #N` markers without duplication.
  Finished books draw the shared compact 12 px vector checkmark instead of
  `Read` text in shelf rows, the Now reading hero, Stats current-book strip
  and Preview; percentages stay `N%`, and inspect/accessibility descriptions
  still report `Read`. Shared APIs: `dessen_data::library::ProgressMark`
  (`None`/`Percent`/`Read`) + `progress_mark(percent)` (with `progress_badge`
  strings preserved) and `dessen_ui::glyph` `CHECKMARK_W`/`CHECKMARK_H = 12` +
  `checkmark_strokes`/`draw_checkmark`. Shared test counts: dessen-data 25
  unit + 3 guard, dessen-ui 17 unit; 181 walks and 55 app unit tests pass.
  Measured asks 202,208 B / code 152,808 B within the unchanged Cargo budget
  (203,008 / 153,584 B + 256 B slack; heap 35,144 B, stack 4,276 B).
- Shared crates + UI consistency refactor: moved the plugin-local data crate to
  repo-root `crates/dessen-data` (standalone Cargo.toml/Cargo.lock,
  host-tuple `.cargo/config.toml`, its own toolchain/rustfmt/clippy config;
  guard fixtures remain inside the crate; `tools/gen_fixtures.py` now writes
  them to `../../crates/dessen-data/tests/fixtures/`). Bento consumes
  `../../crates/dessen-data` and `../../crates/dessen-ui` (shared status strip,
  Bento-style header, segmented tabs, built-in glyphs, text/date/duration
  helpers), removing the dead plugin-local `status_font` shim; Library and
  Firmware now adopt the shared data crate too. The shared-crate extraction
  itself was pixel-identical (181 walks pass at 0 tolerance; 118 goldens
  unchanged then; latest polish above updates them intentionally) with 55 app
  unit + 25 dessen-data unit + 3 guard + 17 dessen-ui unit tests, no budget
  regression (heap 35,144 B, stack peak 4,276 B unchanged/budget exact;
  measured asks/code 202,208 B / 152,808 B within the unchanged Cargo budget
  203,008 / 153,584 B). Source builds require the repo checkout for the
  sibling path deps; built card folders stay self-contained.
- Installed strip-fit build physical-device feedback round (boxed library list,
  no Shortcuts heading, equal larger module gaps, plain title-line progress):
  - **Boxed library list:** replaced the three separate rounded row cards with
    one boxed list per active shelf: single 2 px ink rounded outline (radius
    15), full-width 2 px internal ink rules edge-to-edge meeting both side
    borders (same 2 px thickness everywhere, no gaps/double-thick joins), row
    touch targets ≥56 px (57 px device interior / 56 px golden). Selected row
    solid `Ink::Black` clipped by the inner box radius with white glyph/text/
    plain progress; no grey/dither. Height policy reserves
    `max(Added rows, Recent rows, Pinned rows)` clamped 0..=3 so Shortcuts
    never moves across tabs; active tabs draw only their actual rows; all-zero
    shelves show the active honest message in compact message height (41 px
    device / 34 px golden) with no box; degraded `Library data unavailable`
    note preserved; 3→2 fallback still applies when truly needed. Device box
    heights measured 1/2/3 rows = **61 / 120 / 179 px** (old 3 cards + gaps =
    191 px → 12 px rows saved, plus 2 px tighter tab-list gap and removed
    heading).
  - **Shortcuts heading removed:** Home and Preview no longer draw the
    "Shortcuts" title/eyebrow or reserve `deck_head` height; the grid starts
    directly at the module slot; accessible `list "Shortcuts"` role and tile
    descriptions remain; Customize keeps its Shortcuts tab/row labels. Save/
    omission notices now draw right-aligned on the Home header date subline
    (no reserved height).
  - **Equal larger module gaps:** normal Level 0 equal gaps **16 px** (hero
    bottom→strip, strip→shelf-tab pill, boxed-list bottom→first Shortcut tile),
    Level 1 10 px, Level 2 6 px; all border-to-border equal. Device capture
    coords: normal hero bottom last y270→strip top y287, strip bottom y353→
    pill top y370, box bottom y598→tile top y615 (16/16/16); degraded Recent
    hero y260→strip y271, strip y337→pill y348, box y603→tile y614 (10/10/10).
    Tabs→box visual gap is 10 px normal (pill bottom409→box top420), 56 px tab
    hit row ends 2 px above the box (no overlap). Layout totals: normal
    **764/788**, golden **740**, degraded Level 1 **759/788** with 3 rows.
  - **Plain title-line progress:** removed bordered/pill progress semantics
    from Recent/Pinned rows; progress is plain bold right-floating text on the
    same line/baseline as the book title (`37%`, `10%`, `Read` for 100,
    none for 0/unknown/Added), no border/pill/padding/background. Measured
    progress width is reserved (`shelf_text_metrics`); title ellipsizes before
    an 8 px gap and never overlaps/clips progress; subtitle author·series
    remains below (full width); hero long titles also reserve percentage width.
    Device long-title capture row 1 title ink ends x374, `43%` ink x394..442
    with 8 px right padding to the interior edge/border (~19 px clear gap);
    goldens cover 37%/10%/Read/0, long titles, selected.
  - **Tests/fixtures:** added `long-titles`, `shelves-2`, `shelves-1`,
    `shelves-0` fixtures and 9 walks (181 total); layout unit tests cover
    boxed heights/rules/progress bounds/equal gaps/2-1-0 reserve and
    no overlap; 55 app unit + 17 crate + 3 guard tests. Every changed/new
    golden was opened and inspected after `dsn test --update`; final tree is
    **118 PNG + 118 `.elements`** goldens, 181 walks 0 failed.
  - **Preserved:** 67 px metric strip with caption clearance and `WEEK`
    caption (`STREAK`/`TODAY`/`WEEK`), segmented shelf/Customize tabs,
    Customize/Preview/rename/persistence, no grey/dither.
  - **Verification/gates:** `dsn check`/`--budget` 0 problems/0 warnings;
    `dsn test --peaks` heap 35,144/38,912 (+10%) / stack 4,276/5,124 (+19%),
    max 12,565,540 instructions; fmt/clippy release+inspect + unit/crate
    clippy/fmt clean; fixture generator deterministic; shipped-binary scan
    clean. Final build `app.bin` **158,612 B** (sha256
    `9e81f4c050b0f194ca69d5938a09bd64bdb228514aac115f7182219468f12446`), staged
    manifest 301 B, card 159,012 B, asks 203,008 B, code 153,584 B;
    `APP_MEM=262144`.
  - **QA Round 12:** **READY FOR DEVICE INSTALL/DOCS** on this final 158,612 B
    build (12/12 PRD criteria PASS, 0 FAIL, 0 BLOCKED; 1 minor non-blocking
    long catalog probe-notice ellipsis on the 480 px header subline). All 42
    `screenshots/device-*.png` captures refreshed from the final build (27
    changed, 15 pixel-identical re-captures; the four golden PNGs untouched);
    independent evidence/commands in `docs/QA-REPORT.md`. Round 12 startup
    timings (display/final DRF): cold full 611/1,133 ms; cache hit 525/1,046;
    reader return 442/1,841; appended session 486/1,884; Library return
    441/963; first-use 1,149/1,670.
  - **Demo:** refreshed the 99 s 1080p silent use-case demo
    (`screenshots/bento-home-0.1.0-usecases.mp4`, inline player in README) from
    real eink-qemu captures of the final 158,612 B build covering boxed
    shelves, Reading Stats, Library/reader handoffs, Modules + Preview,
    Shortcuts rename/reorder/hide, cold-relaunch persistence, catalog/Plugin
    Hub + max-8 cap, and sparse/no-Library fallbacks.
- Physical-device D3 strip-fit follow-up (installed-build feedback):
  - **Taller metric-derived strip:** the unified reading-pulse strip height is
    now computed from real font metrics — value line (`max(body_lh, 26 px
    flame)`) + caption line + 2 px border both sides + 4 px vertical inner
    clearance, never below the 56 px touch minimum. Device UI_12/UI_10 fonts
    (30/25 px) give **67 px** (up from 58), golden fonts give 64 px; the same
    height is kept in normal and compact/degraded states so STREAK/TODAY/WEEK
    captions never touch/clip the 2 px outline. Real eink-qemu capture: strip
    y275..341 (67 px) normal and y263..329 degraded; caption ink y317..330
    with 9 px clear paper rows below to the border; value/flame ink starts
    y283 with 6 px clear rows below the top border. `Preview` uses the same
    metric-derived strip height.
  - **`WEEK` caption:** zone 3 Home caption shortened from `THIS WEEK` to
    `WEEK` (fixes real-device ellipsis; STREAK/TODAY/WEEK all fit fully:
    device ink widths 80/68/60 px). Accessible description/description attr
    keeps `this week` (`Streak N, today <duration>, this week <duration>. Open
    Reading Stats.`); empty/unavailable/loading strips use the same captions.
  - **Equal visual section gaps:** Home aligns the shelf-tab visual pill top to
    the same border-to-border gap as hero→strip by pulling the 56 px tab hit row
    up by the pill's top inset (8 px normal, 4 px compact, 2 px tightest) while
    keeping a 2 px non-overlapping clearance above the hit rects and full 56 px
    tap targets. Measured normal hero bottom y264 → strip top y275 = **10 px**
    and strip bottom y341 → library pill top y352 = **10 px**; compact degraded
    gaps are **6 px / 6 px**. No hit rectangles overlap the strip/other
    controls; layout keeps the existing 3-card shelf rows.
  - **Fit/layout:** normal device Home total **783 / 788 px**, golden **746 px**;
    degraded Home stays Level 1 with 3 shelf rows at **787 / 788 px**. Layout
    unit tests assert metric strip height/clearance, equal hero→strip vs
    strip→library visual gaps, non-overlapping 56 px tab hits and fit across
    normal/golden/degraded/library-hidden cases.
  - **Verification:** 69 changed goldens (no added/removed) opened and inspected
    after `dsn test --update`; 172 walks 0 failed (109 PNG + 109 `.elements`
    goldens); 54 app unit + 17 crate unit + 3 guard tests; format/clippy
    release+inspect clean; fixture generator deterministic; shipped-binary scan
    clean; `dsn check`/`--budget` 0 problems, 0 warnings. Local 480×800
    eink-qemu captures verify normal/N=8, N=5, compact/degraded, large stats
    (123 / `5h 18m`), empty, unavailable, focused strip and Preview without
    clipping. Final build `app.bin` **157,692 B** (sha256
    `90fe9fc0bbd114e37b040e669e83d40e8ba3d6dccca2107b22ee7a9080fbaf56`), asks
    202,080 B, code 152,664 B, heap peak 35,144 B of `heap!(38912)` (+10%),
    stack 4,276 B of `stack!(5120)` (+19%); `APP_MEM=262144`. QA Round 11 is
    READY (12/12) on the prior 157,596 B build; this strip-fit 157,692 B build
    was installed for physical-device feedback (see entry above).
- D3 + C + S2B design plus Customize segmented tabs and shelf-tab persistence:
  - **Unified reading-pulse strip (D3):** replaced the two-cell 1/3+2/3 stats
    row with one full-width outlined paper card (2 px ink border, rounded 15;
    initially 58 px normal / 56 px compact, later revised to the metric-derived
    67 px device / 64 px golden height in the strip-fit follow-up above)
    spanning content width. Two
    inset 7 px 2 px vertical ink rules split it into three equal zones
    (STREAK / TODAY / THIS WEEK) with centered bold content: zone 1 bold
    numeral + 20×26 1-bit vector flame slightly taller than the numeral and
    uppercase `STREAK` caption (no day/days wording anywhere in the strip or
    descriptions); zones 2/3 bold formatted durations via
    `Buf::duration_minutes` (`45 min`, `5h 18m`, `1h`, `1h 5m`) + `TODAY`/
    `THIS WEEK` (caption shortened to `WEEK` in the follow-up above); chevron
    overlaid at right edge with symmetric right padding
    on zone 3. Whole strip is one 58 px tap target, one keyboard focus stop
    (`Focus::StatsStrip`) and one `button "Reading pulse"` description listing
    streak/today/week + `Open Reading Stats` (`opens="Reading Stats"`); old
    separate streak/pulse stops/taps/roles removed. Focus inverts whole card
    to solid black/white. Empty/unavailable/loading show honest vector dashes
    with captions and state in accessible description; no fabricated numbers.
  - **Segmented shelf tabs (C):** one 40 px 2 px-outlined outer pill centered
    in the 56 px touch row with 4 px inner inset, three equal segments; active
    segment solid black pill with white text, inactive paper/black; focused
    active = white inset ring, focused inactive = ink inset ring so active is
    the only solid-black pill; segment hit rects full 56 px; keyboard/tap/
    descriptions preserved.
  - **Vertical breathing room (S2B):** pulse strip height 58 (saved from 64)
    reclaimed as Level 0 inter-module gap 10 px (from 8); top/bottom 8/12,
    inner gaps 4, hero padding 8, strip 58; Level 1 gaps 6/6 inner 3 strip 56
    and Level 2 gaps 4/2 strip 56; shelf rows 3→2 still last resort. Full
    device Home total 782 px of 788 (3 shelves + 2 shortcut rows) and golden
    Home 748 px, no clipping; layout unit tests cover unified zones/dividers,
    segmented geometry/alignment and spacing/fits; new `large-stats` fixture
    (123-day streak, `5h 18m`).
  - **Customize tabs addendum:** Modules/Shortcuts top tabs now use the same
    segmented-pill style (`customize_tabs_geometry`, 40 px outer pill inside
    56 px hit row, 4 px inset equal segments, active black/white, inactive
    paper/black, active/inactive focus rings, full 56 px hit rects, same tabs
    descriptions). Device captures verify Modules active and Shortcuts active
    on 480×800.
  - **Shelf-tab persistence addendum:** BENT v1 reserved byte 11 now stores
    the selected Home shelf tab (0 Added, 1 Recent, 2 Pinned; sanitized to 0
    for >2). Old v1 records have byte 11 = 0 → Added with no migration;
    corrupt/missing fall back Added. Tab changes save immediately via the same
    A/B settings write + “Couldn't save layout” notice path (in-memory
    selection kept on failure). Loaded on cold launch and after returning from
    reader/apps; valid tab retained even with empty/unavailable Library.
    Added `shelf-recent`/`shelf-pinned`/`library-unavailable-pinned`/
    `empty-library-pinned` fixtures and walks, save-fail notice walk; device
    captures verify cold Recent/Pinned, tapping Recent then emulator `reset`
    cold boot keeps Recent active, and opening a book from Pinned Home then
    Home key returns with Pinned active.
  - **Verification:** 172 dsn walks / 109 goldens, 54 app unit + 17 crate unit
    + 3 guard tests; format/clippy release+inspect, fixture determinism,
    shipped-binary scan; all changed/new goldens opened and inspected (D3: 65
    changed, 3 added, 2 obsolete removed; tabs/persistence: 31 changed, 3
    added, 1 obsolete removed). Local 480×800 eink-qemu captures measure strip
    box x27..452 y275..332 (58 px, dividers x168..169 and x310..311, 142 px
    zones), tab outer pill x27..452 y351..390 (40 px in 56 px hit row) with
    active Added pill x31..169 and ink border; N=5, degraded/compact, empty,
    unavailable, large stats, strip/tab focus, Preview, Customize tabs and
    shelf persistence verified without clipping. Final build `app.bin`
    157,596 B (sha256
    `588e17797d9e1d41b49f1f37737c4261f6ac8ab3df1bb1b937baae684e87ac92`), asks
    201,984 B, code 152,548 B, heap peak 35,144 B of `heap!(38912)` (+10%),
    stack 4,276 B of `stack!(5120)` (+19%); `APP_MEM=262144`, 0 check
    problems/warnings. QA Round 11 on this 157,596 B build: READY FOR DEVICE
    INSTALL/DOCS (12/12, 0 FAIL/BLOCKED), all 42 device captures refreshed
    (31 changed, 11 pixel-identical, 4 golden PNGs untouched); superseded for
    upload by the strip-fit follow-up build above.
- Installed-build feedback round + late-night greeting:
  - **Reorder arrows:** first Shortcuts row now shows only Down, last row only
    Up, middle rows both, single-entry row neither (plus the Rename action);
    no dashed/non-interactive arrow placeholders remain. Arrow slots are
    right-packed 56×56 with 4 px gaps via pure `layout::entry_actions`, focus
    stops/taps only include existing arrows, and reorder focus transfers to
    the opposite valid arrow.
  - **Plugins optional:** fixed mandatory shortcuts are now only Settings and
    File Transfer; Plugins is optional (default visible, checkbox toggle +
    reorder) alongside Library/Reading Stats/Files/apps/catalog plugins.
    Fixtures/walks/README counts updated to 2 always-shown entries.
  - **Home Preview third level:** removed the cramped inline Modules preview
    card/chips; Modules has a 56 px full-width **Preview** button opening an
    opaque full-screen Home Preview with native-style status strip topmost,
    back arrow + "Home preview" title + rule, and Back arrow/Back returning to
    Customize with state intact. Roomier slots show book (88×132 cover or
    placeholder/no-book copy), 1/3-2/3 stats strip, roomy shelf tabs, balanced
    visible shortcut tiles and hidden optional dashed placeholders (up to 8 +
    `+N hidden`); hidden modules are dashed explicit-label placeholders. No
    grey/dither, all 480×800 states fit.
  - **Customize back arrow:** header row now has a 56×56 back arrow button
    (accessible `Back` role=back, Stats/Preview 3-stroke look; white arrow on
    black when focused) with title/eyebrow and Done on the right; tap, Done and
    Back key close Customize to Home. Customize header layout verified on
    480×800 goldens and device captures.
  - **Hardware Home platform limitation:** confirmed in CrossPoint source
    (`DessenAppActivity::handleHomeGesture` returns `homeLauncher`;
    `ActivityManager` swallows the gesture before app dispatch, xpui-dessen
    `was_home_gesture` false) and emulator (`press:home` in Customize leaves
    the screen pixel-identical). Plugin-side equivalent implemented (header
    back arrow/Done/Back key close to Home; emulator back tap returns
    pixel-identical Home). Hardware Home closing Customize needs a firmware
    change, documented in README.
  - **Label weight bug:** `fitted_label` no longer falls back to regular/medium
    weight; all Home tiles, Customize rows, shelf tabs and Preview labels stay
    bold when compacted, word-fitted or bold-ellipsized. Real device capture
    confirms Firmware/ellipsized and renamed long labels share tile weight.
  - **Rename shortcuts:** every Customize Shortcuts row (fixed/optional/app/
    catalog) has a 56×56 pencil button (`Rename <label>`) opening firmware
    `dsn_text_input` with prompt `Rename <current> (blank resets)` / `blank =
    <default>`. Trimmed valid UTF-8 labels 1..=32 bytes/no control chars apply
    immediately on Customize/Home/Preview/accessibility; empty resets to the
    default; cancel/error/invalid/too-long input leaves unchanged. Persisted in
    a separate versioned checksummed A/B sidecar `labels.a`/`labels.b`
    (`BNLB` v1: magic/version/seq/count, hash-keyed ≤32 B labels, ≤1,988 B,
    fallible heap read buffer, newer valid slot wins); old `BENT` v1 layout
    records stay byte-compatible. Unknown/duplicate/removed-plugin labels drop;
    corrupt labels fall back; write failures keep in-memory change + notice.
    Added unit tests + `renamed`, `labels-corrupt`, `rename-cancel` fixtures and
    rename/reset/cancel/write-fail/migration/persisted/Long walks; real device
    captures show keyboard prompt, empty-submit reset to Library and persisted
    Books/Prefs/Send/Notes/SuperLong... labels on Home/Customize/Preview.
  - **Greeting boundaries:** `greeting_for_hour` now returns Good morning
    05..=11, Good afternoon 12..=17, Good evening 18..=20, Good night 21..=04
    (23:51 is Good night); unit tests cover 0,4,5,11,12,17,18,20,21,23 and a
    23:51 device capture shows Good night.
  - **Stats data clarification:** real device Streak/today/week/Books values
    derive only from device `/.crosspoint/reading_sessions.jsonl` + `dsn_clock`;
    fabricated logs appear only in tests/goldens/screenshots/demo.
  - **Verification:** 166 dsn walks / 105 goldens (historical for the 157,240 B
    build; current tree: 172 walks / 109 goldens), 52 app unit + 17 crate unit
    + 3 guard tests, format/clippy release+inspect, fixture determinism,
    shipped-binary scan; all changed/new feedback goldens opened and inspected;
    local 480×800 eink-qemu captures cover arrows omission, Plugins toggle,
    Preview normal/hidden, renamed Home/Customize/Preview/keyboard/reset, max-8
    disabled, bold ellipsis, Good night 23:51, Customize back=Home pixel match,
    Home gesture no-op hash match, prior Stats/status/gear/shelf/stats split and
    catalog picker. Final build `app.bin` 157,240 B (sha256
    `241f6d26fbb641c6deeae9b2f652d21a96599354d2a92cd444d38229fd41b379`), asks
    201,632 B, code 152,280 B, heap peak 35,144 B of `heap!(38912)` (+10%),
    stack 4,292 B of `stack!(5120)` (+19%); `APP_MEM=262144`, 0 check
    problems/warnings. QA Round 9 READY remains on the prior 147,064 B build;
    this feedback build gets the next QA round + install; existing
    `screenshots/device-*.png` were not edited.
- Home reading-pulse row aligned to the shelf-tab three-column grid: the
  reading-streak tile is column 1 (`c = (content_w - 2*gap)/3`, same 4 px gap
  as Added/Recent/Pinned) and the reading-pulse tile spans columns 2+3
  (`content_w - c - gap = 2*c + gap + remainder`), so streak.right equals the
  first shelf tab right border and pulse left/right equal the second/third tab
  edges pixel-exactly, including compacted metrics and hidden-library layouts
  (1 px integer remainder stays with pulse/third column). Normal/empty/
  unavailable/loading copy and 56 px outlined/black styles unchanged; text
  fits on device. Added layout unit tests for the 3-column formula/remainder
  and border alignment on standard/compacted/library-hidden metrics, plus
  `home-streak-focus`/`home-pulse-focus` keyboard walks (new focused-pulse
  golden). 54 changed reading-pulse goldens and the new golden were opened and
  inspected; real 480×800 eink-qemu capture with 4 days streak / 45 min today /
  45 min this week verified border x=165 streak/Added, x=170 pulse/Recent,
  x=452 pulse/Pinned (c=139, gap 4, pulse 283 on 426 px device content).
- QA Round 9 verified the current final 147,064 B build on real CrossPoint
  firmware in eink-qemu: **READY FOR DEVICE INSTALL/DOCS**, 12/12 PRD criteria
  PASS, 0 FAIL, 0 BLOCKED, with all 42 real 480×800 device captures refreshed
  from this build (`screenshots/device-*.png`; `device-overflow-page2.png` now
  shows the new-build Customize overflow list, paging removed). Timings
  (DessenApp entry→display commit / final DRF completion, one final Home frame
  and one DRF refresh): cold full 591/1,113 ms, cache hit 505/1,026 ms, reader
  return 422/1,821 ms, real appended session 464/1,864 ms, Library return
  420/941 ms, first-use cold cover+icons 1,128/1,649 ms. Final build matches
  README: `app.bin` 147,064 B (sha256
  `971c9cf297696dbdc7366eaebeae8084af071abfd5824e7f8acad27e53665c06`), asks
  190,944 B, code 142,188 B, heap peak 34,752 B of `heap!(38400)` (+10%), stack
  4,276 B of `stack!(5120)` (+19%); 145 walks / 89 goldens, 48 app unit + 17
  crate unit + 3 guard tests; docs-only cleanup updates README/CHANGELOG with
  no code/test/build changes.
- Combined Shortcuts, catalog-plugin and Files follow-up:
  - **Shortcuts rename + dynamic tiled grid:** all visible/accessible "Entry
    points" copy renamed to "Shortcuts"; right-side shortcut counts, preview
    badge and decorative Customize counts removed (only left optional count +
    minimal "Up to 8 shortcuts"/"Maximum 8 shortcuts" inline hint remain, with
    device-font compact count fallback so neither clips); More/Back paging UI,
    state and goldens deleted. Up to 8 visible shortcuts render in a balanced
    full-width tiled grid (N≤4 one equal-width row; 5→3+2, 6→3+3, 7→4+3,
    8→4+4 with per-row equal tiles/gaps filling content width, 56 px touch and
    one-row Home height compaction). Max-8 enforced in merge/sanitize-like cap,
    toggles, focus and taps: unchecked optional rows at 8 draw dashed disabled
    checkboxes, skip focus/tap, and re-enable after hiding one; up to 48
    entries stay in Customize for swapping; loaded/corrupt records over 8
    visible trim deterministically keeping fixed + earliest optionals and
    persist the trimmed record; new optionals append visible only if slots are
    free, else hidden.
  - **CrossPoint `device.json` catalog plugins:** discovery now classifies
    valid `device.json` ≤ 8 KiB with non-empty string `browse.url` as catalog
    shortcuts alongside DSN1 app.bin plugins (valid app+manifest takes
    precedence; title device.json > manifest > folder; optional manifest icon
    else glyph; unknown fields ignored; corrupt/missing/plugin.js-only/
    event-only/empty/non-string URL/quarantine/oversize/requires-unmet omitted;
    same roots/priority/caps/fallible reads). Catalog tiles carry
    `opens="Plugins picker"` inspect metadata and launch via a bounded
    device.json re-probe then `open_home(NATIVE_PLUGINS)` (2-step native
    Plugins picker); failed probes stay on Home with the inline `Couldn't open
    <label>` notice. Nested JSON objects are exposed as `Field::Object` in
    `dessen-data`.
  - **Files optional:** fixed shortcuts are now Settings, File Transfer and
    Plugins; File Explorer ("Files" on device) is an optional shortcut, default
    visible with a Customize checkbox; fixed-policy counts/walks updated.
  - **Tests/fixtures/docs:** added fabricated `catalog-plugins`,
    `catalog-persisted`, `catalog-probe-fail`, `shortcuts-3..7`, `max-eight`
    fixtures and walks; `overflow` now loads a 12-visible record to test trim +
    persist; unit tests cover device.json parser/validation matrix, catalog
    omission/precedence/root priority/caps, app target mapping, max-8 trim and
    N=1..8 row splits. All 145 walks / 89 goldens, 48 app unit + 17 crate unit
    +3 guard tests, format/clippy, fixture determinism, shipped-binary scan and
    local eink-qemu captures pass (live N=3..8 layouts, max-8 disabled/enabled,
    Files toggle, Plugin Hub/Catalog One native Plugins picker launch, no
    clipping). Final release after the reading-pulse alignment update:
    `app.bin` 147,064 B (sha256
    `971c9cf297696dbdc7366eaebeae8084af071abfd5824e7f8acad27e53665c06`),
    asks 190,944 B, code 142,188 B, heap peak 34,752 B of `heap!(38400)` (+10%),
    stack 4,276 B of `stack!(5120)` (+19%); `APP_MEM=262144`, 0 check problems/
    warnings. `screenshots/device-*.png` were refreshed in QA Round 9 from the
    final 147,064 B build.
- Initial Bento Home release for the Xteink X4 Pro (PSRAM, dessen + XPUI): a
  home-replacement launcher (no tab bar) with a black Now Reading hero
  (88×132 clipped real cover or honest placeholder, progress and series),
  reading-pulse strip, Home-owned Recently Added / Recent / Pinned shelves
  read-only from Library CAT3 cache and firmware recents with fallbacks, and
  an agnostic 4×2 entry deck with >8-entry More/Back paging and a 48-entry
  cap.
- Built-in pushed Reading Stats screen streaming `/.crosspoint/reading_sessions.jsonl`
  in 2 KiB reads: 371-day ring, streak/best, today/this-week/daily average,
  Mon–Sun bars, approximate `About N books` or `Books' worth`, empty/
  unavailable and clock-unavailable states; no fabricated zeros. Added a
  versioned checksummed BTS1 incremental tally cache (`stats.cache`, 2,054 B in
  Home's own app folder) validated against log offset/prefix/tail hashes and
  the clock day without mtime; appended bytes alone are parsed, and
  missing/corrupt/truncated/mismatched/clock-changed logs fall back to full
  streaming parse. Fast JSON decoding/borrowed keys cut full parse time.
- Library shelf rows now lead with a crisp 1-bit closed-book glyph (20×22,
  2 px rounded outline + spine/page strokes, 24 px leading column replacing
  the old 01/02/03 numeric index; white-on-black inversion on the selected
  row) instead of numbers. Series now appears on **all** shelves (Recently
  Added, Recent and Pinned) when catalogue metadata is available: the adapter
  resolves series for the first three shown recent rows through the same
  bounded read-only CAT3 hash/shard lookups (reusing hero/pinned series when
  paths match, at most three bounded slot reads otherwise), and Pinned reads
  series from its validated slot. Series displays as `Series · Book N` when
  an index exists, omits empty/`Standalone` cleanly with no dangling dot, and
  truncates long author+series with an ellipsis while retaining `Book N` and
  progress badges where they fit; internal series dots are drawn as vector
  dots (no missing-glyph boxes in golden fonts). Added `series-labels` fixture
  and walks covering Added/Recent/Pinned series present, missing/Standalone,
  already-marked and overlong truncation, plus the `Book` glyph inspection.
- Structured status bar matching CrossPoint's native Home exactly: shared top
  strip at panel top 10 / height 20 / 22 px edge inset (board top safe inset
  subtracted), fixed Ubuntu 8 `SMALL_FONT_ID` 1-bit clock/percent glyphs
  (`0-9 : %`, 12 px ink, embedded masks since XPUI exposes only the larger
  small role), 24-hour clock top-left, battery percent right-aligned 4 px
  left of the 16×12 1 px square outline + 2×6 nub glyph, native floored fill
  and charging bolt while external power is connected (0/7/80/100/None
  unit-tested; unknown hides both, unset/invalid clock leaves time blank).
  Applied identically on Home, Customize, Reading Stats and inspect skeleton.
  Pushed Reading Stats replaces its `NavigationScreen` bar with custom chrome:
  the same status strip topmost, then a 56 px header row with 3-stroke back
  arrow + bold "Reading stats" title + rule below it, preserving tap/Back pop,
  inspect `bar pushed=yes` and `button role=back` reports. Removed the “One
  launcher” tagline from the Home header/skeleton (greeting + date only).
- Settings entry icon: replaced the hand-drawn circle+ticks (read as a
  target/gun sight) with CrossPoint's canonical 32×32 `icon_settings_32`
  (lucide settings) gear bitmap, copied from the Library plugin's
  `SETTINGS_ICON` (0 = ink, 1 = paper, 4 bytes per row). Unfocused draws the
  bitmap through `Renderer::draw_image` (black-on-paper) at 32×32 in the
  entry tile; because `draw_image` paints ink black only, the focused
  solid-black tile draws the same mask's ink runs as white 1 px fills
  (white-on-black inversion, 283 pixels, no dither). Customize's 28 px rows
  center the same 32×32 bitmap with its transparent margins; added the
  `home-settings-focus` walk/golden checking the inverted tile. Battery/status
  bar, Stats chrome, series labels and all other entry glyphs unchanged.
- Startup/return latency refinements: adaptive 513 B manifest scratch (8 KiB
  cap only when needed), 1 KiB root-listing first try (8 KiB on
  `DSN_ERR_TOO_BIG`), 4-slot initial plugin reserve, reused manifest buffer;
  CAT3 `deleted`/`pins`/recents share the 1,600 B slot buffer first (full
  16,448/10,752 B only when exceeded), progress queried once per unique
  recent path, and recent existence probes reused for matching pins/added
  rows; 2-fill rounded outlines and raw text draws after existing
  measurements cut first-frame render 131 → 47 ms. Shipped startup remains
  one paint/one refresh with all validation intact.
- Customize sheet (top-right sliders button, separate from the native
  Settings tile): Modules toggles, fixed Shortcuts row and live 64×96-cover
  layout preview; Shortcuts fixed/optional rows with 56×56 reorder arrows,
  dashed disabled ends, scrolling list and focus transfer. Versioned
  checksummed `BENT` settings persist immediately to alternating
  `settings.a`/`settings.b` slots with corrupt-record defaults and a
  write-failure notice.
- Dynamic plugin discovery from three roots with bounded parsing (≤ 8 KiB
  manifests, known `requires` bitflags, bounded directory listings), full
  DSN1 header/payload/mem_size validation, pre-launch re-probe with inline
  “Couldn't open …” notice, and lazy 32×32 / ≤ 132 B 1-bit icon
  conversion/cache with deterministic fallback glyphs.
- Plugin-local `dessen-data` shared crate (`crates/dessen-data`): CAT3
  library parser, reading-log stats and bounded JSON scanner, with host unit
  tests and copied fabricated guard fixtures. Library plugin adoption is
  deferred; CAT3 v3 stays frozen. No native `library.idx` parsing and no card
  walk or EPUB/OPF parsing in Home's own code; firmware `dsn_book_cover`
  remains the documented cover-cache exception.
- Memory/resilience hardening from independent review: fallible bounded
  allocations in discovery/entries/icon paths, 32×32 / ≤ 132 B icon cap and
  8-per-stage visible conversion, shared 16,448 B pins/deleted scratch,
  early-stop pin lookups, inspect-only startup hooks (`.boot-hold` skeleton /
  `.stage-hold` partial loading), corrected dashed rounded outlines, and a
  `stress48` peak fixture.
- Startup latency fix: `Home::new` now loads core/stats/cover/icons
  synchronously before the first paint, removing the skeleton frame and four
  intermediate renders from shipped startup. QA Round 5 on eink-qemu (prior
  148,004 B build; DessenApp entry→display commit / final DRF completion):
  cold warmed card 901/1,423 → **590/1,112 ms**, cold with matching cache
  **504/1,026 ms**, reader return unchanged log 818/2,217 → **421/1,819 ms**,
  reader return with a real appended session **464/1,863 ms**, Library return
  **419/940 ms**, first-use cold cover+icons 1,427/1,949 → **1,126/1,647 ms**
  (one final Home frame / one DRF refresh; one 1.33 s panel refresh remains,
  ~58 ms Dessen init; shelf/series adds ~11–15 ms vs Round 4). Neutral
  skeleton/partial loading frames remain inspect-only (`.boot-hold` /
  `.stage-hold`). DSN1 validation combines the header and first probe read;
  stack budget lowered to 5,120 B (current measured peak 4,276 B).
- Verification: 124 dsn screen walks (0 failed) over 72 480×800 goldens
  (all updated and inspected for the status/Stats and gear changes; scenario
  checks cover status `font=small ink_height=12`/position relations, Stats
  bar/back/header on full/empty/worth/other pushed states, and focused Settings
  gear inversion), 42 app unit tests, 16 crate unit tests + 3 guard tests;
  measured release peaks heap 33,264 B of 36,864 B (+10%), stack 4,276 B of
  5,120 B (+19%), code 140,300 B, asks 187,472 B, `app.bin` 145,132 B (sha256
  `15b2acb01724c5d5b679251ed39e3c1612dfd57d541bda381519e6c8ffcf2068`),
  `APP_MEM=262144`.
- Real CrossPoint/eink-qemu QA Round 5 (prior 148,004 B build): verdict
  **READY FOR DEVICE INSTALL/DOCS**, 12/12 PRD criteria PASS, 0 FAIL, 0
  BLOCKED, with 42 fresh real 480×800 device captures in
  `screenshots/device-*.png` (fabricated fixture data only; shelf glyph/series,
  status bar, stats cache and single-refresh startup verified); physical
  device install and hardware-only checks remain with the lead.
- Local eink-qemu verification of the 144,996 B status/Stats build confirms
  pixel-identical status chrome to built-in Home on the same firmware/theme
  (545 ink pixels at 16:00+80%, 458 at 7% charging, 577 at 100%), Stats
  status topmost with back/title header below and a working header tap back to
  pixel-identical Home, blank status time on RTC-1970 no-date with the note
  fitting 480×800, and no clipping. That build is in QA Round 6.
- Local eink-qemu verification of the prior 145,132 B gear build confirms
  the Settings icon on real 480×800 captures: unfocused tile matches the
  native 32×32 bitmap exactly (283 ink pixels / 741 paper pixels, 0 mismatches)
  and keyboard-focused Settings matches exact white-on-black inversion (283
  white pixels on black, 0 mismatches, two ink levels only). Round 5 device
  screenshots remain captures of the prior 148,004 B build (not edited here);
  QA Round 7 + device install for this build are with the lead.
- Demo video: added the 96 s 1080p `eink-qemu` use-case walkthrough to
  `README.md` (inline GitHub attachment plus
  `screenshots/bento-home-0.1.0-usecases.mp4`).
- Known limits: requires PSRAM (non-PSRAM boards unsupported); the firmware
  Home Launcher picker and direct `dsn_open_app` do not enforce manifest
  `requires` (Home filters its own discovered entries); a valid-but-stale
  Library cache/icons are shown as-is until Library Refresh or plugin change;
  `stats.cache` assumes an append-only reading log (offset/prefix/tail
  validation, no mtime; falls back on mismatch/corruption/clock-day change);
  post-probe firmware OOM/race/corrupt-target fallback to built-in Home
  cannot be prevented; hardware-only ghosting, dither, write-failure and
  power-loss checks remain.
