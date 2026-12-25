# Changelog

## 0.1.0

- Standalone Library app for the X4 Pro (dessen + XPUI, Rust): reads CrossPoint
  CLX1 library indexes (v2 and v4) lazily through `dsn_fs_read_at`.
- Tabs Recent / Title / Author / Series with sort directions, grouped headings
  and collapse/expand (heading tap, long-press, keys), tab visibility picker
  with real checkboxes and persistence, firmware-style search through
  `dsn_text_input`, metadata-off and no-series behaviour, and clear
  missing/unsupported/damaged index states.
- Open books via `dsn_open_book` after persisting tab/visibility/directions/
  collapse state to the app folder.
- Recent pinned overlay: the unfiltered descending Recent shelf shows recently
  opened books first (from `dsn_recents`, filtered/deduped/capped like the
  firmware store), then index arrival order with pinned books' index rows
  removed; pinned books outside the index add rows, and totals follow firmware
  count arithmetic. Ascending Recent and search stay index-only; failures fall
  back to plain index order. Pinned rows show store title/author and open store
  paths.
- Fast collapse: Title/Author/Series group starts are found with chunked
  streaming reads (2 KiB record/name-section/permutation chunks, bounded heap
  scratch, per-book 64-bit key hashes) instead of one open/read per book: on the
  600-book fixture 38 ReadAt calls for Title and 66–69 for Author/Series vs
  1,800–2,400 per book, identical group starts (host test), with a per-book
  fallback only if an allocation fails. The declared heap is now 57,344 B
  (56 KiB; link ceiling 256 KiB for the PSRAM-only build) so the chunked path
  covers the full 4,096-book index maximum: worst-case scan working set is
  45,056 B, measured max-size collapse peak 46,936 B, and a 4,096-book host
  fixture + scenario walk verify it stays on the chunked path. Rows whose
  selection stays in the visible window no longer re-read the card when moving.
- Restyled to CrossPoint's RoundedRaff theme: 20 px side padding, rounded row
  cards (radius 20, gap 6, inverted selection), full-slot 20 px radius tab pills
  in a 50 px strip where the active tab is always solid black with white label
  and direction triangle (inactive focused tab keeps its outline), gear outline
  on focus, 1 px divider, 18 px rounded picker with 2 px frame, 24 px padding,
  6 px gaps, inverted focused option and rounded Done; section headings and
  unselected collapsed group rows are paper/white outlined chips with a 2 px
  black frame and uppercase small bold text (selected group row stays black
  with white text).
- Device-feedback round 3: removed persistent dithered fills from the header
  and list (black active tab, outlined heading/group chips; the picker scrim
  is drawn only while the picker is open), added the top-left header back arrow
  (`NavigationScreen::back_button(true)`) in normal and error states, and made
  Back from the normal list/tab strip dismiss immediately to Home while keeping
  contextual Back (picker closes/applies, search clears, collapsed groups
  expand/restore, error states exit); Up still reaches the tab strip.
- New fixtures for pinned Recent (full/meta-off/added-only/extra), a 600-book
  library and a 4,096-book format-maximum library; 109 screen-test walks and
  19 host unit tests; heap 57,344 B (stack unchanged at 3,712 B; measured peaks
  46,936 B / 3,196 B; asks 144,080 B, code 79,296 B).
