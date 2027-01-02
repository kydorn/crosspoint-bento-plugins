#!/usr/bin/env python3
"""Generate Bento Apps' deterministic fixtures (storage cards, BNAS caches,
56 px BMP icons, release ZIPs, net fixtures and an app icon).

Run from the plugin folder: python3 tools/gen_fixtures.py
"""
from __future__ import annotations

import json
import shutil
import struct
import zipfile
import zlib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
REPO = ROOT.parent.parent
FIX = ROOT / "tests" / "fixtures"
NOW = 1764000000  # dsn's fixed screen-test clock (2025-11-24 16:00 UTC)

APPS = {
    "bento-home": {
        "title": "Bento Home",
        "id": "org.example.bento-home",
        "icon": "bento-home.png",
        "description": "Calm e-ink home dashboard for books, reading and plugins",
        "latest": "0.3.0",
        "old": "0.2.0",
    },
    "bento-library": {
        "title": "Bento Library",
        "id": "org.example.bento-library",
        "icon": "bento-library.png",
        "description": "Browse the books on your reader.",
        "latest": "0.6.0",
        "old": "0.5.10",
    },
    "bento-firmware": {
        "title": "Bento Firmware",
        "id": "org.example.bento-firmware",
        "icon": "bento-firmware.png",
        "description": "Download CrossPoint firmware from crosspointreader.com to the SD card",
        "latest": "0.3.0",
        "old": "0.3.0",
    },
    "bento-stats": {
        "title": "Bento Stats",
        "id": "org.example.bento-stats",
        "icon": "bento-stats.png",
        "description": "Reading streak, weekly minutes and a reading-days calendar with Month, 3 months and Year ranges",
        "latest": "0.2.0",
        "old": "0.1.0",
    },
    "bento-webnovels": {
        "title": "Bento Webnovels",
        "id": "org.example.bento-webnovels",
        "icon": "bento-webnovels.png",
        "description": "Search, download and update web novels as EPUBs",
        "latest": "0.2.0",
        "old": "0.2.0",
    },
    "bento-apps": {
        "title": "Bento Apps",
        "id": "org.example.bento-apps",
        "icon": "bento-apps.png",
        "description": "Update installed Bento plugins and discover the Bento collection",
        "latest": "0.2.0",
        "old": "0.1.0",
    },
}


APPS.update({
    "bento-clock": {
        "title": "Bento Clock", "id": "org.example.bento-clock", "icon": "bento-clock.png",
        "description": "Fabricated clock plugin for scrolling tests", "latest": "1.0.0", "old": "1.0.0",
    },
    "bento-notes": {
        "title": "Bento Notes", "id": "org.example.bento-notes", "icon": "bento-notes.png",
        "description": "Fabricated notes plugin for scrolling tests", "latest": "1.0.0", "old": "1.0.0",
    },
    "bento-weather": {
        "title": "Bento Weather", "id": "org.example.bento-weather", "icon": "bento-weather.png",
        "description": "Fabricated weather plugin for scrolling tests", "latest": "1.0.0", "old": "1.0.0",
    },
})

RELEASE_BASE = "https://github.com/kydorn/crosspoint-bento-plugins/releases/download/"
RAW_BASE = "https://raw.githubusercontent.com/kydorn/crosspoint-bento-plugins"

def fnv1a64(data: bytes) -> int:
    h = 0xCBF29CE484222325
    for b in data:
        h ^= b
        h = (h * 0x100000001B3) & 0xFFFFFFFFFFFFFFFF
    return h

def icon_cache_name(folder: str, ident: str, version: str, icon_name: str) -> str:
    data = b"\0".join(x.encode() for x in [folder, ident, version, icon_name])
    return f"ic-{fnv1a64(data):016x}.bmp"

# ------------------------------------------------------------------ PNG/BMP

