# PRD — Bento Home: single Hero module, module settings & reordering

Status: Draft for review
Scope: `plugins/bento-home/`

## Mockups

Schematic 466×788 mockups live beside this document:

- [Default hero: Greeting off, Date on](mockups/hero-date-only-default.svg)
- [Greeting + Date on, long title and series wrapping](mockups/hero-greeting-date-wrapped.svg)
- [Both header settings off, Customize shortcut in grid](mockups/hero-both-off-shortcut-customize.svg)
- [Empty Hero: no current book](mockups/hero-empty-no-book.svg)
- [Customize → Modules list](mockups/customize-modules.svg)
- [Customize → Hero settings](mockups/hero-settings.svg)

![Default hero](mockups/hero-date-only-default.svg)

## 1. Problem

- The top header row (greeting, date, Customize button) consumes a full row of vertical space.
- The Now reading hero cover is too small (88×132) to be recognizable.
- The header is always present and non-configurable.
- Module order is fixed and modules have no per-module settings.
- Greeting/date/customize exist as a header outside the hero; making them sometimes inside and sometimes outside the card splits one visual piece across two containers.

## 2. Goals

- Make the Now reading hero a single module that owns greeting, date, the Customize entry point, cover, book details and progress.
- Reclaim header space for a much larger cover.
- Let users configure Hero content (Greeting, Date, series, author, progress).
- Let users hide and reorder Home modules, with Hero fixed first.
- Keep Customize reachable at all times, with exactly one visible entry point.
- Keep the existing e-ink ink-only visual language (solid black/white, no grey/dither).

## 3. Non-goals

- No separate “Top header” module; Date is a Hero setting, not a module.
- No greeting outside the dark hero container.
- No dark/light appearance toggle for the hero (hero stays dark).
- No drag-and-drop reordering; up/down buttons only.
- No module-specific settings beyond Hero in this change.
- No new Home modules.
- No Show-cover toggle or Title-max-lines setting: cover is always shown when a book is current, title wraps to at most 2 lines always.
- No moving or hiding Hero; it is always first.

## 4. Module model

Home stack modules, in default order:

1. **Hero** (always shown, fixed first)
2. **Reading pulse** (optional)
3. **Library** (optional)
4. **Shortcuts** (always shown)

Rules:

- Hero is mandatory, fixed first, and cannot be hidden or reordered; Greeting, Date and the Customize sliders button are part of it, not separate modules.
- Reading pulse and Library can be hidden. Shortcuts cannot be hidden.
- Reading pulse, Library and Shortcuts can be reordered with up/down arrows after the fixed Hero; list order is Home vertical order, top to bottom.
- Hiding a module keeps its slot in the saved order; hiding compacts the remaining stack.
- Hero is never hidden, so there is no empty-Hero state.

## 5. Hero layout & typography

Reference device: 466×788, 20 px side margins (426 px content width), 10 px module gaps.

Target standard layout (all modules on, pulse strip, 3 shelf rows, 2 shortcut rows) must fit 788 px without the compaction fallback:

- Hero card height ≈ 256 px
- Cover 157×236 px, 2:3, 2 px frame (was 88×132); cover is always shown when a book is current
- Card remains solid black; no grey/dither

Hero right-column content, top to bottom:

1. **Greeting** (optional): “Good afternoon” / morning / evening, bold small text
2. **Date** (optional): “Mon 24 Nov”, bold small text
3. **Separator** below the visible header block: solid white 2 px rule from the text column to 8 px before the corner sliders button when present (otherwise to the right edge); omitted when the header block is absent
4. **“Now reading”** label, bold small text, slightly emphasized (mockup 16 px vs previous 15 px)
5. **Book title** — bold body text, always wraps up to 2 lines, ellipsis beyond line 2
6. **Series · #N** — separate line from author, up to 2 lines, ellipsis beyond line 2; existing Bento series/number formatting
7. **Author** — separate line below series, single line, ellipsis
8. **Percent** — centered directly above the progress bar
9. **Progress bar** — bottom of card, text-column width, 8 px

