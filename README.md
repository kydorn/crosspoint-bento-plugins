# crosspoint-bento-plugins

Dessen apps/plugins for CrossPoint Reader, written in Rust on
[XPUI](https://github.com/XPUI-Framework/xpui-framework) and built with
[dsn](https://github.com/Free-Ink/dessen-cli).

| Plugin | What |
|---|---|
| [`plugins/bento-library/`](plugins/bento-library/) | Bento Library app for the Xteink X4 Pro (PSRAM): plugin-owned SD-card catalogue/scan, tabs, series grouping, search |
| [`plugins/bento-firmware/`](plugins/bento-firmware/) | Bento Firmware for PSRAM boards (Xteink X4 Pro and other CrossPoint readers): auto-detects the reader, downloads Stable, Release candidate and Nightly firmware from crosspointreader.com to the SD card, with the Nightly summary and changelog |
| [`plugins/bento-home/`](plugins/bento-home/) | Bento Home for the Xteink X4 Pro (PSRAM): home-replacement dashboard with current book and real cover (or placeholder), reading-pulse strip launching the standalone Bento Stats plugin, read-only boxed Library shelves, agnostic Shortcuts grid, Customize/Preview and catalog launch — [screenshots, docs and demo video](plugins/bento-home/README.md) |
| [`plugins/bento-stats/`](plugins/bento-stats/) | Bento Stats for the Xteink X4 Pro (PSRAM): standalone full Stats screen with Overview (streak/books/minutes tiles, totals row + flexible Mon–Sun bars) and Reading days (Month / 3 months daily calendar grids + Year 12-month buckets) pages — [screenshots and docs](plugins/bento-stats/README.md) |
| [`plugins/bento-webnovels/`](plugins/bento-webnovels/) | Bento Webnovels for the Xteink X4 Pro (PSRAM): unified browser + on-device plugin for Royal Road and Pawchive; search/download/edit in the browser surface and check/update EPUBs on device, keeping titles, covers, series and reading progress — [screenshots and docs](plugins/bento-webnovels/README.md) |
| [`plugins/bento-apps/`](plugins/bento-apps/) | Bento Apps for the Xteink X4 Pro (PSRAM): update-only Bento plugin manager; checks GitHub Releases, shows installed/available Bento apps, updates one or all with backup/rollback and self-update last — [screenshots, docs and demo video](plugins/bento-apps/README.md) |

Shared, host-testable crates live at the repo root:

| Shared crate | What |
|---|---|
| [`crates/dessen-data/`](crates/dessen-data/) | Pure `no_std` + `alloc` data formats: Library CAT3 catalogue/recents/pins parsers with byte-guard fixtures, reading-session log + stats math (all-time totals), BTS1 v2 cache orchestration and 371-day heat ring, bounded JSON slice helpers and a streaming ranged-read JSON parser, forward-only streaming gzip inflater, neutral hash/format helpers |
| [`crates/dessen-ui/`](crates/dessen-ui/) | Shared XPUI/dessen UI primitives: native-matched status strip, Bento-style status + back + title + rule header, optional-percent / indeterminate progress modal, clipped-popup frame flush helper, segmented pill tabs, generic built-in glyphs, text/date/duration/two-line-wrap helpers |

Each plugin is an app folder under `plugins/` in the `dsn new` layout, so
`dsn check`, `dsn build` and `dsn test` work from inside it (`cd plugins/bento-library`,
`cd plugins/bento-firmware`, `cd plugins/bento-home`, `cd plugins/bento-stats`,
`cd plugins/bento-webnovels`, `cd plugins/bento-apps`). There is no root Cargo workspace: each plugin and each shared
crate is standalone with its own `Cargo.toml`, committed `Cargo.lock`,
`.cargo/config.toml` and toolchain. Source builds need the full repo checkout
because plugins consume the shared crates as path dependencies
(`../../crates/dessen-data`, `../../crates/dessen-ui`); staged card folders
under `build/plugin/<app>/` contain only the built app, manifest and icon and
stay self-contained when copied to `/plugins/<app>/`. Design mockups and PRDs
live under [`docs/design/`](docs/design/). Reusable UI rules — shared chrome,
spacing, pagination/readouts, details, focus/touch, copy, icons, progress,
cache/update safety, QA and the implemented `dessen-ui` component set — live in
[`docs/design/DESIGN-PATTERNS.md`](docs/design/DESIGN-PATTERNS.md). Reusable
role skills for lead sessions dispatching child sessions (design, tech spec,
reviews, implementation, emulator QA, docs/video) and how to prompt them live
in [`.agents/README.md`](.agents/README.md). See [AGENTS.md](AGENTS.md) for
the development notes and references.

## License

MIT — see [LICENSE](LICENSE).
