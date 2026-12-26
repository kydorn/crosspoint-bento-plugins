#!/usr/bin/env python3
"""Generate fabricated CrossPoint CLX1 library index fixtures (v2 and v4).

The fixtures contain only invented books, authors and series.  The builder
logic mirrors crosspoint-reader lib/LibraryIndex/LibraryBuilder.cpp:

  * records are in folded-title order (12-byte fold prefix, then walk order)
  * author permutation is ordered by surnameKey, unknown authors last
  * arrival permutation is ordered by modification time, then firstSeen
  * v4 series permutations: series key (16-byte fold prefix, no-series last),
    numeric volume (unnumbered last), ordinal; descending reverses groups and
    numbered volumes but keeps unnumbered volumes last in each group
  * v2 has only author + arrival permutations and 3 blob fields after the name

Run:  python3 tools/gen_fixtures.py
"""

from __future__ import annotations

import os
import struct
import unicodedata
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
FIXTURES = ROOT / "tests" / "fixtures"

MAGIC = b"CLX1"
FOLD_VERSION = 5
ALIGN = 512
FOLD_BYTES = 96
AUTHOR_KEY_BYTES = 12
MAX_RECORDS = 4096
FLAG_SERIES_DEGRADED = 1 << 2
META_EXTRACTED = 1
META_SERIES_READ = 1 << 2

EXPLICIT = {
    0x00D8: "o", 0x00F8: "o", 0x00C6: "ae", 0x00E6: "ae",
    0x0152: "oe", 0x0153: "oe", 0x00DF: "ss",
    0x0141: "l", 0x0142: "l", 0x00D0: "d", 0x00F0: "d",
    0x0110: "d", 0x0111: "d", 0x00DE: "th", 0x00FE: "th",
    0x0131: "i", 0x0027: "'", 0x2019: "'", 0x2018: "'",
}


def fold(text: str) -> str:
    """A compact copy of LibraryText.cpp fold() for the fixture alphabet."""
    out: list[str] = []
    pending = False

    def emit(s: str) -> None:
        nonlocal pending
        if pending and out:
            out.append(" ")
        pending = False
        out.append(s)

    for ch in text:
        cp = ord(ch)
        cat = unicodedata.category(ch)
        if cat in ("Mn", "Mc", "Me"):
            continue
        if cp in EXPLICIT:
            emit(EXPLICIT[cp])
            continue
        if cp < 128:
            if ch.isalnum():
                emit(ch.lower())
            elif out:
                pending = True
            continue
        # Decompose Latin accents to ASCII bases; other letters pass through.
        base = unicodedata.normalize("NFD", ch)
        stripped = "".join(c for c in base if unicodedata.category(c) != "Mn")
        low = stripped.lower()
        if low and all(c.isascii() and c.isalnum() for c in low):
            emit(low)
        elif ch.isalpha() or ch.isnumeric():
            emit(ch)
        elif out:
            pending = True
    return "".join(out)


def clean_person_name(author: str) -> str:
    out: list[str] = []
    depth = 0
    for i, ch in enumerate(author):
        if ch in "[(":
            depth += 1
            continue
        if ch in "])":
            if depth > 0:
                depth -= 1
            continue
        if ch == ";":
            break
        if depth > 0:
            continue
        if ch == "_":
            between = 0 < i < len(author) - 1 and author[i - 1].isalpha() and author[i + 1].isalpha()
            out.append("." if between else " ")
            continue
        out.append(ch)
    text = "".join(out).rstrip(" ,-._").lstrip(" ")
    collapsed = []
    space = False
    for ch in text:
        if ch == " ":
            space = True
            continue
        if space and collapsed:
            collapsed.append(" ")
        space = False
        collapsed.append(ch)
    text = "".join(collapsed)
    if text.count(",") == 1:
        last, first = text.split(",", 1)
        first = first.lstrip(" ")
        last = last.rstrip(" ")
        if first and last:
            return first + " " + last
    return text


