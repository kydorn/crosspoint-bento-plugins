---
name: Plugin demo video
description: Generate or refresh a polished 1080p use-case demo video for a dessen plugin in this repo from real eink-qemu captures, verify it, and embed it inline in the plugin README on GitHub. Use when asked to make a demo video, record a plugin walkthrough, make a video "like the Library one", or add/update a plugin's README video.
---

# Plugin demo video

Every plugin in this repo should get one silent, 1920×1080 @ 30 fps use-case
demo built from **real eink-qemu captures** and composed with the shared
renderer in this skill. The design is consistent across plugins: the dark
device mockup on the left (real 480×800 screen pixels, scaled 1.1875×), the
right-hand narrative panel (kicker, title, lead, changing `ON SCREEN` action
strip, timing chip, step tracker, source line), and a 16:9 frame.

The Library 0.4.0 video is the reference output; `examples/library.scenes.js`
reproduces it byte-for-byte with the shared renderer.

## Deliverables per plugin

- Full-quality MP4: `plugins/<plugin>/build/qa/<plugin>-<version>-usecases.mp4`
  (usually under gitignored `build/`, so it stays a working deliverable).
- Notes: `plugins/<plugin>/build/qa/usecases-notes.md` (working artifact, same
  folder as the MP4; records scene/use-case table, capture commands, measured
  timings, limits and verification results).
- Tracked copy: `plugins/<plugin>/screenshots/<prefix>-usecases.mp4` (follow the
  folder's existing prefix convention, e.g. `r6-` in `plugins/bento-library/screenshots/`).
- Inline player in `plugins/<plugin>/README.md` under `## Demo`, using a GitHub
  attachment URL (see below), plus a link to the tracked full-size MP4.
- Optional `CHANGELOG.md` note when the demo ships with a release.

Do not modify plugin source, tests, goldens, fixtures or other screenshots
for the video. Never upload anything to the physical reader. Only commit/push
when the user asks.

## 1. Plan the use cases

Read the plugin's `README.md`, `CHANGELOG.md`, `app.json` and screen scenarios
first. Pick **4–8 user-visible use cases** that together cover the plugin's
core value and a risky edge or safe-cancel path (e.g. launch/cache, main
action, success handoff, persistence, destructive action + cancel, navigation
/gestures, search). Name each one with a short numbered title.

For each use case, list the emulator shots needed and the exact steps; avoid
long dead time or more than ~15 s per use case. Target ~60–100 s total.
Write the copy in the same voice as the Library example: concrete, benefit-led
titles, one-line lead, 3–5 steps max, action strip describing what happens
on screen.

Use real fabricated fixtures only (`tests/fixtures/`). For a demo that needs
different content (e.g. a valid EPUB for the reader handoff), change it only
on a throwaway card copy under `/tmp` and say so in the notes. Never use real
books or the user's real SD card.

**Workspace rule:** keep all work under `/tmp/opencode/demo-video/<plugin>/`
(scripts, runs, cards, scenes.js, node_modules, preview, verify). Never scan
`/`, `~` or `/tmp` broadly; use repo-relative paths and the known `/tmp/opencode`
locations.

## 2. Capture real eink-qemu frames

Check the local emulator/firmware paths before using them; the durable setup
is documented in [`docs/emulator-testing.md`](../../../docs/emulator-testing.md).
`/tmp` is ephemeral, so use the persistent locations:

```sh
export PATH="$HOME/.cargo/bin:$HOME/.rustup/toolchains/1.100.1-x86_64-unknown-linux-gnu/bin:$HOME/.local/bin:$PATH"
export LD_LIBRARY_PATH=$HOME/.local/opt/eink-qemu/qemu/lib/x86_64-linux-gnu
E=$HOME/.local/opt/eink-qemu/qemu/bin/eink-qemu
FIRMWARE=/home/pablo/code/crosspoint-reader/.pio/build/x4pro
```

Build the plugin (`cd <plugin> && dsn build`), then stage
`plugins/<plugin>/build/plugin/<app>/` into the emulator with
`--put plugins/<plugin>/build/plugin/<plugin>=/plugins`. Boot a fresh or throwaway card
copy: create it with `eink-qemu sd new` / `sd put` from a plugin fixture tree
(see `docs/emulator-testing.md`; `.crosspoint/reading_sessions.jsonl`,
`.dessen/shelf.tsv`, `books/`, `plugins/`). `eink-qemu run --sd <img>` boots a
copy, so keep source cards untouched. CrossPoint needs
`/.crosspoint/settings.json` with `"pluginsEnabled": 1` (and
`"customHomeApp": "/plugins/<app>/app.bin"` to open directly; `dsn run` writes
it automatically).

Example run:

```sh
$E run $FIRMWARE --put plugins/bento-library/build/plugin/bento-library=/plugins --machine x4pro \
  --out "$WORK/runs/demo-flow" --sd "$WORK/cards/work.img" --script "$WORK/script.txt"
```

The script language supports:

```text
ready
shot:name                 # writes shots/name.png (settled 480x800 frame)
touch:x,y                 # tap at screen coordinates; x,y are 480x800 px
touch:x,y:800             # hold/long-press
wait-screen               # wait for the screen to settle
wait-quiet:5              # wait until quiet for 5 s (scans/network)
wait:2
```

Launch the plugin from Home → Plugins using the real touch coordinates from
the plugin's emulator captures or elements files (Library: Plugins tile
`90,615`, Library row `120,215` on the 480×800 X4 Pro). Each run records
`frames/`, `shots/`, `frames.json`/`run.jsonl` and `log.txt`; read guest
millisecond timestamps from those files for timing chips. Never invent
timings; label a chip with the exact measured calculation (single run, not an
average) and state the source.

