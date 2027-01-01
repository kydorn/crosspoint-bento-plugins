# Bento Firmware

Downloads the latest CrossPoint firmware (`.bin`) for your device from
crosspointreader.com straight to the SD card, on the reader itself, over
Wi-Fi. No computer-side script is needed. After downloading, flash the file
with the built-in SD-card updater.

Channels:

- **Stable** — latest release build, e.g. `crosspoint-2.1.0-x4pro.bin`
- **Release candidate** — latest RC build, when one is published
- **Nightly** — latest dev build from crosspointreader.com, named
  `crosspoint-YYYYMMDD-<commit>-<device>.bin`, with the nightly summary and
  changelog shown on its screen

This is the native dessen + XPUI replacement for the old browser/web-plugin
version. It keeps the same `config.json` (`device` + `dest_dir`) in its app
folder; if you are upgrading from the old `/plugins/firmware` install, copy
`config.json` into `/plugins/bento-firmware` to keep your saved settings. The
device is auto-detected; the saved `device` is only used when the hardware
cannot be identified uniquely (see below).

## Demo

https://github.com/user-attachments/assets/453a32cc-6b42-4e93-b55f-65c56fa3a46b

[Download the Bento Firmware 0.2.0 use-case demo](screenshots/bento-firmware-0.2.0-usecases.mp4)
(60 s MP4, 1080p, silent) — a real `eink-qemu` walkthrough of auto-detected
launch, the 3-step progress modal at 33% increments, the inline title-bar
refresh icon, Stable details, the Nightly summary and changelog, direct SD
download, clear offline errors and the unavailable RC screen.

## Install

1. Build and copy the card folder:

   ```sh
   dsn build
   cp -r build/plugin/bento-firmware /path/to/card/plugins/bento-firmware
   ```

   The folder holds `app.bin`, `manifest.json` and `bento-firmware.png`.
2. On the reader, enable plugins (**Settings → Connectivity → Plugins**) and
   make sure Wi-Fi has a saved network.
3. Open **Home → Plugins → Bento Firmware**.

This build requires **PSRAM** (`"requires": ["psram"]` in `app.json`), so it
runs on the X4 Pro, X4 Classic, Sticky, Paper Mono, Metalio, EEGO A4, Picco,
Waveshare 3.97 and OnePage boards, not the non-PSRAM X3/X4.

## Use

1. **Device auto-detection:** at startup the app reads dessen's device facts —
   panel size, safe-area insets, touch/PSRAM flags and whether the frontlight
   has warm/cool channels. It selects the matching site id automatically
   (`x4pro`, `x4c`, `papermono`, `picco`, `eego_a4`, `ws397`, `onepage`, plus
   the `x4` X4/X3 id for its panel profile), so the root screen has no Device
   row. Sticky and Metalio E-Ink 4 report identical facts to a dessen app; on
   those — or an unrecognized board — a saved `config.json` device is used,
   or a **Device** row opens the picker once; picking saves `config.json` and
   checks the versions again automatically.
2. **Folder** opens the reader's text keyboard. The folder is trimmed, given
   a leading `/` and stripped of trailing slashes; `.` / `..` segments,
   empty segments, FAT-invalid/control characters and overlong paths are
   refused with an error and the old folder stays. The default is `/`.
   The folder must already exist on the SD card (there is no mkdir syscall);
   `/` always works. A non-root missing folder is reported before a download
   starts.
3. The root screen checks all three channels once on startup (and on the
   refresh icon button beside the title). A device change also re-checks.
   While it runs, the common full-screen progress modal shows each version as
   a step (`Version 1 of 3` Stable, `2 of 3` Release candidate, `3 of 3`
   Nightly) at 33% increments, after a 0% "Connecting to Wi-Fi" stage.
4. Tap a channel to open its screen: filename, version, size (when the
   server reports one), destination path and a prominent **Download** button
   (it becomes **Download Again** after a successful download). Nightly also
   shows the build `summary` above the outlined CHANGELOG heading and the
   top-level `changelog` array (message, short hash, date and author;
   scrollable, capped at the first 120 entries, summary at 4 KiB).
5. **Download** shows `Downloading <file>... This can take a minute.` before
   the blocking transfer, then the saved path and byte count plus the flash
   hint. Errors (no Wi-Fi, missing folder, HTTP/network failure, denied, too
   large, cancelled) are shown on the screen.

A **Back** pressed while `dsn_fetch_to_sd` is running cancels the transfer
(`DSN_ERR_CANCELLED`, no file kept); as dessen documents, that same Back then
arrives as a normal Back when the app waits again, so it pops the channel
screen to the root. The screen also sets `Download cancelled. No file was
saved.` for cancels that do not arrive as Back this way. Back on the root
screen leaves the app; the shared header's back arrow does the same (matching
Library), and Back on a channel screen (key or header back arrow) pops it.

## Screenshots

Captured on the Xteink X4 Pro emulator with the RoundedRaff theme, live
crosspointreader.com responses and the shared status/header chrome (captures
refreshed for the progress modal and inline refresh icon):

