# Design brief — Home replacement for Xteink X4 Pro

You are designing a **Home-replacement dessen plugin** for the Xteink X4 Pro
(480×800 e-ink touchscreen), as a browser mockup only. No plugin code, no
changes outside `docs/design/mocks/home/designs/<your-id>/`.

**Selected proposal:** **Bento Home** (`docs/design/mocks/home/designs/b-bento/`) is the
sole active proposal; the showcase includes only active folders under
`docs/design/mocks/home/designs/` and excludes the internal `starter/` harness reference.

## What every proposal must show

Use fabricated books/authors/series/stats only (see `mocker/fixtures.js`).

1. **Current book** — title, series (from Library plugin), author, progress
   percent, progress bar, **and the shared The Glass Tide book cover**.
2. **Built-in library** — the home plugin owns the Recently Added, Recent and
   Pinned shelves (and current book) as built-in home modules, fed by the
   Library plugin catalogue (series/recents/pins; `library.idx` lacks series)
   as a data source, **not a UI switch**. The Library entry point opens the
   full Library plugin catalogue.
3. **Reading stats** — a built-in home screen computed from CrossPoint's
   `/.crosspoint/reading_sessions.jsonl` (streak, minutes, books finished,
   weekly bars), not a separate plugin app; its optional Reading Stats entry
   point and the stats strip open it.
4. **Native features** — Settings, File Transfer, File Explorer, Plugins.
5. **Agnostic entry points** — one launcher space links to plugin targets,
   built-in home screens, or native targets with the **same item shape and
   UI**: one uniform tile/row per entry with its own icon + label. No
   Native/Plugin grouping, labels, or kind badges. Optional entries include
   Library (Library plugin), Reading Stats (built-in home screen shortcut),
   and Sketchpad/Sudoku (sample plugin entries); all remain optional
   (`fixed: false`) and can be toggled. Four core native destinations
   (Settings, File Transfer, File Explorer, Plugins) are **fixed/mandatory**
   (`fixed: true`): customizers may reorder them but never hide them, so show
   them without a hide/show toggle (static/reorder-only row). Plugin icons come
   from each plugin's manifest (64×64 PNG beside `app.json`, black/white/two
   greys); the mock approximates them with distinct inline SVG icons
   (`HomeMocker.icon`). There is **no** system-library vs plugin-library mode
   and no source switch.
6. **Gear customizer** — a gear button inside the 480×800 screen manages home
   modules/widgets **and** entry-point visibility: optional modules/entries get
   uniform toggle rows (no kind badges); fixed entries and the fixed
   `entries` module are static/reorder-only rows and are never toggled off.
   Toggles must be stateful in the mock.
7. **Working interactions inside the 480×800 screen** — at least: open gear
   panel, toggle optional module visibility, show/hide optional entry points
   (library shelf tabs are strongly encouraged). External preview tabs are not
   enough; hotspots must be real controls inside the device.

## Hard constraints

- Logical screen exactly **480×800 CSS px**, no scrolling, no content overflow.
- Pure ink/paper e-ink look: **active/selected = solid black with white
  text/icons; unselected = white/paper with black text**. Outlined chips,
  2 px frames, bold type for secondary structure. **Never grey/dithered
  selection or scrims** (e-ink ghosting). See `library/screenshots/`.
- Touch targets (every button/hotspot) **≥ 56 px tall** — checker-enforced.
- Inline SVG or text icons only; no external assets, fonts, images or network.
  Must work under `file://` and a static server.
- **Current-book cover is mandatory:** show the shared "The Glass Tide" cover
  prominently wherever the current book appears, using the shared inline SVG
  (pure black/white, 2:3, 64–150 px wide; never recolour/filter it).

  ```html
  <!-- auto-filled by mocker.js; size with --cover-w (default 96px, 2:3) -->
  <span class="book-cover" data-cover="the-glass-tide" style="--cover-w:96px"></span>
  ```

  `.book-cover` adds a neutral 2 px frame (white on `.card--solid`); override
  its width/border/radius locally or use your own frame with
  `el.innerHTML = HomeMocker.cover("the-glass-tide")` (call
  `HomeMocker.mountCovers(el)` after inserting `[data-cover]` dynamically).
  Starter uses 78 px on the home card and 64 px on Stats.
