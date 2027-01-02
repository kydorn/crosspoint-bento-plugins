#!/usr/bin/env python3
"""Measure Bento Apps startup on eink-qemu X4 Pro from DessenApp entry.

Builds three fixture cards (warm fresh cache, stale auto-check, cold no-cache),
runs each app folder (old and new) on the same cards, and reports guest ms from
`[ACT] Entering activity: DessenApp` to the first app displayBuffer and panel
frame, plus the first loaded-list frame.

Requires `dsn` and `eink-qemu` (and the X4 Pro firmware) in the environment.
Run from the plugin folder: python3 tools/measure_startup.py --old <dir> --new build/plugin/bento-apps
"""
from __future__ import annotations

import argparse
import json
import re
import shutil
import struct
import subprocess
import sys
import zlib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
FIX = ROOT / "tests" / "fixtures" / "storage"
FRESH_TS = 1767257900  # 2026-01-01 08:58:20 UTC, just before the emulator RTC base
SCENARIOS = {
    # fixture, patch cache fresh, script steps
    "warm-fresh": ("updates", True, ["ready", "shot:first", "wait:3", "shot:settled"]),
    "stale-check": ("updates", False, ["ready", "shot:first", "wait:3", "shot:cached", "wait:6", "shot:checked"]),
    "cold-empty": (
        "cold-self",
        False,
        ["ready", "shot:first", "wait:4", "shot:s4", "wait:4", "shot:s8", "wait:4", "shot:s12",
         "wait:4", "shot:s16", "wait:4", "shot:s20", "wait:4", "shot:s24"],
    ),
}


def fnv1a64(data: bytes) -> int:
    h = 0xCBF29CE484222325
    for b in data:
        h ^= b
        h = (h * 0x100000001B3) & 0xFFFFFFFFFFFFFFFF
    return h


def patch_bnas(path: Path, ts: int) -> None:
    b = bytearray(path.read_bytes())
    assert b[:4] == b"BNAS" and b[4] == 1, path
    struct.pack_into("<I", b, 11, ts)
    struct.pack_into("<Q", b, len(b) - 8, fnv1a64(bytes(b[:-8])))
    path.write_bytes(b)