def author_key(author: str) -> str:
    folded = fold(clean_person_name(author))
    tokens = [t for t in folded.split(" ") if t and len(t) > 1]
    tokens.sort()
    key = " ".join(tokens)
    encoded = key.encode("utf-8")[:AUTHOR_KEY_BYTES]
    return encoded.decode("utf-8", errors="ignore").rstrip(" ")


def surname_key(author: str) -> str:
    folded = fold(author)
    if not folded:
        return ""
    if " " not in folded:
        return folded
    head, _, tail = folded.rpartition(" ")
    return tail + " " + head


def utf8_truncate(text: str, limit: int) -> bytes:
    return text.encode("utf-8")[:limit].decode("utf-8", errors="ignore").encode("utf-8")


def path_hash(data: bytes) -> int:
    h = 0xCBF29CE484222325
    for b in data:
        h ^= b
        h = (h * 0x100000001B3) & 0xFFFFFFFFFFFFFFFF
    return h


def align_up(v: int) -> int:
    return (v + ALIGN - 1) // ALIGN * ALIGN


class Book:
    def __init__(self, name, title, author, series="", index="", folder="/",
                 walk=0, mtime=0, first_seen=0, has_title=True, source_author=None):
        self.name = name                      # file name on the card
        self.title = title                    # metadata title ("" if none)
        self.author = author                  # canonical display author ("" if none)
        self.source_author = author if source_author is None else source_author
        self.series = series
        self.index = index                    # canonical volume text, "" = unnumbered
        self.folder = folder
        self.walk = walk
        self.mtime = mtime
        self.first_seen = first_seen
        self.has_title = has_title            # False: blob title len 0, title = stem
        self.path = ("/" if folder == "/" else folder + "/") + name
        # Fold key: source title from metadata, or the filename stem.
        stem = os.path.splitext(name)[0]
        fold_source = title if (has_title and title) else stem
        self.fold = fold(fold_source)

    def series_sort_index(self):
        if not self.series or not self.index:
            return float("inf")
        try:
            return float(self.index)
        except ValueError:
            return float("inf")