def read_png_gray(path: Path) -> list[list[int]]:
    b = path.read_bytes()
    assert b[:8] == b"\x89PNG\r\n\x1a\n"
    pos = 8
    idat = bytearray()
    width = height = bit_depth = color_type = None
    while pos < len(b):
        n = struct.unpack(">I", b[pos:pos+4])[0]
        kind = b[pos+4:pos+8]
        data = b[pos+8:pos+8+n]
        pos += 12 + n
        if kind == b"IHDR":
            width, height, bit_depth, color_type, _, _, interlace = struct.unpack(">IIBBBBB", data)
            assert interlace == 0 and color_type == 0 and bit_depth in (1, 8)
        elif kind == b"IDAT":
            idat.extend(data)
        elif kind == b"IEND":
            break
    raw = zlib.decompress(bytes(idat))
    stride = ((width * bit_depth + 7) // 8)
    rows = []
    prev = bytearray(stride)
    p = 0
    for y in range(height):
        f = raw[p]; p += 1
        cur = bytearray(raw[p:p+stride]); p += stride
        for i in range(stride):
            a = cur[i-1] if i > 0 else 0
            up = prev[i]
            ul = prev[i-1] if i > 0 else 0
            if f == 1:
                cur[i] = (cur[i] + a) & 0xff
            elif f == 2:
                cur[i] = (cur[i] + up) & 0xff
            elif f == 3:
                cur[i] = (cur[i] + ((a + up) >> 1)) & 0xff
            elif f == 4:
                pa = abs(up - ul); pb = abs(a - ul); pc = abs(a + up - 2 * ul)
                pr = a if (pa <= pb and pa <= pc) else (up if pb <= pc else ul)
                cur[i] = (cur[i] + pr) & 0xff
        prev = cur
        line = []
        for x in range(width):
            if bit_depth == 1:
                bit = (cur[x // 8] >> (7 - (x % 8))) & 1
                line.append(255 if bit else 0)
            else:
                line.append(cur[x])
        rows.append(line)
    return rows

def icon_bmp_56(path: Path) -> bytes:
    src = read_png_gray(path)
    assert len(src) == 64 and all(len(r) == 64 for r in src)
    # nearest-neighbour downscale 64 -> 56
    img = []
    for y in range(56):
        sy = min(63, y * 64 // 56)
        row = []
        for x in range(56):
            sx = min(63, x * 64 // 56)
            row.append(0 if src[sy][sx] < 128 else 1)
        img.append(row)
    # top-down 1-bit BMP, palette entry 0 black, entry 1 white (bit 1 = white)
    stride = 8
    pixels = bytearray()
    for row in img:
        line = bytearray(stride)
        for x, white in enumerate(row):
            if white:
                line[x // 8] |= 1 << (7 - (x % 8))
        pixels.extend(line)
    head = bytearray(62)
    head[0:2] = b"BM"
    struct.pack_into("<I", head, 2, 62 + len(pixels))
    struct.pack_into("<I", head, 10, 62)
    struct.pack_into("<I", head, 14, 40)
    struct.pack_into("<i", head, 18, 56)
    struct.pack_into("<i", head, 22, -56)
    struct.pack_into("<H", head, 26, 1)
    struct.pack_into("<H", head, 28, 1)
    struct.pack_into("<I", head, 30, 0)
    struct.pack_into("<I", head, 34, len(pixels))
    struct.pack_into("<I", head, 38, 2835)
    struct.pack_into("<I", head, 42, 2835)
    struct.pack_into("<I", head, 46, 2)
    head[54:58] = bytes([0, 0, 0, 0])
    head[58:62] = bytes([255, 255, 255, 0])
    out = bytes(head) + bytes(pixels)
    assert len(out) == 510
    return out

# ------------------------------------------------------------------ BNAS

def encode_bnas(last_checked: int, apps: list[dict], seq: int = 1) -> bytes:
    payload = bytearray()
    payload += struct.pack("<I", last_checked)
    payload.append(len(apps))
    def s8(v, cap):
        b = v.encode()
        assert len(b) <= cap
        return bytes([len(b)]) + b
    def s16(v, cap):
        b = v.encode()
        assert len(b) <= cap
        return struct.pack("<H", len(b)) + b
    for a in apps:
        payload += s8(a["app"], 64)
        payload += s8(a["title"], 64)
        payload += s16(a["description"], 256)
        payload += s8(a["icon_name"], 64)
        payload += s8(a["latest_version"], 32)
        payload += s8(a["tag"], 64)
        payload += s8(a["asset_name"], 128)
        payload += s16(a["asset_url"], 320)
        payload += struct.pack("<I", a["asset_size"])
        payload += s8(a["icon_cache"], 32)
        payload += s8(a["meta_version"], 32)
        payload.append(1 if a["meta_ok"] else 0)
        payload += s8(a["icon_version"], 32)
        payload.append(1 if a["icon_ok"] else 0)
        payload.append(0)
    head = b"BNAS" + bytes([1]) + struct.pack("<I", seq) + struct.pack("<H", len(payload))
    body = head + payload
    return body + struct.pack("<Q", fnv1a64(body))

# ------------------------------------------------------------------ DSN1 / zip

def dsn1(tag: bytes = b"") -> bytes:
    mem = 128
    head = struct.pack("<IIII", 0x314E5344, mem, 16, 1)
    out = bytearray(64)
    out[:16] = head
    out[16:20] = b"DSN1"
    out[20:20+min(len(tag), 20)] = tag[:20]
    return bytes(out)

def dsn1_large(tag: bytes = b"") -> bytes:
    """Realistic near-cap package image (360 KiB file, 512 KiB mem_size)."""
    mem = 512 * 1024
    size = 360 * 1024
    out = bytearray(size)
    out[:16] = struct.pack("<IIII", 0x314E5344, mem, 16, 1)
    out[16:20] = b"DSN1"
    out[20:20+min(len(tag), 20)] = tag[:20]
    return bytes(out)

def manifest_json(app: str, version: str, info: dict) -> bytes:
    obj = {
        "title": info["title"],
        "description": info["description"],
        "id": info["id"],
        "version": version,
        "icon": info["icon"],
        "requires": ["psram"],
    }
    return (json.dumps(obj, separators=(",", ":")) + "\n").encode()

def make_package_zip(app: str, dest: Path, extra_files: dict | None = None,
                     title: str | None = None, version: str | None = None,
                     directory_entry: bool = True) -> int:
    info = APPS[app]
    ver = version or info["latest"]
    title = title or info["title"]
    files: dict[str, bytes] = {
        "manifest.json": manifest_json(app, ver, {**info, "title": title}),
        "app.bin": dsn1_large(ver.encode()) if app == "bento-library" else dsn1(ver.encode()),
        info["icon"]: (REPO / "plugins" / app / info["icon"]).read_bytes(),
    }
    if extra_files:
        files.update(extra_files)
    dest.parent.mkdir(parents=True, exist_ok=True)
    fixed_time = (2026, 1, 1, 0, 0, 0)
    with zipfile.ZipFile(dest, "w") as z:
        if directory_entry:
            zi = zipfile.ZipInfo(f"{app}/", date_time=fixed_time)
            zi.compress_type = zipfile.ZIP_STORED
            zi.extra = b"\x55\x54\x05\x00\x01\x00\x00\x00\x00" + b"\x00" * 15
            z.writestr(zi, b"")
        for name, data in files.items():
            zname = f"{app}/{name}"
            zi = zipfile.ZipInfo(zname, date_time=fixed_time)
            zi.compress_type = zipfile.ZIP_DEFLATED
            z.writestr(zi, data)
    return dest.stat().st_size

def asset_name(app: str, version: str) -> str:
    return f"{app}-{app}-v{version}.zip"

def asset_url(app: str, version: str) -> str:
    return f"{RELEASE_BASE}{app}-v{version}/{asset_name(app, version)}"

# ------------------------------------------------------------------ storage

def write_json(path: Path, obj):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(obj, separators=(",", ":")) + "\n")

def write_icon_cache(app_dir: Path, key: str, source_png: Path):
    (app_dir / key).write_bytes(icon_bmp_56(source_png))

def write_installed(case: Path, root: str, folder: str, app: str, version: str,
                    ident: str | None = None, icon_name: str | None = None,
                    title: str | None = None) -> Path:
    info = APPS[app]
    d = case / root.strip("/") / folder
    d.mkdir(parents=True, exist_ok=True)
    ident = ident or info["id"]
    icon_name = icon_name or info["icon"]
    title = title or info["title"]
    write_json(d / "manifest.json", {
        "title": title,
        "description": info["description"],
        "id": ident,
        "version": version,
        "icon": icon_name,
        "requires": ["psram"],
    })
    (d / "app.bin").write_bytes(
        dsn1_large(f"old-{version}".encode()) if app == "bento-library" else dsn1(f"old-{version}".encode())
    )
    src_icon = REPO / "plugins" / app / info["icon"]
    if src_icon.exists():
        shutil.copyfile(src_icon, d / icon_name)
    return d

def write_self_app(case: Path, version: str = "0.1.0"):
    app_dir = case / "app"
    app_dir.mkdir(parents=True, exist_ok=True)
    info = APPS["bento-apps"]
    write_json(app_dir / "manifest.json", {
        "title": info["title"],
        "description": info["description"],
        "id": info["id"],
        "version": version,
        "icon": info["icon"],
        "requires": ["psram"],
    })
    (app_dir / "app.bin").write_bytes(dsn1(b"self"))
    shutil.copyfile(REPO / "plugins" / "bento-apps" / "bento-apps.png", app_dir / "bento-apps.png")

def encode_rec(target_dir: str, app: str, version: str,
               files: list[tuple[str, bool, int]]) -> bytes:
    def s8(v: str) -> bytes:
        return bytes([len(v.encode())]) + v.encode()
    payload = bytearray(b"BKUP" + bytes([1]))
    payload += s8(target_dir) + s8(app) + s8(version)
    payload.append(len(files))
    for name, existed, idx in files:
        payload += s8(name)
        payload.append(1 if existed else 0)
        payload.append(idx)
    payload += struct.pack("<Q", fnv1a64(bytes(payload)))
    return bytes(payload)

def write_snapshot(case: Path, entries: list[dict], last_checked: int):
    (case / "app" / "apps-cache.a").write_bytes(encode_bnas(last_checked, entries))

def snapshot_apps(app_list: list[str], asset_sizes: dict[str, int] | None = None,
                  meta_ok: dict[str, bool] | None = None,
                  icon_ok: dict[str, bool] | None = None,
                  meta_version: dict[str, str] | None = None,
                  descriptions: dict[str, str] | None = None) -> list[dict]:
    out = []
    for app in app_list:
        info = APPS[app]
        latest = info["latest"]
        version_for_key = (meta_version or {}).get(app, latest)
        icon_name = info["icon"]
        cache = icon_cache_name(app, info["id"], latest, icon_name)
        size = (asset_sizes or {}).get(app, 0)
        out.append({
            "app": app,
            "title": info["title"],
            "description": (descriptions or {}).get(app, info["description"]),
            "icon_name": icon_name,
            "latest_version": latest,
            "tag": f"{app}-v{latest}",
            "asset_name": asset_name(app, latest),
            "asset_url": asset_url(app, latest),
            "asset_size": size,
            "icon_cache": cache,
            "meta_version": version_for_key,
            "meta_ok": (meta_ok or {}).get(app, True),
            "icon_version": latest,
            "icon_ok": (icon_ok or {}).get(app, True),
        })
    return out

def base_case(name: str, apps: list[str], installed: list[tuple[str, str, str | None]] | None = None,
              last_checked: int = NOW - 30, snapshot_extra: list[str] | None = None,
              self_version: str | None = "0.1.0",
              meta_ok: dict[str, bool] | None = None,
              icon_ok: dict[str, bool] | None = None,
              preload_icons: bool = True,
              preload_local: bool = True,
              markers: dict[str, bytes] | None = None,
              descriptions: dict[str, str] | None = None,
              root: str = "/.crosspoint/plugins") -> Path:
    case = FIX / "storage" / name
    if case.exists():
        shutil.rmtree(case)
    case.mkdir(parents=True)
    (case / root.strip("/")).mkdir(parents=True, exist_ok=True)
    (case / "app").mkdir(parents=True, exist_ok=True)
    if self_version is not None:
        write_self_app(case, self_version)
    else:
        (case / "app" / ".keep").write_text("")
    apps_snap = list(apps)
    for extra in (snapshot_extra or []):
        if extra not in apps_snap:
            apps_snap.append(extra)
    entries = snapshot_apps(apps_snap, meta_ok=meta_ok, icon_ok=icon_ok, descriptions=descriptions)
    # Preload icon BMPs for release keys and installed local keys.
    if preload_icons:
        for a in entries:
            src_icon = REPO / "plugins" / a["app"] / APPS[a["app"]]["icon"]
            if a["icon_ok"] and src_icon.exists():
                write_icon_cache(case / "app", a["icon_cache"], src_icon)
    installed_list = installed or []
    for (app, version, folder) in installed_list:
        write_installed(case, root, folder or app, app, version)
        if preload_local:
            info = APPS[app]
            key = icon_cache_name(folder or app, info["id"], version, info["icon"])
            write_icon_cache(case / "app", key, REPO / "plugins" / app / info["icon"])
    (case / "app" / "apps-cache.a").write_bytes(encode_bnas(last_checked, entries))
    for name, data in (markers or {}).items():
        (case / "app" / name).write_bytes(data)
    return case


# ------------------------------------------------------------ package zips

def build_zip(entries, *, mutate=None, eocd_comment=b""):
    """Build a ZIP32 with deflate/stored entries; mutations for parser tests."""
    import zlib as _z
    local = bytearray()
    central = bytearray()
    count = 0
    for ent in entries:
        name = ent["name"].encode()
        raw = ent["data"]
        method = ent.get("method", 8)
        flags = ent.get("flags", 0)
        extra = ent.get("extra", b"")
        comment = ent.get("comment", b"")
        crc = ent.get("crc", _z.crc32(raw) & 0xffffffff)
        if ent.get("comp_override") is not None:
            comp = ent["comp_override"]
        elif method == 8:
            co = _z.compressobj(9, _z.DEFLATED, -15)
            comp = co.compress(raw) + co.flush()
        else:
            comp = raw
        local_extra = ent.get("local_extra", extra)
        local_name = ent.get("local_name", name)
        if flags & 8:
            lcrc = lsz = lus = 0
        else:
            lcrc, lsz, lus = crc, len(comp), len(raw)
        off = len(local)
        local += struct.pack("<4sHHHHHIIIHH", b"PK\x03\x04", 20, flags, method, 0, 0x5c21,
                             lcrc, lsz, lus, len(local_name), len(local_extra))
        local += local_name + local_extra + comp
        if flags & 8:
            local += struct.pack("<4sIII", b"PK\x07\x08", crc, len(comp), len(raw))
        central += struct.pack("<4sHHHHHHIIIHHHHHII", b"PK\x01\x02", 20, 20, flags, method,
                               0, 0x5c21, crc, len(comp), len(raw), len(name), len(extra),
                               len(comment), 0, 0, 0, off)
        central += name + extra + comment
        count += 1
    cd_offset = len(local)
    body = bytes(local) + bytes(central)
    eocd = struct.pack("<4sHHHHIIH", b"PK\x05\x06", 0, 0, count, count, len(central),
                       cd_offset, len(eocd_comment))
    out = bytearray(body + eocd + eocd_comment)
    if mutate:
        mutate(out, cd_offset, len(central), count)
    return bytes(out)

def pkg_entries(app="bento-home", *, version=None, title=None, icon=None,
                extra_files=None, methods=8, bit3=False, dir_entry=True,
                manifest_id=None, manifest_icon=None, app_bin=None):
    info = APPS[app]
    version = version or info["latest"]
    title = title or info["title"]
    icon = icon or info["icon"]
    manifest_icon = manifest_icon or icon
    mf = {
        "title": title,
        "description": info["description"],
        "id": manifest_id or info["id"],
        "version": version,
        "icon": manifest_icon,
        "requires": ["psram"],
    }
    files = [
        ("manifest.json", (json.dumps(mf, separators=(",", ":")) + "\n").encode()),
        ("app.bin", app_bin if app_bin is not None else dsn1(version.encode())),
        (icon, (REPO / "plugins" / app / info["icon"]).read_bytes()),
    ]
    if extra_files:
        files.extend(extra_files.items())
    entries = []
    if dir_entry:
        entries.append({
            "name": f"{app}/",
            "data": b"",
            "method": 0,
            "flags": 8 if bit3 else 0,
            "extra": b"\x55\x54\x05\x00\x01\x00\x00\x00\x00" + b"\x00" * 15,
        })
    for name, data in files:
        entries.append({
            "name": f"{app}/{name}",
            "data": data,
            "method": 0 if isinstance(methods, int) and methods == 0 else 8,
            "flags": 8 if bit3 else 0,
        })
    return entries

def write_packages():
    pkg = FIX / "packages"
    pkg.mkdir(parents=True, exist_ok=True)
    def write(name, data):
        (pkg / name).write_bytes(data)
    valid_home = pkg_entries()
    write("valid_home.zip", build_zip(valid_home))
    valid_lib = pkg_entries("bento-library", extra_files={"README.md": b"# Fixture\n", "config.json": b'{"k":1}\n'})
    write("valid_library_config.zip", build_zip(valid_lib))
    write("valid_stored.zip", build_zip(pkg_entries(methods=0)))
    write("valid_bit3.zip", build_zip(pkg_entries(bit3=True)))
    write("valid_extra_comment.zip", build_zip([
        {**e, "extra": b"\x0a\x00\x04\x00test", "local_extra": b"\x0a\x00\x04\x00loc1", "comment": b"fixture"} if i == 1 else e
        for i, e in enumerate(pkg_entries())
    ]))
    write("invalid_traversal.zip", build_zip(pkg_entries(extra_files={"../evil.txt": b"no"})))
    write("invalid_nested.zip", build_zip(pkg_entries(extra_files={"sub/evil.txt": b"no"})))
    write("invalid_token.zip", build_zip(pkg_entries(extra_files={"token.json": b"{}"})))
    write("invalid_own_cache.zip", build_zip(pkg_entries(extra_files={"apps-cache.a": b"BNAS"})))
    write("invalid_duplicate_case.zip", build_zip(pkg_entries(extra_files={"APP.BIN": b"no"})))
    write("invalid_missing_manifest.zip", build_zip([e for e in valid_home if not e["name"].endswith("manifest.json")]))
    write("invalid_missing_app.zip", build_zip([e for e in valid_home if not e["name"].endswith("app.bin")]))
    write("invalid_title.zip", build_zip(pkg_entries(title="Wrong Title")))
    write("invalid_icon.zip", build_zip(pkg_entries(icon="wrong.png", manifest_icon="wrong.png")))
    bad_dsn = bytearray(dsn1(b"bad")); struct.pack_into("<I", bad_dsn, 4, 33)
    write("invalid_dsn1.zip", build_zip(pkg_entries(app_bin=bytes(bad_dsn))))
    def bad_crc_zip():
        entries = pkg_entries()
        entries[1]["crc"] = 0xdeadbeef
        return build_zip(entries)
    write("invalid_crc.zip", bad_crc_zip())
    enc = pkg_entries()
    for e in enc: e["flags"] = 1
    write("invalid_encrypted.zip", build_zip(enc))
    def local_name_mut(out, cd_offset, cd_size, count):
        # replace local name "manifest.json" with "xanifest.json"
        idx = out.find(b"bento-home/manifest.json")
        if idx >= 0: out[idx:idx+23] = b"bento-home/xanifest.json"
    # local name mismatch needs same length but different name
    def local_name_mut2(out, cd_offset, cd_size, count):
        idx = out.find(b"bento-home/manifest.json")
        if idx >= 0: out[idx+19] = ord('x')
    write("invalid_local_name.zip", build_zip(valid_home, mutate=local_name_mut2))
    write("invalid_too_many_entries.zip", build_zip(pkg_entries(extra_files={f"x{i}.txt": b"x" for i in range(31)})))
    large = dsn1(b"large") + b"\0" * (384 * 1024)
    write("invalid_too_large_file.zip", build_zip(pkg_entries(app_bin=large)))
    def zip64_mut(out, cd_offset, cd_size, count):
        # EOCD entries count sentinel 0xFFFF
        pos = out.rfind(b"PK\x05\x06")
        struct.pack_into("<H", out, pos + 10, 0xFFFF)
    write("invalid_zip64.zip", build_zip(valid_home, mutate=zip64_mut))
    bad = bytearray(build_zip(valid_home)); bad[-10] ^= 0xff
    write("invalid_eocd.zip", bytes(bad))
    write("valid_comment_500.zip", build_zip(valid_home, eocd_comment=b"c" * 500))
    bad_deflate = pkg_entries()
    bad_deflate[1]["comp_override"] = b"\xff\xff\xff\xff"
    write("invalid_deflate.zip", build_zip(bad_deflate))

# ------------------------------------------------------------------ net

def write_net_release(root: Path, apps: list[str], *, metadata: bool = True,
                      icons: bool = True, zips: bool = True,
                      extra_zips: bool = True, status: int | None = None,
                      write_releases: bool = True):
    rels = []
    for app in apps:
        info = APPS[app]
        latest = info["latest"]
        tag = f"{app}-v{latest}"
        name = asset_name(app, latest)
        url = asset_url(app, latest)
        size = 0
        if zips or extra_zips:
            # Always generate asset file so size is known; caller can choose net root.
            zpath = root / "github.com" / "kydorn" / "crosspoint-bento-plugins" / "releases" / "download" / tag / name
            extra = None
            if app == "bento-library" and extra_zips:
                extra = {"README.md": b"# Bento Library fixture\n"}
            if app == "bento-stats" and extra_zips:
                extra = {"config.json": b'{"default":"packaged"}\n', "TOKEN.json": b"no"}
                extra.pop("TOKEN.json")
            size = make_package_zip(app, zpath, extra_files=extra)
        rels.append({
            "tag_name": tag,
            "draft": False,
            "prerelease": False,
            "name": f"{info['title']} {latest}",
            "body": "Fabricated fixture release.",
            "assets": [{"name": name, "size": size, "browser_download_url": url}],
        })
    if write_releases:
        rel_file = root / "api.github.com" / "repos" / "kydorn" / "crosspoint-bento-plugins" / "releases%3Fper_page=100"
        rel_file.parent.mkdir(parents=True, exist_ok=True)
        rel_file.write_text(json.dumps(rels, separators=(",", ":")))
        if status is not None:
            Path(str(rel_file) + ".status").write_text(str(status))
    if metadata:
        for app in apps + (["bento-apps"] if "bento-apps" not in apps else []):
            info = APPS[app]
            latest = info["latest"]
            raw = root / "raw.githubusercontent.com" / "kydorn" / "crosspoint-bento-plugins" / f"{app}-v{latest}" / "plugins" / app / "app.json"
            raw.parent.mkdir(parents=True, exist_ok=True)
            raw.write_text(json.dumps({
                "title": info["title"], "description": info["description"],
                "id": info["id"], "version": latest, "icon": info["icon"],
                "requires": ["psram"],
            }, separators=(",", ":")))
    if icons:
        for app in apps + (["bento-apps"] if "bento-apps" not in apps else []):
            info = APPS[app]
            latest = info["latest"]
            raw = root / "raw.githubusercontent.com" / "kydorn" / "crosspoint-bento-plugins" / f"{app}-v{latest}" / "plugins" / app / info["icon"]
            raw.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(REPO / "plugins" / app / info["icon"], raw)

def main():
    if FIX.exists():
        shutil.rmtree(FIX)
    FIX.mkdir(parents=True)
    net = FIX / "net"
    # Full net root: releases JSON with five published apps + all metadata/icons/assets
    # (and a self-update asset not in releases JSON).
    all_apps = ["bento-home", "bento-library", "bento-firmware", "bento-stats", "bento-webnovels"]
    full = net / "full"
    write_net_release(full, all_apps)
    write_net_release(full, ["bento-apps"], metadata=True, icons=True, zips=True, extra_zips=False, write_releases=False)
    # Releases JSON including Bento Apps itself (cold self / self Update all).
    write_net_release(net / "all", all_apps + ["bento-apps"])
    # Raw icon fetch failure for Bento Home (fallback to prior cached icon).
    shutil.copytree(full, net / "icon-fail")
    broken_icon = net / "icon-fail" / "raw.githubusercontent.com" / "kydorn" / "crosspoint-bento-plugins" / "bento-home-v0.3.0" / "plugins" / "bento-home" / "bento-home.png"
    if broken_icon.exists():
        broken_icon.unlink()
    # Metadata icon-name change for Bento Home.
    shutil.copytree(full, net / "icon-change")
    changed_meta = net / "icon-change" / "raw.githubusercontent.com" / "kydorn" / "crosspoint-bento-plugins" / "bento-home-v0.3.0" / "plugins" / "bento-home" / "app.json"
    meta_obj = json.loads(changed_meta.read_text())
    meta_obj["icon"] = "bento-home-alt.png"
    changed_meta.write_text(json.dumps(meta_obj, separators=(",", ":")))
    shutil.copyfile(REPO / "plugins" / "bento-library" / "bento-library.png", changed_meta.parent / "bento-home-alt.png")
    # stall root: copy full, add .stall beside Bento Home asset
    shutil.copytree(full, net / "stall")
    home_asset = net / "stall" / "github.com" / "kydorn" / "crosspoint-bento-plugins" / "releases" / "download" / "bento-home-v0.3.0" / asset_name("bento-home", "0.3.0")
    (home_asset.parent / (home_asset.name + ".stall")).write_text("")
    # empty net root (no fixtures)
    (net / "empty").mkdir(parents=True)
    # rate limit / unexpected roots
    shutil.copytree(full, net / "ratelimit")
    rl = net / "ratelimit" / "api.github.com" / "repos" / "kydorn" / "crosspoint-bento-plugins" / "releases%3Fper_page=100"
    (rl.parent / (rl.name + ".status")).write_text("429")
    shutil.copytree(full, net / "unexpected")
    un = net / "unexpected" / "api.github.com" / "repos" / "kydorn" / "crosspoint-bento-plugins" / "releases%3Fper_page=100"
    un.write_text("{not json")
    # partial update-all failure root: corrupt one asset
    shutil.copytree(full, net / "partial-fail")
    stats_asset = net / "partial-fail" / "github.com" / "kydorn" / "crosspoint-bento-plugins" / "releases" / "download" / "bento-stats-v0.2.0" / asset_name("bento-stats", "0.2.0")
    stats_asset.write_bytes(b"not a zip")
    # metadata retry roots
    shutil.copytree(full, net / "meta-retry")
    shutil.copytree(full, net / "meta-fail")
    for app in ["bento-home", "bento-library", "bento-firmware", "bento-stats", "bento-webnovels"]:
        info = APPS[app]
        raw = net / "meta-fail" / "raw.githubusercontent.com" / "kydorn" / "crosspoint-bento-plugins" / f"{app}-v{info['latest']}" / "plugins" / app / "app.json"
        if raw.exists():
            raw.unlink()
    shutil.copytree(full, net / "cancel-meta")
    raw = net / "cancel-meta" / "raw.githubusercontent.com" / "kydorn" / "crosspoint-bento-plugins" / "bento-home-v0.3.0" / "plugins" / "bento-home" / "app.json"
    (raw.parent / (raw.name + ".stall")).write_text("")

    # --- mock-update fixtures ---
    updates_installed = [
        ("bento-home", "0.2.0", None),
        ("bento-library", "0.5.10", None),
        ("bento-stats", "0.1.0", None),
        ("bento-firmware", "0.3.0", None),
        ("bento-webnovels", "0.2.0", None),
    ]
    updates = base_case("updates", all_apps, updates_installed)
    # all-up-to-date: four installed at latest; Webnovels available
    base_case("all-up-to-date", all_apps, [
        ("bento-home", "0.3.0", None),
        ("bento-library", "0.6.0", None),
        ("bento-firmware", "0.3.0", None),
        ("bento-stats", "0.2.0", None),
    ])
    # no-plugins: no installed plugins
    no_plugins = base_case("no-plugins", all_apps, [])
    # many available rows: root list scrolling coverage (fabricated future apps)
    many_apps = all_apps + ["bento-clock", "bento-notes", "bento-weather"]
    base_case("many", many_apps, [], icon_ok={a: (a in all_apps) for a in many_apps})
    # skeleton: no cache, loading-hold marker
    sk = FIX / "storage" / "skeleton"
    sk.mkdir(parents=True)
    (sk / "app").mkdir(parents=True)
    write_self_app(sk, "0.1.0")
    (sk / "app" / ".loading-hold").write_text("")
    (sk / ".crosspoint" / "plugins").mkdir(parents=True)
    (sk / ".crosspoint" / "plugins" / ".keep").write_text("")
    # offline: no cache, .no-wifi marker
    off = base_case("offline", [], [], self_version="0.1.0", preload_icons=False, markers={".no-wifi": b""})
    # remove cache from offline
    (off / "app" / "apps-cache.a").unlink()
    # no-cache error/cancel fixtures
    for name in ["offline-connection", "offline-ratelimit", "offline-unexpected", "offline-cancel"]:
        c = base_case(name, [], [], self_version="0.1.0", preload_icons=False)
        (c / "app" / "apps-cache.a").unlink()
    # no-location: marker + no cache
    nol = base_case("no-location", [], [], self_version="0.1.0", preload_icons=False, markers={".no-location": b""})
    (nol / "app" / "apps-cache.a").unlink()
    # progress-all: updates + no cache? fresh updated fixture (copy updates) with no hold marker
    # progress-single: copy updates and add hold-write marker
    hold = base_case("hold-write", all_apps, updates_installed, markers={".hold-write": b""})
    # rollback fixture: copy updates and add fail-write marker
    fail = base_case("write-fail", all_apps, updates_installed, markers={".fail-write": b""},
                     meta_ok={"bento-library": False},
                     descriptions={"bento-library": ""})
    fpath = fail / ".crosspoint" / "plugins" / "bento-library" / "manifest.json"
    fm = json.loads(fpath.read_text())
    fm["description"] = "Fabricated old description"
    write_json(fpath, fm)
    # self-update fixture: only own app installed + bento-apps release snapshot
    self_case = base_case("self-update", ["bento-home", "bento-library", "bento-firmware", "bento-stats", "bento-webnovels"],
                          [], self_version="0.1.0", snapshot_extra=["bento-apps"])
    # legacy folders fixture
    legacy = base_case("legacy", all_apps, [
        ("bento-home", "0.2.0", "bento-home"),
        ("bento-library", "0.5.10", "library"),
        ("bento-stats", "0.1.0", "reading-stats"),
        ("bento-firmware", "0.3.0", "firmware"),
        ("bento-webnovels", "0.2.0", "webnovel-reloaded"),
    ])
    # Fix legacy manifests to carry legacy ids
    for folder, ident in [("library", "org.example.library"), ("firmware", "org.example.firmware"),
                          ("reading-stats", "org.example.reading-stats"), ("webnovel-reloaded", "org.example.webnovel-reloaded")]:
        mpath = legacy / ".crosspoint" / "plugins" / folder / "manifest.json"
        m = json.loads(mpath.read_text())
        m["id"] = ident
        write_json(mpath, m)
    # cached offline/stale fixtures
    old = NOW - 7200
    cached_offline = base_case("cached-offline", all_apps, updates_installed, last_checked=old)
    cached_rl = base_case("cached-ratelimit", all_apps, updates_installed, last_checked=old)
    cached_un = base_case("cached-unexpected", all_apps, updates_installed, last_checked=old)
    cached_cancel = base_case("cached-cancel", all_apps, updates_installed, last_checked=old,
                              meta_ok={"bento-home": False, "bento-library": False, "bento-firmware": False, "bento-stats": False, "bento-webnovels": False})
    # local icon miss fixture: fresh cache, icon flags true? make release icon invalid + local source exists, no caches
    icon_miss = base_case("icon-local-miss", all_apps, updates_installed, preload_icons=False, preload_local=False,
                          icon_ok={a: False for a in all_apps})
    # meta-failed retry fixtures
    stale_meta = {a: False for a in all_apps}
    stale_desc = {a: "Fabricated old cached description" for a in all_apps}
    meta_retry = base_case("meta-failed-retry", all_apps, updates_installed, last_checked=old,
                           meta_ok=stale_meta, descriptions=stale_desc)
    meta_fail = base_case("meta-failed-retained", all_apps, updates_installed, last_checked=old,
                          meta_ok=stale_meta, descriptions=stale_desc)
    for case in (meta_retry, meta_fail):
        for folder in all_apps:
            mpath = case / ".crosspoint" / "plugins" / folder / "manifest.json"
            m = json.loads(mpath.read_text())
            m["description"] = "Fabricated old installed description"
            write_json(mpath, m)
    # recovery fixture (uncommitted Library update interrupted)
    rec_case = base_case("recovery", all_apps, updates_installed, root="/plugins")
    # adjust target library partial new manifest/version, marker, record/backups
    rec_id = "1234abcd"
    target_dir = "/plugins/bento-library"
    td = rec_case / "plugins" / "bento-library"
    td.mkdir(parents=True, exist_ok=True)
    old_manifest = manifest_json("bento-library", "0.5.10", APPS["bento-library"])
    new_manifest = manifest_json("bento-library", "0.6.0", APPS["bento-library"])
    (td / "manifest.json").write_bytes(new_manifest)
    (td / ".installing").write_text("")
    (rec_case / "app" / f"bak-{rec_id}-0").write_bytes(old_manifest)
    rec_payload = bytearray(b"BKUP" + bytes([1]))
    def s8(v):
        return bytes([len(v.encode())]) + v.encode()
    rec_payload += s8(target_dir)
    rec_payload += s8("bento-library")
    rec_payload += s8("0.6.0")
    rec_payload.append(1)
    rec_payload += s8("manifest.json")
    rec_payload.append(1)
    rec_payload.append(0)
    rec_payload += struct.pack("<Q", fnv1a64(bytes(rec_payload)))
    (rec_case / "app" / f"bak-{rec_id}.rec").write_bytes(bytes(rec_payload))
    # committed recovery fixture (valid .done) target stays new, marker removed
    rec_comm = base_case("recovery-committed", all_apps, updates_installed, root="/plugins")
    td2 = rec_comm / "plugins" / "bento-library"
    td2.mkdir(parents=True, exist_ok=True)
    (td2 / "manifest.json").write_bytes(new_manifest)
    (td2 / ".installing").write_text("")
    (rec_comm / "app" / f"bak-{rec_id}-0").write_bytes(old_manifest)
    (rec_comm / "app" / f"bak-{rec_id}.rec").write_bytes(bytes(rec_payload))
    (rec_comm / "app" / f"bak-{rec_id}.done").write_bytes(b"1")
    # self recovery fixtures
    for suffix, done_data in [("uncommitted", None), ("committed", b"1")]:
        name = f"recovery-self-{suffix}"
        c = base_case(name, all_apps, [], self_version="0.2.0", snapshot_extra=["bento-apps"])
        # target /app manifest is 0.2.0, backup old 0.1.0
        old_self = manifest_json("bento-apps", "0.1.0", APPS["bento-apps"])
        new_self = manifest_json("bento-apps", "0.2.0", APPS["bento-apps"])
        (c / "app" / "manifest.json").write_bytes(new_self)
        (c / "app" / f"bak-{rec_id}-0").write_bytes(old_self)
        rec_self = bytearray(b"BKUP" + bytes([1]))
        rec_self += s8("/app")
        rec_self += s8("bento-apps")
        rec_self += s8("0.2.0")
        rec_self.append(1)
        rec_self += s8("manifest.json")
        rec_self.append(1)
        rec_self.append(0)
        rec_self += struct.pack("<Q", fnv1a64(bytes(rec_self)))
        (c / "app" / f"bak-{rec_id}.rec").write_bytes(bytes(rec_self))
        if done_data is not None:
            (c / "app" / f"bak-{rec_id}.done").write_bytes(done_data)
    # Self installed up-to-date (no Open/Update action; no detail focus stop).
    base_case("self-current", all_apps, [], self_version="0.2.0",
              snapshot_extra=["bento-apps"])
    # Single-row root list for the bottom-right singular count.
    base_case("single-plugin", ["bento-home"], [])
    # Mixed 8-plugin fixture: Installed/Updates/Available partitions.
    base_case("many-mixed", many_apps, [
        ("bento-home", "0.2.0", None),
        ("bento-library", "0.5.10", None),
        ("bento-firmware", "0.3.0", None),
        ("bento-stats", "0.2.0", None),
        ("bento-webnovels", "0.2.0", None),
    ])
    # All 8 installed with pending updates: Installed paging (5 then 3) and
    # Updates paging (4 then 4) with an empty Available tab.
    base_case("many-updates", many_apps, [
        ("bento-home", "0.2.0", None),
        ("bento-library", "0.5.10", None),
        ("bento-firmware", "0.2.0", None),
        ("bento-stats", "0.1.0", None),
        ("bento-webnovels", "0.1.0", None),
        ("bento-clock", "0.9.0", None),
        ("bento-notes", "0.9.0", None),
        ("bento-weather", "0.9.0", None),
    ], preload_local=False)
    # QA fix round: check-progress hold markers and Open failure marker.
    base_case("refresh-hold-connect", all_apps, updates_installed,
              markers={".hold-check-connecting": b""})
    base_case("refresh-hold-github", all_apps, updates_installed,
              markers={".hold-check-github": b""})
    up_to_date_installed = [
        ("bento-home", "0.3.0", None),
        ("bento-library", "0.6.0", None),
        ("bento-firmware", "0.3.0", None),
        ("bento-stats", "0.2.0", None),
    ]
    base_case("refresh-empty-hold-connect", all_apps, up_to_date_installed,
              markers={".hold-check-connecting": b""})
    base_case("refresh-empty-hold-github", all_apps, up_to_date_installed,
              markers={".hold-check-github": b""})
    base_case("open-fail", all_apps, updates_installed, markers={".fail-open": b""})
    # Boot first frame: valid warm cache + inspect marker holds Boot before setup.
    base_case("boot-hold", all_apps, updates_installed, markers={".hold-boot": b""})
    # --- review round fixtures (B1/M1/M3/M4/M5) ---
    base_case("self-only", all_apps, [], self_version="0.1.0", snapshot_extra=["bento-apps"])
    base_case("self-no-release", all_apps, [], self_version="0.1.0")
    cold_self = base_case("cold-self", all_apps, [], self_version="0.1.0", preload_icons=False)
    (cold_self / "app" / "apps-cache.a").unlink()
    base_case(
        "cold-new-app",
        ["bento-home"],
        [("bento-home", "0.3.0", None), ("bento-library", "0.5.10", None)],
        last_checked=old,
    )
    quarantined = base_case("quarantined", all_apps, [])
    qlib = write_installed(quarantined, "/.crosspoint/plugins", "bento-library", "bento-library", "0.6.0")
    (qlib / ".installing").write_text("")
    # Cache invalid cases (fallback skeleton -> check with net/full).
    cache_corrupt = base_case("cache-corrupt", all_apps, updates_installed)
    data = bytearray((cache_corrupt / "app" / "apps-cache.a").read_bytes())
    data[-1] ^= 0xff
    (cache_corrupt / "app" / "apps-cache.a").write_bytes(bytes(data))
    cache_old = base_case("cache-old-version", all_apps, updates_installed)
    data = bytearray((cache_old / "app" / "apps-cache.a").read_bytes())
    data[4] = 2
    (cache_old / "app" / "apps-cache.a").write_bytes(bytes(data))
    cache_big = base_case("cache-oversize", all_apps, updates_installed)
    (cache_big / "app" / "apps-cache.a").write_bytes(b"BNAS" + bytes([1]) + b"\0" * (33 * 1024))
    # Existing config.json must be kept by the update job (helper unit-tested).
    cfg = base_case("config-preserve", all_apps, updates_installed)
    (cfg / ".crosspoint" / "plugins" / "bento-stats" / "config.json").write_text('{"user":"keep"}\n')
    # Long description scroll in Plugin details.
    long_desc = "StartMarker\n" + "".join(f"Row {i:02d}\n" for i in range(1, 15)) + "EndMarker"
    base_case(
        "long-desc",
        ["bento-home", "bento-library"],
        [("bento-library", "0.6.0", None), ("bento-home", "0.3.0", None)],
        descriptions={"bento-library": long_desc},
    )
    # Update all with both Bento Home and Bento Apps (self queued last).
    base_case(
        "update-all-self",
        all_apps,
        [("bento-home", "0.2.0", None)],
        self_version="0.1.0",
        snapshot_extra=["bento-apps"],
    )
    # Fresh cached list + one-shot .no-wifi for Connect-failure notices.
    base_case("cached-nowifi", all_apps, updates_installed, markers={".no-wifi": b""})
    # Icon failure fallback for an available app with prior cached icon.
    icon_fb = base_case("icon-failure-fallback", [], [], self_version="0.1.0", preload_icons=False)
    old_icon_key = icon_cache_name("bento-home", APPS["bento-home"]["id"], "0.2.0", APPS["bento-home"]["icon"])
    write_icon_cache(icon_fb / "app", old_icon_key, REPO / "plugins" / "bento-home" / "bento-home.png")
    entries = snapshot_apps(["bento-home"], icon_ok={"bento-home": False}, meta_ok={"bento-home": False})
    entries[0]["icon_version"] = "0.2.0"
    entries[0]["icon_cache"] = old_icon_key
    entries[0]["meta_version"] = "0.2.0"
    write_snapshot(icon_fb, entries, old)
    # Metadata icon-name change refetches the new raw icon.
    name_ch = base_case("icon-name-change", [], [], self_version="0.1.0", preload_icons=False)
    write_installed(name_ch, "/.crosspoint/plugins", "bento-home", "bento-home", "0.2.0")
    old_key = icon_cache_name("bento-home", APPS["bento-home"]["id"], "0.2.0", APPS["bento-home"]["icon"])
    write_icon_cache(name_ch / "app", old_key, REPO / "plugins" / "bento-home" / "bento-home.png")
    entries = snapshot_apps(["bento-home"])
    entries[0]["latest_version"] = "0.2.0"
    entries[0]["tag"] = "bento-home-v0.2.0"
    entries[0]["asset_name"] = asset_name("bento-home", "0.2.0")
    entries[0]["asset_url"] = asset_url("bento-home", "0.2.0")
    entries[0]["meta_version"] = "0.2.0"
    entries[0]["icon_version"] = "0.2.0"
    entries[0]["icon_cache"] = old_key
    write_snapshot(name_ch, entries, old)
    # Fresh cache with stale metadata: Refresh/Confirm activates check.
    refresh = base_case(
        "refresh-activate",
        all_apps,
        updates_installed,
        meta_ok={a: False for a in all_apps},
        descriptions={a: "Fabricated old cached description" for a in all_apps},
    )
    for folder in all_apps:
        mpath = refresh / ".crosspoint" / "plugins" / folder / "manifest.json"
        m = json.loads(mpath.read_text())
        m["description"] = "Fabricated old installed description"
        write_json(mpath, m)
    # Stale cache that still believes installed old versions are current; the
    # auto-check on the Installed tab discovers updates and fills Updates.
    stale_updates = base_case("stale-updates", all_apps, updates_installed, last_checked=old)
    old_versions = {
        "bento-home": "0.2.0",
        "bento-library": "0.5.10",
        "bento-stats": "0.1.0",
        "bento-firmware": "0.3.0",
        "bento-webnovels": "0.2.0",
    }
    entries = snapshot_apps(all_apps)
    for entry in entries:
        app = entry["app"]
        oldver = old_versions.get(app, APPS[app]["latest"])
        old_key = icon_cache_name(app, APPS[app]["id"], oldver, APPS[app]["icon"])
        entry["latest_version"] = oldver
        entry["tag"] = f"{app}-v{oldver}"
        entry["asset_name"] = asset_name(app, oldver)
        entry["asset_url"] = asset_url(app, oldver)
        entry["icon_cache"] = old_key
        entry["meta_version"] = oldver
        entry["icon_version"] = oldver
        entry["icon_ok"] = True
        write_icon_cache(stale_updates / "app", old_key, REPO / "plugins" / app / APPS[app]["icon"])
    write_snapshot(stale_updates, entries, old)
    # Recovery variants (startup notices / cleanup ordering / absent markers).
    rec_absent = base_case("recovery-absent", all_apps, updates_installed, root="/plugins")
    tda = rec_absent / "plugins" / "bento-library"
    (tda / "manifest.json").write_bytes(new_manifest)
    (rec_absent / "app" / f"bak-{rec_id}-0").write_bytes(old_manifest)
    (rec_absent / "app" / f"bak-{rec_id}.rec").write_bytes(bytes(rec_payload))
    for fname, fail_line, label in [
        ("recovery-cleanup-pending", f"bak-{rec_id}-0", "cleanup"),
        ("recovery-record-delete", f"bak-{rec_id}.rec", "record"),
    ]:
        c = base_case(fname, all_apps, updates_installed, root="/plugins")
        td = c / "plugins" / "bento-library"
        (td / "manifest.json").write_bytes(new_manifest)
        (c / "app" / f"bak-{rec_id}-0").write_bytes(old_manifest)
        (c / "app" / f"bak-{rec_id}.rec").write_bytes(bytes(rec_payload))
        (c / "app" / f"bak-{rec_id}.done").write_bytes(b"1")
        (c / "app" / ".fail-delete").write_text(fail_line + "\n")
        _ = label
    c = base_case("recovery-marker-failed", all_apps, updates_installed, root="/plugins")
    td = c / "plugins" / "bento-library"
    (td / "manifest.json").write_bytes(new_manifest)
    (td / ".installing").write_text("")
    (c / "app" / f"bak-{rec_id}-0").write_bytes(old_manifest)
    (c / "app" / f"bak-{rec_id}.rec").write_bytes(bytes(rec_payload))
    (c / "app" / f"bak-{rec_id}.done").write_bytes(b"1")
    (c / "app" / ".fail-delete").write_text(".installing\n")
    corrupt = base_case("recovery-corrupt-record", all_apps, updates_installed)
    (corrupt / "app" / f"bak-{rec_id}.rec").write_bytes(b"not a valid record")
    base_case("recovery-list-fail", all_apps, updates_installed, markers={".fail-list": b""})
    write_packages()
    print("fixtures generated")

if __name__ == "__main__":
    main()
