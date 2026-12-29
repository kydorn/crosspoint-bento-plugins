#!/usr/bin/env python3
"""Generate Reading Stats' fabricated test fixtures and 64x64 icon.

Everything here is invented and deterministic: reading-session logs (full,
books'-worth, long, large, corrupt/empty), BTS1 v1 stats.cache variants
(valid, appendable, corrupt), inspect-only loading/no-clock markers, and the
plugin's own 64x64 opaque black/white heat-map/chart icon.

Run:  python3 tools/gen_fixtures.py
"""

from __future__ import annotations

import datetime as dt
import json
import shutil
import struct
import zlib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
FIXTURES = ROOT / "tests" / "fixtures"

STATS_CACHE_BYTES = 2062
STATS_FINGERPRINT_BYTES = 32
RING_DAYS = 371
MAX_COMPLETIONS = 64
START_MIN = 946_684_800
START_MAX = 0xF000_0000
SECS_MAX = 7 * 86_400


def fnv1a64(data: bytes) -> int:
    h = 0xCBF29CE484222325
    for b in data:
        h ^= b
        h = (h * 0x100000001B3) & 0xFFFFFFFFFFFFFFFF
    return h


# ----------------------------------------------------------------- PNG


def png_gray64(pixels: list[list[int]]) -> bytes:
    assert len(pixels) == 64 and all(len(row) == 64 for row in pixels)
    raw = bytearray()
    for row in pixels:
        raw.append(0)
        raw.extend(row)

    def chunk(kind: bytes, data: bytes) -> bytes:
        return (
            struct.pack(">I", len(data))
            + kind
            + data
            + struct.pack(">I", zlib.crc32(kind + data) & 0xFFFFFFFF)
        )

    ihdr = struct.pack(">IIBBBBB", 64, 64, 8, 0, 0, 0, 0)
    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", ihdr)
        + chunk(b"IDAT", zlib.compress(bytes(raw), 9))
        + chunk(b"IEND", b"")
    )


