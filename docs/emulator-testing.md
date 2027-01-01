# Testing plugins on the X4 Pro emulator (eink-qemu)

Verified on 2026-12-30 with `dsn 0.3.0`, `eink-qemu 0.12.2` and the
CrossPoint `develop` build of 2026-12-25: `bento-home` opened on a fixture
card and captured settled 480x800 screenshots.

Everything here uses durable paths under `$HOME`, not `/tmp/opencode`
(which is wiped on reboot).

## Environment (already configured on this machine)

```sh
export PATH="$HOME/.cargo/bin:$HOME/.rustup/toolchains/1.100.1-x86_64-unknown-linux-gnu/bin:$HOME/.local/bin:$PATH"
export LD_LIBRARY_PATH="$HOME/.local/opt/eink-qemu/qemu/lib/x86_64-linux-gnu"
dsn doctor
```

- **dsn**: `/home/pablo/.local/bin/dsn` (v0.3.0) and Rust 1.100.1.
  `$HOME/.cargo/bin` provides `rustup`; the toolchain bin provides `cargo`.
- **eink-qemu**: `/home/pablo/.local/opt/eink-qemu/qemu/bin/eink-qemu`,
  symlinked at `~/.local/bin/eink-qemu`. The QEMU binary is
  `qemu/qemu-system-xtensa`.
- **QEMU libraries**: the system has glib, pixman, SDL2, libgcrypt and
  libpng, but not `libslirp.so.0`. It was extracted from the Fedora
  `libslirp` RPM into
  `$HOME/.local/opt/eink-qemu/qemu/lib/x86_64-linux-gnu`, which is why
  `LD_LIBRARY_PATH` is required. Without it `dsn run` fails with
  `error while loading shared libraries: libslirp.so.0` (exit 3).
- **dsn global settings** (`~/.config/dsn/config.toml`):

  ```toml
  emulator = /home/pablo/.local/opt/eink-qemu/qemu/bin/eink-qemu
  firmware.x4pro = /home/pablo/code/crosspoint-reader/.pio/build/x4pro
  run.board = x4pro
  ```

  Check with `dsn config show` or `dsn doctor` (`emulator` ok,
  `firmware.x4pro` ok).
- **Firmware**: `/home/pablo/code/crosspoint-reader` is on `develop` and
  includes the dessen runtime (`a7821a29`). `.pio/build/x4pro/` holds
  `firmware.bin` and `firmware.elf` and works with plugins. If it is missing
  or needs a rebuild, build that environment from the checkout:

  ```sh
  cd /home/pablo/code/crosspoint-reader
  ~/.platformio/penv/bin/pio run -e x4pro
  ```

  To test a local firmware branch instead, point `--firmware <build-dir>`
  or `dsn config set --global firmware.x4pro <build-dir>` at its
  `.pio/build/x4pro` directory. A firmware must include the dessen runtime
  (same `DSN_API_VERSION` as the app).

### Reinstalling eink-qemu if the install is lost

Download the CLI and matching Xtensa QEMU archives from
<https://github.com/serialx/eink-qemu/releases> and extract both into the
same directory (they share the `qemu/` layout):

```sh
mkdir -p "$HOME/.local/opt/eink-qemu" /tmp/opencode/eq-libs
cd /tmp/opencode/eq-libs
VER=0.12.2
curl -fsSLO "https://github.com/serialx/eink-qemu/releases/download/$VER/eink-qemu-cli-$VER-x86_64-unknown-linux-gnu.tar.xz"
curl -fsSLO "https://github.com/serialx/eink-qemu/releases/download/$VER/eink-qemu-xtensa-softmmu-$VER-x86_64-linux-gnu.tar.xz"
tar -xJf "eink-qemu-cli-$VER-x86_64-unknown-linux-gnu.tar.xz" -C "$HOME/.local/opt/eink-qemu"
tar -xJf "eink-qemu-xtensa-softmmu-$VER-x86_64-linux-gnu.tar.xz" -C "$HOME/.local/opt/eink-qemu"
ln -sf "$HOME/.local/opt/eink-qemu/qemu/bin/eink-qemu" "$HOME/.local/bin/eink-qemu"

# Local libslirp for this Bazzite host (no root needed)
dnf download --destdir . libslirp
rpm2cpio libslirp-*.x86_64.rpm | cpio -idmv
cp usr/lib64/libslirp.so.0* "$HOME/.local/opt/eink-qemu/qemu/lib/x86_64-linux-gnu/"

dsn config set --global emulator "$HOME/.local/opt/eink-qemu/qemu/bin/eink-qemu"
dsn config set --global firmware.x4pro /home/pablo/code/crosspoint-reader/.pio/build/x4pro
dsn config set --global run.board x4pro
```

For X3/X4 boards also extract the `riscv32-softmmu` archive. The release
desktop app is not needed for scripted runs.

## Run a plugin on the emulator

From a plugin folder under `plugins/` (`bento-home`, `bento-stats`, `bento-library`, `bento-firmware`):

```sh
cd plugins/bento-home
dsn check                    # manifest, link settings, budget
dsn build                    # build/plugin/bento-home/{app.bin,manifest.json,*.png}
dsn run --board x4pro --headless ready shot:home
```

