# Bento plugin design patterns

Authoritative, repo-local rule sheet for building and changing plugin screens:
shared chrome, spacing, rows, details, pagination, focus/touch, device-safe
copy, icons, progress/failure, cache/skeleton, update safety and QA.

**Scope:** applies to every plugin in this repo unless its PRD/mockup
explicitly records a product-specific exception. Shared primitives live in
`crates/dessen-ui`; the most complete current reference implementations are
Bento Apps (update manager, pagination/readout, details/actions, progress,
cache, update transaction), Bento Webnovels (paginated cards/readout),
Bento Library (grouped list/headings/tabs), Bento Home (tiles/lists, A/B state,
app launch) and Bento Firmware (`HeaderChrome`, check progress). Read this
before inventing new layout/interaction code; read the linked PRD/TECH-SPEC
for product copy and transaction details.

Read with [`AGENTS.md`](../../AGENTS.md), [`docs/emulator-testing.md`](../emulator-testing.md)
and the plugin's PRD/TECH-SPEC/README. The hard corrections below came from
real X4 Pro reader feedback and QA rounds — do not regress them.

## Contents

1. [Non-negotiable reader-feedback rules](#1-non-negotiable-reader-feedback-rules)
2. [Shared chrome, navigation and tabs](#2-shared-chrome-navigation-and-tabs)
3. [Layout and spacing](#3-layout-and-spacing)
4. [Rows and plugin details](#4-rows-and-plugin-details)
5. [True pagination and footer readout](#5-true-pagination-and-footer-readout)
6. [Focus, keys, touch and blocking input](#6-focus-keys-touch-and-blocking-input)
7. [Copy, device-safe glyphs and e-ink](#7-copy-device-safe-glyphs-and-e-ink)
8. [Icons, checkmarks and image rendering](#8-icons-checkmarks-and-image-rendering)
9. [Progress, manual checks and failure](#9-progress-manual-checks-and-failure)
10. [Cache, skeleton and safe updates](#10-cache-skeleton-and-safe-updates)
11. [Verification and QA](#11-verification-and-qa)
12. [New-plugin and pre-shipping checklists](#12-new-plugin-and-pre-shipping-checklists)
13. [Canonical code anchors and deeper docs](#13-canonical-code-anchors-and-deeper-docs)
14. [Opinionated components for `crates/dessen-ui`](#14-opinionated-components-for-cratesdessen-ui)
15. [Known pre-existing differences](#15-known-pre-existing-differences)

## 1. Non-negotiable reader-feedback rules

| Area | Do | Never |
|---|---|---|
| **Header Back / Refresh** | Plain shared black glyphs on paper (`draw_header`, `draw_refresh_icon`); 56×56 tap targets; touch-only; Back key/tap works; Refresh tap runs the shared indeterminate `Checking` modal. | Black filled focus square/tile or white-glyph focus state on Back/Refresh; putting Back/Refresh in the keyboard focus order. Content controls/rows own solid-black focus. |
| **Root tabs** | Shared segmented pill tabs (56 row / 40 pill / 4 inset) for multi-view roots: Bento Apps uses **Installed / Updates / Available**, default Installed; active tab solid black/white text, inactive paper/black text; touch and Left/Right (and horizontal swipe) switch tabs globally; Up/Down navigate content; tabs hidden on full errors/details; tab switch resets page and focus to the first actionable row/button (or none/sole Refresh); details Back returns to origin tab/page/focus. | Mixed-section caption lists; making tabs keyboard focus stops or black-background header buttons; hiding errors behind an empty tab strip; switching tabs during a blocking check/update. |
| **Spacing** | Give content breathing room: Bento Apps tab root uses `6` row gap and generous tab→content (`12`) / top-block→rows (`16`) spacing; Library headings keep their quiet `22/22/14` rhythm. | Cramped rows touching tabs or cards; reviving old mixed-section root captions; shrinking gaps to fit more rows. |
| **Pagination** | Complete cards only; capacity from real viewport/footer; per tab/root; PageUp/PageDown (PageBack/PageForward) and swipe up/down; page switch focuses first row of the new page; focus crossing flips to the canonical page containing the target row; Library repeats continuing group headings on top. | Partial rows, continuous pixel scrolling of lists, hardcoded page counts, stale page offsets after switching tabs, leaving focus off-screen after a page/focus boundary. |
| **Footer readout** | `shown/total noun` always plural (`5/5 books`, `4/5 plugins`, `5/8 plugins`, `8/8 plugins`, `1/1 plugins`); per current root tab (Installed/Updates/Available); right-aligned small regular in the reserved footer band; hidden on errors/details/zero rows; aligned skeleton placeholder. | Total-only `5 plugins` / singular `1 plugin`; counting rows from another tab; overlapping rows/notices; showing on error/detail/empty screens. |
| **Details** | Plain Back header + plain trailing Refresh; identity tick centered on status line with `8` px gap below version; up-to-date identity line is just `Version X`; one clear action hierarchy; installed non-self gets **Open** (`dsn_open_app` on `<dir>/app.bin`, not self); Refresh stays open with cached failure banner; Back returns to origin tab/page/focus. | Redundant “Installed X · Latest Y” on up-to-date details or bottom “Up to date / Version X is the latest.” box; making Open/Install available for not-installed plugins or self; letting Refresh silently no-op. |
| **Copy / glyphs** | Audit every device string; keep logical version transitions as ASCII `->` in model/inspect/accessibility copy and draw visual transitions with the shared vector arrow glyph (`draw_version_line`/`draw_version_arrow`: horizontal shaft + arrowhead in text ink, centered on the small font); use ASCII `>` for breadcrumb hints (`Use Home > Plugins > Plugin Hub.`); shorten/wrap to fit. | Trusting desktop goldens for glyph support (they render non-ASCII as boxes); painting ASCII `->` or shipping U+2192 `→`/U+2794 `➔` text (device fonts lack them -> tofu); letting static copy/hints/captions truncate. |
| **Ellipsis / truncation (non-negotiable)** | Ellipsis/truncation is **ONLY** for dynamic/user-provided content that can genuinely be arbitrarily long: book titles, series, authors, long user-supplied/custom names/descriptions, and third-party plugin manifest titles/descriptions from unknown plugins (wrap/ellipsis allowed only when genuinely too long). Our own Bento plugin names (**Bento Apps, Bento Home, Bento Library, Bento Firmware, Bento Stats, Bento Webnovels**) are our own UI/content and must fit in full with NO ellipsis at 480×800 (including the Installed transition + **New** pill / focused states). | **NEVER** ellipsize static product/UI copy: tab labels, buttons, pills/badges, captions/section labels, footer/readout text, hints, empty/error cards, notices, status/version lines, modal labels/stages, accessibility strings. If static copy would ellipsize, the design or copy is wrong: fix the layout (widen/reposition/wrap, adjust gaps/padding) or shorten the copy. |
| **Static card/notice wrapping** | Empty/error/info card bodies and hints wrap at complete words/lines when a single line cannot fit at device metrics; cards size to the wrapped block; summary/checked rows reserve full measured widths. Static copy must show complete sentences; only dynamic plugin titles inside combined notices may be shortened (bounded with an ellipsis) to keep static notice text visible. | Single-line drawing of static card/body/hint copy where the device font clips it with `…` (D6 Available empty card); shrinking static copy or letting a dynamic title push static notice text off the card. |
| **Icons / focus** | 56×56 black icon; focused row = solid black card + white text + white rounded tile behind the black icon; 12 px shared checkmark. | Grey/dither fills (except approved Stats Reading days cells and shared modal scrim); inverted/white-ink `draw_image`; scaled `draw_image`. |
| **Solid-black semantics** | Solid black is an **interaction signal only**: focused/selected rows, primary action buttons (`Update all (N)`, Updates-empty **Refresh**), selected tabs. Non-interactive status/info cards (e.g. `You are up to date`, `No new Bento plugins`) are paper cards with a 2 px rounded outline and black icon/text; non-interactive highlight pills (e.g. `New`) are outlined tags, never solid/capsule buttons. | Solid-black non-interactive status/info cards that look focused or tappable; capsule/button-looking badges; grey/dither fills. |
| **Progress / blocking** | Shared `ProgressModal` for blocking updates/installs **and** manual check/refresh/retry (`Checking` / `Bento Apps` / `Connecting to Wi-Fi` only if connecting, then `Checking GitHub`, indeterminate). Flush painted frames before blocking; cached failure keeps list + banner; copy is honest and actionable. | Silent no-op on Refresh/Retry; custom modal chrome/buttons; dropping cached data on a failed check; pretending failure succeeded. |
| **Rows / layout** | 20 px margins; 96 px 2 px-outlined rounded-20 rows; 6 px gaps; ≥56 px controls; root subtitles show concise version copy (`0.5.10 -> 0.6.0` logical; full installed→available transition drawn with the vector arrow glyph, up-to-date `0.6.0`, available `Latest 0.2.0`); updateable Installed rows add a short 2 px outlined non-interactive **New** pill before the chevron (white outline/text on focused rows); whole-row navigation to details with chevron; white outlined resting cards; ink/paper only. | Per-row inline Update/Install actions; repeating `Installed`/`Latest`/`· Up to date`/`· Not installed` in root subtitles; long `Update available`/`<version> available` pills that crowd/truncate the transition; status chips/checkmarks in root rows; cramped 18/12 spacing; grey selection. |
| **State / updates** | A/B checksummed cache + 10-minute freshness; geometry-matched skeleton painted as the first frame on every launch before cache/recovery/scan/network work; verified transactional updates with backup/rollback/commit markers; self-update last and hard-protected; recovery before scan. | Untrusted package writes without allowlist/DSN1/caps/CRC checks; losing config; rolling back a committed `.done` update; installing plugins without folder-creation API support; doing cache/SD/recovery/scan/network work in `new()` or before the first skeleton frame. |
| **Verification** | `dsn check` 0 problems/warnings, goldens + host walks + unit tests, real eink-qemu captures before shipping; inspect device captures for glyphs, truncation, alignment, spacing, readout and focus backgrounds. | Shipping only from golden renders or unopened PNG diffs; treating emulator captures as a substitute for hardware checks. |

## 2. Shared chrome, navigation and tabs

Use `dessen_ui` primitives rather than re-implementing chrome.

| Item | Value / rule | Anchor |
|---|---|---|
| Status strip | Native top `10`, height `20`, horizontal inset `22`; 24 h clock + battery %, Ubuntu 8 masks. | `crates/dessen-ui/src/status.rs` (`STATUS_TOP`, `STATUS_HEIGHT`, `STATUS_INSET`) |
| Header | 20 px margins; bold title; 30 px 3-stroke back arrow in ≥56×56 `Trigger::Back` target; 1 px edge-to-edge rule; content gap `12`. | `crates/dessen-ui/src/header.rs` (`header_layout_with_trailing`, `MIN_TOUCH`, `CONTENT_GAP`, `draw_header`) |
| Golden content top | `header.content_top = 102` at 480×800/inset 0 (rule y=90 + 12). Mock CSS starts at 104 (+2 illustrative); compute from layout, don't hardcode mock y. | `crates/dessen-ui/src/header.rs::header_layout`, Bento Apps TECH-SPEC §7 |
| Trailing Refresh | Reserve `MIN_TOUCH` (56) with `header_layout_with_trailing`; draw shared `draw_refresh_icon` as a 32 px glyph centered in the 56 px slot; describe `button "Refresh" style=icon focused=no`; declare `Trigger::Message(Refresh)` on the trailing rect. | Shared `crates/dessen-ui/src/header.rs::HeaderChrome`; pre-migration exemplars `plugins/bento-firmware/src/views.rs::HeaderChrome`, `plugins/bento-apps/src/views.rs::draw_trailing_refresh`; glyph `crates/dessen-ui/src/glyph.rs::draw_refresh_icon` |
| Back | Root Back exits; pushed screen Back returns; contextual overlays (picker/sheet/search/collapse/dialog) consume Back first. Details Back is the plain shared arrow on paper (no square, no focus stop, no title shift). | `crates/dessen-ui/src/header.rs::draw_header`, `plugins/bento-apps/src/screens.rs::close_detail`, `plugins/bento-home/src/screen.rs` overlay handling |
| Tabs | Shared segmented pills: 56 px touch row, 40 px 2 px-outlined outer pill, 4 px inset; active pill solid black/white text; optional direction triangle; full 56 px hit rects. Bento Apps root uses `Installed / Updates / Available` below the header with Installed active by default; describe `tabs "<active>" style=page focus=none`. | `crates/dessen-ui/src/tabs.rs` (`ROW_H`, `PILL_H`, `INSET`, `tabs_geometry_count`, `draw_tabs_with_direction`); Apps/Library/Stats |
| App launch | Validate target dir and readable `<dir>/app.bin`, call `dsn_open_app(path)`, handle nonzero with an inline notice rather than crashing/leaving a dead button. Never offer Open for self in update-only plugin details. | `plugins/bento-apps/src/device.rs::open_app_dir`, `plugins/bento-home/src/device.rs::open_app_dir`, `plugins/bento-home/src/screen.rs::launch_plugin_at` |
| Inspect labels | Controls need stable descriptions for walks/accessibility (`xpui::describe!`): `button` with `style`/`focused`/`label`, `row` with state/subtitle/`opens`, `bar`, `tabs`, `progress`, `icon`. | Plugin `views.rs`/`screens.rs` |

**Header Refresh is touch-only and always plain.** It is not a keyboard focus
stop on root or details; nor is Back. On not-installed details or self
up-to-date details there may be no focus stop at all (only header icons).
Refresh taps must always show the shared `Checking` modal and perform a real
check, including when the cache is fresh.

## 3. Layout and spacing

Base system: ink/paper only (no `Ink::Grey`/`LightGrey`; the only dither is
the shared `ProgressModal` scrim, plus the explicitly approved Bento Stats
Reading days 2×2 block-dither exception). White/paper cards with 2 px black
outlines at rest; selected/focused/primary controls use solid black with white
ink. **Solid black is reserved for interactive emphasis** — focused/selected
rows, primary action buttons, and selected tabs. Non-interactive status/info
cards (such as `You are up to date` / `No new Bento plugins`) are paper cards
with a 2 px rounded outline and black icon/text, never solid black that reads
as focused/tappable. No
grey/dither fills in either case. Minimum touch target `56` px. Keep titles on
≤2 lines with ellipsis beyond line 2 for dynamic titles only; static product copy never ellipsizes — wrap/shorten it instead.

### Shared / canonical values

| Constant / rule | Value | Where / notes |
|---|---|---|
| Screen margin | `MARGIN = 20` | Shared header, Apps, Webnovels, Library, Home, Stats |
| Control height / min touch | `56` (`MIN_TOUCH`; primary `PRIMARY_H=56`) | Buttons radius `20`; rows/tiles ≥56 |
| Card / row radius | `20` (Library/Apps/Webnovels rows); `16` (Stats cards, Home tiles); `15` (Home boxed shortcuts outer) | Match the component family; don't mix radii in one list |
| Row gap | `6` default (Apps, Webnovels, Home); `4` Library shared-chrome list | New lists use `6` unless matching Library/PRD |
| Tabs | 56 row / 40 pill / 4 inset; `TAB_CONTENT_GAP=12` below tabs | `crates/dessen-ui/src/tabs.rs`; Apps root |
| Root content spacing | Apps tabbed root: `ROW_GAP=6`, `TOP_BLOCK_ROW_GAP=16`, notice bottom `10`; Library headings keep `22/22/14`; old mixed-section Apps root captions are superseded | `plugins/bento-apps/src/views.rs`; Library `row_gap=4`/headings |
| Footer band | `small_lh + FOOTER_GAP(4)` when rows exist; bottom margin `8`; readout 4 px inside content right; golden y `774..792` (`800-8-18`) right edge `456` | Bento Apps root; never hardcode 18, measure `Font::ui_small().line_height()`. Webnovels uses `x=right-width-4`, `y=h-8-line_h` |
| Skeleton placeholder | `FOOTER_PLACEHOLDER_W=80` × `8` high, right-aligned in the footer rect | Bento Apps `SkeletonView` |
| Blocking/modal | Shared `ProgressModal`: card width `clamp(w-48, 280, 520)`, radius `20`, border `2`, pad `24`; height `248` determinate / `220` indeterminate; 14 px outlined track with 8 px fill | `crates/dessen-ui/src/progress.rs` |
| Notice line | small bold, up to 2 wrapped lines; Bento Apps gaps `8` top / `10` bottom; reserved only when non-empty | `plugins/bento-apps/src/views.rs`; Webnovels reserves a footer notice band and suppresses its readout when a notice takes two lines |

### Bento Apps root and details constants (canonical example)

| Area | Constants |
|---|---|
| Root tabs | `RootTab::{Installed,Updates,Available}`, `TAB_LABELS`, `TabTap(usize)`, `root_tabs_rect`; shared `draw_tabs` with `Font::ui_small().bold()`; tabs row at `header.content_top`, 440×56, active Installed default; `TAB_CONTENT_GAP=12` |
| Root blocks | `MARGIN=20`, `SUMMARY_H=22`, `GAP_SUMMARY_BUTTON=6`, `PRIMARY_H=56`, `EMPTY_H=92`, `CAPTION_H=16` (details ABOUT only), `ROW_H=96`, `ROW_GAP=6`, `ROW_PITCH=102`, `TOP_BLOCK_ROW_GAP=16`, `NOTICE_BOTTOM_GAP=10`, `BOTTOM_MARGIN=8`, `FOOTER_GAP=4`, `FOOTER_PLACEHOLDER_W=80` |
| Root geometry | `root_page_geometry`, `root_page_for_row`, `root_page_prev`, `root_footer_rect`, `tab_row_indices` in `plugins/bento-apps/src/views.rs`; `plugin_position_text` in `src/model.rs`; per-tab `tab_total`/footer/readout; no root captions |
| Updates empty | outlined paper `You are up to date` card (92 px, checkmark + `N Bento plugins · checked just now`; `Nothing to update` / `No installed Bento plugins` with zero installed) + 16 px gap + full-width solid-black primary **Refresh** at y `content_top+92+16`, sole content focus stop; header Refresh stays plain icon |
| Installed highlight | updateable rows show the full logical `0.5.10 -> 0.6.0` transition (drawn as two text segments + vector arrow glyph) + 2 px rounded-8 outlined **New** pill (stroke only, height 24, before chevron; white outline/text on focused rows, black outline/text on paper); title keeps full width, subtitle width leaves room for the short pill; up-to-date rows show plain `0.6.0`. Updates-tab rows keep the same full transition with no pill |
| Details | `DETAIL_IDENTITY_H=84`; identity frame 72×72 radius 16 border 2 with 56×56 icon at +8; text x = frame.right+16; version line `top+36` (`Version 0.3.0` up-to-date; update transition segments drawn with the vector arrow glyph, logical inspect `Installed 0.5.10 -> Latest 0.6.0`); status line `top+36+small_lh+8`; 12 px tick centered `(status_lh-12)/2`; actions 56 high radius 20, gap 12, bottom margin 20; not-installed hint 440×72 at `screen_h-20-72` |
| Skeleton | Same header + real tabs with Installed active; five outlined 96 px row cards (Installed layout, no summary/Update all/captions) with 56 px icon outline, 148×10 title bar, 112×8 subtitle bar, chevron; footer placeholder bar aligned as above. Real header Back; no text/rows/focus. |

**Do not** use old cramped 18/12 spacing. **Bento Apps' old mixed-section root
(Updates / Up to date / Available captions and its 22/22/14 caption rhythm) is
superseded by the 0.1.1 tabbed root.** Use `RootTab`/`tab_row_indices`,
per-tab `root_page_geometry`/pagination/readout, the Installed update badge,
and the Updates-empty Refresh button as the canonical tabbed root pattern.
Library's `HEADING_VPAD=5`, `HEADING_RULE_GAP=10`, `HEADING_RULE_MIN=12` and
quiet hairline heading style remain its own list variant (label + 1 px rule,
no boxes). Bento Home/Stats have product-specific layouts (Home
modules/boxed shortcuts; Stats tiles/grids) — reuse their measured
constants/PRDs rather than forcing the Apps list onto them.

## 4. Rows and plugin details

### List rows

- Whole row/card navigates to details; include a right chevron. No inline
  Update/Install button on the row; bulk action stays on the root (e.g.
  `Update all (N)` only when `N≥1`). Available (not-installed) rows open
  details with a static hint, not an install action.
- Bento Apps row: 440×96, 2 px outlined radius 20 at rest; focused row solid
  black, white title/subtitle/chevron, 56×56 white radius-8 tile behind the
  black 56×56 icon. Root subtitles are concise: updateable full transition
  `0.5.10 -> 0.6.0` (logical inspect/accessibility string; drawn as two text
  segments separated by the vector arrow glyph), up-to-date `0.6.0` (no root
  checkmark), available `Latest 0.2.0`; updateable rows on the **Installed**
  tab add a short non-interactive 2 px rounded-8 outlined **New** pill before
  the chevron (white outline/text when focused, black outline/text on paper;
  stroke-only, never a capsule/tap target). Updates-tab rows keep the full
  transition without the pill. Keeping the pill short guarantees the full
  transition and our own Bento plugin names fit at device metrics; third-party
  manifest titles may ellipsize only when genuinely too long. Describe `row
  "Title" subtitle=... arrow=vector|none state=... opens="Plugin details"
  selected=yes|no`; icon `icon "Title" state=image|glyph`.
- Bento Webnovels cards: 440×132, radius 20, 12 px pad, 72×96 cover, 6 px gap,
  two-line title/subtitle + small meta; focused card solid black with white
  text/cover outline; empty state is a rounded outlined card with honest copy.
- Bento Library rows: 20 px margins, 20 px text pad, radius 20, 4 px gaps,
  ≥56 px touch rows; selected row solid black/white (never grey); expanded
  section headings are quiet uppercase small-bold hairline captions (no box);
  collapsed group rows are plain selectable rows; 12 px finished checkmark
  replaces `Read` text in badge while inspect description still reports
  `Read`.

### Plugin details anatomy (Bento Apps reference)

`plugins/bento-apps/src/views.rs::render_detail` / `detail_action_rects`;
behavior in `src/screens.rs` (`open_row`, `sync_detail`, `open_detail_target`,
`detail_focus_stops`, `detail_initial_focus`).

1. **Header:** plain shared Back arrow + plain shared black trailing Refresh
   (56×56 tap target, touch-only, `focused="no"`).
2. **Identity:** 72×72 radius-16 border-2 frame holding 56 px icon at +8; title
   at text x=frame.right+16; version line at `top+36` — up-to-date is just
   `Version 0.6.0`, update-available logical `Installed 0.5.10 -> Latest
   0.6.0` drawn with the vector arrow glyph, not-installed `Latest 0.2.0`;
   status line at least 8 px below version
   (`DETAIL_STATUS_GAP=8`); `Up to date` uses 12 px checkmark vertically
   centered in the status line `(status_lh-12)/2` + 17 px text offset. No
   bottom duplicate “Up to date / Version X is the latest.” card — identity
   status is authoritative.
3. **Notice line:** `notice` (e.g. `Couldn't open Bento X.`) or cached failure
   `banner` appears small bold, up to 2 lines, above `ABOUT`; `ABOUT` moves
   down below it. No description → `No description`.
4. **Description:** plain wrapped manifest text in the scrollable middle
   region below `ABOUT` + rule; PageUp/PageDown/swipes scroll it; bottom limit
   is actions top −12 (or screen bottom −20 with no actions); draw a simple
   right-side scrollbar when overflow; header/status/actions stay fixed.
5. **Bottom actions** (`bottom_y = screen_h - 20 - 56`, gap 12):
   - update available, installed non-self: **Open** outlined secondary
     (`bottom_y - 12 - 56`) stacked above **Update** solid primary
     (`bottom_y`); Open focused = solid black/white inset ring, Update primary
     solid black/white with inset ring when focused;
   - up-to-date installed non-self: one full-width primary **Open**;
   - installed self: no Open; update-available self gets full-width **Update**;
     up-to-date self has no bottom action;
   - not installed: static outlined hint card `Not installed` /
     `Use Home > Plugins > Plugin Hub.`; no Open/Update; update-only MVP has no
     Install action.
6. **State/focus matrix:**

| State | Identity status | Bottom actions | Keyboard focus stops | Initial focus |
|---|---|---|---|---|
| Update available, installed non-self | `Update available` | Open (outlined) + Update (solid primary) | `[Open, Update]` | Update |
| Up to date, installed non-self | tick + `Up to date` | Open (full-width primary) | `[Open]` | Open |
| Update available, self | `Update available` | Update (full-width primary) | `[Update]` | Update |
| Up to date, self | tick + `Up to date` | none | `[]` | none |
| Not installed | `Not installed` | static hint card | `[]` | none |

Directional focus clamps (Up/Left previous, Down/Right next, no wrap); with
zero stops Up/Down/Confirm are no-ops and no focus ring is drawn. Back key/tap
returns to list; header Refresh is tap-only. Open calls
`device::open_app_dir` → validates dir + `<dir>/app.bin` read probe →
`dsn_open_app`; failure stays on details and sets `Couldn't open <title>.`
(inspect `.fail-open` forces failure). A details-triggered Update starts the
single update and returns to root refreshed with its notice.

## 5. True pagination and footer readout

**Canonical implementation:** `plugins/bento-apps/src/views.rs`
(`root_page_geometry`, `root_page_for_row`, `root_page_prev`,
`root_footer_rect`), `src/screens.rs` (`page_step`, `ensure_row_page`,
`page_for_row_start`), `src/model.rs::plugin_position_text`; fixed-card
variant in `plugins/bento-webnovels/src/views.rs` (`library_capacity`,
`position_text`, `draw_position`) and `src/screens.rs` (`page`, `move_focus`,
`back`). Bento Library builds pages of complete rows with headings/captions
in `screen.rs::rebuild_rows`, `reveal_selection`, `move_selection`,
`page_step`.

### Rules

- **True pages, no partial rows or pixel-scrolled lists, per tab/root.** Lay
  out only cards that fully fit above the footer band (and any bottom hints).
  If a row would cross `viewport_bottom`, stop the page before it.
- **Capacity comes from real geometry**, not a guessed row count:
  - fixed-height cards: `capacity = max(1, (viewport_h + gap) / (card_h + gap))`
    (`plugins/bento-webnovels/src/views.rs::library_capacity` uses header,
    buttons/notice/reserved footer and bottom margin);
  - Bento Apps tabbed root: start below shared tabs (`content_top+56+12`),
    add any notice/banner then the tab's top block (Updates with pending:
    summary 22 + gap6 + Update-all 56 + 16 gap; empty/error/available/installed
    cards 92; Updates empty Refresh at card+16), then lay out rows at 96+6
    pitch while `row_top + ROW_H <= viewport_bottom`; guarantee at least one
    row on absurdly short viewports. Reserve the footer band
    `small_lh + FOOTER_GAP` when the current tab has rows. No root captions.
- **Canonical page starts** are per tab and derived by forward traversal from
  `0` (never arbitrary offsets). `root_page_for_row(target)` returns the
  canonical page start containing a logical row within the current tab;
  `root_page_prev` walks previous pages. Switching tabs resets page=0.
- **Repeated captions:** Bento Library repeats a continuing group heading on
  the next page. Bento Apps root no longer has section captions (superseded by
  Installed/Updates/Available tabs); only the tab's top block/notice repeats
  on each page as part of its per-tab layout.
- **Navigation:**
  - `Key::PageBack`/PageUp = previous page; `Key::PageForward`/PageDown = next
    page; `SwipeDir::Up` = next page; `SwipeDir::Down` = previous page; clamp
    at first/last page with no visual change; pages are per current tab.
  - A page switch sets focus to the **first row of the new page** (keeping it
    visible).
  - Bento Apps root: Left/Right and horizontal swipes switch tabs globally;
    Up/Down move focus across content controls/logical rows; if focus crosses
    a page boundary, flip `page_start` to the canonical page containing the
    target row and keep that row fully visible. Tab switch sets page=0 and
    focus to the first actionable row/button (or none/sole Refresh).
  - Rebuild/refresh resets page to 0 when rows change/reset
    (`rebuild_rows(true)`, job finish, check success) or clamps to the
    canonical page containing the previous start (icon refreshes); see
    `clamp_page_start`.
- **Footer readout:** `shown/total <noun>` where
  `shown = min(page_start + rows_on_page, total)` for the **current tab**;
  always plural, including `1/1 plugins` and `5/5 plugins`/`5/5 books`; not
  just total. Draw small regular, right-aligned 4 px inside the content right
  margin at `screen_h - BOTTOM_MARGIN - small_lh` (golden 480×800: x right
  edge 456, y 774..792). Hidden on full errors, empty tabs/zero rows and
  details; fixed across page switches. The cold skeleton reserves the same
  rect with an 80×8 right-aligned placeholder bar. Bento Webnovels hides the
  readout if a two-line notice occupies the footer band.
- **Readout examples:** `5/5 plugins` (Installed), `3/3 plugins` (Updates),
  `1/1 plugins` (Available), `5/8 plugins`, `8/8 plugins`, `4/8 plugins`,
  `4/5 plugins`, `4/4 books`, `6/6 books`.
- **Testable geometry:** rendering and hit-testing/focus/page code must share
  the same layout helper (Apps root page geometry; Webnovels `library_layout` /
  capacity) so taps/pages never disagree with pixels.

## 6. Focus, keys, touch and blocking input

- **Root focus stops = content controls only, per tab:** header Back/Refresh
  are touch-only and never focus stops, and root tabs are not keyboard focus
  stops. Bento Apps: Installed/Available focus their rows (or none when
  empty); Updates with pending updates focuses `Update all (N)` + rows
  (initial focus first row; Up from first row reaches Update all, Down returns
  to first row); Updates empty has sole content stop **Refresh**; full error
  has sole `Retry`. Initial focus per tab is its first actionable row/button
  or none. Left/Right (and horizontal swipes) switch tabs globally; Up/Down
  move focus; ends and tab edges clamp. Never draw an invisible focus ring.
- **Details focus stops = action buttons only** (`Open`/`Update` when
  present; matrix in §4). Initial focus `Update` if update-available else
  `Open` if installed non-self else none. Header Refresh/Back are touch-only;
  Back key/tap returns to list. Contextual sheets/dialogs take focus/Back
  first, then restore the underlying row focus/page (`close_detail` remembers
  app index and calls `ensure_row_page`).
- **Touch:** all targets ≥56 px (`MIN_TOUCH`; rows 96, buttons 56, header
  Back/Refresh 56×56, icon slots 56); taps outside controls are no-ops; row
  tap opens details; Refresh tap runs the manual-check modal; details actions
  tap Open/Update; description scrolls via swipe; root pages via swipe
  up/down.
- **Blocking input:** while a blocking update/check runs,
  `on_key`/`on_swipe` return `Ignore`; Back during an uncancellable network
  check is ignored/consumed (modal stays); Back during a cancellable
  `dsn_fetch_to_sd` download cancels safely and queues `swallow_back_once` so
  the follow-up Back is swallowed once. After cancel/exit, no stale Back
  should dismiss the app from the wrong state. Confirm/keys only activate
  visible focus stops.
- **Touch/modal visibility:** any tap/key action that starts blocking work
  must first paint feedback (modal or `Checking…` state). `dsn_net_request`
  has no cancel polling and `dsn_fetch_to_sd` is the only cancellable network
  path; CPU/SD verify/write/recovery stages are not cancellable.

## 7. Copy, device-safe glyphs and e-ink

- **Ellipsis/truncation policy (non-negotiable, reader-feedback rule):**
  Ellipsis is ONLY for dynamic/user-provided content that can genuinely be
  arbitrarily long — book titles, series, authors, long user-supplied/custom
  names or descriptions, and third-party plugin manifest titles/descriptions
  from unknown plugins (wrap/ellipsis only when genuinely too long). **Never**
  ellipsize static product/UI copy: tab labels, buttons, pills/badges,
  captions/section labels, footer/readout text, hints, empty/error cards,
  notices, status/version lines, modal labels/stages, accessibility strings.
  **Our own Bento plugin names** (Bento Apps, Bento Home, Bento Library, Bento
  Firmware, Bento Stats, Bento Webnovels) are our content, not dynamic user
  data: they must fit in full with no ellipsis at 480×800, including focused
  and Installed transition/New-pill states. Third-party manifest titles and
  descriptions are dynamic/user data and may wrap/ellipsis only when genuinely
  too long. If static copy would ellipsize, the design or copy is wrong: fix
  the layout (widen/reposition, wrap complete lines, adjust gaps/padding) or
  shorten the copy. Shared primitives that can truncate (`draw_text`,
  `draw_truncated`, `draw_centered`, `wrap_two_lines`, `SectionCaption`,
  `ProgressModal` title, `ListRow`, footer width clamp) are responsible only
  for dynamic content; callers must size static labels/cards to fit.
- **Vector arrows for version transitions (no Unicode arrow text):** logical
  version strings stay ASCII (`ARROW = "->"`, e.g. `0.5.10 -> 0.6.0`,
  `Installed 0.5.10 -> Latest 0.6.0`) for model/inspect/accessibility stability
  and host checks; the screen draws the transition as two text segments with
  a crisp vector arrow glyph between them (`draw_version_line` /
  `draw_version_arrow` in `plugins/bento-apps/src/views.rs`: 2 px horizontal
  shaft + arrowhead, same ink, centered on the small font line). Never paint
  ASCII `->`, U+2192 `→`, or U+2794 `➔` as visible screen text: device fonts
  lack U+2192 (tested replacement glyph) and other Unicode arrows risk tofu.
  Arrows must fit width without ellipsis or pushing our plugin names to
  truncate; Installed adds the short **New** pill after the full transition,
  Updates keeps the full transition with no pill, Details keeps the full
  `Installed … Latest …` line.
- **ASCII by default for breadcrumbs & concise version copy:** Bento Apps
  logical strings use `0.5.10 -> 0.6.0` / `Installed 0.5.10 -> Latest 0.6.0`
  (rendered with the vector arrow glyph), up-to-date `Version 0.6.0` and
  available `Latest 0.2.0`. Hints use `Use Home > Plugins > Plugin Hub.` and
  `Home > Plugins`; never use U+2192 `→` on device. Constants
  `ARROW = "->"`, `version_transition_parts`, `notice_label`,
  `PLUGIN_HUB_HINT` in `plugins/bento-apps/src/model.rs`. Existing `·` / `—`
  copy is device-verified in context, but new non-ASCII punctuation is
  suspect until seen on device.
- **Goldens are ASCII-only:** the desktop golden font shows boxes for any
  non-ASCII glyph while device fonts render them differently (and may lack
  some). Never conclude a glyph is supported/unsupported from a host golden;
  audit strings and verify real eink-qemu captures. Fold/search accent tests
  belong in host unit tests.
- **Fit copy to the box:** static product copy must fit or wrap in full at
  device metrics (desktop goldens under-measure device fonts, especially
  small/regular copy): keep hints single-line/short where specified
  (`Use Home > Plugins > Plugin Hub.`, Updates-empty `You are up to date` /
  `Nothing to update`, Available `No new Bento plugins` / full `All published
  Bento plugins are installed`, Installed pill `New`, rows full transitions +
  `New`), wrap empty/error card bodies to complete lines, reserve full
  measured summary/checked widths, and bound only dynamic third-party titles
  inside combined notices. Do not rely on ellipsis for any static UI copy;
  inspect real device captures for missing glyphs, clipped hints/tabs/rows,
  footer overlap, pill collisions, arrow alignment/size, and missing copy.
- **Honest, actionable status/error copy:** e.g. `Couldn't check for updates` /
  `No Wi-Fi connection. Join a network in Settings, then try again.` /
  `GitHub rate limit reached` / `Try again later.`; cached failure banner
  `Offline · Showing last check <age>` (etc.) keeps the cached list; update
  failure `Couldn't update Bento X. Old version kept.`; partial
  `Updated M · K failed.`; finish-later cleanup copy in
  `plugins/bento-apps/src/model.rs` / PRD §5.13. Never show a fake success or
  silent failure.
- **Status readout/pluralization:** footer count always plural (`plugins`,
  `books`, `groups`); other counters follow their PRD (`Updated 1 plugin.` vs
  `Updated N plugins.`, `3 updates available`, `Update all (3)`).
- **Ink/e-paper:** solid black/white only on ordinary UI; solid black means
  interactive focus/selection/primary (focused/selected rows, primary action
  buttons including Updates-empty **Refresh**, selected tabs). Non-interactive
  status/info cards (e.g. `You are up to date`, `No new Bento plugins`) use
  paper + 2 px rounded outline + black icon/text, never solid black;
  non-interactive `New` pills are stroke-only rounded outlines,
  never capsules/buttons.
  Avoid large dithered fills (ghosting). Approved exception only: Bento Stats
  Reading days heat cells/legend use solid black/white 2×2 block dithering
  densities (~25/50/75) via `plugins/bento-stats/src/dither.rs` — do not copy
  that to normal UI. Shared `ProgressModal` scrim dither is the other allowed
  dither.

## 8. Icons, checkmarks and image rendering

- **XPUI renderer fact:** `Renderer::draw_image` paints bit-0 ink in black
  only, with no scaling and no white ink. Do not attempt inverted/XOR images
  or white-ink bitmaps. For a focused row/card, fill a **white rounded tile**
  behind the black icon (Bento Apps row: 56×56 tile, radius 8, exactly the
  icon box; Bento Home shortcut tile: icon box expanded by 2 px, radius 6 on
  its 32 px icon). Fallback glyph on a focused row is black on the same white
  tile, matching icon rows. Resting rows use black icon/glyph on paper.
- **56 px icon cache:** convert source icons via `dsn_image_convert(src, dest,
  56)`; cache as 56×56 1-bit BMP (510 B on card, 392 B decoded packed bytes;
  `ICON_PX=56`, `MAX_ICON_BYTES=392` in
  `plugins/bento-apps/src/icon.rs`). Converter selects codec by source
  filename extension — preserve/keep `rawicon.<ext>` temp with the right
  extension, then delete temp on all paths. Decode BMP pure in host tests
  (`icon::decode_bmp`, `plugins/bento-apps/tests/unit`). Details draws the
  same 56 px icon in a 72×72 frame (+8 inset).
- **Checkmark:** shared 12 px `draw_checkmark` (`CHECKMARK_W/H=12` in
  `crates/dessen-ui/src/glyph.rs`) replaces `Read` text in rows/badges/hero
  corners; inspect/accessibility still reports `Read`. Center it vertically
  in the text line box (details: `(status_lh-12)/2`; rows: `(small_lh-12)/2`).
- **Glyph reuse:** use shared `draw_refresh_icon`, `draw_back_arrow`,
  `outline_rounded`, `chevron_right`, `draw_settings_gear`, built-in glyphs in
  `crates/dessen-ui/src/glyph.rs`; manifest-bound plugin icons stay in apps
  (shared crate has no plugin icons). Outline rounded cards with
  `outline_rounded` (two solid fills, cheaper than row strokes).
- **Icon inspect:** describe `icon` with `state=image|glyph`; row/icon/button
  descriptions should let tests assert image vs fallback and focused state.

## 9. Progress, manual checks and failure

- **Shared `ProgressModal`** (`crates/dessen-ui/src/progress.rs`):
  `ProgressModalData { operation, step, title, stage, percent }`.
  - Eyebrow: `Operation` or `Operation · Noun i of N` when `step.total > 1`
    (e.g. `Updating · Plugin 1 of 3`, `Checking`); title wrapped up to 2
    lines; stage row; `percent: Some(p)` draws percent text + 14 px outlined
    track/fill and `progress "stage" percent=N`; `percent: None` draws the
    shorter indeterminate card with just stage and no percent/bar.
  - No custom modal chrome/buttons; scrim is the only dither. No cancel
    button inside the modal (Back handles cancellable downloads).
  - Update milestone percentages (Apps): `Downloading` 42 → `Checking package`
    70 → `Writing files` 92; `Connect` indeterminate; Update all scales
    `((index*100)+milestone)/total` monotonic (`model::progress_percent`).
    Single-plugin updates omit the step counter (`step: None`).
- **Manual check/refresh/retry also uses the modal.** Root/details Refresh
  tap and Retry/check actions show indeterminate `ProgressModal`:
  `operation:"Checking"`, `step:None`, `title:"Bento Apps"`, stage
  `Connecting to Wi-Fi` only when connecting, then `Checking GitHub`,
  `percent:None`. It closes on completion/failure; details stays open across
  refresh and resyncs row/description/focus; cached failure shows the
  banner above `ABOUT`. Initial automatic launch/stale check may keep
  skeleton/cached list + `Checking…` without modal. A manual Refresh must
  trigger a real check even with fresh cache and must never look like a no-op;
  Back is ignored while blocking (wire request is not cancellable). Inspect
  holds `.hold-check-connecting` / `.hold-check-github` park stages for
  deterministic goldens (`plugins/bento-apps/src/device.rs`).
- **Flush before blocking:** after painting a frame/stage change and before
  CPU/SD or network blocking work, call `dessen_ui::frame::flush_painted()`
  (`crates/dessen-ui/src/frame.rs`, clip-suppressed `Popup::show`; replace
  with `Renderer::refresh` if XPUI exposes it). Apps `run_check` flushes after
  painting modal stage and before connect/request; update jobs flush before
  blocking stages; Library flushes progress before scan steps. Without this
  the panel stays on the old frame (cached list/old modal).
- **Failure behavior:** keep cached rows on check failure and show inline
  banner; no cache shows full error card + focused Retry; update failure
  restores old files/notice; partial failures count and continue Update all;
  `fetch_to_sd` cancellation leaves old files intact and shows
  `Update cancelled.`; uncancellable checks ignore Back. Capture/restore
  stage timing caveat: on real device first manual Refresh may keep the
  `Connecting to Wi-Fi` label during the GitHub request until the next
  refresh (Bento Apps QA round 3 M1) and Retry can fail before a modal frame
  paints (M2); host hold walks cover both paths. Fix opportunistically without
  blocking, but keep feedback visible where possible.

## 10. Cache, skeleton and safe updates

### Cache and skeleton

- **A/B checksummed cache:** Bento Apps uses BNAS v1 snapshot in
  `apps-cache.a`/`apps-cache.b`, 32 KiB cap, FNV-1a-64, 10-minute freshness
  (`FRESH_SECONDS=600` in `plugins/bento-apps/src/cache.rs`). Valid fresh
  cache paints list immediately and skips network; stale cache paints cached
  list first then checks after first frame; corrupt/old/oversize ignored and
  rebuilt; failures keep cache + banner. Bento Home similarly uses A/B
  settings/labels files (`settings.a/b`, `labels.a/b`, snapshot/`core.cache`);
  link Home README for formats. Never block first frame on network/clock
  reads; state lives in screen, `body()` only reads state (device I/O in
  `update`/`tick`/lifecycle/service).
- **First frame is always the skeleton (Boot phase):** Bento Apps' `new()`
  does only cheap chrome/status/clock/battery/size/inset setup and enters
  `Phase::Boot`; the first painted app frame is the static skeleton with real
  header/Back/Refresh, real Installed/Updates/Available tabs (Installed
  active), Installed-layout row-card placeholders (no summary/Update all/
  captions) and footer placeholder, on warm, stale and cold launches. Boot
  work runs in `tick`/`update` after that frame: BNAS load, recovery before
  scan, installed scan, rows, cached/local icons, inspect sync icons and (no
  cache) auto-check. Fresh cache shows the Installed list only after Boot; stale
  cache paints the Installed list then auto-checks (updates add badges and fill
  Updates without auto-switching tabs); no cache stays in `ColdLoading` to its
  check/error/list result (lands on Installed). Ignore input/actions/checks
  while `Boot` (skeleton Back disabled until Boot completes). Inspect
  `.hold-boot` holds the skeleton for `boot-first-frame`. Reproduce startup
  timings with `plugins/bento-apps/tools/measure_startup.py`; never do
  cache/SD/recovery/scan/network work in `new()` or before the first frame.
- **Skeleton:** same geometry as loaded screen (shared status/header/tabs, tab
  top blocks/empty cards, footer placeholder bar aligned to readout) so
  replacement doesn't jump; no grey shimmer/full screen modal; Back declared;
  no text/rows/focus. Bento Apps skeleton shows the real tabs with Installed
  active and five Installed-layout row cards. Inspect `.loading-hold` holds the
  cold skeleton for goldens. See `plugins/bento-apps/src/views.rs::SkeletonView`
  and Library `views.rs::SkeletonView`; Apps TECH-SPEC §7.3.
- **Cached failure:** keep rows/actions/details in the current tab; cached
  notice/banner appears below the tabs above tab content; Updates summary
  shows `Checking…` only while checking; banner copy exact per error class and
  clears on next successful check. Details shows cached banner above ABOUT.

### Update transaction (no mkdir/rename on current firmware)

Summary; full rules in
[`plugins/bento-apps/docs/TECH-SPEC.md` §5](../../plugins/bento-apps/docs/TECH-SPEC.md):

- Download to app-folder temp/ZIP (`_update.zip`), precheck asset size,
  enforce caps after transfer (ABI cannot abort mid-transfer); verify ZIP32
  allowlist (manifest/app.bin/icon + documented README/device.json/plugin.js;
  existing `config.json` preserve-only; reject traversal/nested/encrypted/
  duplicate/oversized/archives), CRC, DSN1 header/API/`mem_size % 16 == 0`;
  delete zip on every path.
- Backups + `BKUP` record, target precheck (expected manifest/version, no
  `.installing`), write non-self `.installing` marker, write allowlisted
  files with `manifest.json` last and `config.json` skipped, write/verify
  exact `b"1"` `.done` commit marker, remove marker after commit. Cleanup
  order `_update.zip`→backups→record confirmed absent→`.done` **last**;
  never delete `.done` while a record exists.
- Valid `.done` commit is never rolled back; uncommitted/invalid/partial
  `.done` restores backups / deletes new files, `remove_present` treats absent
  delete as success; launch recovery runs **before** scan/discovery and
  reports classified quiet notices; committed cleanup retries next launch.
- Self-update targets own `dsn_fs_app_dir` folder, writes no `.installing`
  marker on itself, hard-protects own cache/backup/temp files, and is queued
  **last** in Update all; success notice tells user to reopen.
- Unsupported brand-new installs stay deferred until folder-creation API
  lands (issue #9/CrossPoint PR #4976); never fake an Install action.

## 11. Verification and QA

- **Local gates** from a plugin folder: `dsn check` (0 problems/warnings),
  `dsn build`, `dsn test`, `dsn test --peaks`, `dsn report`,
  `dsn report --update-budget`, `cargo fmt --check`, release and inspect
  `cargo clippy --release -- -D warnings` (plus `--features inspect`), unit
  tests from `tests/unit`, shared crate checks from their own folders.
  Never edit goldens or raise the 1 px tolerance; open every changed PNG/diff
  before `dsn test --update`. Keep inspect-only markers compiled out of
  release and audit release strings for marker/describe leftovers.
- **Screen walks/goldens:** every state, key, touch, error, empty and cached
  path; fixtures deterministic (`tools/gen_fixtures.py`); 480×800 goldens
  separate from device captures; assertions for focus/no-focus, readout,
  modal stages, launch/failure and copy.
- **Real eink-qemu captures before shipping:** build card from fixture or
  live repo per [`docs/emulator-testing.md`](../emulator-testing.md); capture
  settled final-build screens (`ready shot:` directly on static screens; use
  `wait-screen`/`wait-quiet` correctly; no `wait-screen` right after `ready`
  on a static screen or it waits into sleep). Store final device captures in
  `<plugin>/screenshots/device-*.png`; don't mix them with goldens.
- **Inspect device screenshots for:** missing/replacement glyphs, truncated
  or clipped hints/captions, footer readout alignment/pluralization and
  row/notice overlap, heading spacing, focus backgrounds on Back/Refresh,
  solid-black focus states/white icon tile, Open/Update/hint/self/available
  layouts, modal/progress stages and honest failure copy. Verify 2-color
  captures except approved Stats dither; compare against mockups and PRD,
  not blindly against host golden text pixels.
- **QA history:** Bento Apps
  [`docs/QA-REPORT.md`](../../plugins/bento-apps/docs/QA-REPORT.md) rounds
  record the hard-won device findings (D1–D4 glyphs/copy/footer/heading,
  plain Back, Open launch, Refresh modal, pagination/spacing, focus
  corrections); use them as regression evidence. Physical hardware-only
  checks remain: real panel ghosting/latency, physical power/keys/Back,
  FAT power-loss/write failures, real Wi-Fi timings, live self-update when a
  release exists, and final reader install.

## 12. New-plugin and pre-shipping checklists

### Start a new plugin

- [ ] Read `AGENTS.md`, this doc, the plugin PRD/TECH-SPEC and one sibling
  implementation; confirm `app.json` (`requires` only when needed, `home`
  only for launchers) and `dsn new` baseline.
- [ ] Use `dessen_ui::status`/`header` (and `tabs` when tabs), `glyph`,
  `progress`, `frame`, `text`; define geometry constants derived from
  `header_layout*`/measured font line heights (golden `content_top=102`, mock
  CSS may be +2).
- [ ] Define every screen state first: cold skeleton, cached first frame,
  loading/checking, success, empty, error, cached failure, pushed
  details/overlay, update/blocking modal. Pick exact copy (ASCII-safe) and
  inspect descriptions/labels.
- [ ] Define rows/cards + list spacing + pagination/readout if list can exceed
  a page; reserve footer band and align skeleton; implement shared
  render+hit-test geometry.
- [ ] Define details/action state matrix (including unavailable/self/error),
  focus stops/initial focus/clamps, Back/tap/swipe/key/touch routes, blocking
  key handling and no-op guards.
- [ ] Define cache (A/B checksummed, freshness, failure banner), skeleton
  geometry, icon cache/fallback and update/transaction rules if writing files
  (or link shared patterns).
- [ ] Add deterministic fixtures, scenario walks covering every state/input
  path, open changed goldens, unit tests for pure logic, then run all gates
  and real eink-qemu captures; update README/CHANGELOG/root docs/CI.

### Check before shipping

- [ ] Header Back/Refresh are plain black on paper, 56×56 tappable, touch-only,
  never keyboard focus stops; Refresh opens shared Checking modal and truly
  checks even on fresh cache.
- [ ] Content focus stops exist only for visible controls; initial focus and
  Up/Down clamps correct; no invisible focus; details has no focus stop on
  not-installed/self up-to-date.
- [ ] Spacing roomy (tabbed root `TAB_CONTENT_GAP=12`/`TOP_BLOCK_ROW_GAP=16`/
  `ROW_GAP=6`; Library headings 22/22/14), labels aligned, no cramped/
  overlapping text; no grey/dither except approved exceptions/modal scrim.
- [ ] Lists paginate complete cards only per tab/root; Library headings
  repeat, Apps root has no section captions; page keys/swipes clamp; focus
  crossing visible; footer is per-tab `shown/total` always plural, hidden on
  empty tabs/errors/details, skeleton placeholder/tabs aligned.
- [ ] Details: plain Back + plain Refresh; tick centered with ≥8 px gap; no
  redundant up-to-date box; Open only installed non-self via `dsn_open_app`
  on `<dir>/app.bin`; Open/Update stacking/full-width Open correct; static
  hint for not-installed; no fake Install.
- [ ] **No-ellipsis/truncation rule:** only dynamic/user data (book/series/
  author titles, third-party manifest titles/descriptions) may ellipsize when
  genuinely too long; static product/UI copy (tabs, buttons, pills, captions,
  readout, hints, cards, notices, version/status lines, modal labels/stages,
  accessibility strings) is complete at 480×800 device metrics; our own Bento
  plugin names never ellipsize. Fix layout/wrap/copy instead of truncating.
- [ ] Copy/glyphs device-safe: logical strings keep `->`/`>`; visible version
  transitions draw the vector arrow glyph (never ASCII `->` or Unicode arrow
  text); short hints, full static copy wrapped/sized to fit; inspect release
  strings for U+2192/U+2794/inspect markers; real device captures checked for
  missing glyphs/truncation/alignment/arrow rendering/readout/focus backgrounds.
- [ ] Icons 56×56 1-bit BMP cache; focused row white tile behind black icon;
  no inverted/white `draw_image`; 12 px checkmark; details 56 icon in 72 frame.
- [ ] Blocking work shows shared modal/feedback, flushes before blocking,
  cancels only where ABI allows (swallow Back once), keeps cached list with
  honest banner on check failure, never silently no-ops.
- [ ] Cache/skeleton/update safety per §10; `.done`/`.installing`/backups/
  cleanup/self rules intact; release free of inspect-only markers; budgets
  synced; gates and device captures recorded; docs/CHANGELOG updated.

## 13. Canonical code anchors and deeper docs

### Code anchors (reuse/adapt, do not duplicate blindly)

| Concern | Anchor |
|---|---|
| Shared chrome/status/header/tabs/glyphs/progress/frame/text | `crates/dessen-ui/src/{status,header,tabs,glyph,progress,frame,text,geometry}.rs`; [`crates/dessen-ui/README.md`](../../crates/dessen-ui/README.md) |
| Shared opinionated components (implemented, plugins not migrated yet) | `crates/dessen-ui/src/{button,detail,list,pager}.rs`, `header.rs` (`HeaderChrome`, `HeaderAction`); [`crates/dessen-ui/README.md`](../../crates/dessen-ui/README.md) §14 below |
| Plain refresh header exemplar (pre-migration) | `plugins/bento-firmware/src/views.rs::HeaderChrome`; shared `crates/dessen-ui/src/header.rs::HeaderChrome` |
| Apps header/trailing refresh, root pagination geometry/footer, rows, details, skeleton, vector version arrow | `plugins/bento-apps/src/views.rs` (`root_page_geometry`, `root_page_for_row`, `root_page_prev`, `root_footer_rect`, `draw_trailing_refresh`, `draw_version_line`, `draw_version_arrow`, `render_row`, `render_detail`, `detail_action_rects`, `SkeletonView`) |
| Apps state/focus/pages/details/check/open | `plugins/bento-apps/src/screens.rs` (`page_step`, `ensure_row_page`, `page_for_row_start`, `move_focus`/`move_detail_focus`, `detail_focus_stops`, `detail_initial_focus`, `open_detail_target`, `begin_check`, `run_check`, `finish_check_error`) |
| Apps copy/readout/progress percent | `plugins/bento-apps/src/model.rs` (`ARROW`, `version_transition_parts`, `notice_label`, `PLUGIN_HUB_HINT`, `plugin_position_text`, `progress_percent`, `detail_can_open`, `detail_can_update`) |
| Apps cache/icon/device/update safety | `plugins/bento-apps/src/cache.rs`, `icon.rs`, `device.rs` (`open_app_dir`, `prepare_icon`, inspect markers), `job.rs`, `package.rs`, `backup.rs` |
| Webnovels paginated cards/readout | `plugins/bento-webnovels/src/views.rs` (`MARGIN`, `CARD_*`, `library_capacity`, `position_text`, `draw_position`, `LibraryView`), `src/screens.rs` (`page`, `focus_max`, `move_focus`, `back`, `handle_key`, `on_swipe`) |
| Webnovels detail/actions | `plugins/bento-webnovels/src/views.rs` (`BookDetail` rendering, action buttons), `src/screens.rs` (`open_book`, `refresh_detail`, `back`) |
| Library pagination/headings/readout/tabs | `plugins/bento-library/src/screen.rs` (`rebuild_rows`, `reveal_selection`, `move_selection`, `page_step`, `update_position`, `on_key_update`, `on_swipe`), `views.rs` (`Metrics`, `PageView`, `draw_heading`, `draw_row`, `SkeletonView`) |
| Home tiles/lists/A-B/launch | `plugins/bento-home/src/layout.rs` (`MARGIN`, `MIN_TOUCH`, shortcut/shelf/home constants), `views.rs` (focused tile white icon tile, rows/settings/preview), `device.rs::open_app_dir`, `screen.rs::launch_plugin_at`, `settings.rs` |
| Stats shared chrome/tabs/layout + approved dither | `plugins/bento-stats/src/layout.rs`, `views.rs` (`draw_heat_cell`), `dither.rs`, `heat.rs`; [`plugins/bento-stats/README.md`](../../plugins/bento-stats/README.md) |
| Shared data formats | `crates/dessen-data/`; [`crates/dessen-data/README.md`](../../crates/dessen-data/README.md) |

### Deeper docs

- [`AGENTS.md`](../../AGENTS.md) — repo build/test rules, platform facts,
  plugin inventory, emulator quickstart.
- [`plugins/bento-apps/README.md`](../../plugins/bento-apps/README.md) and
  [`docs/TECH-SPEC.md`](../../plugins/bento-apps/docs/TECH-SPEC.md) —
  pagination/details/progress/cache/update transaction/fixtures/QA.
- [`plugins/bento-apps/docs/QA-REPORT.md`](../../plugins/bento-apps/docs/QA-REPORT.md)
  — real emulator QA rounds and reader-feedback findings.
- [`docs/design/prd/bento-apps.md`](prd/bento-apps.md) and
  [`docs/design/prd/mockups/bento-apps/README.md`](prd/mockups/bento-apps/README.md)
  — product copy/states/mockups (tabbed Installed/Updates/Available, concise
  version copy, Updates-empty Refresh, per-tab readout, details Open/Refresh).
- [`plugins/bento-webnovels/README.md`](../../plugins/bento-webnovels/README.md),
  [`plugins/bento-library/README.md`](../../plugins/bento-library/README.md),
  [`plugins/bento-home/README.md`](../../plugins/bento-home/README.md),
  [`plugins/bento-firmware/README.md`](../../plugins/bento-firmware/README.md),
  [`plugins/bento-stats/README.md`](../../plugins/bento-stats/README.md) —
  per-plugin behaviour, limits, layouts and screenshots.
- [`docs/emulator-testing.md`](../emulator-testing.md) — durable eink-qemu
  setup, snapshot cards, scripted steps and gotchas.

## 14. Opinionated components for `crates/dessen-ui`

**Status:** implemented as additive component code in `crates/dessen-ui`
(`#![no_std]`, no device calls/plugin data, existing primitives/APIs
unchanged). **No plugin screen has been migrated yet** — migrations happen
after current UI-refresh delivery in a separate QA'd round (§14.8). The
components are deliberately narrow geometry/draw helpers plus `HeaderChrome`
as a `Node`/`View`; no theme/layout framework. See
[`crates/dessen-ui/README.md`](../../crates/dessen-ui/README.md) for module
summaries.

### 14.1 `header::{HeaderChrome, HeaderAction}`

**Implemented:** `crates/dessen-ui/src/header.rs`.

```rust
pub const MAX_HEADER_ACTIONS: usize = 4;
pub const HEADER_ACTION_GLYPH: i32 = 32;

#[derive(Clone, Copy)]
pub struct HeaderAction<'a, M> {
    pub label: &'a str,
    pub message: M,
    pub draw: fn(RectI), // drawn inside the centered 32px glyph rect, black on paper
}
impl<'a, M> HeaderAction<'a, M> {
    pub fn refresh(message: M) -> Self; // label "Refresh", draw_refresh_icon
    pub fn plain(label: &'a str, message: M, draw: fn(RectI)) -> Self;
}

pub struct HeaderChrome<'a, M> { /* status, inset_top, title, actions, geometry, measured */ }
impl<'a, M> HeaderChrome<'a, M> {
    pub fn new(status: Status, inset_top: i32, title: &'a str) -> Self;
    pub fn refresh(self, message: M) -> Self;
    pub fn action(self, action: HeaderAction<'a, M>) -> Self;
    pub fn action_count(&self) -> usize;
}
pub fn header_action_rect(geometry: &HeaderGeometry, index: usize, count: usize) -> RectI;
// Node<M> + View<M> for M: Clone
```

**Enforces:** status strip + `draw_header` Back/title/rule; Back declares
`Trigger::Back` and keeps `button "<title>" role=back` + `bar` descriptions;
optional 1..4 plain trailing actions reserve `count * MIN_TOUCH` (56 px each on
normal screens left-to-right inside `trailing`), center a 32 px black glyph,
declare `Trigger::Message` on the full 56 px hit target, and inspect as
`button "<label>" style=icon focused=no`. `HeaderAction::refresh` uses shared
black-only `draw_refresh_icon` (`Refresh`, `Trigger::Message`); no header focus
background/tile/focus stop and no white-ink glyph. `Node::measure` returns
`content_top` height (102 golden for 480×800/inset 0); `HeaderAction::plain`
supports another plain icon (e.g. Search/Clear) without introducing focusable
header buttons. Actions beyond `MAX_HEADER_ACTIONS` are ignored (allocation-free).

**Migration:** Bento Firmware (move local `HeaderChrome` to shared) and Bento
Apps root/details first; later Stats root (no actions) and
Webnovels/Library/Home headers. Library's focusable gear remains separate/local;
its plain Refresh/Search/Clear can use action slots later.

### 14.2 `button::{ActionButton, ActionKind}`

**Implemented:** `crates/dessen-ui/src/button.rs`.

```rust
pub const ACTION_H: i32 = 56;
pub const ACTION_RADIUS: i32 = 20;
pub const ACTION_FOCUS_INSET: i32 = 4;
pub const ACTION_FOCUS_RADIUS: i32 = 16;
pub const ACTION_SIDE_PAD: i32 = 8;

pub enum ActionKind { Primary, Outline }
pub struct ActionButton<'a> {
    pub label: &'a str,
    pub accessible_label: &'a str,
    pub kind: ActionKind,
    pub focused: bool,
    pub disabled: bool,
}
impl<'a> ActionButton<'a> {
    pub fn new(label: &'a str, accessible_label: &'a str, kind: ActionKind) -> Self;
    pub fn with_focused(self, focused: bool) -> Self;
    pub fn with_disabled(self, disabled: bool) -> Self;
    pub fn effective_focused(&self) -> bool; // focused && !disabled
    pub fn style_name(&self) -> &'static str; // "prominent" | "bordered"
    pub fn describe_label(&self) -> &str;     // accessible_label or label
    pub fn draw(&self, area: RectI);
}
pub fn action_rect(x: i32, y: i32, w: i32) -> RectI; // height 56
```

**Enforces:** 56 px height/radius 20 (`action_rect`); `Primary` = solid black
+ white bold centered label, focused white inset ring (`inset 4`, radius 16,
2 px); `Outline` = paper + 2 px black outline at rest, focused solid black +
white ring/text; `disabled` = paper + 2 px outline + black text, never focused
(callers must not wire triggers); bold centered label with 8 px side padding.
The label draw calls `draw_text` with `width - 8`, so static button labels
must fit that room in full (no ellipsis); only dynamic/third-party labels may
truncate when genuinely too long.
Inspect `button` uses `describe_label()` as label and always reports
`label` (visible), `style` (`prominent` for Primary or focused Outline;
`bordered` for resting Outline/disabled), `focused=yes|no`, `disabled=yes|no`.
This is an interactive-only component; non-interactive status/info cards are
outlined paper cards, not solid-black `Primary` shapes.

**Migration:** Bento Apps Retry/Update all and details Open/Update first;
later Webnovels/Library actions where standard; Firmware keeps XPUI stock
`Button`s.

### 14.3 `list::{ListRhythm, SectionCaption, BENTO_RHYTHM}`

**Implemented:** `crates/dessen-ui/src/list.rs`.

```rust
pub const SECTION_RULE_GAP: i32 = 10;
pub const SECTION_RULE_MIN: i32 = 12;
pub const SECTION_VPAD: i32 = 5;
pub struct ListRhythm {
    pub block_caption_gap: i32, // 22
    pub caption_h: i32,         // 16
    pub caption_row_gap: i32,   // 14
    pub row_gap: i32,           // 6
    pub row_section_gap: i32,   // 22 (28 effective after trailing row_gap)
}
pub const BENTO_RHYTHM: ListRhythm = ListRhythm { /* 22 / 16 / 14 / 6 / 22 */ };
// Default -> BENTO_RHYTHM; methods: first_caption_y, first_row_y,
// section_gap_after_row(), next_section_caption_y

pub fn section_caption_label_width(area_w: i32) -> i32;
pub fn section_caption_height(lines: u8, small_line_height: i32) -> i32;
pub struct SectionCaption<'a> { pub label: &'a str } // caller supplies UPPERCASE
impl SectionCaption<'_> { pub fn draw(&self, area: RectI, wrap: TwoLines); }
```

**Enforces:** `BENTO_RHYTHM` 22 first-caption / 22 section gap (28 effective
from row bottom) / 14 caption→row / 6 row gap / 16 caption band. Quiet
hairline caption: small-bold uppercase label (up to two wrapped lines, ellipsis
beyond for dynamic labels only; static section labels must fit or be
shortened), 1 px solid black rule from last-line width + 10 to right edge (min
12 px room), rule vertically aligned to last line center, no box/fill/dither,
`heading` inspect description. Multi-line vertical centering works with full
band heights (`section_caption_height`) and compact 16 px caption bands. Caller
supplies uppercase (no allocation in draw path) and wraps with
`section_caption_label_width(area.w)`.

**Migration:** Bento Apps root captions/ABOUT + constants first; later Library
quiet headings/skeleton with `row_gap=4`/variable heights; Webnovels has no
section captions; Home/Stats keep their own layouts.

### 14.4 `list::{ListRow, RowDescribe}` + focus primitives

**Implemented:** `crates/dessen-ui/src/list.rs`.

```rust
pub const ROW_H: i32 = 96;
pub const ROW_RADIUS: i32 = 20;
pub const ROW_BORDER: i32 = 2;
pub const ROW_GAP: i32 = 6;
pub const ROW_ICON_PX: i32 = 56;
pub const ROW_ICON_TILE_RADIUS: i32 = 8;
pub const CHECK_TEXT_GAP: i32 = 17;
pub struct RowDescribe<'a> { pub state: &'a str, pub installed: &'a str,
    pub latest: &'a str, pub opens: Option<&'a str> }
pub struct ListRow<'a> {
    pub title: &'a str, pub subtitle: &'a str,
    pub check: bool,          // up-to-date 12px checkmark before subtitle
    pub chevron: bool,
    pub icon_state: &'a str,  // "image" | "glyph"
    pub describe: RowDescribe<'a>,
}
impl<'a> ListRow<'a> { pub fn new(title: &'a str, subtitle: &'a str) -> Self; }
pub fn row_icon_box(area: RectI) -> RectI;
pub fn row_text_box(area: RectI, chevron: bool) -> RectI;
pub fn row_chevron_rect(area: RectI) -> RectI;
pub fn fill_row_card(area: RectI, focused: bool, radius: i32) -> Ink;
pub fn fill_icon_focus_tile(icon_box: RectI, focused: bool, radius: i32);
pub fn draw_list_row(area: RectI, row: &ListRow<'_>, focused: bool,
                     draw_icon: impl FnOnce(RectI));
```

**Enforces:** 96 px row (icon box x+14/y+20 56×56; text x+82; title y+12;
subtitle y+50; chevron right-34/y+35 16×26); resting 2 px outlined radius-20
paper card; focused solid black card with white title/subtitle/check/chevron
and white 56×56 radius-8 tile behind the black icon; caller's `draw_icon`
callback draws black bitmap/fallback after the tile (no inversion/white image);
`check` draws centered 12 px shared checkmark + 17 px subtitle offset;
`draw_icon` should not emit its own `icon` report. Emits `selected` when
focused, `icon "<title>" state=image|glyph`, and `row` with title, subtitle,
installed/latest/state/opens, selected=yes|no. The solid-black focused card is
for interactive/focusable rows only; non-interactive status/info cards use
`outline_rounded` paper cards (`fill_row_card(area, false, radius)` style).
Row title/subtitle draw through `draw_text` (one-line truncation): static row
copy and our own Bento plugin names must fit in full; only dynamic/third-party
plugin titles may ellipsize when genuinely too long.

**Migration:** Bento Apps standard row first; later Library/Webnovels share
`fill_row_card`/`fill_icon_focus_tile`/checkmark primitives for variable rows;
Home shares the tile rule with its own 32 px geometry.

### 14.5 `pager::*` — `Pager`, page movement, footer/readout

**Implemented:** `crates/dessen-ui/src/pager.rs`.

```rust
pub const FOOTER_GAP: i32 = 4;
pub const BOTTOM_MARGIN: i32 = 8;
pub const FOOTER_RIGHT_INSET: i32 = 4;
pub const FOOTER_PLACEHOLDER_W: i32 = 80;
pub const FOOTER_PLACEHOLDER_H: i32 = 8;

pub struct PageWindow { pub start: usize, pub len: usize }
pub struct Pager { pub total: usize, pub page_start: usize, pub page_len: usize }
impl Pager {
    pub fn new(total: usize, page_start: usize, page_len: usize) -> Self;
    pub fn shown(&self) -> usize;
    pub fn position_text(&self, plural_noun: &str) -> String;
    pub fn is_first(&self) -> bool;
    pub fn is_last(&self) -> bool;
}
pub fn position_text(page_start: usize, rows_on_page: usize, total: usize,
                     plural_noun: &str) -> String;
pub fn fixed_page_capacity(viewport_height: i32, row_height: i32, gap: i32) -> usize;
pub fn page_for_row<F: Fn(usize) -> PageWindow>(window: F, target: usize, total: usize) -> usize;
pub fn page_forward<F: Fn(usize) -> PageWindow>(window: F, current: usize, total: usize) -> usize;
pub fn page_back<F: Fn(usize) -> PageWindow>(window: F, current: usize, total: usize) -> usize;
pub fn footer_band_height(small_line_height: i32) -> i32;
pub fn viewport_bottom(screen_h: i32, small_line_height: i32, footer_shown: bool) -> i32;
pub fn footer_rect(screen_w: i32, screen_h: i32, origin: Point,
                   text_width: i32, small_line_height: i32) -> RectI;
pub fn footer_placeholder_rect(screen_w: i32, screen_h: i32, origin: Point,
                               small_line_height: i32) -> RectI;
pub fn draw_footer_position(footer: RectI, text: &str);
pub fn draw_footer_placeholder(area: RectI);
```

**Enforces:** `position_text` builds `shown/total <plural_noun>` with
`shown = min(page_start + rows_on_page, total)`, always caller's plural noun
(`4/5 plugins`, `5/8 plugins`, `1/1 plugins`, `4/4 books`), empty when total 0;
`Pager::new` clamps start/len. `fixed_page_capacity` returns only complete
fixed-height rows (with gap), min 1; `page_for_row` finds canonical page start
for focus crossing; `page_forward`/`page_back` walk canonical complete-row
windows and clamp at ends without infinite loops on degenerate windows. Footer
band = `small_lh + FOOTER_GAP`; `viewport_bottom` subtracts bottom margin 8 and
(if shown) the band (770 golden); `footer_rect` right-aligns 4 px inside content
right (`x=right-width-4`, `y=screen_h-8-small_lh`, right edge 456, y 774..792 at
480×800/18); `footer_placeholder_rect` is the aligned 80×8 bar; draw helpers
render small regular text or the rounded placeholder bar. Caller owns hiding
rules, key/swipe routing and focus assignment.

**Migration:** Bento Apps readout/footer/page helpers first; later Webnovels
readout/footer/capacity/page helper; Library last after explicit product
decision (its selection-based readout/Page keys differ, §15).

### 14.6 `detail::*` — `DetailStatus`/`DetailActions`

**Implemented:** `crates/dessen-ui/src/detail.rs`.

```rust
pub const DETAIL_STATUS_GAP: i32 = 8;
pub const DETAIL_TICK_TEXT_GAP: i32 = 17;
pub const DETAIL_ACTION_H: i32 = 56;       // button::ACTION_H
pub const DETAIL_ACTION_RADIUS: i32 = 20;  // button::ACTION_RADIUS
pub const DETAIL_ACTION_GAP: i32 = 12;
pub const DETAIL_BOTTOM_MARGIN: i32 = 20;
pub const DETAIL_HINT_H: i32 = 72;
pub const DETAIL_HINT_RADIUS: i32 = 20;
pub fn detail_status_y(versions_y: i32, small_line_height: i32) -> i32;
pub fn detail_status_tick_rect(text_x: i32, status_y: i32, status_line_height: i32) -> RectI;
pub fn draw_detail_status(text_x: i32, status_y: i32, text: &str,
                          up_to_date: bool, max_w: i32);
pub struct DetailActionLayout { pub open: Option<RectI>, pub update: Option<RectI>,
    pub hint: Option<RectI>, pub open_primary: bool }
pub fn detail_action_layout(screen_w: i32, screen_h: i32, origin: Point,
                            can_open: bool, can_update: bool, is_available: bool)
    -> DetailActionLayout;
pub fn draw_detail_hint(card: RectI, title: &str, body: &str);
```

**Enforces:** status line starts `small_lh + 8` below version; 12 px tick is
centered in status line box `(status_lh-12)/2`; up-to-date draws tick + 17 px
text offset; action layout at bottom margin 20: update-available non-self =
Open outlined (`bottom_y-12-56`) + Update primary (`bottom_y`), up-to-date
non-self = single full-width primary Open (`open_primary=true`), self update =
Update only, self current/nothing = no actions, not-installed always = static
72 px hint card only (`open/update` forced None). `draw_detail_hint` draws paper
2 px rounded outline + black title/body. Caller draws actions with
`ActionButton` and performs launch via plugin `open_app_dir`; no device calls
in `dessen-ui`.

**Migration:** Bento Apps details first; later plugin-manager-style details;
Webnovels reuses `ActionButton` without sharing its cover/description geometry.

### 14.7 Reuse as-is

- `ProgressModal`/`ProgressModalData` already cover updates/installs and
  manual indeterminate checks (`percent: None`); no duplicate Checking modal or
  wrapper state machine. Screen owns when to show/close, Back handling and
  `flush_painted()`. Its eyebrow/stage/operation are drawn with
  `draw_truncated` and its title with two-line `wrap_two_lines` + ellipsis:
  static caller copy must fit in full (operation/step, stage labels, percent
  row), while a dynamic third-party plugin title may wrap/ellipsize when
  genuinely too long; our own plugin titles must fit.
- `draw_refresh_icon` stays black-only; no refresh ink parameter (white/focus
  Refresh is banned). `HeaderAction` (inside `HeaderChrome`) covers plain
  trailing actions only; Library's focusable gear stays separate.
- `open_app_dir` stays in plugin `device.rs` (probe readable `<dir>/app.bin`,
  `dsn_open_app`, return code); `dessen-ui` has no device calls.
- Existing shared `tabs`, `status`, `frame`, `text`, `geometry`, `glyph`
  primitives stay authoritative; new components compose them.

### 14.8 Migration map

All migrations happen **after current UI-refresh delivery in a separate QA'd
round**; re-run walks/goldens and inspect device captures for each plugin
moved. No plugin screens are changed by the component implementation itself.

| Component | Adopt first | Later (separate QA'd migrations) | Constraints |
|---|---|---|---|
| `HeaderChrome` / `HeaderAction` | Bento Firmware (replace local `HeaderChrome`), Bento Apps root/details | Stats root (no actions), Webnovels/Library/Home headers | Plain Back/plain trailing actions touch-only; Library gear stays separate/local |
| `ActionButton` | Bento Apps root Retry/Update all/Updates-empty Refresh + details Open/Update | Webnovels buttons, Library sheet/dialog actions, Home standard CTAs where 56/radius-20 fits | 56 px standard; Webnovels 48→56 is a visual change needing refreshed goldens/captures; Firmware keeps XPUI stock `Button` |
| `ListRhythm` / `SectionCaption` | Library quiet headings/ABOUT; **Bento Apps root captions superseded by 0.1.1 tabs** | Library quiet headings/skeleton | Defaults 22/22/14/6; Library overrides row gap 4/variable heights; caller-supplied uppercase label; do not re-add root captions to Apps |
| `ListRow` / focus primitives | Bento Apps standard row | Library/Webnovels variable rows share card/tile/check primitives; Home shares tile rule | Do not force 96 px rows; no inverted `draw_image`; only interactive rows use solid-black focus card |
| `Pager` / footer/readout | Bento Apps readout/footer/page helpers | Bento Webnovels readout/footer/capacity/page helpers | Library last only after product decision on selection-based readout/Page keys |
| `DetailStatus` / `DetailActions` | Bento Apps details | Plugin-manager-style details in future plugins; Webnovels reuses `ActionButton` only | No redundant status box; no Install in update-only MVP; launch stays plugin device code |
| `ProgressModal` | Already used by Apps/Firmware/Library/Webnovels | — | Keep generic presentation-only modal; no new wrapper runtime |
| Refresh ink parameter | — (not added) | — | YAGNI: no white Refresh/header focus tiles |

## 15. Known pre-existing differences

Do not copy these blindly into a new plugin; they are recorded so docs and
code stay honest until/unless each plugin is migrated to the canonical rule.

- **Bento Library readout/paging:** `update_position` shows
  `selected_index/total books|groups` (selection-based), not page
  `shown/total`; `Key::PageBack`/`PageForward` map to selection up/down in
  `on_key_update` while swipe up/down call `page_step` (and picker/sheet keys
  use Page keys for cursor movement). Library also uses `ROW_GAP=4` (allowed
  for its shared-chrome list variant). Canonical page `shown/total` and page
  keys are Bento Apps/Webnovels.
- **Bento Webnovels control height:** top buttons use `BUTTON_H=48` and cards
  are 132 px with 72×96 covers; readout is canonical `shown/total books` but
  is omitted when a two-line notice occupies the footer band. New work uses
  ≥56 px controls and the reserved footer band; don't regress Webnovels
  cards/details while keeping its existing layout.
- **Bento Home/Stats layouts:** Home dashboard modules/shelves/boxed shortcuts
  have their own measured geometry (see Home README/layout); Stats cards use
  radius 16/border 2/gap 8 and Reading days uses the approved ink-only 2×2
  block-dither heat cells/legend (the sole dither exception besides modal
  scrim). Neither overrides the shared chrome/Back/Refresh/focus/copy rules.
- **Other header controls:** Library's focusable gear button intentionally
  paints a solid-black rounded focus card; the hard plain/touch-only rule
  here is for **Back and Refresh** icons. Keep existing gear/picker/sheet
  behavior unless the PRD changes it.
- **QA-report terminology:** older QA rounds in `QA-REPORT.md` refer to
  superseded focused Back/Refresh states (rounds 1–3) before the latest plain
  Refresh correction; treat the current code/this doc as authoritative for
  new work. Device screenshots/demo in plugin READMEs may also predate the
  latest correction until refreshed by the lead.
- **Bento Apps “All up to date” terminology:** older QA rounds/mockups used
  `All up to date` on a mixed-section root; 0.1.1 supersedes it with the
  tabbed root's outlined paper `You are up to date` card + primary Refresh
  inside Updates. Do not copy the old mixed-section root or solid-black
  status card into new work.