def heat_cell_icon(img: list[list[int]], x: int, y: int, size: int, level: int) -> None:
    def rect(rx: int, ry: int, rw: int, rh: int, v: int) -> None:
        for yy in range(max(0, ry), min(64, ry + rh)):
            for xx in range(max(0, rx), min(64, rx + rw)):
                img[yy][xx] = v

    if level == 3:
        rect(x, y, size, size, 0)
        return
    rect(x, y, size, size, 255)
    rect(x, y, size, 1, 0)
    rect(x, y + size - 1, size, 1, 0)
    rect(x, y + 1, 1, size - 2, 0)
    rect(x + size - 1, y + 1, 1, size - 2, 0)
    if level == 1:
        dot = max(2, (size - 2) // 2)
        rect(x + (size - dot) // 2, y + (size - dot) // 2, dot, dot, 0)
    elif level == 2:
        inner = size - 2
        half = max(1, inner // 2)
        rect(x + 1, y + size - 1 - half, inner, half, 0)


def reading_stats_icon() -> bytes:
    img = [[255] * 64 for _ in range(64)]

    def rect(x: int, y: int, w: int, h: int, v: int = 0) -> None:
        for yy in range(max(0, y), min(64, y + h)):
            for xx in range(max(0, x), min(64, x + w)):
                img[yy][xx] = v

    # Opaque black/white rounded-square frame matching the repo icon style.
    rect(5, 5, 54, 54, 0)
    rect(8, 8, 48, 48, 255)
    # 5x4 heat-map grid (6 px cells, 2 px gaps) with the four levels.
    pattern = [
        [0, 1, 0, 2, 0],
        [1, 2, 3, 1, 0],
        [0, 2, 3, 1, 2],
        [1, 0, 2, 0, 1],
    ]
    for row, levels in enumerate(pattern):
        for col, level in enumerate(levels):
            heat_cell_icon(img, 13 + col * 8, 12 + row * 8, 6, level)
    # Compact bar chart along the bottom: baseline + four rising bars.
    rect(12, 51, 40, 2, 0)
    for i, (x, h) in enumerate([(15, 6), (25, 3), (35, 9), (45, 5)]):
        rect(x, 51 - h, 6, h, 0 if i != 1 else 255)
        if i == 1:
            rect(x, 51 - h, 6, 1, 0)
            rect(x, 50, 6, 1, 0)
            rect(x, 49, 1, 2, 0)
            rect(x + 5, 49, 1, 2, 0)
    return png_gray64(img)


# ----------------------------------------------------------------- sessions


def utc_epoch(year: int, month: int, day: int, hour: int = 0, minute: int = 0) -> int:
    return int(dt.datetime(year, month, day, hour, minute, tzinfo=dt.timezone.utc).timestamp())


def day_start_epoch(day_offset: int) -> int:
    base = utc_epoch(2025, 11, 24)
    return base + day_offset * 86400


def session_line(doc: str, start: int, secs: int, tz: int = 0, frm: int = 0, to: int = 0,
                 title: str = "Fabricated Session", path: str = "/books/the-glass-tide.epub",
                 clk: int = 1) -> str:
    obj = {
        "doc": doc,
        "start": start,
        "secs": secs,
        "tz": tz,
        "from": frm,
        "to": to,
        "title": title,
        "path": path,
        "clk": clk,
    }
    return json.dumps(obj, separators=(",", ":"), ensure_ascii=True)


def doc_hash(ch: str) -> str:
    return (ch * 64)[:64]


def full_sessions() -> bytes:
    lines = []
    # Today (Mon 2025-11-24): 30m + 15m completion doc 1 (45m today -> level 3).
    lines.append(session_line(doc_hash("1"), utc_epoch(2025, 11, 24, 9), 1800, 0, 0, 10000, "The Glass Tide"))
    lines.append(session_line(doc_hash("1"), utc_epoch(2025, 11, 24, 10), 900, 0, 10000, 10000, "The Glass Tide"))
    # Yesterday: 60m, progress 5000 (level 3).
    lines.append(session_line(doc_hash("2"), utc_epoch(2025, 11, 23, 20), 3600, 0, 0, 5000, "Night Orchard"))
    # 2 days ago: 30m, completion doc 3 (level 2).
    lines.append(session_line(doc_hash("3"), utc_epoch(2025, 11, 22, 21), 1800, 0, 5000, 10000, "Lantern Coast Stories"))
    # 3 days ago: 20m, progress 2500 (level 2).
    lines.append(session_line(doc_hash("4"), utc_epoch(2025, 11, 21, 12), 1200, 0, 0, 2500, "Tidewright"))
    # Leftmost heat-map column (Mon 2024-11-25 = today - 364) level 1.
    lines.append(session_line(doc_hash("6"), utc_epoch(2024, 11, 25, 12), 600, 0, 0, 0, "A Year Ago"))
    # Earlier 5-day streak (Oct 10-14) so best_streak = 5, current = 4 (level 1);
    # its last line stays last so the append fixture restores best 5.
    for i, day in enumerate(range(10, 15)):
        lines.append(session_line(doc_hash("5"), utc_epoch(2025, 10, day, 12), 600, 0, 0, 1000, f"Earlier {i}"))
    return ("\n".join(lines) + "\n").encode()


def worth_sessions() -> bytes:
    lines = [
        session_line(doc_hash("a"), utc_epoch(2025, 11, 24, 9), 600, 0, 0, 9000, "The Glass Tide"),
        session_line(doc_hash("b"), utc_epoch(2025, 11, 23, 20), 600, 0, 1000, 8000, "Night Orchard"),
    ]
    return ("\n".join(lines) + "\n").encode()


def large_stats_sessions() -> bytes:
    """123-day current streak; today 318 min -> 5h 18m formatting."""
    base = dt.date(2025, 11, 24)
    lines = []
    for days_ago in range(123):
        day = base - dt.timedelta(days=days_ago)
        secs = 19080 if days_ago == 0 else 600
        lines.append(session_line(
            doc_hash("L"), utc_epoch(day.year, day.month, day.day, 12), secs,
            0, 0, 10000, "Large Log",
        ))
    return ("\n".join(lines) + "\n").encode()


def long_log_sessions() -> bytes:
    lines = []
    for i in range(1050):
        day = day_start_epoch(-(i % 30))
        start = day + 8 * 3600 + (i % 12) * 600
        lines.append(session_line(doc_hash("d"), start, 30, 0, 0, 0, "Long Log"))
    return ("\n".join(lines) + "\n").encode()


# ----------------------------------------------------------------- stats cache


def stats_cache_for(log: bytes, today: int) -> bytes:
    """Encode the versioned incremental reading-log tally cache for `log`.

    Mirrors dessen-data::reading::{Tally, encode_stats_cache}: 42-byte header,
    64 completion hashes, progress_bp, 371-day ring, trailing FNV-1a-64 sum.
    """
    days = [0] * RING_DAYS
    newest_day = None
    valid_sessions = 0
    total_seconds = 0
    completions: list[int] = []
    overflow = False
    progress_bp = 0
    lines = log.split(b"\n")
    complete = lines[:-1]
    consumed = 0
    for raw in complete:
        consumed += len(raw) + 1
        try:
            obj = json.loads(raw)
        except Exception:
            continue
        if not isinstance(obj, dict):
            continue
        doc = obj.get("doc")
        start = obj.get("start")
        secs = obj.get("secs")
        if not isinstance(doc, str) or not isinstance(start, int) or not isinstance(secs, int):
            continue
        if isinstance(start, bool) or isinstance(secs, bool):
            continue
        if not (START_MIN <= start <= START_MAX) or not (1 <= secs <= SECS_MAX):
            continue
        tz = obj.get("tz")
        frm = obj.get("from")
        to = obj.get("to")
        tz = tz if isinstance(tz, int) and not isinstance(tz, bool) else 0
        frm = frm if isinstance(frm, int) and not isinstance(frm, bool) else 0
        to = to if isinstance(to, int) and not isinstance(to, bool) else 0
        tz = max(-720, min(840, tz))
        frm = max(0, min(10000, frm))
        to = max(0, min(10000, to))
        day = (start + tz * 60) // 86400
        if day > today:
            continue
        total_seconds = min(0xFFFFFFFFFFFFFFFF, total_seconds + secs)
        if day < today - (RING_DAYS - 1):
            valid_sessions += 1
        else:
            valid_sessions += 1
            if newest_day is None or day > newest_day:
                newest_day = day
            days[day % RING_DAYS] = min(0xFFFFFFFF, days[day % RING_DAYS] + secs)
        if to > frm:
            progress_bp = min(0xFFFFFFFFFFFFFFFF, progress_bp + (to - frm))
        if to == 10000 and doc:
            h = fnv1a64(doc.encode())
            h = 1 if h == 0 else h
            if h not in completions:
                if len(completions) < MAX_COMPLETIONS:
                    completions.append(h)
                else:
                    overflow = True
    out = bytearray(STATS_CACHE_BYTES)
    out[0:4] = b"BTS1"
    out[4] = 2
    out[5] = 1
    struct.pack_into("<i", out, 6, today)
    struct.pack_into("<I", out, 10, consumed)
    prefix_hash = fnv1a64(log[:STATS_FINGERPRINT_BYTES])
    tail_hash = fnv1a64(log[consumed - STATS_FINGERPRINT_BYTES:consumed])
    struct.pack_into("<Q", out, 14, prefix_hash)
    struct.pack_into("<Q", out, 22, tail_hash)
    struct.pack_into("<I", out, 30, valid_sessions)
    struct.pack_into("<i", out, 34, newest_day if newest_day is not None else -0x80000000)
    out[38] = len(completions)
    out[39] = 1 if overflow else 0
    for i, h in enumerate(completions):
        struct.pack_into("<Q", out, 42 + i * 8, h)
    struct.pack_into("<Q", out, 554, progress_bp)
    for i, v in enumerate(days):
        struct.pack_into("<I", out, 562 + i * 4, v)
    struct.pack_into("<Q", out, 2046, total_seconds)
    struct.pack_into("<Q", out, 2054, fnv1a64(bytes(out[:2054])))
    return bytes(out)


def day_number(year: int, month: int, day: int) -> int:
    return (dt.date(year, month, day) - dt.date(1970, 1, 1)).days


# ----------------------------------------------------------------- fixtures


def write_log(root: Path, data: bytes) -> None:
    log = root / ".crosspoint"
    log.mkdir(parents=True, exist_ok=True)
    (log / "reading_sessions.jsonl").write_bytes(data)


def copy_full(name: str) -> Path:
    dst = FIXTURES / name
    if dst.exists():
        shutil.rmtree(dst)
    shutil.copytree(FIXTURES / "full", dst)
    return dst


def build_all() -> None:
    if FIXTURES.exists():
        shutil.rmtree(FIXTURES)
    FIXTURES.mkdir(parents=True, exist_ok=True)

    full = FIXTURES / "full"
    write_log(full, full_sessions())

    d = FIXTURES / "session-books-worth"
    write_log(d, worth_sessions())

    d = FIXTURES / "large-stats"
    write_log(d, large_stats_sessions())

    d = FIXTURES / "long-log"
    write_log(d, long_log_sessions())

    today = day_number(2025, 11, 24)

    # Valid cache matching the full log.
    d = copy_full("stats-cache-valid")
    app = d / "app"
    app.mkdir(parents=True, exist_ok=True)
    log = (d / ".crosspoint" / "reading_sessions.jsonl").read_bytes()
    (app / "stats.cache").write_bytes(stats_cache_for(log, today))

    # Appendable cache built for the log prefix before its last line (Earlier 4
    # restores the 5-day best streak; the full log is already present).
    d = copy_full("stats-cache-append")
    app = d / "app"
    app.mkdir(parents=True, exist_ok=True)
    log = (d / ".crosspoint" / "reading_sessions.jsonl").read_bytes()
    cut = log.rstrip(b"\n").rfind(b"\n") + 1
    prefix = log[:cut]
    (app / "stats.cache").write_bytes(stats_cache_for(prefix, today))

    d = copy_full("stats-cache-corrupt")
    app = d / "app"
    app.mkdir(parents=True, exist_ok=True)
    (app / "stats.cache").write_bytes(b"BTS1 corrupt cache")

    # no-date: inspect-only marker forces load_clock None so the device-date
    # note and blank status time render in a golden walk.
    d = copy_full("no-date")
    app = d / "app"
    app.mkdir(parents=True, exist_ok=True)
    (app / ".no-clock").write_bytes(b"1")

    # loading: inspect-only marker holds the initial loading frame.
    d = copy_full("loading")
    app = d / "app"
    app.mkdir(parents=True, exist_ok=True)
    (app / ".loading-hold").write_bytes(b"1")

    d = FIXTURES / "no-sessions"
    d.mkdir(parents=True, exist_ok=True)
    write_log(d, full_sessions())
    (d / ".crosspoint" / "reading_sessions.jsonl").unlink()

    d = FIXTURES / "empty-sessions"
    d.mkdir(parents=True, exist_ok=True)
    write_log(d, b"")

    d = FIXTURES / "corrupt-sessions"
    d.mkdir(parents=True, exist_ok=True)
    write_log(d, b"not json at all\n{\"doc\":\"abc\"}\n{\"doc\":\"d\",\"start\":1,\"secs\":0}\n")

    # The plugin's own 64x64 opaque black/white icon.
    (ROOT / "reading-stats.png").write_bytes(reading_stats_icon())


if __name__ == "__main__":
    build_all()
    print("generated fixtures under", FIXTURES)