def build_index(books, version, metadata_enabled=True, flags=0):
    """Return the bytes of a CLX1 index and the computed order for checks."""
    n = len(books)
    assert n <= MAX_RECORDS
    # Record/title order.
    title_order = sorted(range(n), key=lambda i: (
        utf8_truncate(books[i].fold, 12).ljust(12, b"\0"), books[i].walk))
    # Builder tie-breaks after the record section exists use the record
    # ordinal, which is the book's position in title order.
    title_pos = {book_i: pos for pos, book_i in enumerate(title_order)}

    # author key with the full author name for stable ties; unknown = 0xFF
    def author_sort_key(i):
        a = books[i].author
        key = b"\xff" * 12 if not a else utf8_truncate(surname_key(a), 12).ljust(12, b"\0")
        return (key, title_pos[i])
    author_asc = sorted(range(n), key=author_sort_key)
    arrival_asc = sorted(range(n), key=lambda i: (books[i].mtime, books[i].first_seen, i))

    # v4 series order.
    def series_key(i):
        b = books[i]
        if not b.series:
            return b"\xff" * 16, float("inf")
        return utf8_truncate(fold(b.series), 16).ljust(16, b"\0"), b.series_sort_index()
    any_series = any(b.series for b in books)
    series_identity = (not any_series) or bool(flags & FLAG_SERIES_DEGRADED)
    series_asc = list(title_order) if series_identity else sorted(
        range(n), key=lambda i: (series_key(i)[0], series_key(i)[1], title_pos[i]))

    # Descending: reverse groups, numbered volumes descending, unnumbered last.
    series_desc = []
    if series_identity:
        series_desc = list(title_order)
    elif n:
        groups = []
        for i in series_asc:
            key = series_key(i)[0]
            if not groups or groups[-1][0] != key:
                groups.append([key, []])
            groups[-1][1].append(i)
        for key, members in reversed(groups):
            numbered = [i for i in members if series_key(i)[1] != float("inf")]
            unnumbered = [i for i in members if series_key(i)[1] == float("inf")]
            # reverse distinct volume runs, keeping title order within equal volume
            runs = []
            for i in numbered:
                v = series_key(i)[1]
                if not runs or runs[-1][0] != v:
                    runs.append((v, []))
                runs[-1][1].append(i)
            for _, run in reversed(runs):
                series_desc.extend(run)
            series_desc.extend(unnumbered)

    # Folders in first-use order.
    folders = []
    folder_id = {}
    for i in title_order:
        f = books[i].folder
        if f not in folder_id:
            folder_id[f] = len(folders)
            folders.append(f)

    perms = 2 if version == 2 else 4
    blob_fields = 3 if version == 2 else 5

    # Build name blobs in record (title) order.
    blobs = {}
    name_bytes = 0
    for ordinal, i in enumerate(title_order):
        b = books[i]
        parts = [struct.pack("<Q", path_hash(b.path.encode("utf-8")))]
        name_b = b.name.encode("utf-8")
        assert 1 <= len(name_b) <= 255
        parts.append(name_b)
        author_b = b.author.encode("utf-8")
        title_b = b.title.encode("utf-8") if (metadata_enabled and b.has_title) else b""
        source_b = b.source_author.encode("utf-8")
        fields = [author_b, title_b, source_b]
        if version == 4:
            fields += [b.series.encode("utf-8") if metadata_enabled else b"",
                       b.index.encode("utf-8") if (metadata_enabled and b.series) else b""]
        assert len(fields) == blob_fields
        for field in fields:
            assert len(field) <= 255
            parts.append(bytes([len(field)]) + field)
        blob = b"".join(parts)
        blobs[ordinal] = blob
        name_bytes += len(blob)

    folder_bytes = b"".join(bytes([len(f.encode("utf-8"))]) + f.encode("utf-8") for f in folders)
    record_start = align_up(ALIGN + len(folder_bytes))
    perm_start = align_up(record_start + 128 * n)
    name_start = align_up(perm_start + perms * 2 * n)
    self_size = name_start + name_bytes

    header = struct.pack(
        "<4sBBBBHHHHIIIIIII20s",
        MAGIC, version, FOLD_VERSION, flags, 1 if metadata_enabled else 0,
        n, len(folders), max((b.first_seen for b in books), default=0) + 1, 0,
        ALIGN, len(folder_bytes), record_start, perm_start, name_start,
        name_bytes, self_size, b"\0" * 20,
    )
    assert len(header) == 64

    data = bytearray(self_size)
    data[0:64] = header
    data[ALIGN:ALIGN + len(folder_bytes)] = folder_bytes

    # Records in title order.
    for ordinal, i in enumerate(title_order):
        b = books[i]
        name_b = b.name.encode("utf-8")
        fold_b = b.fold.encode("utf-8") if metadata_enabled else utf8_truncate(b.fold, FOLD_BYTES)
        fold_b = fold_b[:FOLD_BYTES]
        # utf8-safe truncate
        fold_b = utf8_truncate(fold_b.decode("utf-8", errors="ignore"), FOLD_BYTES)
        assert len(fold_b) <= FOLD_BYTES
        key_b = author_key(b.author).encode("utf-8") if metadata_enabled else b""
        status = (META_EXTRACTED | (META_SERIES_READ if (metadata_enabled and version == 4 and b.series) else 0)) if metadata_enabled else 0
        rec = struct.pack(
            "<IIHHBBBB96s12sI",
            sum(len(blobs[o]) for o in range(ordinal)),  # nameOff
            1024 + 37 * i,                               # fileSize (arbitrary)
            b.first_seen, folder_id[b.folder],
            len(name_b), len(fold_b), len(key_b), status,
            fold_b.ljust(FOLD_BYTES, b"\0"),
            key_b.ljust(AUTHOR_KEY_BYTES, b"\0"),
            b.mtime,
        )
        assert len(rec) == 128
        off = record_start + 128 * ordinal
        data[off:off + 128] = rec

    # Permutations: author, arrival, [series asc, series desc].
    ordinal_of = {i: ord_ for ord_, i in enumerate(title_order)}
    def put_perms(offset, order):
        for k, i in enumerate(order):
            data[offset + 2 * k:offset + 2 * k + 2] = struct.pack("<H", ordinal_of[i])

    put_perms(perm_start, author_asc)
    put_perms(perm_start + 2 * n, arrival_asc)
    if version == 4:
        put_perms(perm_start + 4 * n, series_asc)
        put_perms(perm_start + 6 * n, series_desc)

    # Name blobs.
    at = name_start
    for ordinal in range(n):
        blob = blobs[ordinal]
        data[at:at + len(blob)] = blob
        at += len(blob)

    orders = {
        "title": [books[i].name for i in title_order],
        "title_desc": [books[i].name for i in reversed(title_order)],
        "author": [books[i].name for i in author_asc],
        "author_desc": [books[i].name for i in reversed(author_asc)],
        "recent": [books[i].name for i in arrival_asc],
        "recent_desc": [books[i].name for i in reversed(arrival_asc)],
    }
    if version == 4:
        orders["series"] = [books[i].name for i in series_asc]
        orders["series_desc"] = [books[i].name for i in series_desc]
    return bytes(data), orders


