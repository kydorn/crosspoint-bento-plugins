# Firmware Downloader

Downloads the latest CrossPoint firmware (`.bin`) for your device from
crosspointreader.com straight to the SD card, on the reader itself, over
Wi-Fi. No computer-side script is needed. After downloading, flash the file
with the built-in SD-card updater.

Channels:

- **Stable** — latest release build, e.g. `crosspoint-2.1.0-x4pro.bin`
- **Release candidate** — latest RC build, when one is published
- **Nightly** — latest dev build from crosspointreader.com, named
  `crosspoint-YYYYMMDD-<commit>-<device>.bin`, with the nightly changelog
  shown on its screen

This is the native dessen + XPUI replacement for the old browser/web-plugin
version. It keeps the same `config.json` (`device` + `dest_dir`) in its app
folder, so an existing settings file is picked up when installed over the old
plugin folder.

## Install

1. Build and copy the card folder:

   ```sh
   dsn build
   cp -r build/plugin/firmware /path/to/card/plugins/firmware
   ```

   The folder holds `app.bin`, `manifest.json` and `firmware.png`.
2. On the reader, enable plugins (**Settings → Connectivity → Plugins**) and
   make sure Wi-Fi has a saved network.
3. Open **Home → Plugins → Firmware Downloader**.

This build requires **PSRAM** (`"requires": ["psram"]` in `app.json`), so it
runs on the X4 Pro, X4 Classic, Sticky, Paper Mono, Metalio, EEGO A4, Picco,
Waveshare 3.97 and OnePage boards, not the non-PSRAM X3/X4.

## Use

1. **Device** opens the picker with all site ids:
   `x4` (X4 / X3 combined image, default), `x4pro`, `x4c`, `sticky`,
   `papermono`, `metalio`, `eego_a4`, `picco`, `ws397`, `onepage`. Picking a
   device saves `config.json` and checks the versions again automatically.
2. **Folder** opens the reader's text keyboard. The folder is trimmed, given
   a leading `/` and stripped of trailing slashes; `.` / `..` segments,
   empty segments, FAT-invalid/control characters and overlong paths are
   refused with an error and the old folder stays. The default is `/`.
   The folder must already exist on the SD card (there is no mkdir syscall);
   `/` always works. A non-root missing folder is reported before a download
   starts.
3. The root screen checks all three channels once on startup (and on **Check
   Versions**). A device change also re-checks. While it runs, the hint says
   `Checking versions...` before the Wi-Fi and network calls.
4. Tap a channel to open its screen: filename, version, size (when the
   server reports one), destination path and a prominent **Download** button
   (it becomes **Download Again** after a successful download). Nightly also
   shows the top-level `changelog` array (message, short hash, date and
   author; scrollable, capped at the first 120 entries).
5. **Download** shows `Downloading <file>... This can take a minute.` before
   the blocking transfer, then the saved path and byte count plus the flash
   hint. Errors (no Wi-Fi, missing folder, HTTP/network failure, denied, too
   large, cancelled) are shown on the screen.

A **Back** pressed while `dsn_fetch_to_sd` is running cancels the transfer
(`DSN_ERR_CANCELLED`, no file kept); as dessen documents, that same Back then
arrives as a normal Back when the app waits again, so it pops the channel
screen to the root. The screen also sets `Download cancelled. No file was
saved.` for cancels that do not arrive as Back this way. Back on the root
screen leaves the app; Back on a channel screen (key or top-left arrow) pops
it.

## Screenshots

Captured on the Xteink X4 Pro emulator with the RoundedRaff theme and live
crosspointreader.com responses:

| | |
|---|---|
| ![Root screen](screenshots/01-root.png) Root: Stable 2.1.0, RC unavailable, Nightly | ![Device picker](screenshots/02-device-picker.png) Device picker (all ten site ids) |
| ![Stable channel](screenshots/03-stable.png) Stable channel details | ![Nightly changelog](screenshots/04-nightly-changelog.png) Nightly screen with on-device changelog |
| ![Changelog scrolled](screenshots/05-nightly-changelog-scrolled.png) Scrolled changelog entries | ![Nightly saved](screenshots/06-nightly-saved.png) Real nightly download saved to `/firmware` (5,336,224 bytes) |

## Flash the downloaded firmware

1. On the reader, open **Settings → General → SD Card Firmware Update**.
2. Navigate to the chosen folder and select the downloaded `.bin`.
3. Confirm the update; the reader validates the image and board tag before
   writing anything, then restarts.

## Limits and notes