Capture enough real states for every beat (tap result, sheet, confirmation,
cancel, success, error, scroll, long-press result, relaunch). Every image in
the video must be a real settled capture — the renderer only adds explanatory
overlays (wipes, tap/hold rings, highlight boxes, badges, captions, timing
chips). For network-dependent plugins, capture real success/error states or
supported test fixtures; do not fake a screen. Record any untested path as a
limit in the notes.

## 3. Author the scenes config

Create `$WORK/scenes.js` by copying
`examples/library.scenes.js` and adapting it. The module exports:

```js
module.exports = {
  meta: {
    name: 'Plugin', version: '0.1.0',
    header: 'PLUGIN 0.1.0',                 // top-left header
    headerRight: 'REAL EINK-QEMU CAPTURES  ·  XTEINK X4 PRO  ·  480×800',
    footer: 'Plugin 0.1.0  ·  use-case demo  ·  real eink-qemu frames',
    deviceLabel: 'X4 PRO  ·  E-INK',
    videoTitle: 'Plugin 0.1.0 — Use-case demo',
    comment: 'Real eink-qemu X4 Pro 480x800 captures, composed at 1920x1080 @ 30 fps',
    out: '/path/to/plugins/<plugin>/build/qa/<plugin>-<version>-usecases.mp4',
  },
  assets: { name: '/absolute/or/relative/path.png', ... }, // relative to scenes.js
  intro: {
    kicker, title, version, tagline,
    description: ['at most 3 lines'],
    items: ['Up to 8 use cases' | ['01', 'label']],
    image: 'asset-or-path', dur: 5.0, footer: '...',
  },
  end: {
    kicker: 'DEMO COMPLETE', category: '8 / 8 USE CASES',
    title: '...', lead: '...',
    items: ['Up to 8 checklist rows'],
    method: [['FINAL BUILD', '...'], ['GATES', '...'], ['SOURCES', '...'], ['MORE', '...']], // up to 4
    image: 'asset-or-path', dur: 6.0,
    highlightBoxes: [{ x, y, w, h }], boxesAt: 0.7,
    source: 'eink-qemu X4 Pro · ...',
  },
  scenes: [
    {
      num: 1, category: 'CACHED LAUNCH',
      title: 'Cached launch,\nstraight to your shelf',   // up to 2 lines
      lead: 'One sentence shown under the title.',
      steps: ['Step 1', 'Step 2', 'Step 3'],             // 1..5 steps
      source: 'eink-qemu · runs/<name> — frames ...',
      beats: [
        { image: 'capture', dur: 1.4, step: 0,
          action: 'Tap the Plugins tile',               // ON SCREEN action strip
          detail: 'Home screen · Plugins tile at (90, 615)', // current-step detail
          tap: { x: 90, y: 615, at: 0.35 } },           // screen px, start time in beat
        { image: 'capture2', dur: 4.8, step: 1,
          action: 'Recent opens from cache', detail: '...',
          boxes: [{ x: 21, y: 132, w: 438, h: 44 }],    // optional highlights, 480x800 px
          timing: { value: '741 ms', label: 'LIBRARY TAP → SETTLED FRAME' },
          badge: 'RELAUNCHED' },                        // optional top badge
      ],
    },
  ],
};
```