def write_fixture(name, data, extra=None, shelf=None):
    d = FIXTURES / name / ".crosspoint"
    d.mkdir(parents=True, exist_ok=True)
    (d / "library.idx").write_bytes(data)
    # The desktop runner keeps Dune/Hyperion as its default shelf unless the
    # storage root has .dessen/shelf.tsv. Every fixture gets one: empty by
    # default, or the opened/added rows a test wants.
    files = {".dessen/shelf.tsv": "" if shelf is None else shelf}
    if extra:
        files.update(extra)
    for rel, content in files.items():
        p = FIXTURES / name / rel
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_bytes(content if isinstance(content, bytes) else content.encode("utf-8"))
    print(f"wrote {name}: {len(data)} bytes")


def full_books():
    b = []
    books = [
        # name, title, author, series, index, folder
        ("driftwood-map.epub", "Driftwood Map", "Rowan Hale", "Lantern Coast", "0.1", "/Series"),
        ("the-salt-lantern.epub", "The Salt Lantern", "Rowan Hale", "Lantern Coast", "1", "/Series"),
        ("tidewright.epub", "Tidewright", "Rowan Hale", "Lantern Coast", "2", "/Series"),
        ("the-glass-tide.epub", "The Glass Tide", "Rowan Hale", "Lantern Coast", "3", "/Series"),
        ("between-tides.epub", "Between Tides", "Rowan Hale", "Lantern Coast", "3.5", "/Series"),
        ("the-far-beacon.epub", "The Far Beacon", "Rowan Hale", "Lantern Coast", "4", "/Series"),
        ("lantern-coast-stories.epub", "Lantern Coast Stories", "Rowan Hale", "Lantern Coast", "", "/Series"),
        ("glasshouse-morning.epub", "Glasshouse Morning", "Mira Vell", "Glasshouse", "1", "/Series"),
        ("glasshouse-evening.epub", "Glasshouse Evening", "Mira Vell", "Glasshouse", "2", "/Series"),
        ("glasshouse-sketches.epub", "Glasshouse Sketches", "Mira Vell", "Glasshouse", "", "/Series"),
        ("elan-of-the-tides.epub", "Elan of the Tides", "Sora Lin", "Elan Chronicles", "1", "/Series"),
        ("elan-of-the-embers.epub", "Elan of the Embers", "Sora Lin", "Elan Chronicles", "2", "/Series"),
        ("a-map-of-quiet-places.epub", "A Map of Quiet Places", "Tomas Ibarra", "", "", "/"),
        ("the-cartographers-debt.epub", "The Cartographer's Debt", "Tomas Ibarra", "", "", "/Standalone"),
        ("night-orchard.epub", "Night Orchard", "Nell Okoro", "", "", "/"),
        ("seven-lanterns.epub", "7 Lanterns", "Nell Okoro", "", "", "/Standalone"),
        ("small-machines.epub", "Small Machines", "Mira Vell", "", "", "/"),
        ("notes-from-the-pier.epub", "Notes from the Pier", "", "", "", "/Standalone"),
        ("l-eneide-des-sables.epub", "L'Eneide des Sables", "Emile Dufort", "", "", "/"),
        ("the-long-chronicle.epub",
         "The Remarkably Long Chronicle of Lanterns and Tides",
         "Nell Okoro", "", "", "/Standalone"),
    ]
    # Fabricated arrival story: newest first.
    newest_first = [
        "tidewright.epub", "night-orchard.epub", "glasshouse-evening.epub",
        "the-far-beacon.epub", "a-map-of-quiet-places.epub", "elan-of-the-tides.epub",
        "the-long-chronicle.epub", "notes-from-the-pier.epub", "the-salt-lantern.epub",
        "small-machines.epub", "driftwood-map.epub", "seven-lanterns.epub",
        "the-glass-tide.epub", "glasshouse-morning.epub", "l-eneide-des-sables.epub",
        "between-tides.epub", "the-cartographers-debt.epub", "elan-of-the-embers.epub",
        "lantern-coast-stories.epub", "glasshouse-sketches.epub",
    ]
    base = 1_700_000_000
    for walk, (name, title, author, series, index, folder) in enumerate(books):
        age = len(newest_first) - 1 - newest_first.index(name)  # 0 oldest
        b.append(Book(name, title, author, series, index, folder,
                      walk=walk, mtime=base + age * 3600, first_seen=walk))
    return b