| | |
|---|---|
| ![Root screen](screenshots/01-root.png) Root (shared status/header + refresh icon): auto-detected X4 Pro, Stable 2.1.0, RC unavailable, Nightly | ![Device picker](screenshots/02-device-picker.png) Fallback device picker (all ten site ids) |
| ![Stable channel](screenshots/03-stable.png) Stable channel details | ![Nightly summary and changelog](screenshots/04-nightly-changelog.png) Nightly screen with live summary above the changelog |
| ![Summary and changelog scrolled](screenshots/05-nightly-changelog-scrolled.png) Scrolled summary and changelog entries | ![Nightly saved](screenshots/06-nightly-saved.png) Real nightly download saved to `/` |
| ![Progress modal](screenshots/07-checking-progress.png) Progress modal checking Version 1 of 3 Stable at 33% | |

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
  `<app folder>/cache-meta.json` and parsed through the shared
  `dessen_data::json::stream` parser in 256-byte ranged reads (`dsn_fs_read_at`
  via `ReadAt`; the old `src/json.rs` module was removed). The ~32 KB stable
  response is never allocated as one buffer; its body is skipped in place. The
  parser refuses responses over 128 KB. The nightly summary is kept as one
  capped string (4 KiB) and shown above the CHANGELOG heading; the changelog is
  kept as one string (the first 120 entries) and printed under the outlined
  heading. Both are pre-wrapped once into line spans with measured widths when
  the detail prepares (matching XPUI's word wrap) and drawn by the lightweight
  `TextLines` node, so scroll frames neither re-wrap paragraphs nor measure
  text per line on every swipe.
- **Shared chrome and RoundedRaff layout:** the root and pushed channel screens
  use `dessen-ui`'s native-matched top status strip (24-hour clock + battery
  geometry/charging/unknown handling) and Bento-style header (30 px 3-stroke
  back arrow in a 56 px `Trigger::Back` target, bold title, 1 px rule; no stock
  XPUI bar). Root rows are custom XPUI compositions matching CrossPoint's
  RoundedRaff theme: 20 px side margins, 20 px row padding, 6 px gaps, 56 px
  minimum touch height, bold titles/small subtitles and a solid black rounded-20
  card with white text for the focused/selected row (white/no-fill otherwise).
  The Nightly changelog heading is an uppercase small bold outlined chip
  (`Shape::Rounded(18)`, 2 px black frame) and the changelog body uses the
  small face. A dedicated `HintLine` + `HostHints` layout reserves the host
  button-hint band below the screen's hint text (hint layout fix). Buttons and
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
  ScrollView, wrapped Text, custom rows/heading and shared chrome) measured
  about 46 KB of app memory on its own, leaving less than the Wi-Fi/network/
  JSON/config code, the nightly changelog heap and summary from the 61,440 B
  non-PSRAM ceiling. This app therefore asks for 96,176 B measured (budget
  96,160 B + 256 B slack; code 75,272 B measured / 75,256 B budget, with
  `heap!(12,288)` and `stack!(2,816)`, `APP_MEM=131072`; measured peaks
  9,952 B heap / 2,040 B stack plus room for a full live nightly summary) and
  declares `requires: ["psram"]`. If a non-PSRAM build becomes a hard
  requirement, the UI would need to drop required XPUI components or custom
  drawing would be required.
- **Tests:** screen tests live in `tests/bento-firmware.scenarios` with fabricated
  network fixtures under `tests/fixtures/net*` (no live internet): 32 walks
  over 23 480x800 goldens in `tests/golden/bento-firmware/` (goldens refreshed for
  the shared status/header chrome). The 11 host unit tests cover config,
  folder/filename rules, hardware fingerprint auto-detection, the shared
  streaming JSON parser (`dessen_data::json::stream`), release/RC/nightly
  parsing, the nightly summary and changelog.
- The desktop golden fonts are ASCII-only, so the `·` separators in the
  changelog meta render as boxes in goldens; device fonts draw them.

## Build, test and check

With [`dsn`](https://github.com/Free-Ink/dessen-cli) and the toolchain
installed, from this folder (source builds/tests require the repo checkout for
the sibling `../../crates/dessen-data` and `../../crates/dessen-ui` path deps; the
built `build/plugin/bento-firmware/` card folder is self-contained):

```sh
dsn check                         # manifest, icon, walks, memory budget
dsn build                         # build/bento-firmware.bin + build/plugin/bento-firmware/
dsn test                          # all screen walks, checks and goldens
dsn test --update                 # rewrite changed goldens after opening them
dsn test --peaks                  # per-step heap/stack peaks (release build)
dsn report                        # bytes on card, memory, boards, largest code
dsn report --update-budget        # write [package.metadata.dessen.budget]
cargo fmt --check
cargo clippy --release -- -D warnings
cargo clippy --release --features inspect -- -D warnings
(cd tests/unit && cargo clippy --all-targets --locked -- -D warnings)
(cd tests/unit && cargo test --locked)
# Shared-crate tests run with each crate folder as cwd (own host-tuple config
# and toolchain; do not use --manifest-path crates/... from this folder):
(cd ../../crates/dessen-data && cargo test --locked)
(cd ../../crates/dessen-ui && cargo test --locked)
```

## Layout

```
src/main.rs       heap!/stack!, modules and the App entry
src/config.rs     devices, auto-detect fingerprints, config.json, folder/safe names
src/online.rs     channel URLs, stable/RC/nightly metadata + summary/changelog
                  (uses shared dessen_data::json::stream)
src/device.rs     app paths, device facts/clock/status, dsn_fetch_to_sd, Wi-Fi,
                  fs_list, text input
src/views.rs      shared HeaderChrome status/header, RoundedRaff Row card,
                  Heading chip, HintLine and HostHints
src/screen.rs     root VStack rows/Modal/folder prompt and pushed channel screen
tests/unit/       host unit tests (11) for pure config/online + shared parser
tests/bento-firmware.scenarios  32 screen walks (keys and taps, error and cancel states)
tests/fixtures/   fabricated fs and network fixtures
tests/golden/bento-firmware/   23 480x800 goldens
```