Beat fields:

- `image` (asset key or path), `dur` (seconds, >0), `step` (0-based, must be
  monotonic within the scene), `action`, `detail`.
- `tap: {x, y, at, label?, dur?, hold?}` — animated tap ring label; screen
  coordinates in 480×800 pixels; `hold` or `tap.hold:true` uses the long-press
  ring (default 0.82 s sweep, label default `Hold`).
- `hold: {x, y, at}` — shorthand for a long-press ring.
- `boxes: [{x,y,w,h}]` — orange/white highlight outlines (480×800 px;
  `boxesAt` optional delay, default 0.34 s).
- `timing: {value, label}` — mint timing chip in the action strip; keep
  `label` short and uppercase-friendly.
- `badge` — top-of-device badge (e.g. `READER HANDOFF`, `RELAUNCHED`).
- `wipe` — optional wipe duration; default 0.34 s (0.19 s for short beats),
  capped at 58% of the beat.

Constraints checked by the renderer: 1–5 steps per scene, monotonic `step`,
at most 8 intro cards, 8 end checklist rows, 4 method rows, and every image
must be an existing 480×800 PNG. Keep action/detail/source text short enough
to fit on one line; the renderer shrinks fonts to fit but tiny text is a
design smell. The target output is 1920×1080 @ 30 fps.

Design system (do not change casually; it keeps the plugin series coherent):
Lato + Fira Code fonts, dark navy gradient with dot grid, accent orange
`#ff6b3d`, mint `#7ee0c3`, device mockup 624×1010 at (84, 36) with the
570×950 screen, right column at x=780 width 1068, bottom progress bar with
scene ticks. Keep the same rhythm: 3–4 s for most beats, longer holds on
dense screens, 5 s intro, 6 s end card.

## 4. Render and inspect

Install the canvas dependency in the work dir (the renderer resolves it from
`--work`):

```sh
mkdir -p "$WORK" && cd "$WORK" && npm install @napi-rs/canvas@^0.1.80
```

Run from the repo root with `R=.agents/skills/plugin-demo-video`:

```sh
node $R/scripts/render-demo.js --scenes "$WORK/scenes.js" --work "$WORK" --check
node $R/scripts/render-demo.js --scenes "$WORK/scenes.js" --work "$WORK" --preview 2.5,14.2,68.0
node $R/scripts/render-demo.js --scenes "$WORK/scenes.js" --work "$WORK" --out plugins/<plugin>/build/qa/<plugin>-<version>-usecases.mp4
```

`--check` prints the timeline and validates steps/config. `--preview`
writes PNGs to `$WORK/preview/tXXXXXX.png`; inspect them with the image
reader and fix layout/text/capture issues before the full render. Use
`--start <s> --end <s>` for a quick partial MP4 during iteration; a full
~93 s render takes about 50 s. `--out` defaults to `meta.out`.

Requirements: Node with `@napi-rs/canvas`, `ffmpeg` on PATH, fonts at
`/usr/share/fonts/lato-fonts/` and `/usr/share/fonts/fira-code/`. The script
throws a clear error if any are missing.

## 5. Verify

```sh
$R/scripts/verify-demo-video.sh plugins/<plugin>/build/qa/<plugin>-<version>-usecases.mp4 "$WORK/verify"
```

This checks H.264 High / yuv420p / 1920×1080 / 30 fps / no audio, clean full
decode, faststart (`moov` before `mdat`), no black segments, and extracts 12
evenly spaced sample frames. Open the sample frames (and ideally a contact
sheet of every scene, or the `$WORK/preview` stills) and verify every caption,
tap ring, highlight box, timing chip and step matches the real capture. Read
`frames.json`/`run.jsonl` yourself for any timing shown. Check there are no
clipped captions or broken frames.