def v2_books():
    books = [
        ("copper-orchard.epub", "Copper Orchard", "Ada Merrin", "/"),
        ("paper-lanterns.epub", "Paper Lanterns", "Bram Osei", "/"),
        ("quiet-harbors.epub", "Quiet Harbors", "Ada Merrin", "/Shelves"),
        ("winter-ledger.epub", "Winter Ledger", "Cora Vale", "/Shelves"),
        ("salt-and-cedar.epub", "Salt & Cedar", "Bram Osei", "/"),
        ("the-long-pier.epub", "The Long Pier", "", "/Shelves"),
    ]
    out = []
    for walk, (name, title, author, folder) in enumerate(books):
        out.append(Book(name, title, author, "", "", folder,
                        walk=walk, mtime=1_710_000_000 + walk * 7200, first_seen=walk))
    return out


def metadata_off_books():
    names = ["amber.epub", "birch.epub", "cedar.epub", "7-days.epub"]
    out = []
    for walk, name in enumerate(names):
        out.append(Book(name, "", "", "", "", "/", walk=walk,
                        mtime=1_720_000_000 + walk * 1000, first_seen=walk, has_title=False))
    return out


def degraded_books():
    books = [
        ("alder-gate.epub", "Alder Gate", "Ivo Penn", "Alder", "1", "/"),
        ("alder-key.epub", "Alder Key", "Ivo Penn", "Alder", "2", "/"),
        ("moss-house.epub", "Moss House", "Juno Reed", "Moss", "1", "/"),
        ("open-field.epub", "Open Field", "Juno Reed", "", "", "/"),
    ]
    out = []
    for walk, (name, title, author, series, index, folder) in enumerate(books):
        out.append(Book(name, title, author, series, index, folder, walk=walk,
                        mtime=1_730_000_000 + walk * 1000, first_seen=walk))
    return out