def build_card(name: str, out: Path) -> Path:
    fixture, fresh, _ = SCENARIOS[name]
    src = FIX / fixture
    stage = out / f"stage-{name}"
    card = out / f"{name}.img"
    shutil.rmtree(stage, ignore_errors=True)
    stage.mkdir(parents=True)
    shutil.copytree(src / "app", stage / "plugins" / "bento-apps")
    for name_ in (".crosspoint", ".plugins", "plugins"):
        if (src / name_).is_dir():
            shutil.copytree(src / name_, stage / name_, dirs_exist_ok=True)
    if fresh:
        patch_bnas(stage / "plugins" / "bento-apps" / "apps-cache.a", FRESH_TS)
    card.unlink(missing_ok=True)
    subprocess.run(["eink-qemu", "sd", "new", str(card)], check=True, stdout=subprocess.DEVNULL)
    entries = sorted(p.name for p in stage.iterdir())
    if entries:
        subprocess.run(["eink-qemu", "sd", "put", str(card), *entries, "--to", "/"],
                       cwd=stage, check=True, stdout=subprocess.DEVNULL)
    for hf in stage.rglob(".*"):
        if not hf.is_file():
            continue
        rel = hf.relative_to(stage)
        target = "/" + str(rel.parent)
        subprocess.run(["eink-qemu", "sd", "mkdir", str(card), target],
                       check=False, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        subprocess.run(["eink-qemu", "sd", "put", str(card), str(hf), "--to", target],
                       check=True, stdout=subprocess.DEVNULL)
    shutil.rmtree(stage, ignore_errors=True)
    return card


def png_gray_rows(path: Path):
    """Decode eink-qemu's 480x800 8-bit grayscale non-interlaced PNG."""
    b = path.read_bytes()
    assert b[:8] == b"\x89PNG\r\n\x1a\n", path
    pos = 8
    idat = bytearray()
    w = h = None
    while pos < len(b):
        n = struct.unpack(">I", b[pos:pos + 4])[0]
        kind = b[pos + 4:pos + 8]
        data = b[pos + 8:pos + 8 + n]
        pos += 12 + n
        if kind == b"IHDR":
            w, h, depth, color, _, _, interlace = struct.unpack(">IIBBBBB", data)
            assert depth == 8 and color == 0 and interlace == 0, path
        elif kind == b"IDAT":
            idat.extend(data)
        elif kind == b"IEND":
            break
    raw = zlib.decompress(bytes(idat))
    stride = w
    rows = []
    prev = bytearray(stride)
    off = 0
    for _ in range(h):
        f = raw[off]
        cur = bytearray(raw[off + 1:off + 1 + stride])
        off += 1 + stride
        if f == 1:
            for x in range(1, stride):
                cur[x] = (cur[x] + cur[x - 1]) & 0xFF
        elif f == 2:
            for x in range(stride):
                cur[x] = (cur[x] + prev[x]) & 0xFF
        elif f == 3:
            for x in range(stride):
                left = cur[x - 1] if x else 0
                cur[x] = (cur[x] + ((left + prev[x]) >> 1)) & 0xFF
        elif f == 4:
            for x in range(stride):
                a = cur[x - 1] if x else 0
                c = prev[x - 1] if x else 0
                p = a + prev[x] - c
                pa, pb, pc = abs(p - a), abs(p - prev[x]), abs(p - c)
                pred = a if pa <= pb and pa <= pc else (prev[x] if pb <= pc else c)
                cur[x] = (cur[x] + pred) & 0xFF
        else:
            assert f == 0, f
        rows.append(cur)
        prev = cur
    return rows


def dark_body(path: Path) -> int:
    rows = png_gray_rows(path)
    return sum(1 for row in rows[110:740] for v in row if v < 128)


def classify(frame_path: Path) -> str:
    n = dark_body(frame_path)
    if n > 45000:
        return "list"
    if n > 15000:
        return "skeleton"
    return "other"


def parse_run(run_dir: Path) -> dict:
    log = (run_dir / "log.txt").read_text(errors="replace")
    entry = int(re.search(r"\[(\d+)\] \[DBG\] \[ACT\] Entering activity: DessenApp", log).group(1))
    displays = [int(m.group(1)) for m in re.finditer(r"\[(\d+)\] \[DBG\] \[GFX\] Time = \d+ ms from clearScreen to displayBuffer", log)]
    app_displays = [t for t in displays if t >= entry]
    frames = json.loads((run_dir / "frames.json").read_text())
    app_frames = []
    for f in frames:
        if f["guest_ms"] < entry:
            continue
        p = run_dir / f["file"]
        app_frames.append({
            "guest_ms": f["guest_ms"],
            "delta_ms": f["guest_ms"] - entry,
            "kind": classify(p),
            "file": f["file"],
            "body_ink": dark_body(p),
        })
    first = app_frames[0] if app_frames else None
    first_list = next((f for f in app_frames if f["kind"] == "list"), None)
    first_display_delta = app_displays[0] - entry if app_displays else None
    list_display_delta = None
    if first_list is not None:
        # displayBuffer and panel frames are emitted in the same order.
        idx = app_frames.index(first_list)
        if idx < len(app_displays):
            list_display_delta = app_displays[idx] - entry
    return {
        "entry_ms": entry,
        "first_display_delta_ms": first_display_delta,
        "first_frame": first,
        "first_list": first_list,
        "first_list_display_delta_ms": list_display_delta,
        "app_frames": app_frames,
    }


def run_one(app_dir: Path, card: Path, name: str, out: Path, rep: int, label: str) -> dict:
    steps = SCENARIOS[name][2]
    cmd = ["dsn", "run", "--board", "x4pro", "--app", str(app_dir), "--card", str(card), "--headless", *steps]
    proc = subprocess.run(cmd, cwd=ROOT, text=True, capture_output=True, timeout=600)
    outlog = out / f"{name}-{label}-{rep}.log"
    outlog.write_text(proc.stdout + proc.stderr)
    m = re.findall(r"^run: (.*) \(", proc.stdout, re.M)
    if proc.returncode != 0 or not m:
        raise RuntimeError(f"dsn run failed ({proc.returncode}); see {outlog}")
    run_dir = (ROOT / m[-1]).resolve()
    info = parse_run(run_dir)
    info["run_dir"] = str(run_dir)
    info["log"] = str(outlog)
    return info


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--old", required=True, help="old built app folder")
    ap.add_argument("--new", default=str(ROOT / "build" / "plugin" / "bento-apps"))
    ap.add_argument("--out", default="/tmp/opencode/bento-apps-startup/measure")
    ap.add_argument("--reps", type=int, default=1)
    args = ap.parse_args()
    out = Path(args.out)
    out.mkdir(parents=True, exist_ok=True)
    cards = {name: build_card(name, out) for name in SCENARIOS}
    # dsn run stages --app at /plugins/<folder name>; keep the basename
    # bento-apps so the app's own cache/icons are found whatever the archive name.
    staged_apps = {}
    for label, folder in (("old", Path(args.old)), ("new", Path(args.new))):
        dest = out / "apps" / label / "bento-apps"
        shutil.rmtree(dest.parent, ignore_errors=True)
        shutil.copytree(folder, dest)
        staged_apps[label] = dest
    results = []
    for name in SCENARIOS:
        for label in ("old", "new"):
            for rep in range(1, args.reps + 1):
                info = run_one(staged_apps[label], cards[name], name, out, rep, label)
                info.update(scenario=name, build=label, rep=rep)
                results.append(info)
                first = info["first_frame"] or {}
                lst = info["first_list"] or {}
                print(f"{name:11} {label} #{rep}: first {first.get('kind')} render+{info['first_display_delta_ms']}ms "
                      f"frame+{first.get('delta_ms')}ms ({first.get('file')}); list render+{info['first_list_display_delta_ms']}ms "
                      f"frame+{lst.get('delta_ms')}ms ({lst.get('file')}); run {info['run_dir']}", flush=True)
    (out / "results.json").write_text(json.dumps(results, indent=2) + "\n")
    return 0


if __name__ == "__main__":
    sys.exit(main())
