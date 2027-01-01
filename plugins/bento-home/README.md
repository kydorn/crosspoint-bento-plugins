# Bento Home

A standalone [dessen](https://github.com/Free-Ink/dessen) home-replacement
plugin for the Xteink X4 Pro (480×800 e-ink, PSRAM), written in Rust on
[XPUI](https://github.com/XPUI-Framework/xpui-framework). It replaces
CrossPoint's Home with one calm Bento dashboard: the current book with its
real cover (or an honest placeholder), a unified 3-zone reading-pulse strip,
Home-owned
library shelves fed read-only from the Library plugin's CAT3 cache and
firmware recents, and one agnostic balanced shortcut grid (up to 8 visible
tiles, no paging). Reading Stats is now its own installable plugin
([`bento-stats/`](../bento-stats/README.md)); Bento keeps the reading-pulse
strip and current-book hero and installs the standalone Stats shortcut when
that plugin is present. No firmware changes are required.

**0.3.0 Hero module (current):** Home now has one mandatory, fixed-first
**Hero** module that owns the optional Greeting (default **off**), optional
Date (default **on**), the 56×56 white-outlined sliders **Customize** corner
button, the always-shown **157×236** 2:3 cover in a 2 px frame (236 px cover
buffer cap 5,432 B), book details, centered percent and progress bar (Series
& #N, Author and Progress default on; title wraps to at most 2 lines, series
wraps to at most 2 lines, author is a separate single ellipsis line). The
former separate header row is gone; Greeting/Date/separator render inside the
Hero per settings (separator is a solid white 2 px rule ending 8 px before the
corner button; the title's first line always starts at least 8 px below the
corner button when visible). With no current book the Hero is a compact solid
black card with the existing empty copy below the header/button and modules
flow up. **Modules:** Hero (always shown, fixed first), Reading pulse
(optional), Library (optional; requires Bento Library), Shortcuts (always
shown); Reading pulse,
Library and Shortcuts reorder with 56×56 up/down arrows after Hero (boundary
arrows omitted) and the Modules count is “N of 2 optional shown”. **Hero
settings:** the gear button on the Hero row (same CrossPoint/lucide settings
gear as the Settings entry) opens a Hero screen with exactly Greeting, Date,
Series, Author and Progress toggles; Customize is Modules-only with no
tabs, and the Shortcuts row's matching gear opens the tabbed Shortcuts
settings level (same Back + Done chrome, title “Shortcuts”, eyebrow “Module
settings”, segmented **Shortcuts | Settings** tabs): the Shortcuts tab keeps
the entry toggle/rename/reorder list, and the Settings tab holds the **Boxed**
toggle (default off) that draws the Home/Preview shortcut grid as one paper
boxed panel with internal 2 px dividers. **Customize entry
point:** a
toggleable **Customize** shortcut (default toggled out/off) sits in Customize
→ Shortcuts; the Hero corner button is visible iff that shortcut is hidden,
and showing the tile hides the corner button (exactly one entry point, normal
8-slot grid/overflow/reorder rules; no locked forced tile). **Persistence:**
BENT **v3** adds module order, Hero settings bits and the Shortcuts Boxed bit
(byte 13 bit 6, default off; legacy v1/v2/v3 records decode it off); older
records decode and migrate without loss (legacy Hero-hidden bit is ignored)
and old shortcut records keep their order/labels/pins while Customize appends
hidden. Measured
0.4.1 build: 227 walks / 147 480×800 goldens (147 PNG + 147 `.elements`),
72 app unit tests; heap **37,432 B** of `heap!(41216)` (+10.2%), stack
**5,620 B** of `stack!(6400)` (+13.9%); asks/code **221,632 / 168,536 B**
(Cargo budget updated), release `app.bin` **173,668 B**, card 174,068 B,
`APP_MEM=266240`, `APP_STACK=6400`, manifest 0.4.1; standard device Home
fits **761/788 px** at base spacing (golden 754) and compact levels plus
degraded note and 3→2 shelf fallback remain.

**0.4.1 second-level chrome consistency (current):** Customize, Hero
settings, Shortcuts settings and Home Preview now all draw the shared
`dessen_ui::header` chrome: status strip, 30 px plain black back arrow in a
56 px `Trigger::Back` target, bold title, 1 px edge-to-edge rule at
`header.bottom()`, and content starting at `content_top = rule + 12` (golden
102 / device 93). Customize/Hero/Shortcuts keep their screen subtitle
(“Modules & shortcuts” / “Module settings” / “Couldn't save layout”) as the
first small content subline left-aligned at the 20 px margin, then content 8
px below it (`SUBLINE_GAP=8`), so the shared 56 px header geometry is never
stretched. Back is plain and touch-only on every second-level screen (never a
keyboard focus stop or black focus square); shared `draw_header` supplies
`bar <title> pushed=yes detail="" title=shown` and `button <title> role=back`
descriptions (Preview now reports `button "Home preview" role=back`). Second-level
styling separates **importance/state from focus**: inversion means importance
or state, never keyboard focus. Done is the primary action (solid black
fill + white body-bold label/radius 20 at all times; 44 px visual pill
centered in its 96×56 px trailing touch target with 6 px clearance above the
1 px rule; focus only adds a white inset ring, inspect style always
`prominent` with focus=yes/no). Preview is the secondary action (outlined
paper/ink at all times; focus only adds a black inset ring, inspect style
always `bordered`). Focus on outlined rows/buttons/icon buttons is a distinct
ink-only ring: normal 2 px outer outline plus a 2 px black inner ring inset 4
px (2 px paper gap), radius reduced by 4 to stay concentric; fill/text/icons
and checkbox/toggle/active-tab states do not invert. Lists share the default 6 px row gap (Hero
settings rows 8→6, Shortcuts entry list 4→6, Preview button gap 8→6),
Shortcuts fixed-row “Always shown” uses regular small text, and the
Shortcuts | Settings **Settings** tab starts its Boxed row 8 px under the tabs
instead of reserving an empty count line. Focus is input-aware. **Touch entry** to Customize (Hero corner button or
Customize shortcut tile), Hero settings (gear tap) and Shortcuts settings
(gear tap) sets `focus = None`: no row, gear, or control is ringed; Shortcuts
shows only the active solid-black tab pill (no focus ring)
and checked/on states. Touch Back/Done from Hero/Shortcuts settings returns
to Customize with `focus = None` (no stray gear highlight), and touch tab
taps/preview-back clear focus too; touch toggle taps keep their post-tap
focus feedback. **Keyboard entry** (`activate_focus`/key navigation) focuses
the first content focus stop: Customize → Hero settings gear, Hero settings
→ Greeting, Shortcuts settings → the active tab's first content control
(Shortcuts tab: first entry toggle when enabled, else first entry
Rename/pencil — e.g. Library on the default fixture; Settings tab: Boxed).
Preview keeps no focus stops (Back key/touch only). Tabs remain in the
keyboard stop list so Up/Down/Left/Right/Confirm can explicitly navigate and
focus them (focus ring only while keyboard focus is actually on a tab). Goldens refreshed (43 PNG + `.elements` changed, `hero-settings-back`
golden dropped because it now renders identically to `customize-modules`) and
6 second-level eink-qemu screenshots refreshed; Preview's device capture is
unchanged because its shared-header geometry was already identical.
`dsn check` 0 problems / 0 warnings; `dsn test` 227 walks 0 failed; 72 unit
tests pass.

**0.4.0 plugin-availability update (current):**
- **Reading pulse without Bento Stats:** the pulse strip stays data-driven from
  `/.crosspoint/reading_sessions.jsonl` (same STREAK/TODAY/WEEK values/states)
  but is non-interactive when Bento Stats is absent or its pre-launch DSN1
  probe fails: no right-edge chevron or chevron padding, no tap target or
  keyboard focus stop, non-button `text` inspect element with no
  `opens="Reading Stats"` / `Open Reading Stats.` description sentence, and
  tapping does nothing (no `Couldn't open Reading Stats` notice). With a
  launchable Bento Stats plugin it keeps the existing chevron, one focus/tap
  `button "Reading pulse"` (`opens="Reading Stats"`), and launch/probe-failure
  notice flow. The Reading Stats shortcut is still omitted when the plugin is
  unavailable.
- **Library module requires Bento Library:** when Bento Library is absent or
  invalid (no discovered DSN1-valid plugin), Home effectively hides the
  Library module (no tabs/box/rows/focus) without clearing the persisted BENT
  module bit, so reinstalling restores the user's on/off choice. Customize →
  Modules keeps the Library row in its order slot with an unchecked dashed
  disabled checkbox (skipped by keyboard focus/tap, reorder arrows still
  work), the hint **Requires Bento Library** replacing its normal hint, and
  the count "N of 2 optional shown" counts effective shown optionals (e.g.
  "1 of 2 optional shown" when only Reading pulse is on). Home Preview keeps
  the Library slot as a dashed **Requires Bento Library** placeholder. When
  Bento Library is installed and DSN1-valid but its cache is missing/corrupt/
  unsupported/rebuild-marked, the module stays available and shows the
  existing **Library data unavailable** degraded UI/fallback unchanged.
- **Library shortcut always present:** the optional, default-visible `library`
  shortcut stays in its default position (first); with a valid Bento Library
  plugin it opens the plugin app, otherwise it opens the native system library
  via `Target::Native(NATIVE_LIBRARY)` (`DSN_HOME_LIBRARY=1`) with label
  **Library** and `Glyph::Library`. Both states share the same `library`
  id/hash, so order, visibility and custom rename labels persist across
  install/remove; native launch failure shows the inline
  `Couldn't open Library` notice.
- **Tests/fixtures:** added `no-library-customize`, `-customize-tap`,
  `-customize-keys`, `-reorder`, `-preview`, `library-corrupt-customize` and
  `probe-fail-pulse-stats`; removed obsolete `no-library-recent`/
  `no-library-pinned` walks/goldens and the old `pulse-missing-stats` golden;
  `catalog-*` fixtures drop the Reading Stats stub to stay within the shortcut
  cap, and snapshot fixtures include Library/Reading Stats candidates. Current
  0.4.1 tree: **227 walks / 147 480×800 goldens** (147 PNG + 147 `.elements`),
  **72 app unit tests**; memory/code measurements above are unchanged.

- **Launcher, not a tab bar:** Home is root and the only launcher (no bottom
  tabs). Back on Home is a no-op; firmware long-Back (1 s) or the top-left
  hold escapes to built-in Home.
- **Status bar + Hero header (native-matched):** the shared top status strip
  (from repo-root `dessen-ui`) matches CrossPoint's built-in Home geometry and type: fixed Ubuntu 8
  `SMALL_FONT_ID` 1-bit clock/percent glyphs (`0-9 : %`, 12 px ink) on the
  native strip (panel top 10, height 20, 22 px side inset), 24-hour clock
  top-left, battery percentage right-aligned 4 px left of the 16×12 1 px
  square battery glyph + 2×6 nub top-right, with native floored fill and a
  charging bolt while external power is connected. Unknown battery hides both,
  unset clock leaves their Hero header below it; the full-screen Home Preview
  puts the same strip topmost with the shared 56 px back-arrow + title + rule
  header below (56 px target; tap and Back key both return). Customize, Hero
  settings and Shortcuts settings use the same shared status/header/rule with
  their Done button in the reserved trailing slot; Back is plain and
  touch-only everywhere (not a keyboard focus stop). Greetings are **Good
  morning 05..=11**, **Good afternoon 12..=17**, **Good evening 18..=20** and
  **Good night 21..=04** (23:51 shows Good night); Greeting defaults off and
  Date defaults on, both configurable in Hero settings (no-date omits the date
  line/separator when no header content remains).
- **Controls:** the Hero's top-right 56×56 **sliders** corner button opens
  Bento Home's Customize sheet when the optional Customize shortcut is toggled
  out of Shortcuts; the sheet header's back arrow, Done and Back key all close
  to Home; the deck's **Settings** entry (CrossPoint's native 32×32 gear
  bitmap, `icon_settings_32`) opens CrossPoint's native Settings, and the Hero
  row's gear (same glyph) opens Hero settings.
- **Current book + real cover:** the Hero shows an opened-recents current book,
  its always-shown **157×236** cover clipped inside a 2 px frame, title
  (2-line wrap), flipped series `#N · Series` on one ellipsized line, separate
  author line, centered percent above the progress bar (which has an extra
  8 px right padding so it clears the card's rounded corner and looks
  optically centered); at 100% the legend above the bar is hidden
  (inspect/accessibility descriptions still report `Read`). The full-screen Home Preview reflects Hero settings and module
  order. Missing, corrupt or unsupported covers keep an honest placeholder.
  (The Reading Stats plugin has no current-book strip, cover or progress bar.)
- **Built-in shelves + reading pulse:** one segmented three-segment shelf-tab
  pill (**New** (added recently), **Recent** (opened recently), **Pinned**;
  active tab solid black, 56 px hit segments) remembers the selected tab in
  the persistent BENT record (saved immediately on change, restored on cold
  launch and after returning from reader/apps; default New) and reads the
  Library plugin's CAT3 cache read-only with honest fallbacks. Each shelf is
  one **boxed list** (2 px rounded ink outline, full-width 2 px internal
  rules, no gaps) sized to max rows across shelves (0–3; active tabs draw only
  their actual rows), with plain right-floating progress on the title line for
  Recent/Pinned (percentages as `N%`, finished books as the compact 12 px
  vector checkmark; inspect descriptions still report `Read`). Every shelf row
  leads with a small 20×22 1-bit book glyph (no numeric index) and shows author
  + series when catalogue metadata is available (indices as ` · #N`; empty or
  `Standalone` series omitted cleanly). The Home **reading-pulse strip** still
  streams `/.crosspoint/reading_sessions.jsonl` with the shared BTS1 cache for
  streak/today/week glance data even without Bento Stats, but only draws the
  chevron and acts as one focus/tap `button "Reading pulse"` launching the
  standalone **Bento Stats** plugin when a launchable plugin is present (failed
  launch shows `Couldn't open Reading Stats`); when absent/probe-failed it
  stays a static text card with no chevron/tap/focus/stats link and no notice.
  See [Reading Stats pulse strip and standalone plugin](#reading-stats-pulse-strip-and-standalone-plugin).
- **Agnostic shortcut grid:** two fixed mandatory native shortcuts (Settings,
  File Transfer) are always present and reorder-only; optional shortcuts
  (the always-present Library shortcut — Bento Library app when valid, native
  `DSN_HOME_LIBRARY=1` fallback otherwise — discovered Reading Stats standalone
  plugin only when installed/valid, Files, Plugins, the toggleable
  **Customize** entry default **hidden/off**, other installed apps and
  CrossPoint `device.json` catalog plugins; all others default visible) toggle
  and reorder. Showing Customize in the grid hides the Hero
  corner button; hiding it restores the corner button so exactly one entry
  point is visible. Every shortcut also has a user-editable display name (blank resets
  the default) persisted in a separate checksummed A/B label sidecar. Up to 8
  are visible in a balanced full-width tiled grid (one row for N≤4, two
  balanced rows for 5–8) with no More/Back paging; the Home/Preview grid has
  **no visible Shortcuts heading** (accessible `list "Shortcuts"` role only;
  Customize keeps its Shortcuts settings screen/row label); all retained entries (48
  cap) stay in Customize for swapping, and at 8 visible any unchecked optional
  is disabled until another is hidden. All tile/customize/preview labels keep
  the same bold weight when compacted, fitted or ellipsized.
- **Fabricated-data tests, measured budget (0.3.0):** 227 screen walks / 147
  goldens (147 PNG + 147 `.elements`), 72 app unit tests + 28 `dessen-data`
  unit + 3 guard + 17 `dessen-ui` unit + 12 `reading-stats` unit; heap 37,432 B
  of 41,216 B, stack 5,620 B of 6,400 B; measured asks/code 221,632 B /
  168,536 B within the updated Cargo budget (`asks=221632`, `code=168536`,
  `heap_peak=37432`, `stack_peak=5620`, slack 256 B); release `app.bin`
  173,668 B, card 174,068 B. New Shortcuts settings tab/boxed-grid and
  startup-snapshot cached/unchanged/changed/corrupt/absent walks cover both
  tabs, touch/keyboard tab switching, Boxed on/off, boxed Home/Preview,
  boxed geometry/compaction and snapshot-cache fallback/update unit tests.

| Home | Hero settings (Boxed off) | Preview after reorder | Customize tile |
|---|---|---|---|
| ![Home](screenshots/device-home-full.png) | ![Hero settings](screenshots/device-hero-settings-boxed-off.png) | ![Preview](screenshots/device-preview-reordered.png) | ![Customize tile](screenshots/device-home-customize-tile.png) |

The four images above are fresh 480×800 **eink-qemu X4 Pro captures** from the
final 0.3.0 build, using fabricated fixture data with a real 37% current-book
progress and cover. The second-level Customize Modules/reordered, Hero settings
and Shortcuts settings/customize-on captures were refreshed from the current
shared-header build; Home Preview's existing capture is unchanged because its
header geometry was already identical. The full 15-image set is in
[`screenshots/`](screenshots/) (`device-*.png`: boxed/unboxed Home, Hero
settings, Customize Modules and reordered Preview, Shortcuts
settings/Customize on, empty Hero, Recent/Pinned shelves). Golden test renders
remain in `tests/golden/bento-home/`. The
historical 0.1.0 QA evidence and Round 12 capture notes remain in
[`docs/QA-REPORT.md`](docs/QA-REPORT.md); the standalone Stats screens are in
[`bento-stats/screenshots/`](../bento-stats/screenshots/).

## Demo

https://github.com/user-attachments/assets/a0f8c994-d405-4960-9a01-d7625363eb65

[Download the Bento Home 0.3.0 use-case demo](screenshots/bento-home-0.3.0-usecases.mp4)
(77.5 s MP4, 1080p, silent) — a real `eink-qemu` walkthrough of the 0.3.0 build
(`app.bin` 173,724 B), with fabricated fixture data including a real 37%
current-book progress and cover: fixed-first Hero and Recent/Pinned shelf rows,
six Hero settings with Greeting on and Boxed off, module reorder with Preview,
the Shortcuts settings screen and Customize tile ↔ corner button, and the
compact empty Hero. Capture and verification notes are in
`build/qa/usecases-notes.md` (build artifact).

## Install and use

```sh
dsn build
# stages build/plugin/bento-home/{app.bin,manifest.json,bento-home.png}
```

Copy that folder to the SD card as `/plugins/bento-home/`. On the reader enable
**Plugins** in Settings, then choose **Bento Home** as the Home Launcher
(Settings → Display → Home Launcher with Plugins enabled). It requires
CrossPoint firmware with the dessen runtime and Plugins enabled. It is a normal
plugin (`"home": true`, `"requires": ["psram"]`). The firmware Home Launcher
picker and direct `dsn_open_app` do not enforce manifest `requires`; Home
filters its own discovered plugin entries by `requires` (`psram`, `touch`,
`buttons` against board facts), which is the enforcement point for this MVP.
Non-PSRAM boards cannot give the plugin enough memory and are out of scope.
The Bento Library plugin is optional: install it for Home Library shelves and
the Library plugin shortcut. Without it (or with an invalid `app.bin`) Home
hides the Library module (Customize shows the unchecked disabled
**Requires Bento Library** row and Preview its dashed placeholder) and the
always-present Library shortcut falls back to the native system library
(`DSN_HOME_LIBRARY=1`). When Bento Library is installed and DSN1-valid but its
cache is rejected/missing/corrupt/rebuild-marked, Home keeps the module and
shows the honest **Library data unavailable** note with firmware recents
fallback.

Home is the root and the only launcher (no bottom tab bar). Back on Home is a
no-op; the firmware long-Back (1 s) or top-left hold remains the escape hatch
to built-in Home. Any external destination (Settings, File Transfer, File
Explorer, Plugins, Library plugin, another plugin, a book) replaces Home and
cold-starts it on return; Home keeps no state across that.

### Shortcuts

The shortcuts are a balanced tiled grid of up to 8 visible entries, each tile
with its own icon and label:

- **Fixed (always present, forced visible, reorder-only):** Settings and File
  Transfer — mapped to the native `dsn_open_home` destinations.
- **Optional (default visible, toggleable and reorderable in Customize):**
  Library (always present; opens the full Bento Library plugin when it is
  installed and its `app.bin` passes validation, otherwise falls back to the
  native system library via `DSN_HOME_LIBRARY=1` with label Library and the
  Library glyph), Reading Stats (only when the standalone Bento Stats plugin is
  installed and its `app.bin` passes validation; discovered by manifest id
  `org.example.bento-stats`/`org.example.reading-stats` or folder
  `bento-stats`/`reading-stats`; opens its plugin app), Files (CrossPoint's
  native File Explorer), Plugins (CrossPoint's native Plugins picker), other
  installed dessen apps found in the three firmware plugin roots
  (`/.crosspoint/plugins`, `/plugins`, `/.plugins`), and CrossPoint
  `device.json` catalog plugins.

Default order: `library` (always present, plugin app or native fallback),
Settings, File Transfer, the discovered `bento-stats`/`reading-stats` plugin
(if present, same `Reading Stats`/manifest label and Stats glyph fallback),
Files, Plugins, then other plugins in deterministic discovery order. The
`library` entry keeps the same id/hash/label/glyph in both target states, so
stored order, visibility and custom rename labels survive installing/removing
Bento Library; a native launch failure shows `Couldn't open Library`. Tiling:
N≤4 draws one equal-width row of N tiles spanning the full content width;
5–8 draws two balanced rows with row1=ceil(N/2), row2=floor(N/2) (5→3+2,
6→3+3, 7→4+3, 8→4+4), equal width per row, equal gaps adjusted to fill the
content width exactly, 56 px touch height and no blank right whitespace. One
row makes Home compact by saving one tile row + gap. Visible shortcuts are
strictly capped at 8: all entries (up to 48) remain in Customize for swapping;
when 8 are visible an unchecked optional row is disabled (dashed checkbox, no
focus/tap) with the inline “Maximum 8 shortcuts” hint until one visible
optional is hidden (“Up to 8 shortcuts”). Loaded/old records with more than 8
visible entries trim deterministically to fixed entries plus the earliest
optional entries in their stored order and persist the trimmed record; new
optional entries append visible only while a slot is free, otherwise hidden.
Hidden optional entries take no tiles; order positions persist and focus
clamps whenever entries change. The grid never silently drops fixed entries.
Every entry (fixed, optional, app, catalog) has a 56×56 pencil/rename action in
Customize Shortcuts: it opens the firmware keyboard with a prompt showing the
current and default name, accepts a trimmed non-control UTF-8 name ≤ 32 bytes,
resets to the default on empty/whitespace input, ignores invalid/cancelled
input, and persists immediately; the effective label is used on Home tiles,
Customize rows, Preview tiles/placeholders and inspect descriptions. Tile and
row labels always use the bold face, including compact/word/ellipsis fallback
(never the old regular/medium fallback).

**Boxed shortcuts grid (Settings tab → Boxed, default off):** the grid keeps
the same balanced row counts and equal tile widths per row, but replaces the
individual tile outlines and inter-tile/row gaps with one paper-filled 2 px
rounded outer outline (radius 15), 2 px vertical internal dividers between
tiles in a row and a full-width 2 px horizontal rule between rows. Boxed is
only a container style, not a black card: non-focused tiles stay paper with
black icon/label, while focused tiles remain solid black with white content
(clipped to the inner box corners). The boxed interior row height is compact
(32 + 2 + small_lh + 4), so the module is shorter than unboxed: device
67/132 px vs tiled 69/146 px for 1/2 rows, golden 60/118 vs 64/136 px;
tile count/order/focus/touch targets are unchanged. Hidden shortcut chips
and Preview placeholders keep their existing behavior and shift up with the
shorter grid. The setting persists immediately in BENT v3 byte 13 bit 6; new
and legacy records default to off (tiled).

### Plugin categories: dessen apps and device.json catalogs

Plugins are discovered from the three firmware roots in priority order
(`/.crosspoint/plugins`, `/plugins`, `/.plugins`), one bounded directory
listing per root (64 dirs/root, 96 total, 43 non-Library candidates), skipping
dot-folders and folders with `.installing`. Folder names are deduplicated
across roots and duplicate/reserved ids get a `plugin:` prefix.

- **Dessen app plugin:** readable `manifest.json` ≤ 8 KiB (valid JSON object,
  title clamped/fallback to folder, optional id/version/icon, `requires` array
  of at most 8 known tokens `psram`/`touch`/`buttons` — unknown or over-limit
  manifests are rejected; decoded into bitflags, never collected) whose
  `<dir>/app.bin` passes the bounded DSN1 RV32IM validator (magic `DSN1`, API
  version 1 without the compressed-instruction bit, `mem_size` 16-aligned in
  32..=4 MiB on PSRAM or ≤ 128 KiB otherwise, entry aligned inside the image,
  payload and entry bytes readable, EOF at/past `mem_size`). A valid `app.bin`
  wins when a folder also carries `device.json`.
- **CrossPoint catalog plugin (no `app.bin`):** a readable `device.json`
  ≤ 8 KiB that is valid JSON with a non-empty string `browse.url` (unknown
  fields ignored). `device.json` `title` (clamped) beats manifest `title`,
  which beats the folder-name fallback; optional manifest `icon` (PNG/JPEG
  basename) is used when present, else the fallback glyph. A folder with
  corrupt/missing `device.json`, `plugin.js` only (web-only), event-only JSON,
  empty or non-string URL, or invalid/unsupported manifest `requires` is
  omitted. Catalog plugins are shown in the same shortcut tiles but the dessen
  ABI cannot launch a catalog directly: tapping one re-validates its bounded
  `device.json` then calls `open_home(NATIVE_PLUGINS)` to open CrossPoint's
  native **Plugins** picker (pick the plugin there to run its catalog). A
  failed probe stays on Home with an inline `Couldn't open <label>` notice
  (inspect builds also support the deterministic `.launch-fail` marker); on
  the 480 px device header subline a long catalog name ellipsizes (e.g.
  `Couldn't open Catalo...`) while the host golden asserts the full text.

Plugin metadata/strings are copied fallibly and invalid or incompatible
entries are omitted. Home re-runs the same validation (and a book file probe)
immediately before launch; a probe failure stays on Home with an inline notice
(`Couldn't open <label>` / `Couldn't open book`; long catalog names may
ellipsize on the 480 px header subline). After a passed probe the
firmware can still fall back to built-in Home on OOM, a race or a corrupt
reader target — a documented platform limitation, not preventable by a plugin.

On the device's wider Ubuntu UI fonts, narrow controls use short display labels
when the full label would not fit: deck/Customize/Preview labels “Transfer”,
“Stats”, “Files” and “Firmware”, and Preview tiles reuse the same short labels.
The three shelf tabs are the short built-in labels **New**, **Recent** and
**Pinned** (no separate “Added”/“Recently Added” alias). Every
fitted/compact/truncated label keeps the bold face (including an ellipsized
long label); no regular or medium-weight fallback exists. Full effective/custom
labels stay in inspect descriptions and wide host-font goldens; arbitrary
titles ellipsize with a bold ellipsis only if no fitting compact/word exists.

Plugin icons come from each manifest's `icon` basename (PNG/JPEG, probe
checked): lazily converted by `dsn_image_convert` to a 32 px 1-bit BMP in Home's
own app folder (`ic-<16hex>.bmp`, keyed by folder + manifest id + version +
icon name — no mtime), parsed from an uncompressed 1-bit BMP (cached read
≤ 2 KiB), and drawn with `Renderer::draw_image`. Decoded icons are capped at
32×32 px / ≤ 132 B each (128 B for 32×32); wider/taller, corrupt or truncated
BMPs are rejected and keep the built-in glyph. `PrepareIcons` decodes cached
visible icons first, skips hidden entries until shown, and bounds blocking
conversions to 8 per stage (surplus visible entries stay on the fallback
glyph). While converting or on missing/bad/error icons the tile draws a
built-in glyph. Stale cache files for old versions are not pruned.

### Current book and cover

Only a path present in opened firmware recents (`dsn_recents`) qualifies as
"Now reading"; the New shelf fallback is never used. Deleted (Library
tombstones) or missing book files are skipped. Progress comes from
`dsn_book_progress` (0..=100), falling back to the matching recent row's
percent, otherwise unknown (`—`/vector dash, no filled bar); percentages show
`N%`, and 100% draws the compact 12 px vector checkmark and a full bar (the
inspect/accessibility progress description still reports `Read`). The hero,
Home Preview shares this read mark. Series comes only from the Library CAT3
catalogue when available, formatted internally as `Series · #N` and displayed
number-first as `#N · Series` when an index exists, omitted cleanly otherwise. Tapping
the hero opens the book in the reader after a readable-file probe. The title
always wraps to at most 2 lines (ellipsis beyond), the hero series is one
ellipsized line displaying `#N · Series`, and author is a separate single
ellipsis line. At 100% the legend above the progress bar is hidden.

The cover is **always shown** when a book is current and is **157×236 px**
inside a 2 px white frame on the black Hero card (2:3, cover buffer cap
`4 + ceil((236*3/4)/8)*236 = 5,432 B`); the full-screen Home Preview reflects
the same larger Hero. A static placeholder frame shows immediately and the
real cover loads once lazily in `tick` via `dsn_book_cover`
(`xpui_dessen::library::cover` path, PSRAM only). Covers wider than the 2:3
frame (up to 3:4) are centred and **clipped** to the 157×236 slot; never scaled
or drawn outside the frame. Missing/corrupt/unsupported covers keep the honest
placeholder. Home's own code performs no card walk or EPUB/OPF parsing, and
never writes Library files. **Firmware cover exception:** the required
`dsn_book_cover` call makes firmware code extract the current EPUB's cover on
first use and cache a thumbnail BMP under `/.crosspoint`; that is the
platform pipeline exception, not a Home scan or Library write.

### Built-in library shelves

The Library module requires the Bento Library plugin (installed and its
`app.bin` DSN1-valid). Without it Home hides the module (its persisted BENT
module bit is preserved; Customize shows the disabled unchecked
**Requires Bento Library** row, effective count and Preview dashed
placeholder — see the availability update above). With Bento Library
installed, Home owns three content-filter **segmented** tabs — **New** (added
recently), **Recent** (opened recently), **Pinned** — showing up to three rows
each (last-resort layout fallback: two), with no source switch and no
pin/delete actions. Tapping a row opens that book.

- **Boxed shelf list:** the three separate row cards are replaced by one boxed
  list per active shelf: a single 2 px ink rounded outline (radius 15),
  **full-width 2 px internal ink rules reaching both side borders edge-to-edge**
  (all outer borders and separators the same 2 px thickness, no gaps between
  rows). Reserve rows = max actual rows across New/Recent/Pinned (clamped
  0..=3), so Shortcuts never moves when switching tabs; each row touch target is
  ≥56 px (device row interior 57 px, golden 56 px). Active tabs with fewer
  rows draw a box around only their actual rows; when all shelves are 0 rows
  there is no box and the active shelf's honest message uses compact message
  height (41 px device / 34 px golden). Selected rows fill solid black, clipped
  cleanly by the inner box corners (white text/glyph/progress mark), no
  grey/dither. Device box heights: **1 row 61 px, 2 rows 120 px, 3 rows
  179 px** (old 3 separate rows + 2 gaps = 191 px; saves 12 px rows + 2 px
  tighter tab-list gap + removed heading).
- **Row leading glyph:** every shelf row draws a 20×22 closed-book glyph
  (2 px rounded cover outline + spine/page strokes) in the 24 px leading
  column (20 px glyph + 4 px gap; title column unchanged at +34 px).
  Selected rows invert the glyph to white on the solid-black row; no numeric
  indices, grey or dither. Inspect builds describe it as image `Book`.
- **New:** streamed from `cat-recent-desc` in 2 KiB chunks up to
  `2 × book_count` bytes, skipping invalid/out-of-range/duplicate ordinals and
  corrupt/deleted/missing slots until 3 valid rows (bounded at 16 slot attempts
  per shelf). Subtitle = author + ` · #N · Series` (series number first); no
  progress mark.
- **Recent:** firmware `dsn_recents` opened rows newest first, first 3 valid
  non-deleted/existing (≤ 10 probes). Series is resolved read-only from the
  CAT3 catalogue for those shown rows (reusing the hero/pinned series when the
  path matches, otherwise at most three bounded slot reads after lookup);
  subtitle = author + ` · #N · Series` (series number first). Progress is
  **plain right-floating text on
  the book title's line** (no pill, border, padding or background): `37%`,
  `10%`, or the compact 12 px vector checkmark for 100, none for
  0/unknown/New. The inspect/accessibility description still reports `Read`.
- **Pinned:** Library `pins` newest first (≤ 32, cap 16,448 B), first 3 valid
  non-deleted/existing resolved through the catalogue; series comes from the
  same validated slot read. Subtitle = author + ` · #N · Series` (series number
  first), same plain right-floating title-line progress mark (percentage text or finished
  checkmark; API progress or matching recent percent).
- **Plain progress/title bounds:** the measured progress mark width is reserved
  on the title line (`layout::shelf_text_metrics`); the title uses the remaining
  width and ellipsizes before an 8 px gap so it never collides/overlaps/clips
  the percentage or checkmark. Long titles (New/Recent/Pinned and the hero
  title, which also reserve progress width) ellipsize cleanly; the subtitle
  author · series remains below across the full interior width. Device capture
  `long-titles` (43% on row 1): title ink ends x374, progress ink x394..442
  with 8 px right padding to interior edge x450/border x451..452 → ~19 px clear
  gap; goldens cover 37%/10%, the finished checkmark and `0/unknown` none.
- **Series formatting:** the stored series name is trimmed and shown with its
  catalogue index number-first as `#N · Series` (unless the series text already
  carries a ` · Book …` or ` · #N` marker, which is flipped without duplication);
  an empty/whitespace series or `Standalone` (any case) yields no series and no
  dangling dot. Shelf rows show `Author · #N · Series`; the Hero shows
  `#N · Series` on one ellipsized line, and Home Preview mirrors the Hero.
  Long author+series rows truncate with an ellipsis while retaining the `#N`
  suffix; when the source is absent/corrupt/not in the catalogue the series is
  omitted while the row still shows its honest recents/progress data.

The Library cache is read only from a discovered Bento Library plugin whose
`app.bin` passes DSN1 validation, and is accepted only when `catalog-meta` is
exactly 32 B `CAT3` version 3 and `cat-rebuild` is absent. When the plugin
itself is absent or invalid (`discovery.library` is `None`) the module is
effectively hidden and no degraded note is shown; the Library shortcut still
falls back to native `DSN_HOME_LIBRARY=1`. When the plugin is installed and
DSN1-valid but its cache is rejected (missing, corrupt, older/newer version,
rebuild marker), the module stays enabled and all private cache reads are
disabled, falling back to firmware recents with the quiet inline note
**Library data unavailable**; New/Pinned show honest unavailable/empty
messages, the Library entry opens its valid plugin target, and no series or
pins are invented. A valid cache with `book_count = 0` is a valid empty
shelf, not a degraded cache. `deleted` tombstones (same format/cap as `pins`,
read-only) hide matching paths from every shelf and from the current book;
paths failing a 1-byte existence probe are skipped. `cat-hashes` is streamed
and validated in 2 KiB chunks; when it is missing/short/corrupt/read-fails,
needed path lookups (hero series, first three shown recent rows, pins) fall
back to a bounded sequential `cat-rec-<n>` shard scan (≤ 12,800 B per 8 books,
stops when resolved or EOF).
A valid hash index with no match means "not in catalogue" (no scan). Home
never writes or prunes `pins`/`deleted`/cache files, and never reads Library
`settings` or staging files. Because the host has no mtime/stat API, a valid
but stale cache is shown as-is until the user runs Library Refresh; Home never
triggers a scan.

All visible candidates are bounded (≤ 10 recents, ≤ 16 New slot probes, ≤ 32
pin probes; only the first 3 valid pins and first 3 shown recent rows enter
path lookups, and only those recent rows not already covered by the hero or
pinned rows read a slot for series; the shard-scan fallback stops as soon as
those needed paths are resolved). The **16,448 B**
scratch buffer is shared only by `pins` and `deleted` (read sequentially in one
scope). `dsn_recents` uses a separate 10,752 B buffer, `cat-hashes`/order
streams use 2,048 B chunks, the shard-scan fallback uses 12,800 B, and one
1,600 B slot buffer stays live across lookups and the added-row stream; only
one stream/shard chunk is live alongside the slot buffer at a time.

### Reading Stats pulse strip and standalone plugin

Reading Stats is now the standalone **Bento Stats** plugin **`bento-stats/`**
(0.2.0, manifest id `org.example.bento-stats`, PSRAM, no `home: true`); see
[`bento-stats/README.md`](../bento-stats/README.md) for its full screen
(Overview with streak/books/minutes tiles, totals row + flexible Mon–Sun bars;
Reading days calendar card with Month / 3 months daily grids + Year monthly
buckets and ink-only heat cells; states, cache and limits). Bento Home no
longer contains a pushed Stats screen, current-book strip or 64×96 cover:
`stats_screen.rs`/`stats_view.rs`, `Target::Stats` and the internal
open/present/pending flow are removed. Bento Home still accepts the old
`org.example.reading-stats` / no-id folder `reading-stats` identity as a
legacy alias for existing fixtures/cards.

- **Discovery/shortcut:** a valid discovered Bento Stats plugin (manifest id
  `org.example.bento-stats` or no-id folder `bento-stats`, plus the legacy
  `org.example.reading-stats` / folder `reading-stats` alias) is special-cased
  like Library: canonical id `bento-stats`, label from the manifest (fallback
  folder), `Glyph::Stats` fallback when it has no icon, default order after
  File Transfer and before File Explorer, `Target::PluginApp(dir)` launch
  through the bounded DSN1 probe. Other plugins in a reserved folder with a
  different id get the `plugin:` prefix like other reserved ids. When the
  plugin is absent, no default stats entry is invented.
- **Pulse strip link/tap availability:** the pulse strip is clickable/focusable
  and draws its chevron/link description only when the discovered Bento Stats
  plugin passes its pre-launch DSN1 probe (`reading_stats_dir` is set after
  probing). Then `Focus::StatsStrip` / tap / Confirm launches the plugin and a
  failed launch shows the inline `Couldn't open Reading Stats` notice on the
  Home header date subline. When the plugin is absent or fails its pre-launch
  probe, the pulse strip remains data-driven from the reading log with no
  chevron/chevron padding, no tap target or focus stop, a non-button `text`
  inspect description without `Open Reading Stats.`, and no launch notice on
  tap; the discovered Reading Stats shortcut (if present) still re-probes and
  shows its own `Couldn't open Reading Stats` notice on failure.
- **Home pulse strip (kept):** one full-width outlined paper card (2 px ink
  border, rounded 15) spanning the content width. Height is derived from real
  font metrics — value line (`max(body_lh, 26 px flame)`) + caption line +
  2 px border on both sides + 4 px vertical inner clearance, never below the
  **56 px** touch minimum: **67 px** at device UI_12/UI_10 fonts (30/25 px),
  64 px at golden fonts (34/18 px), identical in normal and compact/degraded
  states. Two inset (7 px top/bottom) 2 px vertical ink rules split it into
  three equal zones at 1/3 and 2/3; each zone centers its content:
  - **Zone 1 STREAK:** bold numeral (e.g. `3`) + 20×26 1-bit vector flame
    immediately to its right, uppercase small-bold caption `STREAK` (no
    “day”/“days” wording).
  - **Zone 2 TODAY / Zone 3 WEEK:** bold formatted durations via
    `Buf::duration_minutes` (`45 min`, `5h 18m`/`1h 5m`, exact hours `1h`),
    captions `TODAY` / `WEEK`; only with a launchable Bento Stats plugin does
    zone 3 reserve symmetric right padding for the overlaid right-edge ink
    chevron (without one WEEK centers in the full zone). Accessible description
    keeps the full words `this week`, and appends `Open Reading Stats.` only
    when launchable (`Streak N, today <duration>, this week <duration>.` or
    `... Open Reading Stats.`).
  - With a launchable plugin the card is **one** 56+ px interactive entry
    (`button "Reading pulse"`, `opens="Reading Stats"`) and one keyboard focus
    stop; focus inverts the whole card to solid black/white, unfocused is
    paper/ink. Without one it is a non-interactive `text` element with the same
    drawn values/states, no focus/tap, and never receives the focus inversion.
    No grey/dither.
  - Non-ready states show honest vector dashes + captions: empty (`No sessions
    yet. Read a book to begin.`), unavailable (`Stats unavailable. Could not
    read stats.`) and loading (`Loading stats.`) in the accessible description
    (with the optional `Open Reading Stats.` sentence only when launchable).
    Large values (e.g. 123 streak / `5h 18m`) fit without truncation.
- **Bento's stats data path:** Home still streams
  `/.crosspoint/reading_sessions.jsonl` in 2 KiB ranged reads (2 KB chunk +
  ~2.1 KB tally, 371-day ring, 64 completion hashes, saturating totals) through
  the shared `dessen_data::reading::load_stats_with_cache` callback API — the
  device edge only supplies ranged log read + app-folder cache read/write. The
  versioned BTS1 **v2**, checksummed 2,062 B `stats.cache` remains in Home's
  app folder (tally including saturating all-time `total_seconds` across all
  valid sessions, offset through last complete newline, 32-byte prefix/tail
  FNV hashes, clock day); unchanged log = cache hit, appended bytes only parsed
  and cache rewritten, missing/corrupt/truncated/mismatched/clock-change/read-
  error or old v1 cache falls back to full parse and repairs; empty/unavailable
  logs write no cache; the log is never modified. Per-line validation limits
  live in `dessen-data` and the standalone plugin README. Bento's pulse uses
  the shared summary (streak/best, today/week minutes; `read_days` packed ring
  is carried for the standalone plugin's calendar reading-days grid and `total_seconds` totals). Host screen tests
  use a fixed valid clock; Bento's Home no longer renders the date-unavailable
  Stats note (the standalone plugin does, with its own inspect `.no-clock`
  walk). **Known limitation (R2-3):** `-2` maps to empty (missing/path/open
  failures), other first-read/mid-stream negatives to unavailable; mid-stream
  classification is unit-tested in `dessen-data::reading`.

### Customize

The Hero corner 56×56 **sliders** button (or the Customize shortcut tile when
shown) opens an opaque white full-screen sheet (no scrim, no animation): the
shared structured status bar topmost, then the shared `dessen_ui::header`
56 px header row: 20 px margins, 30 px plain black **back arrow** in a 56 px
tap target, bold **Customize** title, 1 px edge-to-edge rule and an outlined
**Done** action (56 px touch target, solid black 44 px radius-20 body-bold
visual pill centered with 6 px clearance above the rule; focus adds only a
white inset ring) in the reserved trailing slot. Content starts 12 px below the rule; the subtitle
“Modules & shortcuts” (or “Couldn't save layout” on a failed save) is the
first small content subline at the 20 px margin, with the count and rows 8/6
px below it. There are **no tabs**: Customize shows the Modules list only;
module-specific configuration opens as another level via a 56×56 **settings
gear** button on that module's row, using the same CrossPoint/lucide
`BuiltinGlyph::Settings` gear (never sliders) as the Settings entry point. The
back arrow is plain black on paper (no focus square and not a keyboard focus
stop), described by the shared header as `button "Customize" role=back` and
`bar "Customize" pushed=yes`; arrow tap, Done and Back key close to the
parent level. This sheet is separate from the shortcut grid's **Settings**
entry (native 32×32 gear bitmap), which launches CrossPoint's native
Settings.

- **Modules list:** fixed-first Hero row (lock + “Always shown”, 56×56
  `Hero settings` gear, no reorder arrows), then Reading pulse and Library
  optional toggle rows (checkbox + label + hint), and the fixed Shortcuts row
  (lock + “Always shown” with the “Always shown” subtitle below the label,
  reorder arrows plus its 56×56 `Shortcuts settings` gear, which is the
  leftmost trailing action icon). Reading pulse,
  Library and Shortcuts reorder with 56×56 up/down arrows after Hero; boundary
  arrows are omitted (no up on the first movable row, no down on the last) and
  missing arrows leave no placeholders. List order equals the Home stack order
  after fixed-first Hero; hidden rows keep their slot. When Bento Library is
  unavailable the Library row stays in its order slot as an unchecked dashed
  **disabled** checkbox skipped by focus/tap (reorder arrows still work), with
  the hint **Requires Bento Library**; its persisted Home module bit is kept
  unchanged and the left count uses effective shown optionals (so “1 of 2
  optional shown” when only Reading pulse is enabled). Left count line “X of 2
  optional shown”, and a 56 px full-width **Preview** button opening the
  separate full-screen Home Preview (third level).
- **Hero settings level:** shared header Subtitle “Module settings” + Done,
  56 px targets (rows use the shared 6 px row gap): exactly Greeting
  (default off), Date (default on), **Series** (on; no description), Author
  (on; no description), Progress (on) and **Boxed** (default on); changes persist immediately and reflect on
  Home/Preview. Boxed off omits the black rounded Hero container and draws all
  Hero contents (header/rule, cover frame, title/series/author, progress,
  corner button, empty copy) directly on the paper background in dark ink.
  There are no Show cover or Title max lines settings.
- **Shortcuts settings level** (opened from the Shortcuts row gear; shared
  header title “Shortcuts”, subline “Module settings” / error, Done; list rows
  use the shared 6 px row gap): segmented
  **Shortcuts | Settings** tabs (shared 40 px pill in a 56 px hit row; touch
  tab taps, keyboard focus on tabs with Left/Right or Confirm, Up/Down moves
  between stops, Back/Done close from either tab; switching tabs resets the
  entry list scroll). The **Shortcuts** tab shows left count “X of N
  optional shown” plus the minimal inline hint “Up to 8 shortcuts”, or
  “Maximum 8 shortcuts” at the cap (on the wider device font the left count
  compacts to “X of N shown” so neither text clips); one row per entry in
  current order (60–64 px rows, clipped scroll viewport with auto-scroll;
  scrolls whenever measured content overflows): fixed rows = lock + icon +
  label + “Always shown” (no checkbox/switch role, no arrows on a
  single-entry list); optional rows = checkbox + icon + label. The
  **Settings** tab has a full-row ≥56 px **Boxed** toggle (checkbox + label +
  hint “One outline, internal dividers”; inspect checkbox “Boxed” state/
  focus) starting 8 px under the tabs (no empty count-line slot) that toggles
  the boxed shortcut grid immediately and persists it; the tab layout leaves
  room for future shortcut settings. Every row has
  a 56×56 pencil **Rename <label>** action and only the reorder arrows that
  exist: first row shows only Down (no Up), last row only Up (no Down), middle
  rows both, single-entry row no arrows; missing arrows have no placeholder
  and no dashed-disabled style. At 8 visible, unchecked optional rows draw a
  dashed disabled checkbox and are skipped by focus/touch; hiding one visible
  optional re-enables them. Reorder moves one slot across fixed/optional and
  focuses the opposite arrow when the original arrow no longer exists
  (otherwise the same arrow). Rename opens the firmware's blocking keyboard
  (`dsn_text_input`) with prompt `Rename <current> (blank resets)` or `Rename
  <current> (blank = <default>)`; trimmed labels are 1..=32 UTF-8 bytes with no
  control characters, empty/whitespace resets to the built-in/discovered
  default, and cancel/error/invalid/too-long input leaves the label unchanged.
  The updated label applies immediately on Shortcuts settings, Home, Home
  Preview and inspect descriptions and is saved immediately. The Customize
  shortcut tile draws the same sliders glyph as the Hero corner button,
  centered in its icon box. The shelf-tab pill sits tighter to its boxed list
  (6 px visual gap at Level 0) than the 10 px separation between Home modules.

### Home Preview (third level)

Preview opens a separate opaque white full-screen preview from Customize
Modules (the Customize sheet stays open underneath with its state intact).
It uses the shared `dessen_ui::header` chrome: status strip topmost, then a
56 px header with 30 px plain black back arrow in a 56 px target, bold
**Home preview** title, 1 px full-width rule and content 12 px below; inspect
reports `bar "Home preview" pushed=yes` and
`button "Home preview" role=back` (shared `draw_header` label). Back arrow tap
and Back key return to Customize
with the prior scroll/focus state. Content is roomy and full-size in Home
order after fixed-first Hero (arbitrary movable order): the mandatory Hero is
always shown (157×236 cover/placeholder, Hero settings reflected), hidden
Reading pulse/Library modules omitted when available (their slots collapse and
lower modules move up, matching Home); when Bento Library is unavailable the
Library slot stays as a dashed **Requires Bento Library** placeholder instead.
No book shows the compact empty Hero (“No current
book yet / Open a book to see it here”), and visible modules use readable real
text, the segmented shelf tabs and the unified 3-zone pulse strip. Shortcuts render the current visible count/order in
the balanced full-width tile grid directly at the slot top (no visible
Shortcuts heading; bold labels, real icons/fallbacks, custom names); hidden
optional entries appear below as dashed label placeholders (up to 8 shown,
then `+N hidden`), so all 480×800 states fit without cramped text
overflow. No grey, dither or scrim is used; no controls other than Back are
active in Preview.

### Persistence and rename labels

Layout persistence is the versioned checksummed `BENT` **v3** record in the
plugin app folder alternating `settings.a` / `settings.b` (no atomic rename
API; `dsn_fs_write` truncates in place): `"BENT"`, version 3, `seq: u32`,
`modules: u8` (bit1 Reading pulse, bit2 Library, bit3 entries-written ignored;
legacy bit0 Hero/Customize visibility is ignored and Hero is mandatory; the
Library bit is preserved while Bento Library is unavailable even though the
module is effectively off),
`count: u8` ≤ 48, **byte 11 = shelf tab** (0 New, 1 Recent, 2 Pinned;
sanitized to 0 on any value > 2), **byte 12 = module order** (three 2-bit
module ids after fixed-first Hero; invalid permutations fall back to Reading
pulse → Library → Shortcuts), **byte 13 = Hero settings + Shortcuts Boxed**
(bit0 Greeting, bit1 Date, bit2 Series, bit3 Author, bit4 Progress, bit5 Hero
Boxed, bit6 Shortcuts Boxed default off; default `0x3e`), then
count × `{id_hash u64, flags u8}` (bit0 visible), then FNV-1a-64 checksum;
total `22+9*count` ≤ 454 B. Old **v1** records (12-byte header) and **v2** records decode with defaults for
new fields (v2 predates Hero Boxed, so it defaults Hero Boxed on; Shortcuts
Boxed bit 6 is off/unset in every legacy v1/v2/v3 record), migrate without
loss (shelf tab and optional module visibility preserved, legacy Hero-hidden
bit ignored), and old shortcut
records keep their order/names/pins while the newly introduced Customize
shortcut appends hidden/off. Missing/corrupt settings and corrupt shelf-tab
bytes fall back to defaults. Selecting New/Recent/Pinned
saves immediately (same A/B slot alternation and “Couldn't save layout” notice
path; a failed write keeps the in-memory selection). The loaded selection is
used on cold launch and after return from reader/apps (Home cold-starts and
re-reads the record), including empty or unavailable Library states as long as
the tab id is valid.

Custom display names live in a **separate** versioned checksummed A/B sidecar
`labels.a` / `labels.b` (`"BNLB"` v1): header 12 B (`magic 4`, `version u8`,
`seq u32`, `count u8`, reserved 2), count × `{id_hash u64, len u8, 1..=32
UTF-8 bytes}` keyed by stable entry id hash, footer 8 B FNV-1a-64 checksum;
maximum record `12 + 48*(9+32) + 8 = 1,988 B` (read buffer 1,989 B allocated
fallibly on heap and reused). The newer valid seq wins (tie → A), a corrupt/
missing sidecar loads defaults without failing, unknown/duplicate/removed-
plugin labels are ignored and cleaned on the next save, and old BENT records
need no migration. Reset removes the custom label entry; custom labels equal to
the default are not stored. Save happens immediately on every module/entry
toggle, module reorder, Hero setting toggle, move and rename (not on Done): write the other settings slot and labels
slot with `seq.next` (wrap 0→1); a failed settings or labels write keeps the
in-memory change, leaves the last good slot untouched and shows “Couldn't save
layout” in the Customize header subline or the Home header date subline (right aligned; no deck-head space). Sanitize drops
unknown/duplicates, forces the two fixed IDs (Settings, File Transfer) present
and visible, keeps hidden optional state and positions, appends missing fixed
IDs then newly discovered entries in default order (new optionals visible only
while fewer than 8 are visible, else hidden; the Customize entry always
defaults hidden/off), trims loaded records over 8 visible deterministically to
fixed + earliest optionals and writes the trimmed record back, and caps at 48
(fixed/built-ins kept; extras omitted with a quiet “Some plugins omitted”
note). Both Reading Stats affordances can be hidden
together; Customize remains the recovery path.

### Hardware Home button in Customize (platform limitation)

CrossPoint's `DessenAppActivity::handleHomeGesture()` returns `homeLauncher`
and `ActivityManager` consumes the Home gesture before the dessen/xpui runtime
sees it; `xpui-dessen`'s input backend reports `was_home_gesture() = false`, so
a home-launcher plugin cannot receive the hardware Home button event. On the
X4 Pro emulator, pressing Home while Customize is open leaves the screen
pixel-identical (confirmed by identical capture hashes), while the Customize
header back arrow returns a pixel-identical Home screen. The plugin-side
equivalent is therefore the visible Customize back arrow, Done button and Back
key (all close to Home now); making hardware Home close Customize requires a
firmware change to forward/close the active home-launcher overlay — not faked
in plugin code.

## Controls, focus, accessibility

- Touch and keys reach every control; no drag-only or long-press-only action.
- Home keys: Up/Down/PageBack/PageForward walk focus stops in reading order
  (Hero corner Customize button when shown, Hero card when a book is current,
  then modules in the saved order: Reading pulse when launchable, shelf
  tabs/active rows when Bento Library is available, visible shortcut tiles),
  Left/Right switch shelf tabs when focus is in them (otherwise prev/next),
  Confirm activates; Back is a root no-op. The pulse strip is one focus stop
  launching the standalone Bento Stats plugin only when it is launchable (a
  failed launch shows its notice); without Bento Stats it is not a focus stop
  and has no tap/chevron/link. A focused active shelf
  segment wears a white inset ring on its solid-black pill, while a focused
  inactive segment draws a 2 px ink inset ring on paper (so the active segment
  stays the only solid-black pill).
  Touch entry opens Customize/Hero settings/Shortcuts settings with no focus
  highlight (`focus=None`; touch Back/Done clears focus when returning to
  Customize); keyboard entry focuses the first content control (Customize
  Hero settings gear; Hero settings Greeting; Shortcuts settings active-tab
  first content control — first entry toggle/pencil on Shortcuts, Boxed on
  Settings). Up/Down walk Hero settings gear, module toggles/reorder arrows +
  Shortcuts settings gear + Preview (Modules), Hero settings rows + Done (Hero
  screen), or tabs (reachable by keyboard for explicit switching), entry
  toggle/rename/available up/down arrows, Settings tab Boxed row + Done
  (Shortcuts settings); touch tab taps clear focus and tabs only draw a focus
  ring when keyboard focus is on a tab. Header Back is plain/touch-only
  and never a focus stop;
  Confirm activates (Done closes to the parent level; Preview opens
  Home Preview; settings gears open Hero/Shortcuts levels; rename opens the
  blocking keyboard; arrows only exist at valid positions and move focus to the
  opposite valid arrow after reorder). Back key closes the current
  Customize/Preview level. Home
  Preview: Back arrow tap/Back key returns to Customize with no focus stops.
  Reading Stats is its own root plugin: its back arrow/Back exits the plugin.
- Inversion means importance/state (primary Done, active tab, checked
  checkbox, toggle on, selected tile), independent of focus. Focus is a
  distinct ink-only ring: focused outlined rows/buttons/icon buttons keep
  paper fill + black content and keep their 2 px outer outline plus a 2 px
  black inner ring inset 4 px (2 px paper gap, radius outer−4); focused
  inactive tabs use the black inset ring and focused active tabs/Done use the
  white inset ring on black. Checkboxes/toggles/rows never invert on focus.
  Back arrows stay plain black on paper and header controls are touch-only.
  There are no dashed-disabled arrows. No grey, dither or scrim anywhere.
- Targets: 56 px sliders/back/Done/Preview/tabs/rename/arrows/shelf-tabs; rows
  and tiles ≥56 px.
- `inspect` builds report buttons, tabs, checkboxes, rows, icons, images,
  status texts (with `ink_height=12`) and progress for screen tests; shipped
  builds compile all reports out.

## Layout, memory and budgets

Layout is computed from `Renderer::screen_size()` and
`Font::ui()/ui_small().line_height()` (never hardcoded text heights), 20 px
side margins; the shared status strip uses fixed native CrossPoint geometry
(panel top 10, strip height 20, 22 px side inset, Ubuntu 8 label glyphs), with
the board's top safe inset subtracted so it lands at panel ink rows 14..25 on
every screen. At real device metrics (UI_12/UI_10 30/25 px, 466×788 safe area)
the full Home is **761 px** (< 788) at normal density and compacts in order:
the Hero sits **4 px** below the status strip bottom (`STATUS_HERO_GAP`, flush
under the clock), with unboxed Hero using 4 px less card padding (pad 4, Hero
**248 px** vs boxed **256 px**); Level 0 equal inter-module gaps **10 px**,
top/bottom 8/12, inner gaps 4, hero padding 8, Hero **256 px** with 157×236
cover, metric-derived pulse strip **67 px**; Level 1 inter-gap 9 px, top/bottom 6/8, inner gaps 3, hero padding
7; Level 2 inter-gap 9 px, top/bottom 4/4, inner gaps 2, hero padding 5
(degraded Home fits 3 shelf rows at Level 2); the shelf-tab hit row starts at
the previous module's bottom with the pill top carrying the module gap, so the
tabs-to-list gap is 6 px (Level 0) / 7 px (compact) — always less than the
module separation; only then last-resort shelf rows
3→2, keeping the Hero, segmented tabs, boxed list, shortcut grid and all
required controls. Golden metrics Home is **754 px** at Level 0 (inter-gap
10, strip 64 px). The shelf-tab 56 px hit row starts at the previous module's
bottom and the pill's top inset carries the full module gap (10/9 px), so its
visual pill top matches the module separation while the boxed list starts at
the hit row bottom (`SHELF_TAB_LIST_GAP=0`): the tabs→box visual gap is **6 px**
at Level 0 and **7 px** on compact levels, always smaller than the module gap. The Shortcuts heading is removed entirely (no deck-head
height; deck starts at the module slot directly, accessible `list
"Shortcuts"` role). Boxed rows use `shelf_row_h = max(56, body+small+2)`
(device 57, golden 56); box heights 1/2/3 rows are 61/120/179 px device
(60/118/176 px golden). The Shortcuts Boxed grid uses a compact interior row
height `32 + 2 + small_lh + 4` inside one 2 px rounded paper box with 2 px
internal dividers, so the module total shrinks by 2/14 px on device and
4/18 px on goldens for 1/2 rows (unboxed tile height remains `max(64,
32 + 2 + small_lh + 10)`). Shortcuts rows scroll whenever measured content
exceeds the viewport (8 rows fit at reference fonts; >8 always scrolls).
Cover buffer cap is **5,432 B** for height 236 (`4 +
ceil((236*3/4)/8)*236`). Hero settings/Modules/Preview and the Shortcuts list
fit the 480×800 safe area in goldens and real captures.

Measured with `dsn test --peaks` (release build, 0.4.1 tree, 227 walks,
including `stress48` with 43 non-Library plugins + Library + the discovered
Reading Stats stub, cached icons and missing `cat-hashes`, plus snapshot cache
fixtures): `heap_peak = 37,432 B` of `heap!(41216)` (+10%), `stack_peak =
5,620 B` of `stack!(6400)` (+14%); both multiples of 256 and within
peak+10%..+50%. Current `dsn report` measures asks **221,632 B** and code
**168,536 B**, matching the updated `Cargo.toml` budget (`asks = 221632`,
`code = 168536`, `heap_peak = 37432`, `stack_peak = 5620`, slack 256 B), with
`APP_MEM=266240` (260 KiB link cap; PSRAM ceiling 4 MiB) and `stack!(6400)`
matching `.cargo/config.toml` `APP_STACK=6400`. Release `app.bin` is
**173,668 B**, card 174,068 B, manifest 0.4.1 (400 B source `app.json`). The
0.1.0 QA Round 12 historical image was `158,612 B`; the 0.2.0 split removed
the built-in Stats views/cover code. The 0.4.1 screen suite is **227 walks
over 147 480×800 goldens** (`tests/golden/bento-home/`, 147 PNG + 147
`.elements`); obsolete built-in
Stats-screen walks/goldens and stale `stats.png`/`device-stats-*.png` were
removed and not re-added. `overflow` stores an old/corrupt record with 12 visible entries to
exercise deterministic trim + persist; `home-strip-focus`/`home-tab-focus`/
`home-tab-focus-inactive` cover keyboard focus on the unified strip and
segmented shelf tabs; `home-large-stats` covers 123-day streak and duration
formatting; `long-titles` covers long title/progress bounds;
`shelves-two`/`shelves-one`/`shelves-none` cover boxed list 2/1/0 row reserves
and stable Shortcuts; shelf-tab persistence fixtures (`shelf-recent`,
`shelf-pinned`, `library-unavailable-pinned`, `empty-library-pinned`,
`save-fail`) cover cold reload and fallbacks; Preview/rename walks cover the
third level, label sidecar, reset/cancel/write-fail/corrupt/migration paths and
omitted end arrows; the 0.4.0 availability walks cover the discovered
Reading Stats entry/glyph, launch via tile and pulse strip, `no-reading-stats`
absence and `probe-fail-pulse-stats` non-interactive pulse text/strip, plus
`no-library` module/Customize/Preview/reorder and `corrupt-library` degraded
module behavior. The rest of this README's
QA/timing/demo tables are historical 0.1.0 records unless marked current.

Startup has two paths. `Home::new` reads settings/clock/status (the cold
firmware battery read is ~84 ms), then looks for the app-folder startup
snapshot `core.cache` (`BHCS` v1, see data formats below). With a valid
snapshot it applies the cached core (discovery, dashboard/current/shelves,
recents-derived fields and the pulse-strip stats projection), keeps the hero
cover (`load_home_cover`, 236 px) and visible icon cache loads synchronous,
and returns the cached Home as the **first frame** quickly. After that frame
XPUI's settle `tick` runs the fresh check: `discover_plugins` + `load_dashboard`
+ `load_stats` are loaded from real sources and encoded to the same canonical
snapshot projection; if equal, `tick` returns no message so XPUI does not
repaint or refresh; if different, one `RefreshCore` update applies fresh
state, reloads a changed cover/icons synchronously, rewrites the snapshot and
repaints once. Settings/labels are always re-read and merged into the cached
discovery projection, so their changes are not stale. Without a valid snapshot
(missing, wrong magic/version, corrupt checksum, truncated/trailing/over-limit,
or a state too large for the 12 KiB cap) startup keeps the existing synchronous
complete load before first paint (`LoadCore`, `LoadStats`, `LoadCover`,
`PrepareIcons`) and writes a fresh snapshot. Fresh state equal to the cached
snapshot does not rewrite the file. A failed stage still degrades and never
loops.

The historical 0.1.0 QA timing table below was measured on the older
synchronous-only build (132 px hero); current snapshot-cache measurements are
in **Startup snapshot cache (0.3.0, current)** below.

Measured on eink-qemu (guest log timestamps, DessenApp entry → display commit
/ final DRF completion; 480×800 X4 Pro firmware, `--sleep off`, same cards):

| Path | QA Round 12 final 158,612 B build (display / final) |
|---|---|
| Cold warmed card (full log parse, cache write; 2 runs identical) | **611 / 1,133 ms** |
| Cold with matching `stats.cache` (2 runs identical) | **525 / 1,046 ms** |
| Return from reader (reader log unchanged, cache hit) | **442 / 1,841 ms** |
| Return from reader (real session appended, `secs:15`) | **486 / 1,884 ms** |
| Return from Library plugin | **441 / 963 ms** |
| First-use cold cover+icons (`card-raw.img`, 2 runs identical) | **1,149 / 1,670 ms** |

All QA Round 12 runs paint one final Home frame after DessenApp entry with one
DRF refresh (cold boot totals splash + logo + final Home: 3 frames, 2 panel
refreshes), no skeleton/blank/stale frame, and immediate taps work. QA Round 12
verified the final 158,612 B build **READY FOR DEVICE INSTALL/DOCS** — 12/12
PRD criteria PASS, 0 FAIL, 0 BLOCKED — with all 42 real 480×800 device captures
refreshed from that build (27 changed, 15 pixel-identical; four golden PNGs
untouched); startup timings above are from that run (max 12,565,540
instructions). Physical install and hardware-only checks remain with the lead.

- **Fixed floor:** the single UC8279 full refresh costs ~1,328 ms and
  Dessen/XPUI init before the plugin is ~58 ms, so ~1.39 s is outside Home.
  The remaining reader-return path after this pass: plugin load ~305 ms
  (discovery 49, CAT3/recents dashboard 154, reading stats 41 on cache hit or
  85 when extending one appended line, cover 20, icons 27, settings/clock 2),
  first-frame render ~56 ms, panel refresh ~1,329 ms. Before: plugin load
  ~640 ms (discovery 124, dashboard 256, stats 196 full parse, cover 20, icons
  28), render ~139 ms, init ~57 ms, refresh ~1,328 ms.
- **What changed:** JSON string decoding reserves once and borrows unescaped
  keys (full log parse 182 → ~72 ms); incremental `stats.cache` avoids reparse
  (cache hit 41 ms vs 127 ms full parse+write; appended line extend+write
  85 ms); discovery reads a 513 B manifest scratch first and allocates the
  8 KiB cap only for larger manifests, starts with 1 KiB root listings
  (retrying 8 KiB only on `DSN_ERR_TOO_BIG`), reserves only 4 plugin slots up
  front and reuses one manifest buffer; CAT3 `deleted`/`pins`/recents use the
  always-allocated 1,600 B slot buffer first (16,448/10,752 B caps only on
  overflow), current/Recent progress reuses the live percent already returned
  by `dsn_recents` (Home only calls `dsn_book_progress` for pins/other paths
  not covered by recents), and already probed recents supply existence results
  for matching pins/added rows
  (adaptively removing ~20 KB of startup heap); Home renders rounded 2 px
  outlines as two native solid fills and uses direct raw text draws where a
  width was already measured (render 131 → 47 ms). All bounded validation
  (manifests, DSN1 header/entry/EOF, CAT3, probes) is unchanged and shipped
  startup remains one paint / one refresh.
- The inspect-only `.boot-hold` marker keeps the neutral `SkeletonView` (real
  structured status/header, placeholder shapes and “Loading...”, no
  empty-state claims) for the `home-skeleton` walk, and `.stage-hold` stops
  after LoadCore so the `home-loading` walk verifies the partial frame's
  controls and captures its golden; inspect-only blank coalescing remains
  available as a test fallback.

### Startup snapshot cache (0.3.0, current)

The shipped snapshot path paints a cached Home first, then self-corrects from
fresh sources after that frame:

| Step | What happens | XPUI/panel behavior |
|---|---|---|
| `Home::new` with valid `core.cache` | Read bounded app-folder file, validate `BHCS` v1 magic/version/payload length/FNV-1a-64 checksum, decode fallible bounded projection, merge today's settings + labels, load cover/icons synchronously, set `fresh_pending` one-shot latch | First `render` + `dsn_refresh()` paint cached Home |
| First `settle` tick | Resolve fresh discovery/dashboard/stats, encode same canonical bytes, compare fingerprint with cached snapshot | Equal: `tick` returns `None`; no message, no `render_if_dirty`, no second refresh |
| Fresh differs | Return `Msg::RefreshCore(Box<FreshCore>)`; `update` applies fresh state (reloading cover/icons synchronously where changed), rewrites snapshot, clears latch | XPUI dispatches once, repaints once; settle flushes one second refresh |
| Missing/invalid/oversize snapshot | Existing synchronous full load before first paint; encode+write fresh snapshot (inspect probe verifies readback) | One first frame/refresh |

Measured on eink-qemu, matched warmed reader-return flow, same
`/tmp/opencode/bh-return/card.img` copy + script (`/tmp/opencode/bh-compare/`,
X4 Pro firmware, `--sleep off`):

| Metric | Baseline (old app, 156,724 B) | New snapshot build (173,724 B) | Change |
|---|---:|---:|---:|
| `DessenApp` entry → first `displayBuffer` | **557 ms** | **352 ms** | **−205 ms (−37%)** |
| `DessenApp` entry → DRF complete | **1,955 ms** | **1,751 ms** | **−204 ms (−10%)** |
| `press:home` → DRF complete | **2,377 ms** | **2,182 ms** | **−195 ms (−8%)** |
| Post-frame fresh check | none (old synchronous path) | runs after first refresh; state equal → **no second displayBuffer/DRF**, final pixels identical (`15e354…`) | no redraw when equal |

The full refresh floor (~1,328 ms) is still firmware panel time. The duplicate
progress fix is visible in the same logs: baseline return startup emits 5
`[HOME] progress.bin` failure lines (3 from `dsn_recents` + 2 duplicate Home
lookups); the new return emits 0 during cached startup and 3 during the fresh
check (recents only). **Tradeoff/caveat:** because XPUI runs the initial paint
and `dsn_refresh()` before the settle tick, the fresh check runs after the
first refresh. If fresh state differs (for example a reading session/progress
or Library change since the snapshot), the required correction repaints once
and adds one more panel refresh, so a changed return can settle later than the
baseline single-frame path; equal state avoids that redraw. The cache is a
self-correcting first-frame optimization, not a replacement for always loading
fresh state.

## Architecture and data sources

Bento Home is one plugin folder with a plugin-local Cargo workspace (`.`,
`tests/unit`). It consumes the two repo-root shared crates as path dependencies
(`../../crates/dessen-data`, `../../crates/dessen-ui`); source builds/tests require
the repo checkout, while a built `build/plugin/bento-home/` card folder stays
self-contained. `src/` separates the pure logic that can be host-tested
(`text`, `layout`, `settings`, `discovery`, `entries`, `icon`, `adapter`,
`snapshot`) from the device edge (`device`, all `xpui_dessen::system` calls), the shared crates,
and the XPUI screens/views (`screen`, `views`, `status_bar`, now a thin wrapper
around `dessen_ui::status`). Reading Stats moved to the standalone
`bento-stats/` plugin (own workspace, shared crates, host tests and dsn
scenarios); Bento's `views.rs` keeps `StatsState` for the pulse strip. `tests/unit`
compiles plain modules by `#[path]`; the `inspect` feature only adds test
descriptions and test hooks and is never shipped.

The repo-root `crates/dessen-data` (`dessen-data`, `no_std` + `alloc`) owns the
pure shared formats: `library` (CAT3 `catalog-meta`, 1,600 B slots,
recent-order stream, `cat-hashes`, `pins`, `deleted`), `reading` (2 KiB
streaming session-log parser, shared callback-driven
`load_stats_with_cache` BTS1 v2 cache orchestration (2,062 B, all-time
`total_seconds`), day/streak/week math, packed 371-day `ReadingDays` heat
ring, Books / Books' worth approximations),
`json` (bounded
scanner/string-array decoder plus `json::stream` ranged-read parser), and
neutral `hash`/`fmt` helpers. It is standalone (own Cargo.toml/Cargo.lock,
`.cargo/config.toml` with `target = "host-tuple"`, `rust-toolchain.toml`), has
28 host unit tests plus `tests/library_guard.rs` over copied fabricated fixture
bytes (`tests/fixtures/`, written by `tools/gen_fixtures.py` to
`../../crates/dessen-data/tests/fixtures/`), and is now consumed by Bento Home,
Reading Stats, Library (CAT3/recents/pins parsers, `push_u32`, byte guard) and
Firmware (`json::stream`). `crates/dessen-ui` (`dessen-ui`, 17 unit
tests) supplies the shared UI primitives Bento adopted: status strip
(Ubuntu 8 masks/geometry/charging/unknown), shared Bento-style header,
segmented pill tabs (dynamic count/direction), generic built-in glyphs
(including the compact 12 px finished checkmark) with attribution, and
text/date/duration helpers; the dead plugin-local `status_font` shim was
removed; current tree has 227 Bento walks and 33 Reading Stats walks / 18
goldens, and Reading Stats also consumes the shared header/status/tabs/glyph
helpers. Also standalone with its own lock/config/toolchain;
source builds need the sibling crates. CAT3 v3 is frozen: a format bump must
change the crate and both consumers (Home rejects mismatches and falls back;
Library rebuilds its cache). Historical PRD/TECH-SPEC/QA documents under `docs/`
remain frozen snapshots mentioning the old plugin-local crate path; current
code uses the repo-root crates above.

| Data / source | Use | Access and limits |
|---|---|---|
| Library plugin folder (`catalog-meta`, `cat-rec-<n>`, `cat-recent-desc`, `cat-hashes`, `pins`, `deleted`) | New / Recent / Pinned series, shelf rows and deleted tombstones | Read-only ranged streaming; only when the Library plugin's `app.bin` passes DSN1 validation and `catalog-meta` is exactly 32 B `CAT3` v3 with no `cat-rebuild`; never writes, prunes or scans Library files; missing/corrupt cache with valid plugin → **Library data unavailable** and firmware recents fallback; absent/invalid plugin → Library module effectively hidden (persisted bit kept), shortcut falls back to native `DSN_HOME_LIBRARY=1` |
| Firmware `dsn_recents`, `dsn_book_progress`, `dsn_book_cover` | Recently-opened current book, Recent shelf fallback, progress, cover | Opened recents only for "Now reading"; cover is 88×132 clipped in the hero and Preview (the standalone Reading Stats plugin has no cover strip); `dsn_book_cover` is a firmware API that may extract the current EPUB and cache a thumbnail under `/.crosspoint` (Home's own code does no EPUB/OPF/card walk) |
| `/.crosspoint/reading_sessions.jsonl` | Home reading-pulse strip (shared with the standalone Reading Stats plugin) | Streamed in 2 KiB chunks with bounded memory through `dessen_data::reading::load_stats_with_cache`; no whole-log load; append-only incremental `stats.cache` in Home's app folder keyed by offset/prefix/tail hashes + clock day, full-stream fallback on any mismatch/corruption; the log is never written; full Stats screen/calendar reading-days grid live in `bento-stats/` |
| Plugin roots `/.crosspoint/plugins`, `/plugins`, `/.plugins` | Optional shortcuts, icons and device catalog entries | Bounded discovery (64 dirs/root, 96 total, 43 candidates); manifest and `device.json` each ≤ 8 KiB, manifest ≤ 8 known `requires` tokens; DSN1 RV32IM validation or valid `device.json` `browse.url` catalog; catalog launch opens the native Plugins picker after a bounded re-probe; icons lazily converted to a 32×32 1-bit BMP cache |
| `dsn_clock`, battery/status | Header date/greeting, native-matched status bar, Home pulse day math (standalone Reading Stats plugin has its own **Device date unavailable** state) | Invalid clock anchors Home pulse day math to the newest valid session day with a blank status time; status bar is 24 h Ubuntu 8 time + right-aligned percent + 16×12 outline/nub glyph with charging bolt on external power (hidden when unknown); no Wi-Fi/storage/extra indicators |
| App folder from `dsn_fs_app_dir` (`settings.a`/`settings.b`, `labels.a`/`labels.b`, `ic-<16hex>.bmp`, `stats.cache`, `core.cache`) | Layout/label persistence, icon cache, incremental stats tally, startup snapshot | Only files Home writes (plus the firmware's own cover thumbnail cache): `BENT` v1 A/B layout records plus `BNLB` v1 A/B labels sidecar (≤1,988 B, keyed by entry id hash, 32 B labels) written immediately on change; icon cache keyed by folder + manifest id + version + icon name (no mtime); `BTS1` checksummed `stats.cache` rewritten only when the log offset advances; `BHCS` v1 `core.cache` (≤12 KiB, single file, FNV-1a-64 checksum) rewritten only when missing/invalid or fresh state differs from cached state |

**Privacy:** Bento Home is fully offline — no network calls, accounts,
telemetry or analytics. It reads only the local card paths above and writes
only its own app-folder layout record, label sidecar, icon cache, incremental
`stats.cache` and startup snapshot `core.cache`. It never modifies Library
plugin files, `pins`/`deleted`, the
reading log, firmware recents or firmware settings. All test fixtures, EPUBs, book titles and authors used by tests,
screenshots and the demo video are fabricated; no real user data ships in the
plugin.

## Data formats, caps and known limitations

- **Caps:** MAX_ENTRIES 48 (record 48), ≤ 32 pins/deleted paths each
  (16,448 B list buffers), 10 recents (10,752 B buffer), Library catalogue
  `book_count` u16 (max 65,535), slot 1,600 B (8 per 12,800 B shard),
  manifest ≤ 8,192 B and `device.json` ≤ 8,192 B with ≤ 8 known `requires`
  tokens, 8 visible shortcuts of up to 48 retained entries, custom shortcut
  labels ≤ 32 UTF-8 bytes (≤ 48 labels; sidecar ≤ 1,988 B), discovery ≤ 64 dirs
  per root / 96 total / 43 plugin candidates, manifest/device first read 513 B
  then full 8 KiB cap only when needed, icon cache read ≤ 2 KiB and decoded ≤ 32×32 /
  ≤ 132 B, reading log lines ≤ 512 B (firmware max) with torn last line
  ignored, Stats completion dedupe 64 docs (`About 64+ books`), 371-day ring
  (53 weeks), `stats.cache` fixed 2,062 B (BTS1 v2 + FNV-1a-64 checksum, 32 B
  prefix/tail fingerprints, clock-day tag, saturating all-time total_seconds),
  startup snapshot `core.cache` ≤ 12 KiB (BHCS v1 + payload length + FNV-1a-64
  checksum; bounded 43 candidates, 3 shelf rows each, strings ≤ 512 B; larger
  states skip caching and fall back to the synchronous load).
- **Shared data crate:** the pure CAT3/reading parsers live in repo-root
  `crates/dessen-data` (`dessen-data`) with its own copied fabricated guard
  fixtures; Library and Firmware adopted the same crate (see
  [Architecture and data sources](#architecture-and-data-sources)). CAT3 v3 is
  frozen; a format bump must change the crate and both consumers (Home rejects
  mismatches and falls back; Library rebuilds).
- **No native index:** `library.idx` (CLX1) is never parsed; only the Library
  plugin's CAT3 cache/orders/slots/pins/deleted and firmware `dsn_recents` /
  `dsn_book_progress` / `dsn_book_cover` are read.
- **Platform scope:** requires PSRAM; non-PSRAM boards are unsupported and
  cannot give the plugin enough memory. The firmware Home Launcher picker and
  direct `dsn_open_app` do not enforce manifest `requires`; Home filters its
  own discovered plugin entries (`psram`, `touch`, `buttons` against board
  facts), which is the enforcement point for this MVP.
- **Stale Library cache & icons:** no mtime/stat API, so same-path replaced
  books or updated caches/icons appear as cached until Library Refresh /
  plugin version-or-icon change; Home never triggers a Library scan, shows a
  valid-but-stale cache as-is, and does not prune stale icon cache files.
- **Stats cache assumptions:** the reading log is append-only; validation
  checks cached offset/prefix/tail hashes and the clock day (no mtime). A
  same-length edit preserving the first/last 32 B could be missed; clock/date
  changes, truncation, corruption or read errors fall back to a full parse.
  Empty/unavailable logs write no cache; cache writes go only to Home's app
  folder and failures are ignored.
- **Startup snapshot `core.cache` (BHCS v1):** app-folder single-file cache
  with `BHCS` magic, version byte 1, little-endian u16 payload length,
  bounded payload (discovery candidate projection; current book + Added/
  Recent/Pinned rows + `library_ready`; pulse stats variant + streak/today/
  week minutes + `stats_loaded`) and trailing FNV-1a-64 checksum. It does not
  store settings/labels/entries (rebuilt from today's sidecars), icon images,
  cover bitmap, full `ReadingSummary` fields unused by the pulse strip, or
  Library/CAT3 source files. Decode rejects wrong magic/version/length,
  bad checksum, trailing/truncated data, invalid enums/bools, > 43 candidates,
  > 3 rows/shelf, strings > 512 B, and encoded bytes > 12 KiB; any failure or
  write failure falls back to the existing synchronous full load and rewrites
  a fresh snapshot. There is no mtime-based invalidation: every valid-snapshot
  launch still loads fresh discovery/dashboard/stats after the cached first
  frame, and stale cached data can be visible only until that post-frame check
  corrects it (with one repaint/refresh when it differs). A single in-place
  write can be torn on power loss; the checksum rejects it and the next launch
  rebuilds. Inspect-only markers `.snapshot-hold` freezes the cached first
  frame and `.snapshot-probe` reports miss/pending/hold/equal/changed/recovered
  on a non-interactive image element for scenario checks.
- **Launch guarantee (post-probe firmware fallback):** pre-launch
  probe/validation is best-effort; after a passed probe firmware OOM, race,
  corrupt target or bad instruction stream can still leave Home to built-in
  Home without an inline notice. Opening any external target ends Home and
  cold-starts it on return.
- **Cover side effect:** firmware `dsn_book_cover` extracts current-book
  EPUB/OPF metadata and caches a thumbnail under `/.crosspoint` (exception;
  Home's own code does no EPUB/OPF/card walk and no Library writes).
- **Stats date unavailable:** the standalone Reading Stats plugin renders
  **Device date unavailable** when the clock is unset (its inspect `.no-clock`
  walk covers the golden; the dsn host clock is otherwise fixed at
  2025-11-24 16:00 UTC); Bento Home's own pulse uses neutral dash/duration
  states from the shared summary.
- **Test-only probe-failure hook:** the `inspect` test build (feature
  `inspect`, never shipped) makes the pre-launch probe fail for targets named
  by lines in `/app/.launch-fail` (entry id or book path). This gives a
  deterministic golden for the inline “Couldn't open …” notice; shipped builds
  compile the hook out. Real removal-between-load-and-tap is verified in
  emulator QA.
- **Status bar (native Home parity):** CrossPoint's built-in Home capture on
  the same X4 Pro eink-qemu firmware/theme measured clock ink x30..68 y14..25,
  percent x396..427 y14..25, glyph body x433..448 + nub x449..450 y14..25
  (16×12 + 2×6 nub, 4 px label gap, Ubuntu 8 `SMALL_FONT_ID` label at 12 px
  ink). Bento's embedded Ubuntu 8 status glyphs and native battery glyph
  land on the same panel coordinates on Home/Customize/Preview/skeleton; its
  pixel sets match native Home exactly at 16:00 + 80%, 7% charging and 100%
  charging (545/458/577 ink pixels). Solid black/white only; unknown battery
  hides percent and glyph (no fake 0%); unset clock leaves time blank; 100%
  label + glyph fit the right edge. No Wi-Fi, IP or storage indicators exist.
- **Skeleton/loading:** with a valid startup snapshot (`core.cache`) the
  first frame is the cached complete Home (cover/icons still loaded
  synchronously), then the fresh check runs after it; without one, shipped
  builds load all startup data before the first paint (one refresh, no
  skeleton/loading flash). The neutral `SkeletonView` (status/header +
  placeholder shapes + “Loading...”, no empty-state claims or zero counts) is
  retained for the inspect-only `.boot-hold` `home-skeleton` walk,
  `.stage-hold` pauses after LoadCore for the `home-loading` partial-frame
  golden/check walk, and `.snapshot-hold` holds a valid cached first frame
  without the fresh check for the `snapshot-hold` golden. A failed stage still
  degrades without loops.
- **Hardware-only checks:** ghosting/flicker of large black tiles on the real
  X4 Pro panel, real 2-grey cover/icon dither legibility, write-failure
  notice/power-loss A/B resilience on real FAT, non-PSRAM/`requires` filtering,
  post-probe firmware fallback, and physical Confirm/Back keys (the X4 Pro
  hardware has no dedicated Confirm/Back pins) remain hardware checks; see
  [Emulator and hardware QA](#emulator-and-hardware-qa) and
  [`docs/QA-REPORT.md`](docs/QA-REPORT.md).

## Tests and development

Fabricated fixtures and `bento-home.png` are generated by
`python3 tools/gen_fixtures.py` (never ship fixture data; tests only). The
fixtures cover: `full` (opened current book, recents, CAT3 cache with
series/added/pinned/valid hashes and a deleted tombstone, valid DSN1 plugin
apps + icons, reading log with completions/progress), `added-only`, `no-book`,
`read-current`, `no-library`, `empty-library`, `corrupt-library`,
`library-newer`, `library-rebuild`, `library-hashes-missing`,
`library-hashes-short`, `deleted-recents`, `corrupt-order`, `missing-target`,
`app-corrupt`, `manifests-bad`, `requires-filter`, `overflow` (12 entries),
`icons-bad`, `stress48` (43 non-Library plugins + Library, cached 32×32 icons
mixed with rejected wide/tall cached BMPs and invalid sources, missing
`cat-hashes`), `loading` (inspect-only `.stage-hold` after LoadCore),
`skeleton` (inspect-only `.boot-hold` before LoadCore), `probe-fail`,
`save-fail`, `saved-reordered`, `saved-fewer`, `saved-minimal`,
`saved-corrupt`, `stale-library`, `no-sessions`, `empty-sessions`,
`corrupt-sessions`, `session-books-worth`, `long-log` (1,050 sessions),
`series-labels` (indexed series, `Standalone` omitted, already-marked series
and an overlong series/author truncation), `catalog-plugins` (manifest+icon
catalog, device-only catalog, app precedence, web/event-only, empty/non-string
URL, corrupt/oversize, quarantined), `catalog-persisted`, `catalog-probe-fail`
(inline launch notice), `shortcuts-3`/`shortcuts-4`/`shortcuts-5`/`shortcuts-6`/
`shortcuts-7` (one-row and balanced 3+2/3+3/4+3 layouts), `max-eight` (8 visible
+ hidden disabled optional, swap, re-enable), `large-stats` (123-day streak,
`5h 18m` duration formatting), `long-titles` (long shelf/hero titles with
37%/10% and finished-checkmark progress), `shelves-2`/`shelves-1`/`shelves-0`
(boxed list
2/1/0 row reserves), `shelf-recent`/`shelf-pinned`/
`library-unavailable-pinned`/`empty-library-pinned` (persisted shelf-tab
selection + empty/unavailable fallbacks), `renamed` (persisted custom
labels on fixed/optional/app/plugin entries incl. a long bold-ellipsis name),
`labels-corrupt` (corrupt label sidecars fall back to defaults),
`rename-cancel` (inspect-only `.cancel-input` marker exercises keyboard
cancel), `stats-cache-valid` (matching BTS1 cache), `stats-cache-append` (cache for the log prefix before its last
line, proving incremental append), `stats-cache-corrupt` (corrupt cache falls
back to full parse), plus the discovered standalone `reading-stats` plugin
stub in `full`/copied fixtures, `no-reading-stats` (absent plugin -> no
Reading Stats shortcut and non-interactive data-driven pulse with no
chevron/tap/focus/link or notice), and `probe-fail` also failing
`reading-stats` (shortcut still probes with notice; pulse non-interactive).
`tools/gen_fixtures.py` also writes the shared data crate's copied guard
fixtures under `../../crates/dessen-data/tests/fixtures/`. Do not edit goldens by
hand or raise the 1 px tolerance; open every changed golden PNG before
`dsn test --update`.

Run from `bento-home/` (source builds/tests require the repo checkout for the
sibling `../../crates/dessen-data` and `../../crates/dessen-ui` path deps; a built
`build/plugin/bento-home/` card folder is self-contained):

```sh
dsn check                          # 0 problems, 0 warnings
dsn build                          # release app.bin + build/plugin/bento-home/
dsn test                           # all 227 walks (checks, standards, 147 goldens)
dsn test --peaks                   # release heap/stack peaks
dsn report                         # bytes on card, memory, boards, largest code
dsn report --update-budget         # budget fields in Cargo.toml
dsn check --budget
cargo fmt --check
cargo clippy --release -- -D warnings
cargo clippy --release --features inspect -- -D warnings
(cd tests/unit && cargo test --locked && cargo clippy --all-targets --locked -- -D warnings && cargo fmt --check)
# Shared crates run with each crate folder as cwd (own host-tuple config/toolchain):
(cd ../../crates/dessen-data && cargo test --locked && cargo clippy --all-targets --locked -- -D warnings && cargo fmt --check)
(cd ../../crates/dessen-ui && cargo test --locked && cargo clippy --all-targets --locked -- -D warnings && cargo clippy --all-targets --locked --features inspect -- -D warnings && cargo fmt --check)
```

Current release gates (0.4.1 tree, 2027-01-02): `dsn check` 0 problems / 0
warnings; `dsn test` 227 walks, 0 failed (147 PNG + 147 `.elements` goldens);
`tests/unit` **72 passed**; `crates/dessen-data` **28 unit + 3 guard passed**;
`crates/dessen-ui` **17 unit passed**; standalone `reading-stats` 33 walks / 18
goldens and 12 unit tests; `cargo fmt --check` and clippy (release and inspect,
plugin/tests/shared crates) clean; fixture generator deterministic and fixture
tree unmutated by tests; shipped-binary scan clean (no inspect markers). Heap
peak 37,432 B of `heap!(41216)` (+10%), stack 5,620 B of `stack!(6400)`
(+14%); measured asks/code 221,632 B / 168,536 B match the updated Cargo
budget (`asks=221632`, `code=168536`, `heap_peak=37432`, `stack_peak=5620`,
slack 256 B); release `app.bin` 173,668 B, card 174,068 B. Independent eink-qemu QA in
[`docs/QA-REPORT.md`](docs/QA-REPORT.md) is the historical 0.1.0 Round 12
report on the 158,612 B build **READY FOR DEVICE INSTALL/DOCS** (12/12 PRD
criteria PASS, 0 FAIL, 0 BLOCKED; all 42 0.1.0 device captures); the 0.2.0
split updates tests/goldens/docs and awaits a fresh emulator/hardware
recapture for the bento-stats/reading-stats tile changes. Physical device
install and hardware-only checks remain with the lead.

The shared crates and `tests/unit` each have a local `.cargo/config.toml` with
`target = "host-tuple"` so running Cargo from inside them does not inherit the
plugin's riscv target/rustflags; the shared crates and `bento-home/` each pin
Rust 1.100.1 in `rust-toolchain.toml` and commit their `Cargo.lock`. There is
no root workspace: run shared-crate Cargo commands with the crate folder as cwd
(`cd ../../crates/dessen-data` / `cd ../../crates/dessen-ui` from here, or `cd
crates/...` from the repo root); do not use `--manifest-path crates/...` from
`bento-home/` or the repo root because Cargo reads `.cargo/config.toml` from
the current directory and would inherit the riscv target/flags. Repo CI
(`.github/workflows/test.yml`) runs the `library`, `firmware`, `bento-home`,
`reading-stats` matrix with the dessen-test action plus per-plugin format, clippy and unit
steps, and a `shared-crates` lint matrix over `dessen-data` and `dessen-ui`
(working-directory `crates/${{ matrix.crate }}`); releases use per-app
`<app>-v<version>` tags (or legacy `v<version>` when unique) in
`.github/workflows/release.yml`.

`tests/unit` includes the pure app modules by `#[path]` (text, layout,
settings, discovery, entries, icon, adapter) and covers CAT3 meta/slots/
orders/pins/deleted/hashes fallback (including 3-pin cap and early shard-scan
stop), series formatting (`Series · #N`, `Standalone`/empty omitted,
existing `· Book N` / `· #N` markers kept without duplication, long labels),
series enrichment on New/Recent/Pinned (including missing catalogue slots and a
long series), read marks (`ProgressMark` none/percent/finished checkmark),
reading-log
streaming/error classification/formulas/Books fallback/overflow/clock-invalid anchor, JSON escapes/malformed/bounded string
arrays, settings encode/decode/checksum/A-B/sanitize/corrupt plus BNLB label record
roundtrip/validation/migration, entry fixed(Settings/File Transfer)/
optional/merge/max-8 trim+re-enable/cap 48, custom-label apply/reset/cancel
fallback, omitted-end-arrow action geometry, greeting boundary hours
(0,4,5,11,12,17,18,20,21,23), discovery roots/priority/
quarantine/bounded manifests/device.json catalog parser/matrix/DSN1, icon
keys/BMP palette/rows and 32×32/132 B rejection cases, layout
compaction/scroll/cover crop/caps, Hero geometry (157×236 2:3 cover frame,
separator ending 8 px before the corner button, ≥8 px title/empty clearance
for all header states, compact empty layout, 2-line title height and one-line
hero series height,
arbitrary module order, module-row boundary arrows), Hero settings defaults v1
migration/v2 bits, module order permutations/reorder, Customize shortcut
default hidden/visibility toggle, hero title/series wrapping with ellipsis,
unified pulse-strip three-zone/dividers,
segmented shelf-tab pill/segment/hit geometry and
spacing/fits for standard/compacted/library-hidden metrics, BENT shelf-tab
roundtrip/compat/sanitize, duration formatting, and stack formatting buffers. The shared data crate runs its own
25 unit tests plus `tests/library_guard.rs` over copied fabricated CAT3 and
reading-log fixture bytes (no repo-root or `../library` paths); the shared UI
crate runs its 17 host unit tests. Screen walks
use fabricated fixtures only, with keys-only (`board=buttons`) and touch
(`board=touch`) walks, `pushed` Stats walks, golden 480×800 screens, and
`standards = taps actions`. Status checks assert `font=small ink_height=12`,
clock/percent side relations and `above` the Home/Stats header; Stats walks
also assert the `pushed` bar and `role=back` button on full/empty/worth and
other pushed states. `home-settings-focus` checks the focused Settings tile and
its white-on-black gear golden; other Home goldens cover the unfocused
black-on-paper gear and Customize's 28 px gear rows. Clock-invalid (no-date)
rendering remains unit-tested and emulator-verified rather than a golden walk
(the dsn host clock is fixed). `home-strip-focus` covers keyboard focus on the single unified reading-pulse
strip; `home-tab-focus` and `home-tab-focus-inactive` cover focus on the
active and inactive segmented shelf tabs (active remains the only black pill).

### Emulator and hardware QA

Historical QA captures and evidence below describe earlier builds before the
latest consistency/read-mark polish (`Added` tab label, `Book N` series format,
`Read` text); current UI uses New/Recent/Pinned, `#N` and the finished
checkmark, and QA is recapturing the images separately.

QA Round 12 verified the final 158,612 B build on real CrossPoint firmware in
eink-qemu: **QA Round 12 verdict READY FOR DEVICE INSTALL/DOCS — 12/12 PRD
acceptance criteria PASS, 0 FAIL, 0 BLOCKED** (one minor non-blocking long
catalog probe-notice ellipsis). The historical 0.1.0 device captures were
removed from `screenshots/` in 0.3.0; full historical evidence, commands and
residual notes remain in [`docs/QA-REPORT.md`](docs/QA-REPORT.md).
Covered on eink-qemu: boxed shelf list (one 2 px rounded outline, full-width
2 px rules, 3/2/1-row heights 179/120/61 px, 0-row 41 px honest message,
max-across reserve keeping Shortcuts fixed), plain title-line progress and
long-title ellipsis/clipping, no Shortcuts heading, equal 16/10 px module gaps,
segmented shelf/Customize tabs, 67 px strip with `WEEK` and clearances,
shelf-tab BENT byte-11 persistence across reader/Library/cold relaunch, Preview
and rename/BNLB paths, launcher selection and cold reboot, root Back no-op and
long-press escape, native Settings/Transfer/Explorer/Plugins, Library plugin
and book handoff/return, shelf book glyph and all-shelf series (including
truncated long series, Standalone omission and `#N`), native status parity,
stats-cache append/corruption/clock edge checks, Stats push/back and
empty/worth/no-date/long-log states, Customize tabs/toggles/reorder persistence
A/B, balanced shortcut grid/max-8 disabled toggle/Files/Plugins optional
toggles, device.json catalog shortcuts and native Plugins picker launch,
88×132/64×96 covers (clipped 3:4 + coverless placeholder), icon
conversion/fallback, live probe failures (removed Library/book/catalog between
load and tap), strict 2-level ink/paper screens, and one final Home frame /
one DRF refresh startup timing (table above). Physical device install and
hardware-only checks remain with the lead.

Local eink-qemu verification of the 144,996 B status/Stats build (same
CrossPoint firmware/theme/card, RoundedRaff, `--rtc 2025-11-24T16:00:00`,
fabricated fixtures) confirms the user-reported fixes: built-in Home and Bento
Home status pixels are **identical** (545 ink pixels at 16:00 + 80%, 458 at
7% + charging bolt, 577 at 100%), with ink rows y14..25 and right battery edge
x450; Stats draws the same 545 status pixels at the top, its header row
below with back arrow + "Reading stats" + rule, and tapping the new back
target (panel 42,62) returns to a pixel-identical Home; the RTC-1970 no-date
capture shows a blank clock slot, matching battery, the **Device date
unavailable** note and fits y14..788. All 71 goldens for the status/Stats
change were updated and inspected; the gear change later brought the suite to
72 goldens/124 walks, the combined Shortcuts/catalog update to 88 goldens/143
walks, and the reading-pulse alignment update to 89 goldens/145 walks.

Local eink-qemu verification of the prior 145,132 B gear build confirmed the
Settings tile uses CrossPoint's canonical 32×32 `icon_settings_32` gear:
unfocused 283 ink pixels / 741 paper pixels (0 mismatches), focused exact
white-on-black inversion (283 white pixels on black, 0 mismatches; 2-level ink
only, no dither), and the Customize Shortcuts row uses the same gear at 28 px.
The prior 146,996 B combined build was verified on 480×800 eink-qemu captures
over the fabricated full fixture card with real Plugin Hub `device.json` and a
fixture catalog: live shortcut counts N=3..8 rendered one-row N=3/4 and
balanced 3+2, 3+3, 4+3, 4+4 rows with equal full-width tiles and no clipped
labels (N=1 is unreachable live because the 2 fixed shortcuts are always visible;
the layout unit test covers N=1..8 arithmetic); max-8 Customize showed
the dashed disabled unchecked optional and the "Maximum 8 shortcuts" hint with
no clipped count (device fallback "5 of 8 shown"), a disabled tap was
pixel-identical, and hiding one visible optional re-enabled it with "Up to 8
shortcuts"; toggling Files off left a balanced 7-shortcut Home with Files
hidden; the Plugin Hub and Catalog One catalog tiles opened CrossPoint's native
Plugins picker (Plugin Hub v0.1.18 listed).

The prior 147,064 B build was verified with a real 480×800 eink-qemu capture
at the fixture clock (`--rtc 2025-11-24T16:00:00`): Home showed “4 days streak”,
“45 min today” and “45 min this week” with no clipping, streak tile = first
column, pulse tile = columns 2+3. Pixel scan of the capture (content box
x27..452, 426 px wide) measured the same border x=165 for streak.right and
Added.right, x=170 for pulse.left and Recent.left, and x=452 for pulse.right
and Pinned.right; columns are c=139 px with the 1 px integer remainder in the
pulse/third column (streak 139 px, 4 px gap, pulse 283 px). The layout unit
test asserts `c=(content_w-2*gap)/3`, pulse=`2*c+gap+remainder`, and exact
right/left alignment for 440 px golden metrics (c=144, pulse=292) and 426 px
standard/compacted metrics plus library-hidden layouts. All 89 goldens were
opened and inspected (54 changed reading-pulse PNGs plus the new focused-pulse
golden). The historical `screenshots/device-*.png` set was removed in 0.3.0.

Local 480×800 eink-qemu captures of the prior 157,240 B feedback build verify:
Customize's back arrow + "Customize" + Done header and full-width 56 px Preview
button; Shortcuts rows with only valid end arrows (first row pencil+Down, last
row pencil+Up, no dashed placeholders), optional Plugins checkbox, bold
"Firmwa..." ellipsis same weight as other tiles, max-8 disabled unchecked rows;
optional Plugins toggled off leaves a balanced 6-tile 3+3 Home with `4 of 5 optional shown`; Home Preview renders roomy
book/stats/library/shortcut slots with hidden optional dashed chips and hidden
modules as dashed explicit labels; persisted renamed `Books/Prefs/Send/Notes/
SuperLong...` labels on Home/Customize/Preview; native keyboard prompt "Rename
Books (blank = Library)", empty submit resets Library on Home; 23:51 shows "Good
night"; hardware Home gesture inside Customize leaves the screen pixel-identical
(confirmed hash match) while the header back arrow returns pixel-identical Home;
Stats screen and native Plugins/catalog picker remain intact. All changed/new
goldens for that build were opened and inspected (including the renamed-fixture
reset golden).

Local 480×800 eink-qemu captures of the prior 157,596 B unified-strip /
segmented-tabs + Customize-tabs + shelf-persistence build (QA Round 11;
superseded by the final 158,612 B build below) verified the D3+C+S2B design: Home normal (8 visible
shortcuts in two rows, three shelves, all modules) shows one 426 px-wide
outlined strip at pixel box x27..452, y275..332 (58 px tall) with two inset
2 px rules at x168..169 and x310..311 (three 142 px zones) and the right
chevron clear of `THIS WEEK`; the bold numeral + 26 px flame group is centered
in zone 1 with the flame slightly taller than the numeral; `45 min` today/week
fit centered in zones 2/3. The segmented shelf tab outer pill is x27..452,
y351..390 (40 px visual height inside the 56 px touch row y343..398) with
active inner `Added` pill x31..169 and ink border; segment boundaries sit
within 0–2 px of the strip's 1/3/2/3 rules after accounting for the 4 px outer
inset. Compact/degraded state (corrupt Library cache, level 1) fits the 56 px
strip; N=5 shows balanced 3+2 two-row shortcuts with breathing room; empty and unavailable stats show vector dashes + captions with
no fabricated numbers and no clipping; the 123-day / `5h 18m` fixture fits
zone 1/2/3 with no truncation; focused strip is solid black with white flame/
text/dividers/chevron; focused active segmented tab has a white inset ring and
focused inactive `Recent` has an ink inset ring while active `Added` stays the
only black pill; Preview mirrors the unified strip and segmented tabs without
overflow. Customize's Modules/Shortcuts tabs now use the same 40 px outer pill
and equal black/paper segments inside the 56 px touch row (device capture shows
Modules active and Shortcuts active states cleanly). Shelf-tab persistence was
verified on device: fixture cards cold-launch Recent/Pinned active, tapping
Recent persisted across emulator `reset` cold boot (pixel-identical Recent
active), and opening a book from Pinned Home then pressing Home returned with
Pinned still active; unavailable/empty shelf fixtures keep Pinned selected.
All changed/new goldens for that build were opened and inspected.

Local 480×800 eink-qemu captures of the final 158,612 B build (QA Round 12)
verify the shipped boxed-list / no-Shortcuts-heading / equal-gap /
title-line-progress fixes:

- **Boxed shelf list:** one 2 px rounded outline (radius 15) around each
  active shelf with full-width 2 px internal rules meeting both side borders
  (pixel scan y420..421 top border, dividers y479..480 and y538..539, bottom
  border y597..598; divider rows span x27..452 exactly, same 2 px thickness,
  no gaps/double joins). Device box heights: 3 rows **420..598 = 179 px**,
  2 rows **420..539 = 120 px**, 1 row **420..480 = 61 px** (old 3 separate row
  cards + 2 gaps = 191 px → **12 px rows saved**; plus 2 px tighter tabs-list
  gap and removed heading space). Rows keep ≥56 px touch targets (57 px
  device interior); sparse shelves draw only actual rows; all-zero shows the
  compact no-box message (41 px device); switching Added/Recent/Pinned keeps
  the first Shortcut tile top at the same y (e.g. 2-row 556..557, 1-row
  497..498). Selected row is solid black clipped by inner box corners with
  white glyph/text/plain progress; degraded `Library data unavailable` note
  remains above the box.
- **No Shortcuts heading:** Home/Preview show no visible `Shortcuts` text;
  the grid starts directly at its module slot; accessible `list "Shortcuts"`
  role and per-tile descriptions remain, and Customize's Shortcuts tab/row
  labels remain. Notices ("Some shortcuts omitted"/"Couldn't save layout")
  move to the Home header subline right-side.
- **Equal visual module gaps:** normal device capture: hero bottom border last
  ink y270 → strip top y287 = **16 px**; strip bottom last y353 → segmented
  shelf-tab pill top y370 = **16 px**; boxed list bottom last y598 → first
  shortcut tile top y615 = **16 px**. Compact degraded (Recent tab):
  hero bottom y260 → strip top y271 = **10 px**; strip bottom y337 → tab pill
  top y348 = **10 px**; boxed list bottom y603 → first shortcut tile top y614 =
  **10 px**. Tabs→boxed list visual gap is **10 px** normal (pill bottom y409
  → box top y420); the 56 px tab hit row ends 2 px above the box with no
  overlap. Layout totals: normal **764/788**, golden **740**, degraded Level 1
  **759/788** (all 3 shelf rows); compaction levels use equal 16/10/6 px gaps.
- **Plain title-line progress:** Recent/Pinned rows have no bordered pill;
  progress is bold plain text right-floating on the title line (device
  long-title capture row 1: title ink ends x374, `43%` ink x394..442 with
  8 px right padding to interior edge x450/border x451..452 → ~19 px clear gap;
  no overlap/clipping). Goldens/scenarios cover `37%`, `10%`, `Read`,
  `0/unknown none`, long titles on Added/Recent/Pinned and selected rows; unit
  tests assert measured-width reservation and 8 px title gap.
- **Fit/quality:** 67 px strip/`WEEK` captions preserved (device caption
  clearance unchanged); normal N=8, N=5, large stats, empty/unavailable,
  sparse 2/1/0 shelves, Preview, focused strip/selected row all fit with no
  clipping/grey/dither. Every changed/new golden was opened and inspected
  after `dsn test --update`; the final tree holds **118 PNG + 118 `.elements`**
  goldens, all **181 walks pass**, and **55 app unit + 25 dessen-data + 3
  guard + 17 dessen-ui tests** pass; QA Round 12 refreshed all 42
  `device-*.png` captures from this build (27 changed, 15 pixel-identical; four
  golden PNGs untouched). Later New/Recent/Pinned, `#N` series and checkmark
  polish keeps the updated goldens passing and targets current measured
  asks/code 202,208 B / 152,808 B within the unchanged budget.

Hardware-only checks still to run on a physical X4 Pro:

- Real panel ghosting/flicker of large black tiles and legibility of the
  firmware's 2-grey cover/icon dither (eink-qemu was run without ghosting).
- Write-failure notice on real FAT and power-loss/kill A/B resilience (covered
  by the inspect `save-fail` golden, unit tests and emulator persistence; not
  repeated on real hardware).
- Non-PSRAM/`requires` filtering (the X4 Pro satisfies `psram`/`touch`/
  `buttons`; host `requires-filter` walks cover it) and the documented
  post-probe firmware fallback to built-in Home (OOM/race/corrupt target).
- The physical X4 Pro has no dedicated Confirm/Back pins; Up/Down focus is
  verified on device, while Confirm/Back activation is covered by simulated
  `board=buttons` walks and touch/edge-swipe on the emulator.

Reproduction: build a card with `/plugins/bento-home/` plus real or sample
plugins, a Library CAT3 cache, books and a reading log; set
`/.crosspoint/settings.json` `"pluginsEnabled": 1` and `"uiTheme": 3`; launch
Bento Home as the Home Launcher. The inspect-only `.launch-fail` marker
(compiled out of shipped builds) gives the deterministic golden for the inline
“Couldn't open …” probe-failure notice; real removal-between-load-and-tap is
verified in the emulator QA report.

## Screenshots

Current 480×800 real eink-qemu device captures live in
[`screenshots/`](screenshots/) as `device-*.png` (boxed/unboxed Home with 37%
progress and cover, Hero settings, Customize Modules and reordered Preview,
Shortcuts settings/Customize on, empty Hero, Recent/Pinned shelves), paired
with the 0.3.0 use-case demo MP4. Golden renders in
[`tests/golden/bento-home/`](tests/golden/bento-home/) remain the host test
reference. The standalone Reading Stats golden screenshots are in
[`bento-stats/screenshots/`](../bento-stats/screenshots/).
See [`docs/QA-REPORT.md`](docs/QA-REPORT.md) for the historical Round 12 state
matrix and capture notes (updated with a 0.2.0 split addendum).

## Documentation

- [PRD](docs/PRD.md) — product requirements, states, acceptance criteria.
- [TECH-SPEC](docs/TECH-SPEC.md) — architecture, data formats, memory/layout
  and test plan.
- [SPEC-REVIEW](docs/SPEC-REVIEW.md) — independent technical specification
  review (Round 2 ACCEPT).
- [REVIEW](docs/REVIEW.md) — independent code review (Round 2 APPROVE).
- [QA-REPORT](docs/QA-REPORT.md) — historical QA Round 12 eink-qemu report on
  0.1.0 (READY,
  12/12 PRD criteria PASS, 0 FAIL/BLOCKED on the final 158,612 B build; all 42
  captures refreshed — 27 changed, 15 pixel-identical — with the four golden
  PNGs untouched); earlier Round 9 (147,064 B), Round 10 (157,240 B) and Round
  11 (157,596 B) were READY; the installed strip-fit 157,692 B build supplied
  physical feedback. One minor non-blocking long catalog probe-notice ellipsis
  on the 480 px header subline is documented; physical install and
  hardware-only residuals remain with the lead.

## License

MIT.
