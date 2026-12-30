# dessen-plugins

Dessen apps/plugins for CrossPoint Reader, written in Rust on
[XPUI](https://github.com/XPUI-Framework/xpui-framework) and built with
[dsn](https://github.com/Free-Ink/dessen-cli).

| Plugin | What |
|---|---|
| [`library/`](library/) | Library app for the Xteink X4 Pro (PSRAM): plugin-owned SD-card catalogue/scan, tabs, series grouping, search |
| [`firmware/`](firmware/) | Firmware Downloader for PSRAM boards (Xteink X4 Pro and other CrossPoint readers): auto-detects the reader, downloads Stable, Release candidate and Nightly firmware from crosspointreader.com to the SD card, with the Nightly summary and changelog |
| [`bento-home/`](bento-home/) | Bento Home for the Xteink X4 Pro (PSRAM): home-replacement dashboard with current book and real cover (or placeholder), reading-pulse strip launching the standalone Reading Stats plugin, read-only boxed Library shelves, agnostic Shortcuts grid, Customize/Preview and catalog launch — [screenshots, docs and demo video](bento-home/README.md) |
| [`reading-stats/`](reading-stats/) | Reading Stats for the Xteink X4 Pro (PSRAM): standalone full Stats screen with Overview (streak/books/minutes tiles, totals row + flexible Mon–Sun bars) and Reading days (Month / 3 months / Year ink-only calendar grid) pages — [screenshots and docs](reading-stats/README.md) |
| [`webnovel/`](webnovel/) | Web Novels for the Xteink X4 Pro (PSRAM): on-device check/update companion for books downloaded by the CrossPoint Web Novels browser plugin (Royal Road, Scribble Hub, AO3, Pawchive); keeps custom titles and covers and remaps reading progress — [screenshots and docs](webnovel/README.md) |

Shared, host-testable crates live at the repo root:

| Shared crate | What |
|---|---|
| [`crates/dessen-data/`](crates/dessen-data/) | Pure `no_std` + `alloc` data formats: Library CAT3 catalogue/recents/pins parsers with byte-guard fixtures, reading-session log + stats math (all-time totals), BTS1 v2 cache orchestration and 371-day heat ring, bounded JSON slice helpers and a streaming ranged-read JSON parser, forward-only streaming gzip inflater, neutral hash/format helpers |
| [`crates/dessen-ui/`](crates/dessen-ui/) | Shared XPUI/dessen UI primitives: native-matched status strip, Bento-style status + back + title + rule header, generic progress modal, segmented pill tabs, generic built-in glyphs, text/date/duration/two-line-wrap helpers |

Each plugin is an app folder in the `dsn new` layout, so `dsn check`, `dsn
build` and `dsn test` work from inside it (`cd library`, `cd firmware`, `cd
bento-home`, `cd reading-stats`, `cd webnovel`). There is no root Cargo workspace: each plugin and each shared
crate is standalone with its own `Cargo.toml`, committed `Cargo.lock`,
`.cargo/config.toml` and toolchain. Source builds need the full repo checkout
because plugins consume the shared crates as path dependencies
(`../crates/dessen-data`, `../crates/dessen-ui`); staged card folders under
`build/plugin/<app>/` contain only the built app, manifest and icon and stay
self-contained when copied to `/plugins/<app>/`. See
[AGENTS.md](AGENTS.md) for the development notes and references.

## License

MIT — see [LICENSE](LICENSE).