Header block behavior:

- Greeting on, Date on: greeting line, date line, separator, Now reading…
- Greeting off, Date on: date line, separator, Now reading…
- Greeting on, Date off: greeting line, separator, Now reading…
- Both off: no greeting/date/separator; starts with Now reading…
- Date unavailable (no clock): omit the date line; keep the rest of the rules based on the visible header content.

Customize corner button:

- 56×56 touch target in the hero top-right; white 2 px rounded outline with white sliders glyph on the black card.
- Visibility is controlled solely by the Customize shortcut toggle (§6), not by Greeting/Date settings.
- Title first line must start at least 8 px below the button bottom (mockup ~11 px) whenever the button is visible, including when Greeting and Date are both off; wrapped lines may use the full text column width once below the button.
- Focus state must remain clear on the dark card.
- Description/accessibility label: “Customize”.

![Greeting and Date on, long title and series](mockups/hero-greeting-date-wrapped.svg)

### Empty case: no current book

Hero stays visible as a compact solid-black card; only the book-specific content is omitted:

- Header block (Greeting/Date/separator) renders per settings, left-aligned at card padding.
- Corner sliders button renders per §6.
- No cover, no “Now reading” label, no title/series/author, no percent or progress bar.
- Keep the existing empty copy centered below the header/button block: bold **No current book yet** and small **Open a book to see it here**.
- Empty card height fits the header block + two-line empty message + padding, and always keeps ≥8 px clearance below the corner button bottom; it is shorter than the full book card (~164 px with Date-only header in the mockup).
- Modules below flow up normally (pulse, library, shortcuts) and retain their order; no blank placeholder area.
- When Greeting and Date are both off, the card shows only the centered empty message plus the corner button if present per §6.
- Accessibility description remains the empty Hero state (“Current book” with empty state), corner button remains “Customize”.

![Empty Hero: no current book](mockups/hero-empty-no-book.svg)

Compact fallbacks:

- Existing layout levels, degraded notice and 3→2 shelf-row fallback remain for large fonts/tall content.
- New cover buffer cap: 5,432 B for 236 px height (was 1,720 B); update heap/APP_MEM/budget and verify with `dsn test --peaks`.

## 6. Customize entry-point rule

Customize is a toggleable entry in the Shortcuts list (Customize → Shortcuts tab). Default: toggled **out/off**, so the Hero corner button is visible.

- **Customize shortcut toggled out/off** → Hero corner sliders button is shown; no Customize tile in the shortcut grid.
- **Customize shortcut toggled on/visible** → Hero corner button is hidden; the Customize tile (sliders glyph, label “Customize”) appears in the shortcut grid like any other shortcut entry.
- Exactly one Customize entry point is visible at all times.
- When shown in Shortcuts, the Customize tile uses the normal 8-slot grid, overflow notice rules and entry reordering; toggling it off removes the tile and immediately restores the Hero corner button.
- No locked/forced shortcut tile anymore: Hero is mandatory, so Customize never loses its fallback placement.

![Both header settings off, Customize shortcut visible in grid](mockups/hero-both-off-shortcut-customize.svg)

## 7. Customize UI

### Modules tab

- Rows: Hero, Reading pulse, Library, Shortcuts.
- Hero row: lock + “Always shown”, no up/down arrows, only the settings gear button 56×56 (Hero is fixed first). The gear uses the same CrossPoint/lucide settings gear glyph as the Settings entry point (`BuiltinGlyph::Settings` / `draw_settings_gear`), not the sliders glyph.
- Shortcuts row: lock + “Always shown”, reorder arrows only (no visibility toggle).
- Reading pulse and Library rows: visibility checkbox, reorder arrows 56×56 matching the Shortcuts tab pattern.
- Boundary arrows are omitted: no up arrow on the first movable row (Reading pulse) and no down arrow on the last (Shortcuts); no empty placeholders.
- Settings gear button appears only on modules that have settings (Hero initially).
- List order equals Home stack order after fixed-first Hero; hidden row retains order.
- Header count: “N of 2 optional shown”; Preview button retained.
- No separate Top header row and no Date-in-hero module row.