Write `plugins/<plugin>/build/qa/usecases-notes.md` with: deliverables/format/SHA-256,
a time-ordered scene table, covered use cases and explicit limits, measured
timings table (run, calculation), source capture mapping, exact emulator
commands and scripts, verification results, and repository hygiene notes.

## 6. Publish to README (GitHub inline playback)

GitHub does **not** play an MP4 committed to the repo from Markdown
(`![demo](screenshots/demo.mp4)` renders a broken image; `<video src="relative.mp4">`
is stripped). It does render an inline `<video controls muted>` player for a
GitHub **attachment URL** (`https://github.com/user-attachments/assets/<uuid>`)
placed alone on its own paragraph, with blank lines before and after.

GitHub attachment limits (free plan checked): 10 MB for videos/images/GIFs
(100 MB for videos on paid plans; H.264 recommended). If the rendered MP4 is
over 10 MB, make a GitHub-sized copy in the work dir and inspect frames
before uploading:

```sh
ffmpeg -y -i plugins/<plugin>/build/qa/<plugin>-<version>-usecases.mp4 \
  -c:v libx264 -preset slow -crf 19 -profile:v high -level 4.2 \
  -pix_fmt yuv420p -movflags +faststart -an "$WORK/github.mp4"
stat -c %s "$WORK/github.mp4"   # keep comfortably under 10,000,000 bytes
```

Upload with the authenticated `gh` CLI using a temporary issue (there is no
separate upload endpoint; canceling/deleting the issue does not remove the
attachment):

```sh
OUT=$(gh issue create --repo <owner/repo> \
  --title "Temporary upload for README demo video" \
  --body "Temporary issue used only to upload the demo video for the README inline player." \
  --attach "$WORK/github.mp4")
NUM=$(printf '%s\n' "$OUT" | sed -E 's#.*/issues/([0-9]+).*#\1#')
gh issue view "$NUM" --repo <owner/repo> --json body -q .body
# copy the https://github.com/user-attachments/assets/<uuid> URL
# verify GitHub Markdown turns the bare URL into a player:
gh api markdown -f mode=gfm -f context=<owner/repo> \
  -f text="$(printf '## Demo\n\n%s\n\nAfter' "$URL")"
gh issue delete "$NUM" --repo <owner/repo> --yes
curl -sL -r 0-1023 -o /dev/null -w 'http=%{http_code} type=%{content_type}\n' "$URL"
# expect http=206 type=video/mp4 (attachment persists after issue deletion)
```

If `gh issue create --attach` is unavailable or the repo disallows temporary
issues, ask the user to upload via the GitHub web editor (edit the README,
drag-drop the MP4 into the editor, copy the inserted `user-attachments`
URL) rather than guessing another upload path or asking for tokens in chat.

Update `plugins/<plugin>/README.md`:

```markdown
## Demo

https://github.com/user-attachments/assets/<uuid>

[Download the <Plugin> <version> use-case demo](screenshots/<prefix>-usecases.mp4)
(93 s MP4, 1080p, silent) — one-sentence summary of the walkthrough.
```

Keep the bare URL in its own paragraph; inside a sentence or blockquote GitHub
renders it as a plain link. Keep the full-quality repo MP4 for download; the
attachment lives outside git history. Do not add a separate poster unless the
user wants one. If the repo file is over 10 MB that is fine for the download
link, but only the under-10 MB re-encode can be uploaded as an attachment.

## 7. Hygiene checklist

- `build/qa/` and `node_modules/` stay untracked; only `screenshots/` copy,
  README and optionally CHANGELOG change in git.
- No real books/people or user SD card contents; fabricated fixtures only.
- No fake UI screenshots, invented timings or unstated stitched states.
- Plugin source/tests/goldens/fixtures untouched.
- Remove old-version screenshots only when the repo convention says so
  (e.g. Library keeps only the latest release run).
- Run `git status` to confirm only intended files; do not commit/push unless
  asked; never upload to the physical reader.

## Reference files

- `examples/library.scenes.js` — complete proven config for the 93.10 s
  Library 0.4.0 video (reproduces it byte-for-byte with the renderer).
- `references/case-study-library-0.4.0.md` — capture setup, scene table,
  timings, verification numbers and lessons from the Library video.
- `scripts/render-demo.js` — canvas + ffmpeg renderer.
- `scripts/verify-demo-video.sh` — MP4 checks and sample frame extraction.
