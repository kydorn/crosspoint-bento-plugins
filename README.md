# dessen-plugins

Dessen apps/plugins for CrossPoint Reader, written in Rust on
[XPUI](https://github.com/XPUI-Framework/xpui-framework) and built with
[dsn](https://github.com/Free-Ink/dessen-cli).

| Plugin | What |
|---|---|
| [`library/`](library/) | Library app for the Xteink X4 Pro (PSRAM): reads CrossPoint's library index, tabs, series grouping, search |
| [`firmware/`](firmware/) | Firmware Downloader for PSRAM boards (Xteink X4 Pro and other CrossPoint readers): auto-detects the reader, downloads Stable, Release candidate and Nightly firmware from crosspointreader.com to the SD card, with the Nightly summary and changelog |
| [`bento-home/`](bento-home/) | Bento Home for the Xteink X4 Pro (PSRAM): home-replacement dashboard with current book and real cover (or placeholder), built-in Reading Stats, read-only boxed Library shelves, agnostic Shortcuts grid, Customize/Preview and catalog launch — [screenshots, docs and demo video](bento-home/README.md) |

Each plugin is a self-contained app folder in the `dsn new` layout, so `dsn
check`, `dsn build` and `dsn test` work from inside it (`cd library`, `cd
firmware`, `cd bento-home`). See [AGENTS.md](AGENTS.md) for the development
notes and references.

## License

MIT — see [LICENSE](LICENSE).
