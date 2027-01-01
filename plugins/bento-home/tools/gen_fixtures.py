#!/usr/bin/env python3
"""Generate Bento Home's fabricated test fixtures and assets.

Everything here is deterministic and invented: tiny dummy book files, a
Library-plugin CAT3 cache (meta/slots/orders/hashes/pins/deleted), valid DSN1
stub app.bin images that only need to pass the bounded validator, 64x64
grayscale icons (plus cached 1-bit BMP icons), reading-session logs, and the
plugin's own 64x64 opaque black/white icon.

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
CRATE_FIXTURES = ROOT.parent / "crates" / "dessen-data" / "tests" / "fixtures"

DSN1_MAGIC = 0x314E5344
NOW = 1764000000  # dsn screen-test clock: 2025-11-24 16:00 UTC (Monday)


def fnv1a64(data: bytes) -> int:
    h = 0xCBF29CE484222325
    for b in data:
        h ^= b
        h = (h * 0x100000001B3) & 0xFFFFFFFFFFFFFFFF
    return h


def path_hash(path: str) -> int:
    h = fnv1a64(path.encode())
    return 1 if h == 0 else h


def id_hash(text: str) -> int:
    h = fnv1a64(text.encode())
    return 1 if h == 0 else h


def push_u32(n: int) -> bytes:
    return str(n).encode()


# ----------------------------------------------------------------- PNG / BMP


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


def icon_pixels(seed: int) -> list[list[int]]:
    # Opaque black/white geometric icon, deterministic by seed (0..255).
    img = [[255] * 64 for _ in range(64)]
    def rect(x: int, y: int, w: int, h: int, v: int = 0) -> None:
        for yy in range(max(0, y), min(64, y + h)):
            for xx in range(max(0, x), min(64, x + w)):
                img[yy][xx] = v
    rect(4, 4, 56, 56, 0)
    rect(8, 8, 48, 48, 255)
    kind = seed % 6
    if kind == 0:  # book
        rect(18, 14, 28, 36, 0)
        rect(22, 18, 20, 28, 255)
        rect(29, 18, 6, 28, 0)
    elif kind == 1:  # pencil
        for i in range(32):
            rect(20 + i, 44 - i, 8, 8, 0)
        rect(17, 41, 10, 10, 0)
    elif kind == 2:  # 3x3 grid
        for gx in range(3):
            for gy in range(3):
                rect(18 + gx * 11, 18 + gy * 11, 8, 8, 0)
    elif kind == 3:  # cog
        rect(24, 24, 16, 16, 0)
        rect(28, 28, 8, 8, 255)
        for dx, dy in [(0, -18), (0, 18), (-18, 0), (18, 0)]:
            rect(30 + dx, 30 + dy, 4, 12 if dx == 0 else 4, 0)
            if dx != 0:
                rect(30 + dx, 30 + dy, 12, 4, 0)
    elif kind == 4:  # bars
        rect(16, 36, 8, 16, 0)
        rect(28, 26, 8, 26, 0)
        rect(40, 16, 8, 36, 0)
    else:  # folder
        rect(14, 18, 20, 8, 0)
        rect(14, 24, 36, 24, 0)
        rect(18, 28, 28, 16, 255)
    return img


def icon_png(seed: int) -> bytes:
    return png_gray64(icon_pixels(seed))


def bento_plugin_icon() -> bytes:
    img = [[255] * 64 for _ in range(64)]
    def rect(x: int, y: int, w: int, h: int, v: int) -> None:
        for yy in range(y, y + h):
            for xx in range(x, x + w):
                img[yy][xx] = v
    rect(6, 6, 52, 52, 0)
    rect(9, 9, 46, 46, 255)
    # 4 bento tiles: solid hero tile, outlined shelves, deck dots.
    rect(13, 13, 24, 24, 0)
    rect(42, 13, 9, 11, 0)
    rect(42, 27, 9, 10, 0)
    rect(13, 42, 38, 8, 0)
    rect(16, 45, 32, 2, 255)
    return png_gray64(img)


def icon_bmp(w: int, h: int, seed: int) -> bytes:
    # Uncompressed 1-bit BMP, black/white palette, top-down, set bits white
    # (palette 1), matching the firmware converter's output format. Tests use
    # 32x32 for valid cached icons and wider/taller sizes for rejection.
    stride = ((w + 31) // 32) * 4
    pixels = bytearray(stride * h)
    for y in range(h):
        for x in range(w):
            white = not (4 <= x < w - 4 and 4 <= y < h - 4) or (
                ((x // 6 + y // 6 + seed) % 3 == 0)
                and 7 <= x < w - 7
                and 7 <= y < h - 7
            )
            if white:
                pixels[y * stride + (x >> 3)] |= 0x80 >> (x & 7)
    size = 62 + len(pixels)
    out = bytearray(size)
    out[0:2] = b"BM"
    struct.pack_into("<IHHI", out, 2, size, 0, 0, 62)
    struct.pack_into("<IiiHHIIiiII", out, 14, 40, w, -h, 1, 1, 0, len(pixels), 2835, 2835, 2, 2)
    out[54:62] = bytes([0, 0, 0, 0, 255, 255, 255, 0])
    out[62:] = pixels
    return bytes(out)


def icon_bmp32(seed: int) -> bytes:
    return icon_bmp(32, 32, seed)


# ----------------------------------------------------------------- CAT3 data


def encode_meta(count: int, next_first_seen: int = 9, tree_hash: int = 0x1122334455667788) -> bytes:
    out = bytearray(32)
    out[0:4] = b"CAT3"
    out[4] = 3
    struct.pack_into("<H", out, 8, count)
    struct.pack_into("<I", out, 12, next_first_seen)
    struct.pack_into("<Q", out, 16, tree_hash)
    return bytes(out)


def encode_slot(path: str, name: str, title: str, author: str, series: str, index: str, first_seen: int) -> bytes:
    out = bytearray(1600)
    p = path.encode()[:511]
    n = name.encode()[:255]
    t = title.encode()[:255]
    a = author.encode()[:255]
    s = series.encode()[:255] if series else b""
    idx = index.encode()[:24] if s else b""
    out[0] = 1
    out[1], out[2], out[3], out[4], out[5] = len(n), len(t), len(a), len(s), len(idx)
    struct.pack_into("<H", out, 6, len(p))
    struct.pack_into("<Q", out, 8, path_hash(path))
    struct.pack_into("<I", out, 16, first_seen)
    struct.pack_into("<I", out, 20, 0)
    out[32:32 + len(p)] = p
    out[543:543 + len(n)] = n
    out[798:798 + len(t)] = t
    out[1053:1053 + len(a)] = a
    out[1308:1308 + len(s)] = s
    out[1563:1563 + len(idx)] = idx
    return bytes(out)


def make_catalog(books, recent_order, pins, deleted):
    """books: list of (path, title, author, series, index)."""
    slots = []
    for i, (path, title, author, series, index) in enumerate(books):
        name = path.rsplit("/", 1)[-1]
        slots.append(encode_slot(path, name, title, author, series, index, i + 1))
    files = {"catalog-meta": encode_meta(len(books))}
    for shard in range((len(books) + 7) // 8):
        chunk = b"".join(slots[shard * 8 : shard * 8 + 8])
        files[f"cat-rec-{shard}"] = chunk
    files["cat-recent-desc"] = b"".join(struct.pack("<H", o) for o in recent_order)
    pairs = sorted((path_hash(books[i][0]), i) for i in range(len(books)))
    files["cat-hashes"] = b"".join(struct.pack(">QH", h, o) for h, o in pairs)
    files["pins"] = ("".join(p + "\n" for p in pins)).encode()
    files["deleted"] = ("".join(p + "\n" for p in deleted)).encode()
    return files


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
    # Today (Mon 2025-11-24): 30m + 15m completion doc 1 (45m today).
    lines.append(session_line(doc_hash("1"), utc_epoch(2025, 11, 24, 9), 1800, 0, 0, 10000, "The Glass Tide"))
    lines.append(session_line(doc_hash("1"), utc_epoch(2025, 11, 24, 10), 900, 0, 10000, 10000, "The Glass Tide"))
    # Yesterday: 60m, progress 5000.
    lines.append(session_line(doc_hash("2"), utc_epoch(2025, 11, 23, 20), 3600, 0, 0, 5000, "Night Orchard"))
    # 2 days ago: 30m, completion doc 3.
    lines.append(session_line(doc_hash("3"), utc_epoch(2025, 11, 22, 21), 1800, 0, 5000, 10000, "Lantern Coast Stories"))
    # 3 days ago: 20m, progress 2500.
    lines.append(session_line(doc_hash("4"), utc_epoch(2025, 11, 21, 12), 1200, 0, 0, 2500, "Tidewright"))
    # Earlier 5-day streak (Oct 10-14) so best_streak = 5, current = 4.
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
    """123-day current streak; today 318 min -> duration formatting 5h 18m."""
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


STATS_CACHE_BYTES = 2062
STATS_FINGERPRINT_BYTES = 32
RING_DAYS = 371
MAX_COMPLETIONS = 64
START_MIN = 946_684_800
START_MAX = 0xF000_0000
SECS_MAX = 7 * 86_400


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


# ----------------------------------------------------------------- plugins


def dsn1_app(mem_size: int = 64, entry: int = 16, api: int = 1, file_len: int = 64,
             magic: int = DSN1_MAGIC) -> bytes:
    out = bytearray([0xAA] * file_len)
    if file_len >= 4:
        struct.pack_into("<I", out, 0, magic)
    if file_len >= 8:
        struct.pack_into("<I", out, 4, mem_size)
    if file_len >= 12:
        struct.pack_into("<I", out, 8, entry)
    if file_len >= 16:
        struct.pack_into("<I", out, 12, api)
    return bytes(out)


def write_manifest(path: Path, manifest: dict) -> None:
    path.write_text(json.dumps(manifest, separators=(",", ":"), ensure_ascii=True) + "\n")


def add_plugin(root: Path, folder: str, title: str, icon_seed: int, *,
               manifest_id: str = "", version: str = "1.0", icon_name: str = "icon.png",
               requires: list[str] | None = None, app_bytes: bytes | None = None,
               manifest_text: str | None = None, icon_bytes: bytes | None = None,
               cache_bmp: bytes | None = None, make_dir: bool = True,
               under: str = "/plugins") -> None:
    d = root / under.strip("/") / folder
    if make_dir:
        d.mkdir(parents=True, exist_ok=True)
    if manifest_text is not None:
        (d / "manifest.json").write_text(manifest_text)
    else:
        manifest = {"title": title}
        if manifest_id:
            manifest["id"] = manifest_id
        if version:
            manifest["version"] = version
        if icon_name:
            manifest["icon"] = icon_name
        if requires is not None:
            manifest["requires"] = requires
        write_manifest(d / "manifest.json", manifest)
    if app_bytes is not None:
        (d / "app.bin").write_bytes(app_bytes)
    if icon_name:
        if icon_bytes is not None:
            (d / icon_name).write_bytes(icon_bytes)
        elif icon_bytes is None and icon_seed is not None:
            (d / icon_name).write_bytes(icon_png(icon_seed))
    if cache_bmp is not None and icon_name:
        cache = cache_name(folder, manifest_id or "", version or "", icon_name)
        app = root / "app"
        app.mkdir(parents=True, exist_ok=True)
        (app / cache).write_bytes(cache_bmp)


def cache_name(folder: str, manifest_id: str, version: str, icon: str) -> str:
    h = fnv1a64(folder.encode() + b"\0" + manifest_id.encode() + b"\0" + version.encode() + b"\0" + icon.encode())
    return f"ic-{h:016x}.bmp"


def add_device_catalog(root: Path, folder: str, *, manifest: dict | None = None,
                       device: dict | None = None, device_text: str | None = None,
                       plugin_js: bool = False, icon_seed: int | None = None,
                       icon_name: str = "icon.png", app_bytes: bytes | None = None,
                       under: str = "/plugins") -> None:
    """Fabricated CrossPoint plugin folder exercising manifest/device.json/web parts."""
    d = root / under.strip("/") / folder
    d.mkdir(parents=True, exist_ok=True)
    if manifest is not None:
        write_manifest(d / "manifest.json", manifest)
    if device is not None:
        (d / "device.json").write_text(
            json.dumps(device, separators=(",", ":"), ensure_ascii=True) + "\n"
        )
    if device_text is not None:
        (d / "device.json").write_text(device_text)
    if plugin_js:
        (d / "plugin.js").write_text("// fabricated browser UI fixture\n")
    if app_bytes is not None:
        (d / "app.bin").write_bytes(app_bytes)
    if icon_seed is not None and icon_name:
        (d / icon_name).write_bytes(icon_png(icon_seed))


def make_plugin(root: Path, folder: str, title: str, seed: int, *, manifest_id: str = "",
                version: str = "1.0", requires: list[str] | None = None,
                cache: bool = False, icon_name: str = "icon.png",
                under: str = "/plugins") -> None:
    add_plugin(
        root, folder, title, seed,
        manifest_id=manifest_id, version=version, requires=requires or ["psram"],
        icon_name=icon_name,
        app_bytes=dsn1_app(),
        cache_bmp=icon_bmp32(seed) if cache else None,
        under=under,
    )


# ----------------------------------------------------------------- fixtures

BOOKS = [
    ("/books/the-glass-tide.epub", "The Glass Tide", "Rowan Hale", "Tidefall", "1"),
    ("/books/night-orchard.epub", "Night Orchard", "Nell Okoro", "", ""),
    ("/books/lantern-coast.epub", "Lantern Coast Stories", "Rowan Hale", "Harbor Lights", "2"),
    ("/books/the-cartographers-debt.epub", "The Cartographer's Debt", "Tomas Ibarra", "", ""),
    ("/books/tidewright.epub", "Tidewright", "Mira Vell", "Tidefall", "3"),
    ("/books/glasshouse-morning.epub", "Glasshouse Morning", "Mira Vell", "Glasshouse", "1"),
    ("/books/notes-from-the-pier.epub", "Notes from the Pier", "Emile Dufort", "", ""),
    ("/books/seven-lanterns.epub", "Seven Lanterns", "Nell Okoro", "", ""),
]
LONG_TITLE_BOOKS = [
    ("/books/the-glass-tide.epub",
     "The Glass Tide and the Extraordinarily Long Chronicle of the Lantern Room",
     "Rowan Hale", "Tidefall", "1"),
    ("/books/night-orchard.epub",
     "Night Orchard and the Unreasonably Long Book Title That Must Ellipsize",
     "Nell Okoro", "", ""),
    ("/books/lantern-coast.epub",
     "Lantern Coast Stories: An Extremely Long Title Spanning Far Beyond the Shelf Width",
     "Rowan Hale", "Harbor Lights", "2"),
] + BOOKS[3:]
LONG_TITLE_SHELF = [
    ("/books/the-glass-tide.epub",
     "The Glass Tide and the Extraordinarily Long Chronicle of the Lantern Room",
     "Rowan Hale", 37),
    ("/books/night-orchard.epub",
     "Night Orchard and the Unreasonably Long Book Title That Must Ellipsize",
     "Nell Okoro", 10),
    ("/books/lantern-coast.epub",
     "Lantern Coast Stories: An Extremely Long Title Spanning Far Beyond the Shelf Width",
     "Rowan Hale", 100),
    ("/books/seven-lanterns.epub", "Seven Lanterns", "Nell Okoro", 0),
]
SERIES_BOOKS = [
    ("/books/the-glass-tide.epub", "The Glass Tide", "Rowan Hale", "Tidefall Saga", "2"),
    ("/books/night-orchard.epub", "Night Orchard", "Nell Okoro", "Standalone", ""),
    ("/books/lantern-coast.epub", "Lantern Coast Stories", "Rowan Hale",
     "The Extraordinarily Long Chronicle of Harbor Lights and Beyond", "12"),
    ("/books/the-cartographers-debt.epub", "The Cartographer's Debt", "Tomas Ibarra", "", ""),
    ("/books/tidewright.epub", "Tidewright", "Mira Vell", "Tidefall Saga", "3"),
    ("/books/glasshouse-morning.epub", "Glasshouse Morning", "Mira Vell", "Glasshouse", "1"),
    ("/books/notes-from-the-pier.epub", "Notes from the Pier", "Emile Dufort", "", ""),
    ("/books/seven-lanterns.epub", "Seven Lanterns", "Nell Okoro", "Standalone", ""),
]
FULL_ORDER = [5, 4, 2, 6, 3, 1, 0, 7]
FULL_PINS = [
    "/books/the-glass-tide.epub",
    "/books/night-orchard.epub",
    "/books/lantern-coast.epub",
    "/books/seven-lanterns.epub",
]
FULL_SHELF = [
    ("/books/the-glass-tide.epub", "The Glass Tide", "Rowan Hale", 37),
    ("/books/night-orchard.epub", "Night Orchard", "Nell Okoro", 10),
    ("/books/lantern-coast.epub", "Lantern Coast Stories", "Rowan Hale", 100),
    ("/books/seven-lanterns.epub", "Seven Lanterns", "Nell Okoro", 0),
]


def shelf_tsv(rows) -> bytes:
    return ("".join(f"{p}\t{t}\t{a}\t{n}\n" for p, t, a, n in rows)).encode()


def write_books(root: Path, extra: list[str] = []) -> None:
    for path, *_ in BOOKS:
        f = root / path.lstrip("/")
        f.parent.mkdir(parents=True, exist_ok=True)
        f.write_bytes(b"dummy epub fixture\n")
    for path in extra:
        f = root / path.lstrip("/")
        f.parent.mkdir(parents=True, exist_ok=True)
        f.write_bytes(b"dummy epub fixture\n")


def write_library(root: Path, *, books=BOOKS, order=FULL_ORDER, pins=FULL_PINS,
                  deleted=None, files_override: dict[str, bytes | None] | None = None,
                  app_bytes: bytes | None = None, manifest=None) -> None:
    d = root / "plugins" / "library"
    d.mkdir(parents=True, exist_ok=True)
    m = manifest or {
        "title": "Library",
        "description": "Browse the books on your reader",
        "id": "org.example.library",
        "version": "0.4.0",
        "icon": "library.png",
        "requires": ["psram"],
    }
    write_manifest(d / "manifest.json", m)
    (d / "app.bin").write_bytes(app_bytes if app_bytes is not None else dsn1_app())
    (d / "library.png").write_bytes(icon_png(0))
    if deleted is None:
        deleted = ["/books/the-cartographers-debt.epub"]
    catalog = make_catalog(books, order, pins, deleted)
    if files_override:
        for name, data in files_override.items():
            if data is None:
                catalog.pop(name, None)
            else:
                catalog[name] = data
    for name, data in catalog.items():
        (d / name).write_bytes(data)


def build_full(root: Path) -> None:
    root.mkdir(parents=True, exist_ok=True)
    write_books(root)
    write_library(root)
    make_plugin(root, "sketchpad", "Sketchpad", 1)
    make_plugin(root, "sudoku", "Sudoku", 2)
    # The standalone Reading Stats plugin (identity org.example.reading-stats,
    # folder reading-stats) is discovered like Library: same id/order/glyph/
    # label but launches its own app.bin. No icon here keeps the built-in
    # Stats glyph fallback in Bento's goldens (real plugin ships its icon).
    make_plugin(
        root, "reading-stats", "Reading Stats", 0,
        manifest_id="org.example.reading-stats", version="0.1.0",
        icon_name="",
    )
    shelf = root / ".dessen"
    shelf.mkdir(parents=True, exist_ok=True)
    (shelf / "shelf.tsv").write_bytes(shelf_tsv(FULL_SHELF))
    log = root / ".crosspoint"
    log.mkdir(parents=True, exist_ok=True)
    (log / "reading_sessions.jsonl").write_bytes(full_sessions())


def write_cached_icon(root: Path, folder: str, manifest_id: str, version: str,
                      icon_name: str, data: bytes) -> None:
    app = root / "app"
    app.mkdir(parents=True, exist_ok=True)
    (app / cache_name(folder, manifest_id, version, icon_name)).write_bytes(data)


def copy_full(name: str) -> Path:
    dst = FIXTURES / name
    if dst.exists():
        shutil.rmtree(dst)
    shutil.copytree(FIXTURES / "full", dst)
    return dst


def pack_module_order(order: list[int]) -> int:
    assert sorted(order) == [0, 1, 2]
    return order[0] | (order[1] << 2) | (order[2] << 4)


def write_settings(
    root: Path, *, slot: str, seq: int, modules: int,
    entries: list[tuple[str, bool]], shelf_tab: int = 0,
    module_order: int | None = None, hero: int | None = None,
    version: int = 0,
) -> None:
    assert 0 <= shelf_tab <= 2
    app = root / "app"
    app.mkdir(parents=True, exist_ok=True)
    if version == 0:
        version = 2 if (module_order is not None or hero is not None) else 1
    body = bytearray()
    body += b"BENT"
    body.append(version)
    body += struct.pack("<I", seq)
    body.append((modules & (6 if version >= 2 else 7)) | 8)
    body.append(len(entries))
    body.append(shelf_tab)
    if version >= 2:
        body.append(0x24 if module_order is None else module_order)
        body.append(0x3E if hero is None else hero)
    for ident, visible in entries:
        body += struct.pack("<Q", id_hash(ident))
        body.append(1 if visible else 0)
    body += struct.pack("<Q", fnv1a64(bytes(body)))
    (app / f"settings.{slot}").write_bytes(bytes(body))


DEFAULT_ENTRIES = [
    "library", "settings", "file-transfer", "reading-stats",
    "file-explorer", "plugins", "sketchpad", "sudoku",
]


def write_labels(root: Path, *, slot: str, seq: int, labels: list[tuple[str, str]]) -> None:
    app = root / "app"
    app.mkdir(parents=True, exist_ok=True)
    body = bytearray()
    body += b"BNLB"
    body.append(1)
    body += struct.pack("<I", seq)
    body.append(len(labels))
    body += b"\x00\x00"
    for ident, label in labels:
        raw = label.encode("utf-8")
        assert 1 <= len(raw) <= 32, (ident, label)
        body += struct.pack("<Q", id_hash(ident))
        body.append(len(raw))
        body += raw
    body += struct.pack("<Q", fnv1a64(bytes(body)))
    (app / f"labels.{slot}").write_bytes(bytes(body))



# ----------------------------------------------------------------- startup snapshot


def snap_string(text: str) -> bytes:
    raw = text.encode()
    assert len(raw) <= 512
    return struct.pack("<H", len(raw)) + raw


def snap_candidate(c: dict) -> bytes:
    out = bytearray()
    out.append(c["kind"])
    out += struct.pack("<Q", c["id_hash"])
    out += snap_string(c["dir"])
    out += snap_string(c["label"])
    out += snap_string(c["id_string"])
    for key in ("icon_src", "icon_cache"):
        value = c.get(key)
        if value is None:
            out.append(0)
        else:
            out.append(1)
            out += snap_string(value)
    return bytes(out)


def snap_optional_candidate(c: dict | None) -> bytes:
    return b"\x00" if c is None else b"\x01" + snap_candidate(c)


def snap_row(row: tuple[str, str, str, str, str, int]) -> bytes:
    path, title, author, series, badge, mark = row
    return b"".join([
        snap_string(path),
        snap_string(title),
        snap_string(author),
        snap_string(series),
        snap_string(badge),
        bytes([mark]),
    ])


def encode_snapshot(discovery: dict, data: dict, stats: tuple, stats_loaded: bool) -> bytes:
    """Mirrors src/snapshot.rs (BHCS v1) for deterministic fixture caches."""
    payload = bytearray()
    payload.append(1 if discovery.get("truncated") else 0)
    payload += snap_optional_candidate(discovery.get("library"))
    payload += snap_optional_candidate(discovery.get("reading_stats"))
    plugins = discovery.get("plugins", [])
    payload += struct.pack("<H", len(plugins))
    for c in plugins:
        payload += snap_candidate(c)
    current = data.get("current")
    if current is None:
        payload.append(0)
    else:
        payload.append(1)
        payload += snap_string(current["path"])
        payload += snap_string(current["title"])
        payload += snap_string(current["author"])
        payload += snap_string(current["series"])
        payload += struct.pack("<i", current["percent"])
    payload.append(1 if data.get("library_ready") else 0)
    for shelf in ("added", "recent", "pinned"):
        rows = data.get(shelf, [])
        payload.append(len(rows))
        for row in rows:
            payload += snap_row(row)
    payload.append(1 if stats_loaded else 0)
    kind = stats[0]
    if kind == "loading":
        payload.append(0)
    elif kind == "empty":
        payload.append(1)
    elif kind == "unavailable":
        payload.append(2)
    elif kind == "ready":
        payload.append(3)
        payload += struct.pack("<III", stats[1], stats[2], stats[3])
    else:
        raise ValueError(kind)
    body = b"BHCS" + bytes([1]) + struct.pack("<H", len(payload)) + bytes(payload)
    return body + struct.pack("<Q", fnv1a64(body))


def snapshot_candidate(folder: str, manifest_id: str, version: str, icon_name: str,
                       *, label: str, id_string: str | None = None, dir_path: str | None = None,
                       icon_src: str | None = None, icon_cache: str | None = None,
                       kind: int = 0) -> dict:
    return {
        "kind": kind,
        "id_hash": id_hash(id_string or folder),
        "dir": dir_path or f"/plugins/{folder}",
        "label": label,
        "id_string": id_string or folder,
        "icon_src": icon_src,
        "icon_cache": icon_cache,
    }


def full_live_snapshot() -> bytes:
    library = snapshot_candidate(
        "library", "org.example.library", "0.4.0", "library.png",
        label="Library", id_string="library",
        dir_path="/plugins/library", icon_src="/plugins/library/library.png",
        icon_cache=cache_name("library", "org.example.library", "0.4.0", "library.png"),
    )
    reading = snapshot_candidate(
        "reading-stats", "org.example.reading-stats", "0.1.0", "",
        label="Reading Stats", id_string="reading-stats", dir_path="/plugins/reading-stats",
    )
    plugins = [
        snapshot_candidate(
            "sketchpad", "", "1.0", "icon.png", label="Sketchpad",
            icon_src="/plugins/sketchpad/icon.png",
            icon_cache=cache_name("sketchpad", "", "1.0", "icon.png"),
        ),
        snapshot_candidate(
            "sudoku", "", "1.0", "icon.png", label="Sudoku",
            icon_src="/plugins/sudoku/icon.png",
            icon_cache=cache_name("sudoku", "", "1.0", "icon.png"),
        ),
    ]
    rows = [
        ("/books/the-glass-tide.epub", "The Glass Tide", "Rowan Hale", "Tidefall · #1", "37%", 1),
        ("/books/night-orchard.epub", "Night Orchard", "Nell Okoro", "", "10%", 1),
        ("/books/lantern-coast.epub", "Lantern Coast Stories", "Rowan Hale", "Harbor Lights · #2", "Read", 2),
    ]
    data = {
        "current": {
            "path": "/books/the-glass-tide.epub",
            "title": "The Glass Tide",
            "author": "Rowan Hale",
            "series": "Tidefall · #1",
            "percent": 37,
        },
        "library_ready": True,
        "added": [
            ("/books/glasshouse-morning.epub", "Glasshouse Morning", "Mira Vell", "Glasshouse · #1", "", 0),
            ("/books/tidewright.epub", "Tidewright", "Mira Vell", "Tidefall · #3", "", 0),
            ("/books/lantern-coast.epub", "Lantern Coast Stories", "Rowan Hale", "Harbor Lights · #2", "", 0),
        ],
        "recent": rows,
        "pinned": rows,
    }
    return encode_snapshot(
        {"library": library, "reading_stats": reading, "plugins": plugins, "truncated": False},
        data,
        ("ready", 4, 45, 45),
        True,
    )


def stale_snapshot() -> bytes:
    data = {
        "current": {
            "path": "/books/cached.epub",
            "title": "Cached Book",
            "author": "Cached Author",
            "series": "Cached Series · #1",
            "percent": 11,
        },
        "library_ready": True,
        "added": [
            ("/books/cached-added.epub", "Cached Added", "Cached Writer", "", "", 0),
        ],
        "recent": [
            ("/books/cached-recent.epub", "Cached Recent", "Cached Writer", "", "11%", 1),
        ],
        "pinned": [
            ("/books/cached-pinned.epub", "Cached Pinned", "Cached Writer", "", "", 0),
        ],
    }
    library = snapshot_candidate(
        "library", "org.example.library", "0.4.0", "library.png",
        label="Library", id_string="library",
        dir_path="/plugins/library", icon_src="/plugins/library/library.png",
        icon_cache=cache_name("library", "org.example.library", "0.4.0", "library.png"),
    )
    reading = snapshot_candidate(
        "reading-stats", "org.example.reading-stats", "0.1.0", "",
        label="Reading Stats", id_string="reading-stats", dir_path="/plugins/reading-stats",
    )
    return encode_snapshot(
        {"library": library, "reading_stats": reading, "plugins": [], "truncated": False},
        data,
        ("ready", 9, 12, 12),
        True,
    )


def build_all() -> None:
    if FIXTURES.exists():
        shutil.rmtree(FIXTURES)
    FIXTURES.mkdir(parents=True, exist_ok=True)

    # Main fixture first; variants copy and adjust it.
    build_full(FIXTURES / "full")

    # added-only: only added rows in the firmware shelf, no opened recents.
    d = copy_full("added-only")
    (d / ".dessen" / "shelf.tsv").write_bytes(shelf_tsv([
        ("/books/the-glass-tide.epub", "The Glass Tide", "Rowan Hale", -1),
        ("/books/night-orchard.epub", "Night Orchard", "Nell Okoro", -1),
        ("/books/lantern-coast.epub", "Lantern Coast Stories", "Rowan Hale", -1),
        ("/books/seven-lanterns.epub", "Seven Lanterns", "Nell Okoro", -1),
    ]))

    # no-library: Library plugin absent.
    d = copy_full("no-library")
    shutil.rmtree(d / "plugins" / "library")

    # no-reading-stats: standalone Reading Stats plugin absent -> no shortcut
    # entry and the Reading pulse strip stays non-interactive (no chevron/tap).
    d = copy_full("no-reading-stats")
    shutil.rmtree(d / "plugins" / "reading-stats")

    # no-book: empty firmware shelf, Library cache still valid.
    d = copy_full("no-book")
    (d / ".dessen" / "shelf.tsv").write_bytes(b"")

    # corrupt-library: bad magic in catalog-meta (Library app itself valid).
    d = copy_full("corrupt-library")
    meta = bytearray(encode_meta(len(BOOKS)))
    meta[0:4] = b"BAD!"
    (d / "plugins" / "library" / "catalog-meta").write_bytes(bytes(meta))

    # library-newer: CAT3 version 4.
    d = copy_full("library-newer")
    meta = bytearray(encode_meta(len(BOOKS)))
    meta[4] = 4
    (d / "plugins" / "library" / "catalog-meta").write_bytes(bytes(meta))

    # library-rebuild: interrupted rebuild marker present.
    d = copy_full("library-rebuild")
    (d / "plugins" / "library" / "cat-rebuild").write_bytes(b"1")

    # Hash index missing/short: bounded sequential slot fallback resolves.
    d = copy_full("library-hashes-missing")
    (d / "plugins" / "library" / "cat-hashes").unlink()
    d = copy_full("library-hashes-short")
    (d / "plugins" / "library" / "cat-hashes").write_bytes(b"\x00" * 15)

    # deleted-recents: tombstone hides Night Orchard from Recent/Pinned.
    d = copy_full("deleted-recents")
    (d / "plugins" / "library" / "deleted").write_bytes(
        b"/books/the-cartographers-debt.epub\n/books/night-orchard.epub\n"
    )

    # corrupt-order: bad early ordinals, later valid rows still fill 3.
    d = copy_full("corrupt-order")
    order = [0xFFFF, 0xFFFF, 5, 4, 2, 6, 1, 0]
    (d / "plugins" / "library" / "cat-recent-desc").write_bytes(
        b"".join(struct.pack("<H", o) for o in order)
    )

    # missing-target: missing files are skipped in hero/shelves.
    d = copy_full("missing-target")
    for p in ["/books/the-glass-tide.epub", "/books/tidewright.epub"]:
        f = d / p.lstrip("/")
        if f.exists():
            f.unlink()

    # app-corrupt: corrupt Library app.bin omits the entry and rejects cache.
    d = copy_full("app-corrupt")
    (d / "plugins" / "library" / "app.bin").write_bytes(dsn1_app(magic=0xBAD0BAD))

    # stale-library: valid cached data shown as-is (no mtime/stat API).
    copy_full("stale-library")

    # overflow: an old/corrupt record marks 12 entries visible (6 plugins +
    # fixed + library + stats); merge trims to the first 8 and persists.
    d = copy_full("overflow")
    for folder, title, seed in [
        ("notes", "Notes", 30),
        ("radio", "Radio", 31),
        ("timer", "Timer", 32),
        ("compass", "Compass", 33),
    ]:
        make_plugin(d, folder, title, seed)
    write_settings(d, slot="a", seq=9, modules=7, entries=[
        (i, True) for i in [
            "library", "settings", "file-transfer", "reading-stats",
            "file-explorer", "plugins", "compass", "notes", "radio",
            "sketchpad", "sudoku", "timer",
        ]
    ])

    # icons-bad: valid cached BMP, valid source converted lazily, bad PNG +
    # corrupt cache fall back to glyphs.
    d = FIXTURES / "icons-bad"
    d.mkdir(parents=True, exist_ok=True)
    write_books(d)
    shelf = d / ".dessen"
    shelf.mkdir(parents=True, exist_ok=True)
    (shelf / "shelf.tsv").write_bytes(shelf_tsv(FULL_SHELF[:2]))
    log = d / ".crosspoint"
    log.mkdir(parents=True, exist_ok=True)
    (log / "reading_sessions.jsonl").write_bytes(full_sessions())
    add_plugin(
        d, "cached", "Cached", 10,
        manifest_id="test.cached", version="1.0", manifest_text=None,
        app_bytes=dsn1_app(), cache_bmp=icon_bmp32(4),
    )
    add_plugin(
        d, "convertme", "Convert Me", 11,
        manifest_id="test.convertme", version="1.0",
        app_bytes=dsn1_app(), cache_bmp=None,
    )
    # Bad PNG source plus a corrupt cached BMP: decode fails, conversion
    # fails, so the fallback glyph stays.
    add_plugin(
        d, "badpng", "Bad PNG", 12,
        manifest_id="test.badpng", version="1.0",
        app_bytes=dsn1_app(), icon_bytes=b"\x89PNG\r\n\x1a\nnot-an-image",
        cache_bmp=b"not a bmp at all",
    )

    # requires-filter: Home's own manifest requires filter against board facts.
    d = FIXTURES / "requires-filter"
    d.mkdir(parents=True, exist_ok=True)
    write_books(d)
    shelf = d / ".dessen"
    shelf.mkdir(parents=True, exist_ok=True)
    (shelf / "shelf.tsv").write_bytes(shelf_tsv(FULL_SHELF[:2]))
    log = d / ".crosspoint"
    log.mkdir(parents=True, exist_ok=True)
    (log / "reading_sessions.jsonl").write_bytes(full_sessions())
    make_plugin(d, "touchapp", "Touch App", 40, manifest_id="test.touch", requires=["touch"])
    make_plugin(d, "buttonsapp", "Buttons App", 41, manifest_id="test.buttons", requires=["buttons"])

    # manifests-bad: invalid manifests/app.bin omitted; root priority; reserved
    # folder id collision gets plugin: prefix; valid plugins shown.
    d = FIXTURES / "manifests-bad"
    d.mkdir(parents=True, exist_ok=True)
    write_books(d)
    shelf = d / ".dessen"
    shelf.mkdir(parents=True, exist_ok=True)
    (shelf / "shelf.tsv").write_bytes(shelf_tsv(FULL_SHELF[:2]))
    make_plugin(d, "good", "Good Plugin", 20, manifest_id="good.plugin", under="/plugins")
    make_plugin(d, "dupe", "Root One", 21, manifest_id="", under="/.crosspoint/plugins")
    make_plugin(d, "dupe", "Root Two", 22, manifest_id="", under="/plugins")
    make_plugin(d, "settings", "Settings Plugin", 23, manifest_id="", under="/plugins")
    add_plugin(d, ".hidden", "Hidden Plugin", 24, manifest_text=None,
               app_bytes=dsn1_app(), icon_bytes=icon_png(24))
    bad = [
        ("badjson", "{not json\n", dsn1_app()),
        ("noapp", None, None),
        ("installing", None, dsn1_app()),
        ("unknownreq", None, dsn1_app()),
        ("badmagic", None, dsn1_app(magic=0x11223344)),
        ("trunc", None, dsn1_app(file_len=8)),
        ("headeronly", None, dsn1_app(file_len=16)),
        ("missingpayload", None, dsn1_app(file_len=18)),
        ("unaligned", None, dsn1_app(mem_size=40, file_len=40)),
        ("toolarge", None, dsn1_app(mem_size=4 * 1024 * 1024 + 16)),
        ("filebig", None, dsn1_app(file_len=65)),
        ("badentry", None, dsn1_app(entry=18)),
        ("entryoob", None, dsn1_app(entry=64)),
        ("wrongapi", None, dsn1_app(api=2)),
        ("rvc", None, dsn1_app(api=0x80000001)),
    ]
    for folder, manifest_text, app in bad:
        requires = ["wifi"] if folder == "unknownreq" else ["psram"]
        add_plugin(
            d, folder, folder, 25, manifest_text=manifest_text,
            manifest_id="", version="1.0", requires=requires,
            app_bytes=app, icon_bytes=icon_png(25),
        )
    # Quarantine marker on `installing`.
    (d / "plugins" / "installing" / ".installing").write_bytes(b"1")

    # catalog-plugins: device.json catalog plugins alongside an app-precedence
    # folder and inert web/events/corrupt variants. Library is absent (native
    # fallback still occupies its slot) and Reading Stats is removed so the
    # remaining shortcuts fit in 8 (4+4).
    d = copy_full("catalog-plugins")
    for name in ("library", "reading-stats", "sketchpad", "sudoku"):
        shutil.rmtree(d / "plugins" / name)
    add_device_catalog(
        d, "catalog-one",
        manifest={
            "name": "catalog-one", "title": "Catalog Card",
            "description": "Browser card for a fabricated device catalog",
            "author": "Fixture Author", "version": "1.0",
            "files": ["manifest.json", "device.json", "plugin.js", "icon.png"],
            "icon": "icon.png",
        },
        device={
            "title": "Catalog One", "description": "Fabricated on-device catalog",
            "version": "2.0",
            "browse": {"format": "json", "url": "https://example.test/catalog.json",
                       "items": "items", "fields": {"title": "title", "id": "name"}},
            "download": {"dest_dir": "/.crosspoint/plugins"},
        },
        plugin_js=True, icon_seed=60,
    )
    add_device_catalog(
        d, "catalog-device",
        device={
            "title": "Device Catalog", "description": "Device-only fabricated catalog",
            "version": "1.0",
            "browse": {"format": "xml", "url": "https://example.test/device.xml"},
        },
    )
    add_device_catalog(
        d, "apppref",
        manifest={"title": "App Wins", "version": "1.0", "icon": "icon.png"},
        device={"title": "Catalog Loses", "browse": {"url": "https://example.test/lost.json"}},
        plugin_js=True, icon_seed=61, app_bytes=dsn1_app(),
    )
    add_device_catalog(
        d, "webonly",
        manifest={"title": "Web Only", "description": "Browser-only fabricated plugin"},
        plugin_js=True,
    )
    add_device_catalog(
        d, "eventsonly",
        manifest={"title": "Events Only"},
        device={"title": "Events Only", "events": {"onSleep": {"action": "noop"}}},
        plugin_js=True,
    )
    add_device_catalog(
        d, "emptybrowse",
        device={"title": "Empty Browse", "browse": {"format": "json", "url": ""}},
    )
    add_device_catalog(
        d, "badurltype",
        device={"title": "Bad URL Type", "browse": {"url": 7}},
    )
    add_device_catalog(
        d, "corruptdevice",
        manifest={"title": "Corrupt Device"},
        device_text="{not json\n",
    )
    add_device_catalog(d, "webjsonly", plugin_js=True)
    add_device_catalog(
        d, "installingcat",
        device={"title": "Installing Cat", "browse": {"url": "https://example.test/i"}},
    )
    (d / "plugins" / "installingcat" / ".installing").write_bytes(b"1")

    # catalog-persisted: stored order/visibility with catalog shortcuts.
    dst = FIXTURES / "catalog-persisted"
    if dst.exists():
        shutil.rmtree(dst)
    shutil.copytree(FIXTURES / "catalog-plugins", dst)
    write_settings(dst, slot="a", seq=2, modules=7, entries=[
        ("catalog-one", True), ("settings", True), ("apppref", True),
        ("catalog-device", False), ("file-transfer", True), ("reading-stats", True),
        ("file-explorer", True), ("plugins", True),
    ])

    # catalog-probe-fail: device.json catalog probe failure keeps Home + notice.
    dst = FIXTURES / "catalog-probe-fail"
    if dst.exists():
        shutil.rmtree(dst)
    shutil.copytree(FIXTURES / "catalog-plugins", dst)
    app = dst / "app"
    app.mkdir(parents=True, exist_ok=True)
    (app / ".launch-fail").write_bytes(b"catalog-one\n")

    # Shortcut grid variants N=3..7 (N=8 is full): fixed 3 + selected optional
    # entries, one-row for N<=4 and balanced two rows for 5..7.
    for n in range(3, 8):
        dst = copy_full(f"shortcuts-{n}")
        flags = [
            ("library", n >= 5),
            ("settings", True),
            ("file-transfer", True),
            ("reading-stats", n >= 6),
            ("file-explorer", n >= 4),
            ("plugins", True),
            ("sketchpad", n >= 7),
            ("sudoku", n >= 8),
        ]
        write_settings(dst, slot="a", seq=10 + n, modules=7, entries=flags)

    # max-eight: 9 retained shortcuts, 8 visible (4+4), hidden optional first
    # in the Customize list to exercise disabled unchecked state + swapping.
    dst = copy_full("max-eight")
    make_plugin(dst, "extra", "Extra App", 62)
    write_settings(dst, slot="a", seq=30, modules=7, entries=[
        ("sudoku", False), ("library", True), ("settings", True),
        ("file-transfer", True), ("reading-stats", True), ("file-explorer", True),
        ("plugins", True), ("extra", True), ("sketchpad", True),
    ])

    # saved-* and save-fail records (default full entries + variants).
    d = copy_full("saved-reordered")
    order = ["reading-stats", "library", "settings", "file-transfer",
             "file-explorer", "plugins", "sketchpad", "sudoku"]
    write_settings(d, slot="a", seq=3, modules=7, entries=[(i, True) for i in order])

    d = copy_full("saved-fewer")
    write_settings(d, slot="a", seq=2, modules=7, entries=[
        (i, i not in ("sketchpad", "sudoku")) for i in DEFAULT_ENTRIES
    ])

    d = copy_full("saved-minimal")
    write_settings(d, slot="a", seq=4, modules=1, entries=[(i, True) for i in DEFAULT_ENTRIES])

    d = copy_full("saved-corrupt")
    app = d / "app"
    app.mkdir(parents=True, exist_ok=True)
    (app / "settings.a").write_bytes(b"garbage not a BENT record")
    (app / "settings.b").write_bytes(b"also corrupt")

    # Single Hero module fixtures: header states, Hero settings, Customize
    # shortcut entry point, module order, empty-without-header and no-clock.
    def hero_bits(greeting: bool, date: bool, series: bool = True,
                  author: bool = True, progress: bool = True) -> int:
        return ((1 if greeting else 0) | (2 if date else 0)
                | (4 if series else 0) | (8 if author else 0)
                | (16 if progress else 0))

    for name, bits in [
        ("hero-greeting-date", hero_bits(True, True)),
        ("hero-greeting-only", hero_bits(True, False)),
        ("hero-both-off", hero_bits(False, False)),
    ]:
        d = copy_full(name)
        write_settings(
            d, slot="a", seq=31, modules=6,
            entries=[(i, True) for i in DEFAULT_ENTRIES],
            hero=bits, module_order=pack_module_order([0, 1, 2]),
        )

    d = copy_full("hero-settings-off")
    write_settings(
        d, slot="a", seq=32, modules=6,
        entries=[(i, True) for i in DEFAULT_ENTRIES],
        hero=hero_bits(False, False, False, False, False),
        module_order=pack_module_order([0, 1, 2]),
    )

    d = copy_full("hero-both-off-customize")
    write_settings(
        d, slot="a", seq=33, modules=6,
        entries=[
            ("library", True), ("settings", True), ("file-transfer", True),
            ("reading-stats", True), ("file-explorer", True), ("plugins", True),
            ("sketchpad", True), ("customize", True), ("sudoku", False),
        ],
        hero=hero_bits(False, False), module_order=pack_module_order([0, 1, 2]),
    )

    d = copy_full("customize-toggle")
    write_settings(
        d, slot="a", seq=34, modules=6,
        entries=[
            ("library", True), ("settings", True), ("file-transfer", True),
            ("reading-stats", True), ("file-explorer", True), ("plugins", True),
            ("customize", False), ("sketchpad", True), ("sudoku", False),
        ],
        hero=hero_bits(False, True), module_order=pack_module_order([0, 1, 2]),
    )

    d = copy_full("modules-reordered")
    write_settings(
        d, slot="a", seq=35, modules=6,
        entries=[(i, True) for i in DEFAULT_ENTRIES],
        hero=hero_bits(False, True), module_order=pack_module_order([2, 0, 1]),
    )

    d = copy_full("no-book-no-header")
    (d / ".dessen" / "shelf.tsv").write_bytes(b"")
    write_settings(
        d, slot="a", seq=36, modules=6,
        entries=[(i, True) for i in DEFAULT_ENTRIES],
        hero=hero_bits(False, False), module_order=pack_module_order([0, 1, 2]),
    )

    d = copy_full("no-date")
    app = d / "app"
    app.mkdir(parents=True, exist_ok=True)
    (app / ".no-clock").write_bytes(b"1")

    d = copy_full("hero-long")
    long_books = [
        ("/books/the-glass-tide.epub",
         "The Glass Tide and the Extraordinarily Long Chronicle of the Lantern Room",
         "Rowan Hale",
         "The Extraordinarily Long Chronicle of Harbor Lights and Beyond", "12"),
    ] + BOOKS[1:]
    write_library(d, books=long_books, order=list(range(8)), pins=FULL_PINS)
    long_shelf = [
        ("/books/the-glass-tide.epub",
         "The Glass Tide and the Extraordinarily Long Chronicle of the Lantern Room",
         "Rowan Hale", 37),
    ] + FULL_SHELF[1:]
    (d / ".dessen" / "shelf.tsv").write_bytes(shelf_tsv(long_shelf))
    write_settings(
        d, slot="a", seq=37, modules=6,
        entries=[(i, True) for i in DEFAULT_ENTRIES],
        hero=hero_bits(True, True), module_order=pack_module_order([0, 1, 2]),
    )

    d = copy_full("save-fail")
    app = d / "app"
    app.mkdir(parents=True, exist_ok=True)
    for name in ("settings.a", "settings.b", "labels.a", "labels.b"):
        (app / name).mkdir()
        (app / name / ".gitkeep").write_text("")

    # renamed: persisted custom labels on fixed, optional, app and long labels.
    d = copy_full("renamed")
    write_settings(d, slot="a", seq=12, modules=7, entries=[
        (i, True) for i in DEFAULT_ENTRIES
    ])
    write_labels(d, slot="a", seq=5, labels=[
        ("settings", "Prefs"),
        ("file-transfer", "Send"),
        ("library", "Books"),
        ("sketchpad", "Notes"),
        ("sudoku", "SuperLongRenamedShortcut"),
    ])

    # rename-cancel: inspect-only marker makes the keyboard answer cancelled.
    d = copy_full("rename-cancel")
    app = d / "app"
    app.mkdir(parents=True, exist_ok=True)
    (app / ".cancel-input").write_bytes(b"1")

    # Shelf-tab persistence fixtures: valid BENT reserved byte 11 selects
    # Recent (1) or Pinned (2); unavailable/empty shelves still remember it.
    d = copy_full("shelf-recent")
    write_settings(d, slot="a", seq=20, modules=7, entries=[(i, True) for i in DEFAULT_ENTRIES], shelf_tab=1)
    d = copy_full("shelf-pinned")
    write_settings(d, slot="a", seq=21, modules=7, entries=[(i, True) for i in DEFAULT_ENTRIES], shelf_tab=2)
    d = copy_full("library-unavailable-pinned")
    meta = bytearray(encode_meta(len(BOOKS)))
    meta[0:4] = b"BAD!"
    (d / "plugins" / "library" / "catalog-meta").write_bytes(bytes(meta))
    write_settings(d, slot="a", seq=22, modules=7, entries=[(i, True) for i in DEFAULT_ENTRIES], shelf_tab=2)
    d = copy_full("empty-library-pinned")
    (d / "plugins" / "library" / "cat-recent-desc").write_bytes(b"")
    # Keep the empty catalogue valid: catalog-meta book_count 0 and empty pins/deleted/hashes.
    (d / "plugins" / "library" / "catalog-meta").write_bytes(encode_meta(0))
    (d / "plugins" / "library" / "pins").write_bytes(b"")
    (d / "plugins" / "library" / "deleted").write_bytes(b"")
    (d / "plugins" / "library" / "cat-hashes").write_bytes(b"")
    write_settings(d, slot="a", seq=23, modules=7, entries=[(i, True) for i in DEFAULT_ENTRIES], shelf_tab=2)

    # labels-corrupt: corrupt label sidecars fall back to defaults without
    # affecting the valid layout record or crashing.
    d = copy_full("labels-corrupt")
    app = d / "app"
    app.mkdir(parents=True, exist_ok=True)
    (app / "labels.a").write_bytes(b"garbage not a BNLB record")
    (app / "labels.b").write_bytes(b"also corrupt labels")

    # Unboxed Hero (Boxed setting off, default checked otherwise) persisted in
    # BENT v3 with the book and with the compact empty Hero.
    d = copy_full("hero-unboxed")
    write_settings(
        d, slot="a", seq=38, modules=6,
        entries=[(i, True) for i in DEFAULT_ENTRIES],
        hero=hero_bits(False, True, True, True, True),
        module_order=pack_module_order([0, 1, 2]), version=3,
    )

    d = copy_full("hero-unboxed-empty")
    (d / ".dessen" / "shelf.tsv").write_bytes(b"")
    write_settings(
        d, slot="a", seq=39, modules=6,
        entries=[(i, True) for i in DEFAULT_ENTRIES],
        hero=hero_bits(False, True, True, True, True),
        module_order=pack_module_order([0, 1, 2]), version=3,
    )

    d = copy_full("probe-fail")
    app = d / "app"
    app.mkdir(parents=True, exist_ok=True)
    (app / ".launch-fail").write_bytes(
        b"/books/the-glass-tide.epub\nlibrary\nsketchpad\nreading-stats\n"
    )

    # read-current: opened current book at 100% -> "Read" / full progress bar.
    d = copy_full("read-current")
    rows = list(FULL_SHELF)
    rows[0] = (rows[0][0], rows[0][1], rows[0][2], 100)
    (d / ".dessen" / "shelf.tsv").write_bytes(shelf_tsv(rows))

    # series-labels: catalogue series on all shelves with indexed series,
    # Standalone (omitted), an already-marked series and an overlong one.
    d = copy_full("series-labels")
    write_library(d, books=SERIES_BOOKS, order=FULL_ORDER, pins=FULL_PINS)

    # long-titles: long shelf titles with progress 37%/10%/Read/0 on all
    # shelves, proving the title ellipsizes before the plain right-floating
    # progress text without overlap.
    d = copy_full("long-titles")
    write_library(d, books=LONG_TITLE_BOOKS, order=list(range(8)), pins=FULL_PINS)
    (d / ".dessen" / "shelf.tsv").write_bytes(shelf_tsv(LONG_TITLE_SHELF))

    # Boxed shelf list row reserves: max rows across Added/Recent/Pinned =
    # 2, 1 and 0 (3 is the full fixture), proving compact reserve heights,
    # no placeholder rows and the compact no-box empty message.
    d = copy_full("shelves-2")
    write_library(d, books=BOOKS, order=FULL_ORDER[:2], pins=FULL_PINS[:2])
    (d / ".dessen" / "shelf.tsv").write_bytes(shelf_tsv(FULL_SHELF[:2]))
    d = copy_full("shelves-1")
    write_library(d, books=BOOKS, order=FULL_ORDER[:1], pins=FULL_PINS[:1])
    (d / ".dessen" / "shelf.tsv").write_bytes(shelf_tsv(FULL_SHELF[:1]))
    d = copy_full("shelves-0")
    write_library(d, books=[], order=[], pins=[])
    (d / ".dessen" / "shelf.tsv").write_bytes(b"")

    # Incremental stats cache fixtures: one valid cache matching the log and
    # one cache built for the log prefix before its last line, so walking
    # proves the append path parses only the new line (Earlier 4 restores
    # the 5-day best streak).
    d = copy_full("stats-cache-valid")
    app = d / "app"
    app.mkdir(parents=True, exist_ok=True)
    log = (d / ".crosspoint" / "reading_sessions.jsonl").read_bytes()
    today = day_number(2025, 11, 24)
    (app / "stats.cache").write_bytes(stats_cache_for(log, today))

    d = copy_full("stats-cache-append")
    app = d / "app"
    app.mkdir(parents=True, exist_ok=True)
    log = (d / ".crosspoint" / "reading_sessions.jsonl").read_bytes()
    cut = log.rstrip(b"\n").rfind(b"\n") + 1
    (app / "stats.cache").write_bytes(stats_cache_for(log[:cut], today))

    d = copy_full("stats-cache-corrupt")
    app = d / "app"
    app.mkdir(parents=True, exist_ok=True)
    (app / "stats.cache").write_bytes(b"BTS1 corrupt cache")

    # empty-library: valid CAT3 cache with book_count=0 (an empty shelf, not a
    # degraded cache): Added/Pinned empty messages, hero/Recent from recents.
    d = copy_full("empty-library")
    lib = d / "plugins" / "library"
    meta = bytearray(encode_meta(0, 1, 0x1122334455667788))
    (lib / "catalog-meta").write_bytes(bytes(meta))
    (lib / "cat-rec-0").write_bytes(b"")
    (lib / "cat-recent-desc").write_bytes(b"")
    (lib / "cat-hashes").write_bytes(b"")
    (lib / "pins").write_bytes(b"")
    (lib / "deleted").write_bytes(b"")

    # Stats variants.
    d = copy_full("no-sessions")
    (d / ".crosspoint" / "reading_sessions.jsonl").unlink()

    d = copy_full("empty-sessions")
    (d / ".crosspoint" / "reading_sessions.jsonl").write_bytes(b"")

    d = copy_full("corrupt-sessions")
    (d / ".crosspoint" / "reading_sessions.jsonl").write_bytes(
        b"not json at all\n{\"doc\":\"abc\"}\n{\"doc\":\"d\",\"start\":1,\"secs\":0}\n"
    )

    d = copy_full("session-books-worth")
    (d / ".crosspoint" / "reading_sessions.jsonl").write_bytes(worth_sessions())

    d = copy_full("long-log")
    (d / ".crosspoint" / "reading_sessions.jsonl").write_bytes(long_log_sessions())

    # large-stats: large streak (123) and formatted durations (5h 18m).
    d = copy_full("large-stats")
    (d / ".crosspoint" / "reading_sessions.jsonl").write_bytes(large_stats_sessions())

    # loading: inspect-only .stage-hold stops startup after LoadCore so the
    # partial Home (labels/book/shelves/fallback glyphs/placeholder cover/
    # loading stats) is painted, its control reports verified and a golden
    # captured. Shipped builds compile the hold hook out.
    d = copy_full("loading")
    app = d / "app"
    app.mkdir(parents=True, exist_ok=True)
    (app / ".stage-hold").write_bytes(b"1")

    # skeleton: inspect-only .boot-hold keeps the neutral pre-LoadCore skeleton
    # frame for its golden/check walk (no empty-state copy or zero counts).
    d = copy_full("skeleton")
    app = d / "app"
    app.mkdir(parents=True, exist_ok=True)
    (app / ".boot-hold").write_bytes(b"1")

    # Startup snapshot cache fixtures (core.cache = BHCS v1 projection).
    # snapshot-hold: valid cached state differs from live sources; the inspect
    # .snapshot-hold skips the post-frame fresh check to verify the cached
    # first frame paints Cached Book / Cached Added / STREAK 9.
    d = copy_full("snapshot-hold")
    app = d / "app"
    app.mkdir(parents=True, exist_ok=True)
    (app / "core.cache").write_bytes(stale_snapshot())
    (app / ".snapshot-hold").write_bytes(b"1")
    (app / ".snapshot-probe").write_bytes(b"1")

    # snapshot-refresh: same stale snapshot without the hold; the fresh check
    # after the first frame updates to the live fixture data and repaints once.
    d = copy_full("snapshot-refresh")
    app = d / "app"
    app.mkdir(parents=True, exist_ok=True)
    (app / "core.cache").write_bytes(stale_snapshot())
    (app / ".snapshot-probe").write_bytes(b"1")

    # snapshot-same: valid snapshot exactly matching the live full fixture;
    # fresh check finds equal state and does not dispatch a repaint.
    d = copy_full("snapshot-same")
    app = d / "app"
    app.mkdir(parents=True, exist_ok=True)
    (app / "core.cache").write_bytes(full_live_snapshot())
    (app / ".snapshot-probe").write_bytes(b"1")

    # snapshot-corrupt: corrupt core.cache falls back to the synchronous load
    # and rewrites a valid snapshot (probe reports recovered).
    d = copy_full("snapshot-corrupt")
    app = d / "app"
    app.mkdir(parents=True, exist_ok=True)
    (app / "core.cache").write_bytes(b"BHCS corrupt snapshot bytes")
    (app / ".snapshot-probe").write_bytes(b"1")

    # snapshot-absent: no cache file; synchronous load writes a fresh one.
    d = copy_full("snapshot-absent")
    app = d / "app"
    app.mkdir(parents=True, exist_ok=True)
    (app / ".snapshot-probe").write_bytes(b"1")

    # stress48: 43 non-Library plugins + Library = 44 plugin folders, all with
    # cached icons, and missing cat-hashes (slot-scan fallback). It exercises
    # the 48-entry cap/omission and the worst-case discovery/Library/icon heap
    # path. Cached wide (64x32) and tall (32x64) BMPs are rejected by the
    # 32x32/132 B icon cap; their invalid source PNGs force fallback glyphs.
    d = copy_full("stress48")
    (d / "plugins" / "library" / "cat-hashes").unlink()
    write_cached_icon(d, "library", "org.example.library", "0.4.0", "library.png", icon_bmp32(1))
    write_cached_icon(d, "sketchpad", "", "1.0", "icon.png", icon_bmp32(2))
    write_cached_icon(d, "sudoku", "", "1.0", "icon.png", icon_bmp32(3))
    for i in range(41):
        folder = f"s{i:02d}"
        if i % 7 == 0:
            cached = icon_bmp(64, 32, 10 + i)
        elif i % 7 == 1:
            cached = icon_bmp(32, 64, 10 + i)
        else:
            cached = icon_bmp(32, 32, 10 + i)
        add_plugin(
            d, folder, f"Stress {i:02d}", 100 + i,
            manifest_id=f"test.{folder}", version="1.0", icon_name="icon.png",
            app_bytes=dsn1_app(),
            icon_bytes=b"\x89PNG\r\n\x1a\nnot-an-image",
            cache_bmp=cached,
        )

    # Crate guard fixtures (copied fabricated bytes, no ../../library refs).
    # Keep sibling shared-crate fixtures (for example gzip/) untouched.
    cat3 = CRATE_FIXTURES / "cat3"
    if cat3.exists():
        shutil.rmtree(cat3)
    cat3.mkdir(parents=True, exist_ok=True)
    guard_books = BOOKS[:3]
    guard_cat = make_catalog(
        guard_books,
        [2, 0, 1],
        ["/books/the-glass-tide.epub", "/books/night-orchard.epub"],
        ["/books/night-orchard.epub"],
    )
    for name, data in guard_cat.items():
        (cat3 / name).write_bytes(data)
    (CRATE_FIXTURES / "reading.jsonl").write_bytes(full_sessions())

    # The plugin's own 64x64 opaque black/white icon.
    (ROOT / "bento-home.png").write_bytes(bento_plugin_icon())


if __name__ == "__main__":
    build_all()
    print("generated fixtures under", FIXTURES)
