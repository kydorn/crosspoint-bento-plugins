# Bento Apps mockups

480×800 e-ink design mockups for **Bento Apps** 0.1.1 (`plugins/bento-apps/`,
`org.example.bento-apps`) — design-only, no plugin code. Open
[`index.html`](index.html) in a browser for the full gallery (self-contained
HTML; open `index.html?screen=<id>` to show one 480×800 screen). PNG previews
are 2× captures (960×1600) in [`screenshots/`](screenshots/).

MVP is **update-only**: Bento Apps discovers all published Bento plugins
(including newly published ones), describes them on Plugin details, updates
installed plugins (single or Update all), and self-updates. Brand-new installs
are deferred to follow-up issue
[#9](https://github.com/kydorn/crosspoint-bento-plugins/issues/9) after
CrossPoint PR
[#4976](https://github.com/crosspoint-reader/crosspoint-reader/pull/4976)
(folder creation for `dsn_fetch_to_sd`) merges; not-installed plugins stay
under **Available** and details shows a non-interactive Plugin Hub hint card.

The tabbed root uses the shared Bento chrome from `crates/dessen-ui` (native
status strip, 56 px back/title/rule header, 20 px margins), the shared
segmented pill tabs (56 px row, 40 px outlined outer pill, 4 px inner inset;
active pill solid black with white text), the repo's real Bento plugin icons,
manifest descriptions and release versions, and the shared progress-modal
geometry. Icons display at 56×56 (cached 56×56 1-bit BMP from the 64×64
source); focused rows draw a 56×56 white tile (radius 8) behind the black
icon (no white-ink image runs/inversion; fallback glyph is black on the same
white tile); Plugin details draws the same 56 px icon centred in its 72 px
frame. Mockups are illustrative at 480×800 (e.g. content starts at 104 px in
CSS; the shared header computes 102 px). Older installed versions shown (e.g.
Library 0.5.10, Home 0.2.0, Stats 0.1.0) are fabricated for the update state.
Device-safe copy uses a drawn vector arrow glyph for visual version
transitions (logical/inspect strings keep ASCII `->`; no ASCII `->` or
Unicode arrow is painted on screen) and the full single-line hint
`Use Home > Plugins > Plugin Hub.`. Static product copy never ellipsizes;
only dynamic third-party plugin titles/descriptions may truncate when
genuinely too long.

**Tabbed root (0.1.1):** default launch is **Installed**, showing all
installed Bento plugins. Up-to-date subtitles are just the version (`0.6.0`);
updateable rows show the full `0.5.10 -> 0.6.0` transition drawn with the
shared vector arrow glyph plus a short non-interactive 2 px rounded-outline
**New** pill before the chevron (white outline/text on focused solid-black
rows, black outline/text on paper rows; never a separate tap target). The
short pill leaves width for the full transition and all Bento plugin names. **Updates** lists only pending updates with summary/checked status,
solid-black primary **Update all (N)** and per-tab footer; when none are
pending it shows an outlined paper **You are up to date** card (or **Nothing
to update** with zero installed) and a separate full-width solid-black
primary **Refresh** button (the sole content focus stop) beside the plain
header Refresh icon. **Available** lists published-but-not-installed plugins
with `Latest <version>` subtitles and no Install action, or an outlined **No
new Bento plugins** empty card. Root tabs switch by touch or Left/Right key
(horizontal swipes too); Up/Down navigate content, PageUp/PageDown and
vertical swipes page within the current tab, and tab switches reset page and
focus to the first actionable row/button. There are no root section captions.
The fixed bottom-right readout is per-tab `shown/total plugins` (hidden on
empty tabs/errors/details); the skeleton shows a right-aligned placeholder
bar and the shared tabs with Installed active.

Plugin details keeps plain shared Back (no black Back square) plus a plain
shared black trailing Refresh glyph on the white header (touch-only, no focus
background/tile; inspect focused="no"), aligned Up-to-date checkmark with
gap below the identity line, no redundant bottom status card, Open for
installed non-self (primary alone when up to date; outlined above Update when
update-available) and none for not-installed/self. Up-to-date identity version
copy is simplified to `Version 0.3.0`; update-available keeps `Installed
0.5.10 -> Latest 0.6.0` + `Update available`; not-installed keeps `Latest
0.2.0` + `Not installed`. Manual root/details Refresh/Retry uses the shared
indeterminate `ProgressModal` (`Checking` / `Bento Apps` / `Connecting to
Wi-Fi` then `Checking GitHub`). Back from details returns to the origin
tab/page/focus.

| Screen | PNG | What it shows |
|---|---|---|
| Installed tab (default) | [`screenshots/installed.png`](screenshots/installed.png) | Default Installed tab with 3 updateable rows (full `0.2.0 -> 0.3.0` transitions with vector arrow glyphs + outlined **New** pill, focused first row white-outline pill) and 2 up-to-date rows with plain version subtitles (`0.3.0`, `0.2.0`); per-tab `5/5 plugins` footer, no summary/Update all/captions. |
| Updates tab — pending updates | [`screenshots/updates.png`](screenshots/updates.png) | Updates tab with `3 updates available` / `Checked just now`, solid-black **Update all (3)**, three update rows with full `0.2.0 -> 0.3.0` transitions drawn with the vector arrow (no pill), focused first row, and `3/3 plugins` footer. |
| Updates tab — up to date | [`screenshots/updates-empty.png`](screenshots/updates-empty.png) | Outlined paper card with checkmark, **You are up to date** and `4 Bento plugins · checked just now`, then a separate solid-black primary **Refresh** button focused with inset white ring; header Refresh icon stays plain; no footer. |
| Available tab | [`screenshots/available.png`](screenshots/available.png) | Available tab with focused Bento Webnovels row (`Latest 0.2.0`) and `1/1 plugins` footer; no Install button; rows open details with the Plugin Hub hint. Empty Available shows **No new Bento plugins** / full `All published Bento plugins are installed` (no ellipsis). |
| No Bento plugins installed | [`screenshots/no-plugins.png`](screenshots/no-plugins.png) | Installed empty state: outlined paper card with **No Bento plugins installed** / `Use Home > Plugins > Plugin Hub.`, real tabs, no footer. Switch to Updates for **Nothing to update** + Refresh, or Available for the published list. |
| Loading skeleton (boot / cold) | [`screenshots/skeleton.png`](screenshots/skeleton.png) | First frame on every launch: real status/header/Back/Refresh, real shared tabs with Installed active, five Installed-layout row-card placeholders (no summary/Update all/captions) and right-aligned footer placeholder bar. |
| Progress modal — Update all | [`screenshots/progress-all.png`](screenshots/progress-all.png) | Shared `ProgressModal` over its scrim: `Updating · Plugin 1 of 3`, plugin title, Downloading stage, 42% outlined bar (illustrative mock value). |
| Progress modal — single plugin | [`screenshots/progress-single.png`](screenshots/progress-single.png) | Shared modal for a single plugin update started from Plugin details: eyebrow `Updating` without a step counter, Bento Library, Writing files stage, 92%. |
| Progress modal — manual check | [`screenshots/progress-check.png`](screenshots/progress-check.png) | Shared indeterminate modal for manual root/details Refresh/Retry: eyebrow `Checking`, title `Bento Apps`, stage `Connecting to Wi-Fi` (only if connecting) then `Checking GitHub`; closes on completion/failure. |
| Offline / error | [`screenshots/offline.png`](screenshots/offline.png) | No connection and no cached result: honest error card plus Retry; tabs hidden on full errors. Same layout serves network, rate-limit and response errors. |
| Plugins folder not found | [`screenshots/no-location.png`](screenshots/no-location.png) | Neither the usual CrossPoint plugin roots nor Bento Apps' own plugin folder can be read; names the usual paths and offers Retry; tabs hidden. |
| Plugin details — update available | [`screenshots/details-update.png`](screenshots/details-update.png) | Second-level details for Bento Library: plain Back + plain touch-only Refresh header, icon, title, `Installed 0.5.10 -> Latest 0.6.0` drawn with the vector arrow (logical inspect string keeps `->`), Update available status, manifest description, and stacked Open (outlined) + Update (solid primary, initially focused). |
| Plugin details — up to date | [`screenshots/details-up-to-date.png`](screenshots/details-up-to-date.png) | Details for current Bento Home: plain Back + plain touch-only Refresh header, simplified `Version 0.3.0` line, aligned checkmark Up to date status, description, and one full-width primary Open action (initially focused). |
| Plugin details — not installed | [`screenshots/details-available.png`](screenshots/details-available.png) | Details for discovered Bento Webnovels: plain Back + plain touch-only trailing Refresh, `Latest 0.2.0`, Not installed status, manifest description and a non-interactive Plugin Hub hint card; no Open/Update and no focus stop (installs deferred to issue #9). |

Release notes are not shown (manifest description only, plain text); see the
PRD.

**No-ellipsis rule:** static copy (tabs, buttons, pills/badges, captions,
footer/readout, hints, empty/error cards, notices, status/version lines,
modal labels/stages) must show in full at 480x800 with device metrics; only
dynamic/user data (third-party plugin titles/descriptions, books/authors)
may wrap or ellipsize when genuinely too long. Our own Bento plugin names are
our content and must never ellipsize. Fixed in 0.1.1: Installed rows show the
full installed→available transition with the **New** pill (D5) and the
Available empty card shows the full `All published Bento plugins are
installed` sentence (D6) with wrapped/centered fallback if needed.
