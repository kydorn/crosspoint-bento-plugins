# Case study — Library 0.4.0 use-case video

Reference run that the skill and `examples/library.scenes.js` were built from.
Some temporary paths below are historical and may be cleaned up later; keep the
raw QA frames under `/tmp/opencode/qa/` or copy the ones you need into your
work dir before re-rendering.

## Output

- Full-quality MP4: `plugins/bento-library/build/qa/library-0.4.0-usecases.mp4`,
  **93.10 s** (2,793 frames), 1920×1080 @ 30 fps, H.264 High@L4.2,
  `yuv420p`, +faststart, silent (one video stream, no audio),
  **12,357,145 bytes**, SHA-256
  `2960961bb0cefe2bef1fbc69f9dca486e9e835b9e441abde5aed9e9429c3acca`.
- Tracked copy: `plugins/bento-library/screenshots/r6-usecases.mp4` (same bytes).
- GitHub inline attachment: CRF 19 re-encode, **7,363,549 bytes**
  (under the free-plan 10 MB attachment limit), uploaded via a temporary
  issue and deleted; URL
  `https://github.com/user-attachments/assets/37dca141-01f0-4587-8352-654f508454c8`
  embedded on its own line in `plugins/bento-library/README.md`. Live rendered page has
  `<video controls muted>`.
- Notes: `plugins/bento-library/build/qa/usecases-notes.md` (working artifact).

## Timeline (8 use cases)

| Time | Scene | Highlights / measured chips |
|---|---|---|
| 00:00–00:05.0 | Intro | Title, tagline, 8 use-case cards |
| 00:05.0–00:12.7 | 1 Cached launch | Home → Plugins → Recent from cache; 741 ms chip |
| 00:12.7–00:21.3 | 2 Action sheet | *The Glass Tide* sheet, metadata, 42%, Continue/Pin/Delete/Cancel; outside + Back cancel |
| 00:21.3–00:27.7 | 3 Reader handoff | Continue → Indexing → real reader page; 362 ms and 2.65 s guest chips |
| 00:27.7–00:39.2 | 4 Pin / persist / unpin | Pin flips, PINNED section, relaunch persists, Unpin clears; 393 ms / 581 ms / 541 ms |
| 00:39.2–00:49.8 | 5 Safe delete | Cancel focused + Back safe cancel, confirm → rescan → 1/22 books; 4.35 s / 8.14 s |
| 00:49.8–01:05.7 | 6 Tabs & groups | Visible tabs → Series; Title/Author/Series sorting; long-press Books ↔ Groups; inactive Author; Recent no-op |
| 01:05.7–01:18.4 | 7 Contextual Back | Heading chip → overview → group → Back → overview → Books → Plugins; plain Back exits |
| 01:18.4–01:27.1 | 8 Search → sheet | Real `g l a s s` keyboard taps → 4 matches → same action sheet |
| 01:27.1–01:33.1 | End card | 8/8 checklist, final build/gates/sources |

## Capture setup used

```sh
export LD_LIBRARY_PATH=/tmp/opencode/eink-qemu/qemu/lib/x86_64-linux-gnu
E=/tmp/opencode/eink-qemu/qemu/bin/eink-qemu
COMMON="/tmp/opencode/dessen-library/firmware-x4pro.bin \
  --put plugins/bento-library/build/plugin/bento-library=/plugins --machine x4pro"
$E run $COMMON --out <work>/runs/<name> --sd <throwaway-card.img> --script <script.txt>
```

- Base QA card: `/tmp/opencode/qa/card-base.img`; first run (`cold`) builds the
  cached 20-book card, later runs copy that `card.img`.
- Six fresh runs under `/tmp/opencode/demo-video/runs/`: `demo-cold`,
  `demo-search`, `demo-groups`, `demo-back`, `demo-sheet`, `demo-reader`.
- `demo-reader`: replaced the fabricated *The Glass Tide* EPUB only on the
  throwaway `reader-work.img` with a generated valid 3-chapter EPUB
  (`make_valid_epub.py`) to show a real rendered reader page instead of the
  indexing error. The video uses the existing 42% QA sheet frame before the
  handoff.
- Exact emulator scripts live in `/tmp/opencode/demo-video/scripts/`
  (`cold.txt`, `search.txt`, `groups.txt`, `back.txt`, `sheet.txt`,
  `reader.txt`) and are also listed in `plugins/bento-library/build/qa/usecases-notes.md`.
- Touch coordinates for Library 0.4.0 (480×800): Home Plugins `90,615`;
  Library row `120,215`; search icon `438,32`; keyboard `g 239,630`,
  `l 423,630`, `a 55,630`, `s 101,630`, OK `415,760`; first result `240,168`;
  back arrow `30,30`; long-press is `touch:x,y:800`.

## Engine and assets

- Renderer geometry: 1920×1080, 30 fps; device `{x:84,y:36,w:624,h:1010,ox:27,oy:26,sw:570,sh:950}`;
  right column `{x:780,w:1068,r:1848}`; fonts Lato + Fira Code from
  `/usr/share/fonts/lato-fonts/` and `/usr/share/fonts/fira-code/`.
- Input captures must be exactly 480×800 PNGs; the renderer rejects other
  sizes. 46 distinct real captures were used.
- `@napi-rs/canvas@^0.1.80` in the work dir; ffmpeg `libx264 -preset slow
  -crf 18 -profile:v high -level 4.2 -pix_fmt yuv420p -r 30 -g 60
  -movflags +faststart -an`; full render ~49 s.
- The generalized renderer at `scripts/render-demo.js` with
  `examples/library.scenes.js` reproduced the original MP4 byte-for-byte
  (same SHA-256 above), proving the template did not change the visual design.

## Verification performed

- `ffprobe`: H.264 High@L4.2, 1920×1080, yuv420p, 30/1 fps, 2,793 frames,
  93.100000 s, 12,357,145 bytes, no audio stream.
- Clean full decode; faststart atoms `ftyp@0`, `moov@32`, `free@32112`,
  `mdat@32120`; `blackdetect=d=0.1:pix_th=0.02` found no black segments;
  per-second luma YAVG ranged 74.16–83.32; 38 sample frames inspected.
- GitHub embed verified via `gh api markdown`: bare user-attachments URL
  becomes `<video ... controls muted ...>`; attachment serves `video/mp4`
  (HTTP 206 on range GET) after the temporary issue is deleted.

## Lessons / gotchas

- GitHub README playback needs an uploaded attachment URL; a committed MP4
  link only offers download. Keep an under-10 MB CRF 19 copy for upload, and
  inspect frames after re-encoding — Library's 12.36 MB → 7.36 MB looked
  identical at 1080p.
- `gh issue create --attach` uploads the file and prints an issue URL; the
  attachment URL lives in the issue body. Delete the issue with
  `gh issue delete <n> --repo <owner/repo> --yes`; the asset URL still works
  (verified after deletion).
- Library's e-ink screen has no cover embedded in the fixture EPUB, so the
  sheet shows the firmware placeholder cover; say so in the notes rather than
  substituting an invented image.
- Long-press beats need `touch:x,y:800` in the emulator script and `hold:`
  (not `tap:`) in the scenes config. E-ink wipes, rings and highlight boxes
  are composited overlays; the screen pixels themselves are real settled
  captures.
- Timing chips are single-run guest-clock deltas from `frames.json` /
  `run.jsonl`; keep the calculation in the notes.