- **Agnostic entry points, built-in library, no library mode:** render
  `fixtures.entries` (`{id,label,icon,hint,fixed?}`, **no `kind`**) as uniform
  entries; no Native/Plugin grouping or badges; no `data-library*`,
  `set-library`, "System library", "Our plugin library" or "Library source"
  copy — the checker rejects leftovers.
- **Fixed entries:** `settings`, `file-transfer`, `file-explorer` and
  `plugins` (the four core native destinations) have `fixed: true`; optional
  entries are `library` (Library plugin), `reading-stats` (built-in Reading
  Stats screen shortcut), `sketchpad` and `sudoku` (sample plugin entries),
  all `fixed: false`. Never render a hide/show toggle for
  a fixed entry (use a static/reorder-only row); `HomeMocker.setEntry` /
  `toggleEntry` ignore fixed ids, `data-entries-off` must not list fixed ids,
  and `HomeMocker.isFixedEntry(id)` reports the flag. The checker rejects
  fixed ids in `data-entries-off` or bound to `data-entry-toggle`.
- **Fixed modules:** `fixtures.modules` items are `{id,label,hint,fixed?}`;
  the `entries` module has `fixed: true` so mandatory entry points (incl.
  Plugins) always stay reachable. `book`, `stats-strip` and `library` are
  optional. Render the fixed `entries` module as a static “Always shown” row
  (no show/hide toggle); `HomeMocker.setModule(id, false)` / `toggleModule`
  ignore fixed module ids, `data-modules-off` must not list fixed modules, and
  `HomeMocker.isFixedModule(id)` reports the flag. The checker rejects fixed
  module ids in `data-modules-off` or bound to module toggles.
- **Agnostic entry points usage** (see `README.md` for full tables):

  ```html
  <!-- launcher tile, one uniform tile per fixtures.entries item, own icon -->
  <button type="button" class="tile entry-tile" data-action="select-row"
          data-entry-item="library">
    <span data-icon="library"></span><span>Library</span>
  </button>

  <!-- gear row for an optional entry: toggle + own icon + label, no kind badge -->
  <button type="button" class="toggle-row toggle-row--compact is-on" role="switch"
          aria-checked="true" data-action="toggle-entry" data-entry="library"
          data-entry-toggle="library">
    <span class="toggle-box"><span data-icon="check"></span></span>
    <span data-icon="library"></span>
    <span class="toggle-text"><span class="toggle-title">Library</span></span>
  </button>

  <!-- gear row for a fixed entry: static/reorder-only, no toggle -->
  <div class="toggle-row toggle-row--compact" aria-label="Settings — always shown">
    <span data-icon="settings"></span>
    <span class="toggle-text"><span class="toggle-title">Settings</span></span>
    <span class="chip">Always shown</span>
  </div>
  ```

  Gear tabs: `data-action="set-gear-tab" data-gear-tab="modules|entries"` with
  panels `[data-gear-section="modules|entries"]`. Preset screen attributes:
  `data-gear-open`, `data-gear-tab="entries"`, `data-modules-off="id,id"`,
  `data-entries-off="id,id"` (optional modules/entries only; fixed ids are
  ignored by runtime and rejected by the checker). The shared state is
  `modules` and `entries` (booleans; fixed modules/entries always true);
  `HomeMocker.setEntry(id, on)` / `toggleEntry(id)` / `isFixedEntry(id)` /
  `setModule(id, on)` / `toggleModule(id)` / `isFixedModule(id)` /
  `setGearTab(tab)` mirror the contract.
- Declare every screen in `design.json` and mirror it with
  `data-screen`/`data-label` in `index.html`. Include at least: a home screen
  with the current book + cover, built-in library shelves and the uniform
  agnostic launcher; a gear customizer state showing module toggles; a state
  showing entry-point visibility toggles/effects; and a stats screen. Add
  screens for distinctive layouts/states.

## Folder contract