- **Endpoints:** metadata comes from `GET https://crosspointreader.com/api/release/latest`
  (stable), `/api/rc/info` (RC) and `/api/build/latest` (nightly). Downloads
  go to `/api/release/firmware`, `/api/rc/firmware` and
  `/api/build/firmware` with `?device=<id>` on the same site. No account or
  token is needed.
- **Memory streaming:** each metadata response is fetched to
  `<app folder>/cache-meta.json` and parsed through 256-byte ranged reads
  (`dsn_fs_read_at`). The ~32 KB stable response is never allocated as one
  buffer; its body is skipped in place. The parser refuses responses over
  128 KB. The nightly changelog is kept as one wrapped text block (the first
  120 entries) and printed under the outlined CHANGELOG heading.
- **RoundedRaff layout:** root rows are custom XPUI compositions matching
  CrossPoint's RoundedRaff theme: 20 px side margins (XPUI's 16 px content
  inset + 4 px), 20 px row padding, 6 px gaps, 56 px minimum touch height,
  bold titles/small subtitles and a solid black rounded-20 card with white
  text for the focused/selected row (white/no-fill otherwise). The Nightly
  changelog heading is an uppercase small bold outlined chip (`Shape::Rounded(18)`,
  2 px black frame) and the changelog body uses the small face. Buttons and
  the device picker remain the host's themed capsules/dialog.
- **No byte progress:** `dsn_fetch_to_sd` blocks and exposes no per-byte
  callback, so the screen shows a blocking `Downloading...` state instead of
  a live byte/percent bar. The final success line reports the saved bytes.
- **Folder must exist:** no system call creates directories; a non-root
  `dest_dir` is checked with `dsn_fs_list` before every download.
- **Server filenames:** asset names and the nightly commit/date parts are
  validated (no `/`, `\`, control, FAT-invalid characters or `..`); an unsafe
  name falls back to `crosspoint-<device>.bin`. Destination paths join the
  folder and name without a double slash at `/`.
- **PSRAM requirement:** the required XPUI screen stack (Modal picker,
  ScrollView, wrapped Text, custom rows and heading) measured about 46 KB of
  app memory on its own, leaving less than the Wi-Fi/network/JSON/config code
  and the nightly changelog heap from the 61,440 B non-PSRAM ceiling. This app
  therefore asks for 85,664 B and declares `requires: ["psram"]`. If a
  non-PSRAM build becomes a hard requirement, the UI would need to drop
  required XPUI components or custom drawing would be required.
- **Tests:** screen tests live in `tests/firmware.scenarios` with fabricated
  network fixtures under `tests/fixtures/net*` (no live internet); goldens
  are in `tests/golden/firmware/`. Unit tests cover config, folder/filename
  rules, the streaming JSON parser, release/RC/nightly parsing and the
  nightly changelog.
- The desktop golden fonts are ASCII-only, so the `·` separators in the
  changelog meta render as boxes in goldens; device fonts draw them.

## Build, test and check

With [`dsn`](https://github.com/Free-Ink/dessen-cli) and the toolchain
installed, from this folder:

```sh
dsn check                         # manifest, icon, walks, memory budget
dsn build                         # build/firmware.bin + build/plugin/firmware/
dsn test                          # all screen walks, checks and goldens
dsn test --update                 # rewrite changed goldens after opening them
dsn test --peaks                  # per-step heap/stack peaks (release build)
dsn report                        # bytes on card, memory, boards, largest code
dsn report --update-budget        # write [package.metadata.dessen.budget]
cargo fmt --check
cargo clippy --release -- -D warnings
cargo clippy --release --features inspect -- -D warnings
(cd tests/unit && cargo clippy --all-targets -- -D warnings)
(cd tests/unit && cargo test)
```

## Layout

```
src/main.rs       heap!/stack!, modules and the App entry
src/json.rs       256-byte chunk streaming JSON parser over ranged ReadAt
src/config.rs     devices, config.json, folder validation, safe names/paths
src/online.rs     channel URLs and the stable/RC/nightly metadata parser
src/device.rs     app paths, dsn_fetch_to_sd, Wi-Fi, fs_list, text input
src/views.rs      RoundedRaff-style Row card and outlined Heading chip
src/screen.rs     root VStack rows/Modal/folder prompt and pushed channel screen
tests/unit/       host unit tests for the pure modules
tests/firmware.scenarios  screen walks (keys and taps, error and cancel states)
tests/fixtures/   fabricated fs and network fixtures
tests/golden/firmware/   480x800 goldens
```