def large_books(count=600):
    """A larger fabricated card: 600 books, 24 authors, 26 series, mixed volumes."""
    firsts = ["Alba", "Bram", "Cora", "Dax", "Elin", "Fenn", "Gale", "Hana", "Ivo", "Jory",
              "Kael", "Lira", "Milo", "Nova", "Orin", "Pia", "Quin", "Rhea", "Soren", "Taro",
              "Uma", "Vero", "Wynn", "Yara"]
    lasts = ["Alder", "Brask", "Crane", "Dusk", "Ember", "Frost", "Grove", "Hollow", "Isle",
             "Juniper", "Kestrel", "Lark", "Moss", "Nettle", "Onyx", "Pell", "Quill", "Reed",
             "Sable", "Thorn", "Umber", "Vale", "Wren", "Yarrow"]
    authors = [f"{f} {l}" for f in firsts for l in lasts]
    # Pick 24 spread-out authors, always including a few with many books.
    author_pool = [authors[(i * 37) % len(authors)] for i in range(24)]
    series_words = ["Amber", "Beacon", "Cinder", "Dove", "Echo", "Fern", "Glimmer", "Harbor",
                    "Ivory", "Jasper", "Kelp", "Lumen", "Maple", "Nimbus", "Opal", "Pine",
                    "Quartz", "River", "Saffron", "Tide", "Umbra", "Velvet", "Willow", "Xenon",
                    "Yonder", "Zephyr"]
    series_kinds = ["Chronicles", "Tales", "Cycle", "Files", "Quartet", "Saga"]
    series = [f"{w} {k}" for w in series_words for k in series_kinds][:26]
    volumes = ["0.1", "1", "1.5", "2", "3", "3.5", "4", "5", "10", ""]
    title_words = ["Atlas", "Bell", "Candle", "Dawn", "Echo", "Flint", "Gate", "Harbor", "Ink",
                   "Jade", "Kite", "Lantern", "Map", "Nest", "Orbit", "Path", "Quarry", "Ridge",
                   "Song", "Thread", "Vale", "Watch", "Yarn", "Zero"]
    out = []
    base_time = 1_740_000_000
    for i in range(count):
        author = author_pool[i % len(author_pool)]
        # Keep each author's books together conceptually; series assigned per
        # block of volumes so every series gets a run of books.
        if i % 10 == 9:
            s_name, s_index = "", ""
        else:
            s_name = series[(i // 10) % len(series)]
            s_index = volumes[i % 10]
        word = title_words[i % len(title_words)]
        title = f"{word} of the {series_words[i % len(series_words)]} {i:03d}"
        if i % 37 == 0:
            title = f"The Remarkably Long Chronicle of {word} and {series_words[(i + 3) % len(series_words)]} Number {i:03d}"
        name = f"large-book-{i:03d}.epub"
        folder = f"/Large/Shelf {i % 8}"
        mtime = base_time + ((i * 7919) % count) * 600
        out.append(Book(name, title, author, s_name, s_index, folder,
                        walk=i, mtime=mtime, first_seen=i))
    return out


def main():
    FIXTURES.mkdir(parents=True, exist_ok=True)

    data, orders = build_index(full_books(), 4, True, 0)
    write_fixture("full", data)
    print("full orders:")
    for k, v in orders.items():
        print(f"  {k}: {', '.join(v)}")

    data, orders = build_index(v2_books(), 2, True, 0)
    write_fixture("v2", data)
    print("v2 orders:")
    for k, v in orders.items():
        print(f"  {k}: {', '.join(v)}")

    data, orders = build_index(metadata_off_books(), 4, False, 0)
    write_fixture("metadata-off", data)
    print("metadata-off orders:")
    for k, v in orders.items():
        print(f"  {k}: {', '.join(v)}")

    data, orders = build_index(degraded_books(), 4, True, FLAG_SERIES_DEGRADED)
    write_fixture("series-degraded", data)
    print("series-degraded orders:")
    for k, v in orders.items():
        print(f"  {k}: {', '.join(v)}")

    # No books: an empty, valid v4 index (512-byte header only).
    data, _ = build_index([], 4, True, 0)
    write_fixture("no-books", data)

    # Future/unsupported format version 3: same bytes as v2 but version byte 3.
    v2_data, _ = build_index(v2_books(), 2, True, 0)
    unsupported = bytearray(v2_data)
    unsupported[4] = 3
    write_fixture("unsupported", bytes(unsupported))

    # Damaged: valid v4 header whose file was cut short.
    full_data, _ = build_index(full_books(), 4, True, 0)
    write_fixture("damaged", full_data[: len(full_data) // 2])

    # Bad magic.
    bad_magic = bytearray(v2_data)
    bad_magic[3] = ord("2")
    write_fixture("bad-magic", bytes(bad_magic))

    # Persisted app-local settings in the desktop runner's app folder (/app):
    # v1 <visible mask> <active tab> <descending mask> <collapsed>
    # full index, all tabs, active Series (3), Series descending (bit 3) + Recent desc (bit 0)
    full_data, _ = build_index(full_books(), 4, True, 0)
    write_fixture("config-series", full_data, {"app/settings": "v1 15 3 9 0\n"})
    # full index, active Series descending, groups collapsed
    write_fixture("config-collapsed", full_data, {"app/settings": "v1 15 3 9 1\n"})
    # metadata-off index, active Author (2) ascending
    meta_data, _ = build_index(metadata_off_books(), 4, False, 0)
    write_fixture("config-meta-author", meta_data, {"app/settings": "v1 7 2 0 0\n"})
    # v2 index with a persisted Series tab (unavailable in v2): must fall back
    v2_data2, _ = build_index(v2_books(), 2, True, 0)
    write_fixture("config-v2-fallback", v2_data2, {"app/settings": "v1 15 3 9 0\n"})

    # Recently opened books (desktop runner shelf fixture: progress 0..100 =
    # opened, in newest-read-first order; -1 = added only).
    full_data, _ = build_index(full_books(), 4, True, 0)
    shelf_full = (
        "/Series/the-glass-tide.epub\tThe Glass Tide\tRowan Hale\t42\n"
        "/night-orchard.epub\tNight Orchard\tNell Okoro\t10\n"
        "/Series/lantern-coast-stories.epub\tLantern Coast Stories\tRowan Hale\t100\n"
    )
    write_fixture("recent-full", full_data, shelf=shelf_full)
    # One pinned book in the index and one the index does not hold: pinned
    # books outside the index add a row (total 21) and open from the card path.
    shelf_extra = (
        "/night-orchard.epub\tNight Orchard\tNell Okoro\t10\n"
        "/Archive/beyond-the-shelf.epub\tBeyond the Shelf\tAda Quill\t25\n"
    )
    write_fixture("recent-extra", full_data, shelf=shelf_extra)
    # Added-only shelf: no opened entries, so the app must fall back to index order.
    shelf_added = (
        "/Series/the-glass-tide.epub\tThe Glass Tide\tRowan Hale\t-1\n"
        "/Standalone/seven-lanterns.epub\t7 Lanterns\tNell Okoro\t-1\n"
    )
    write_fixture("recent-added-only", full_data, shelf=shelf_added)
    # Opened books on a metadata-off index: titles/authors come from the shelf
    # (filenames, empty author) and the index arrival order is title order.
    meta_data, _ = build_index(metadata_off_books(), 4, False, 0)
    shelf_meta = (
        "/amber.epub\tamber.epub\t\t5\n"
        "/birch.epub\tbirch.epub\t\t40\n"
    )
    write_fixture("recent-meta-off", meta_data, shelf=shelf_meta)

    # Larger fabricated card for the streaming group-scan tests and emulator.
    large_data, large_orders = build_index(large_books(), 4, True, 0)
    write_fixture("large", large_data)
    print(f"large: {len(large_data)} bytes, {len(large_orders['title'])} books")

    # The full 4,096-book index format maximum, for the fast-scan heap budget
    # host test and the max-size collapse walk.
    max_data, max_orders = build_index(large_books(4096), 4, True, 0)
    write_fixture("max", max_data)
    print(f"max: {len(max_data)} bytes, {len(max_orders['title'])} books")

    # Empty storage: no library.idx at all, but a card folder that exists.
    write_fixture("empty", b"", extra=None)
    (FIXTURES / "empty" / ".crosspoint" / "library.idx").unlink()
    (FIXTURES / "empty" / ".crosspoint" / "other.txt").write_text("no index here\n")


if __name__ == "__main__":
    main()