Create `docs/design/mocks/home/designs/<your-id>/` (folder name = `design.json` `id`):

```
design.json    { id, title, author?, notes, screens:[{id,label,description?}] }
index.html     480×800 markup + preview shell; include shared assets:
                 ../../mocker/mocker.css, ../../mocker/fixtures.js, ../../mocker/mocker.js
style.css      optional local CSS overrides/additions
*.js           optional local behaviour
screenshots/   generated by capture.mjs (do not hand-edit)
```

Harness reference: `docs/design/mocks/home/starter/` is the internal reference design (not
in the showcase). To start a new design, copy it to
`docs/design/mocks/home/designs/<your-id>/`, update `design.json` and the shared paths
(`../mocker/` → `../../mocker/`).
Read `docs/design/mocks/home/README.md` for the full DOM contract (`data-goto`,
`data-action`, `data-base` variant screens, state bindings, CSS classes and
icons). You are free to add your own CSS/JS for distinctive layouts; keep
shared state hooks so the checklist screens capture deterministically.

## Commands (from repo root)

```sh
python3 -m http.server 8000 --directory docs/design/mocks/home        # preview: http://localhost:8000/designs/<your-id>/index.html
node docs/design/mocks/home/tools/check.mjs docs/design/mocks/home/designs/<your-id>
node docs/design/mocks/home/tools/capture.mjs docs/design/mocks/home/designs/<your-id>
node docs/design/mocks/home/tools/showcase.mjs                         # rebuild gallery (active designs/* only)
node docs/design/mocks/home/tools/validate.mjs                         # verify fixtures, active designs + showcase
```

`capture.mjs` writes `screenshots/<screen-id>.png` at 2x (960×1600 by
default; `--scale 1` for 480×800) and fails on console errors, overflow,
missing/mismatched screens, small touch targets, leftover library-mode
controls/labels, invalid/unknown `fixtures.entries` / `fixtures.modules`
ids/icons, missing fixed core destinations or fixed `entries` module, or fixed
misuse (`data-entries-off` / `data-modules-off` listing a fixed id, or a
hide/show toggle bound to a fixed id).

## Proposal checklist

- [ ] Distinct, considered home layout (not a starter reskin); every required
      content contract item visible somewhere across your screens.
- [ ] Current book shows title, series, author, % and progress bar — plus the
      shared `the-glass-tide` cover at 64–150 px wide (e.g. `data-cover`).
- [ ] Recently Added, Recent, Pinned all reachable/visible as built-in Home
      shelves fed by the Library plugin catalogue (no source toggle).
- [ ] Reading stats screen/page (streak, minutes, finished books, weekly bars).
- [ ] Settings, File Transfer, File Explorer, Plugins present.
- [ ] Agnostic launcher renders `fixtures.entries` as one uniform tile/row per
      entry with its own distinct icon + label (e.g. 4×2 grid, dock, rail or
      key deck); no Native/Plugin grouping or kind badges, no system-vs-plugin
      mode and no "our plugin library" screen; Library entry opens the full
      catalogue.
- [ ] Core native destinations (Settings, File Transfer, File Explorer,
      Plugins — `fixed: true`) are shown as reorder-only/static entries, never
      toggled off; optional entries (Library plugin, built-in Reading Stats
      shortcut, sample Sketchpad/Sudoku plugins) remain optional and hideable.
- [ ] The Entry points module is fixed/mandatory (`fixed: true`) and rendered
      as a static “Always shown” row in Modules (never toggled off); only
      optional modules (`book`, `stats-strip`, `library`) have toggles.
- [ ] Gear button inside the 480×800 screen opens a customizer; optional module
      visibility toggles work; optional entry-point toggles are uniform
      (toggle + icon + label, no kind badges) and visibly stateful; fixed
      entries/modules show a static marker/reorder handle instead of a toggle.
- [ ] Active/selected surfaces are solid black + white; no grey/dither.
- [ ] All controls ≥ 56 px tall; no overflow; no external assets.
- [ ] `design.json` matches `index.html`; notes filled in for the showcase.
- [ ] `check.mjs` and `capture.mjs` pass; screenshots exist for every screen.