![Customize Modules](mockups/customize-modules.svg)

### Hero settings screen (opened from Hero gear)

- Back arrow + Done; 56 px touch targets; changes persist.
- Rows:
  1. **Greeting** — toggle, default **off**
  2. **Date** — toggle, default **on**
  3. **Series & #N** — toggle, default **on**; wraps to max 2 lines
  4. **Author** — toggle, default **on**
  5. **Progress** — toggle, default **on**; centered percent + bar
- Cover is always shown; title always wraps to max 2 lines (no settings for either).
- Preview/Home reflects changes immediately.

![Hero settings](mockups/hero-settings.svg)

## 8. Persistence, migration & accessibility

- Persist module visibility (Reading pulse, Library), module order, the Customize shortcut visibility toggle, and all Hero settings.
- Hero remains fixed first; stored module order applies to Reading pulse, Library and Shortcuts.
- Existing settings files load without loss; new Hero fields and Customize shortcut toggle take defaults when absent (Greeting off, Date on, Series on, Author on, Progress on, Customize shortcut off/out); existing shortcut order/names/pins preserved.
- Legacy module visibility values remain valid; legacy Hero-hidden values are ignored because Hero is mandatory.
- All interactive controls have ≥56 px touch targets and descriptive labels (settings, reorder, checkbox, corner button).
- Keyboard/focus navigation includes hero corner button, nested settings, module rows and reorder controls.

## 9. Acceptance criteria

1. Reference 466×788 all-modules layout fits 788 px at base spacing with cover 157×236 (2:3) and all modules visible; no unexpected compaction fallback.
2. Content order matches §5 exactly; separator appears below visible header block; percent centered above bar; title always wraps to max 2 lines with ellipsis; series wraps to 2 lines; author separate line; cover always shown.
3. Long title/series and both-header-off states keep 8 px clearance below the corner button whenever the button is visible.
4. Greeting/Date toggles produce all four header states; defaults are Greeting off, Date on.
5. Customize corner button is visible iff Customize shortcut is toggled out of the Shortcuts list; toggling Customize into Shortcuts hides the corner button and shows the Customize tile (and vice versa); exactly one entry point is visible in every state.
6. Modules list has exactly Hero / Reading pulse / Library / Shortcuts; Hero and Shortcuts are always shown; Hero is fixed first with only the settings gear button (no reorder arrows); only Hero has a settings gear (same glyph as Settings entry point); Reading pulse, Library and Shortcuts reorder, persist, and Home stack order follows the list.
7. Hero settings gear opens the settings screen with exactly Greeting, Date, Series & #N, Author, Progress; choices persist across relaunch.
8. No-current-book empty Hero renders per §5 (compact black card, existing empty copy, header/button rules, no cover/progress, ≥8 px button clearance, modules flow up) without clipping/overlap; no-date, degraded, overflow and large-font states render without clipping/overlap.
9. Unit tests cover settings defaults/migration, module order/reorder with fixed-first Hero, Customize shortcut toggle ↔ corner button, Hero text wrapping, separator/button clearance, empty Hero geometry and cover geometry.
10. Screen walks/goldens cover all header states, long title/series, settings screen, reordered modules, Customize-shortcut on/off, no-current-book, no-book-no-header, no-date, and compact states; inspect every changed golden before updating.
11. `dsn check` reports 0 problems/warnings; heap/stack stay within peak+10%..+50%; cover buffer cap (5,432 B) budget updated via `dsn report --update-budget`; README/CHANGELOG updated.