`dsn run` builds the release app, copies the plugin folder onto a copy of
the card at `/plugins/<app>/`, writes `/.crosspoint/settings.json` with
`"pluginsEnabled": 1` and `"customHomeApp": "/plugins/<app>/app.bin"`, and
boots the emulator. The app opens directly as Home (`ready` ends on its
first settled `DessenApp` screen). Outputs are kept under
`<plugin>/build/emulator/<timestamp>-x4pro/`: `shots/`, `frames/`,
`log.txt`, `report.html`, `run.jsonl`.

Useful flags:

- `--card <image>` boot a copy of an existing card (source is untouched).
- `--no-open` do not make the app the Home app; launch it from the firmware's
  native Home via Plugins (`touch:90,615` opens Plugins on the 480x800
  native Home; the first plugin row is around `touch:120,215` — confirm on
  the captured `shots/` because rows move with the plugin list).
- `--no-wifi` offline run; Wi-Fi is on by default (`PICSimLabWifi`).
- `--turbo` faster but **not** device timing; leave it off for benchmarks.
- `--script FILE` run a step list from a file. `eink-qemu steps` lists all
  steps.

Scripted input uses 480x800 screenshot pixels, origin top-left. Example on
a Bento Home fixture card:

```sh
dsn run --board x4pro --card /tmp/opencode/guide-card.img --headless \
  ready shot:home touch:240,325 wait-screen shot:recent
```

(`touch:240,325` is the Recent shelf tab in that capture.) Steps include
`ready`, `wait-screen`, `wait-quiet:5`, `wait:2`, `wait-log:REGEX`,
`shot:NAME`, `touch:X,Y`, `touch:X,Y:800` (hold/long-press), `press:KEY`
(`up`, `down`, `power`, ...), `swipe:...`, `reset`, `repeat:N ... end`,
`timeout:SECONDS`, `expect-shot:NAME=PNG`, `heap`, `mark:NAME`. Run
`eink-qemu steps` for the exact syntax and `eink-qemu run --help` for
options.

### Gotchas

- **Do not put `wait-screen` immediately after `ready` on a static screen.**
  It waits for a *new* screen change; CrossPoint sleeps after 10 minutes of
  guest inactivity and the wait then captures the `CrossPoint SLEEPING`
  screen after ~35 host seconds. Use `ready shot:home` directly, or touch /
  press something before `wait-screen`. The 10-minute auto-sleep applies to
  long waits too.
- After launching a scanning/loading app, `wait-screen` can return on the
  loading/progress frame; use `wait-quiet:5` (or a `wait-log:` milestone)
  before the final `shot:`.
- Guest timings live in `run.jsonl`, `frames.json`/`frames/` and `log.txt`.
  Measure, don't invent timings. Device timing accuracy needs the default
  pacing (no `--turbo`).
- **Ghosting simulation is off by default** in the CLI (screenshots are
  clean pixel captures). For e-paper history/ghosting checks run the
  `eink-qemu` CLI directly with `--ghosting` (or let the firmware/panel model
  demonstrate it); `dsn run` does not expose a ghosting flag.
- Screenshot pixels are captured from the emulator; host `dsn test` goldens
  are drawn by FreeInk's host framebuffer and are ASCII-only for non-ASCII
  glyphs, so do not compare those text pixels to device captures.
- The emulator is not a substitute for the human hardware check (real panel
  ghosting, latency, FAT power-loss and physical buttons still need the X4
  Pro).

## Cards with fixtures

The checked-in fixture trees (regenerated by each plugin's
`python3 tools/gen_fixtures.py`) are storage roots: `books/`, `plugins/`,
`.crosspoint/` and `.dessen/`. Build a card from one, then run with
`--card`:

```sh
E="$HOME/.local/opt/eink-qemu/qemu/bin/eink-qemu"
CARD=/tmp/opencode/bento-card.img
rm -f "$CARD"
"$E" sd new "$CARD"                     # 2050 MiB sparse FAT32, 32 KiB clusters
cd plugins/bento-home/tests/fixtures/full
"$E" sd put "$CARD" books plugins .crosspoint .dessen --to /
"$E" sd ls "$CARD" /                     # inspect
cd ../../.. && dsn run --board x4pro --card "$CARD" --headless ready shot:home
```

`dsn run --card` copies the card into the run directory and adds the target
plugin under `/plugins/<app>/`; the fixture's other plugin folders provide
discovery entries. The fixture `.crosspoint/reading_sessions.jsonl`,
`.dessen/shelf.tsv` and `books/*.epub` are fabricated test data. Use
`plugins/bento-stats/tests/fixtures/full` or `plugins/bento-library/tests/fixtures/full` the same
way for those plugins. Direct `eink-qemu run <firmware> --sd <card.img> ...`
also accepts `--put <host>=<card-dir>` and leaves the source card untouched
unless `--sd-in-place` is passed.

## Captures and screenshots

- Real device captures live in each plugin's `screenshots/device-*.png`;
  golden PNGs live in `tests/golden/<app>/`. Keep them separate.
- Refresh device captures only from real settled eink-qemu runs of the final
  build; inspect changed images, and never edit goldens or raise tolerance
  without opening every changed image.
- Existing screenshots are 480x800 X4 Pro frames from the emulator; the
  demo-video skill (`.agents/skills/plugin-demo-video/SKILL.md`) uses the
  same emulator paths and `eink-qemu` scripted runs.
