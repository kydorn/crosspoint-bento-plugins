#!/usr/bin/env python3
"""Generate fabricated SD-card fixtures for the Library plugin.

Every fixture is a plain card tree of tiny EPUB files with invented books,
authors and series (plus `.dessen/shelf.tsv` recent-store rows and optional
app-local settings).  No native CrossPoint library index is generated: the
app scans these trees itself and extracts OPF metadata.

Run:  python3 tools/gen_fixtures.py
"""

from __future__ import annotations

import html
import io
import shutil
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
FIXTURES = ROOT / "tests" / "fixtures"


class Book:
    def __init__(self, name, title, author, series="", index="", folder="/", **kwargs):
        self.name = name
        self.title = title
        self.author = author
        self.series = series
        self.index = index
        self.folder = folder
        self.path = ("/" if folder == "/" else folder + "/") + name
        self.file_size = 0


def epub_bytes(book):
    """A tiny, deterministic EPUB whose OPF carries the book's metadata."""
    esc = html.escape
    container = (
        '<?xml version="1.0"?>\n'
        '<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">'
        '<rootfiles><rootfile full-path="OEBPS/content.opf" '
        'media-type="application/oebps-package+xml"/></rootfiles></container>'
    )
    meta = []
    if book.title:
        meta.append(f"<dc:title>{esc(book.title)}</dc:title>")
    else:
        meta.append("<dc:title></dc:title>")
    if book.author:
        meta.append(f"<dc:creator>{esc(book.author)}</dc:creator>")
    else:
        meta.append("<dc:creator></dc:creator>")
    meta.append("<dc:language>en</dc:language>")
    if book.series:
        meta.append(f'<meta name="calibre:series" content="{esc(book.series)}"/>')
        if book.index:
            meta.append(
                f'<meta name="calibre:series_index" content="{esc(book.index)}"/>'
            )
    opf = (
        '<?xml version="1.0" encoding="utf-8"?>\n'
        '<package xmlns="http://www.idpf.org/2007/opf" version="3.0">'
        '<metadata xmlns:dc="http://purl.org/dc/elements/1.1/" '
        'xmlns:calibre="http://calibre.ebooks.org/">'
        + "".join(meta)
        + "</metadata>"
        '<manifest><item id="n" href="nav.xhtml" media-type="application/xhtml+xml" '
        'properties="nav"/></manifest>'
        '<spine><itemref idref="n"/></spine></package>'
    )
    nav = (
        '<?xml version="1.0" encoding="utf-8"?>\n'
        '<html xmlns="http://www.w3.org/1999/xhtml"><head><title>Nav</title></head>'
        "<body><nav><ol><li>Start</li></ol></nav></body></html>"
    )
    out = io.BytesIO()
    entries = [
        ("mimetype", b"application/epub+zip", zipfile.ZIP_STORED),
        ("META-INF/container.xml", container.encode("utf-8"), zipfile.ZIP_DEFLATED),
        ("OEBPS/content.opf", opf.encode("utf-8"), zipfile.ZIP_DEFLATED),
        ("OEBPS/nav.xhtml", nav.encode("utf-8"), zipfile.ZIP_DEFLATED),
    ]
    with zipfile.ZipFile(out, "w") as zf:
        for name, data, method in entries:
            info = zipfile.ZipInfo(name, date_time=(2024, 1, 1, 0, 0, 0))
            info.compress_type = method
            info.external_attr = 0o644 << 16
            zf.writestr(info, data)
    return out.getvalue()


def write_epubs(fixture, books):
    for book in books:
        data = epub_bytes(book)
        book.file_size = len(data)
        path = FIXTURES / fixture / book.path.lstrip("/")
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)


def write_fixture(name, books, extra=None, shelf=None):
    write_epubs(name, books)
    files = {".dessen/shelf.tsv": "" if shelf is None else shelf}
    if extra:
        files.update(extra)
    for rel, content in files.items():
        path = FIXTURES / name / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(content if isinstance(content, bytes) else content.encode("utf-8"))
    print(f"wrote {name}: {len(books)} books")


def sidecar_opf(title, author, series, index=""):
    esc = html.escape
    series_meta = ""
    if series:
        series_meta = f'<meta name="calibre:series" content="{esc(series)}"/>'
        if index:
            series_meta += f'<meta name="calibre:series_index" content="{esc(index)}"/>'
    return (
        '<?xml version="1.0" encoding="utf-8"?>\n'
        '<package xmlns="http://www.idpf.org/2007/opf" version="2.0">'
        '<metadata xmlns:dc="http://purl.org/dc/elements/1.1/">'
        f"<dc:title>{esc(title)}</dc:title><dc:creator>{esc(author)}</dc:creator>"
        f"{series_meta}</metadata></package>"
    )


def write_sidecar_fixture():
    """EPUBs without embedded series whose book folders carry a Calibre/BookOrbit
    metadata.opf sidecar with the series; embedded series stays for comparison."""
    books = [
        Book("the-ash-crown.epub", "The Ash Crown", "Ivo Penn", "", "", "/Sidecar/The Ash Crown"),
        Book("the-ember-throne.epub", "The Ember Throne", "Ivo Penn", "", "", "/Sidecar/The Ember Throne"),
        Book("moss-house.epub", "Moss House", "Juno Reed", "Moss Cycle", "1", "/Sidecar/Moss House"),
    ]
    write_fixture("sidecar-series", books)
    for book, series, index in [
        (books[0], "Ember Archive", "1"),
        (books[1], "Ember Archive", "2"),
    ]:
        folder = FIXTURES / "sidecar-series" / book.path.lstrip("/").rsplit("/", 1)[0]
        (folder / "metadata.opf").write_text(
            sidecar_opf(book.title, book.author, series, index), encoding="utf-8"
        )


def full_books():
    books = [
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
    return [Book(name, title, author, series, index, folder)
            for name, title, author, series, index, folder in books]


def v2_books():
    books = [
        ("copper-orchard.epub", "Copper Orchard", "Ada Merrin", "/"),
        ("paper-lanterns.epub", "Paper Lanterns", "Bram Osei", "/"),
        ("quiet-harbors.epub", "Quiet Harbors", "Ada Merrin", "/Shelves"),
        ("winter-ledger.epub", "Winter Ledger", "Cora Vale", "/Shelves"),
        ("salt-and-cedar.epub", "Salt & Cedar", "Bram Osei", "/"),
        ("the-long-pier.epub", "The Long Pier", "", "/Shelves"),
    ]
    return [Book(name, title, author, "", "", folder)
            for name, title, author, folder in books]


def metadata_off_books():
    names = ["amber.epub", "birch.epub", "cedar.epub", "7-days.epub"]
    return [Book(name, "", "", "", "", "/") for name in names]


def damaged_books():
    return [
        Book("alder-gate.epub", "Alder Gate", "Ivo Penn", "Alder", "1", "/"),
        Book("moss-house.epub", "Moss House", "Juno Reed", "Moss", "1", "/"),
        Book("open-field.epub", "Open Field", "Juno Reed", "", "", "/"),
    ]


def large_books(count=120):
    """A larger fabricated card: 24 authors, mixed series, long titles."""
    firsts = ["Alba", "Bram", "Cora", "Dax", "Elin", "Fenn", "Gale", "Hana", "Ivo", "Jory",
              "Kael", "Lira", "Milo", "Nova", "Orin", "Pia", "Quin", "Rhea", "Soren", "Taro",
              "Uma", "Vero", "Wynn", "Yara"]
    lasts = ["Alder", "Brask", "Crane", "Dusk", "Ember", "Frost", "Grove", "Hollow", "Isle",
             "Juniper", "Kestrel", "Lark", "Moss", "Nettle", "Onyx", "Pell", "Quill", "Reed",
             "Sable", "Thorn", "Umber", "Vale", "Wren", "Yarrow"]
    authors = [f"{f} {l}" for f in firsts for l in lasts]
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
    for i in range(count):
        author = author_pool[i % len(author_pool)]
        if i % 10 == 9:
            s_name, s_index = "", ""
        else:
            s_name = series[(i // 10) % len(series)]
            s_index = volumes[i % 10]
        word = title_words[i % len(title_words)]
        title = f"{word} of the {series_words[i % len(series_words)]} {i:03d}"
        if i % 37 == 0:
            title = (
                f"The Remarkably Long Chronicle of {word} and "
                f"{series_words[(i + 3) % len(series_words)]} Number {i:03d}"
            )
        name = f"large-book-{i:03d}.epub"
        folder = f"/Large/Shelf {i % 8}"
        out.append(Book(name, title, author, s_name, s_index, folder))
    return out


SLOT_BYTES = 1600
PATH_OFF = 32
NAME_OFF = PATH_OFF + 511
TITLE_OFF = NAME_OFF + 255
AUTHOR_OFF = TITLE_OFF + 255
SERIES_OFF = AUTHOR_OFF + 255
INDEX_OFF = SERIES_OFF + 255
FNV_OFFSET = 0xCBF29CE484222325
FNV_PRIME = 0x100000001B3


def fnv_update(h, data):
    for byte in data:
        h ^= byte
        h = (h * FNV_PRIME) & 0xFFFFFFFFFFFFFFFF
    return h


def fnv1a(data):
    return fnv_update(FNV_OFFSET, data) or 1


def tree_hash(paths):
    h = FNV_OFFSET
    for path in sorted(paths):
        h = fnv_update(h, path.encode("utf-8") + b"\0")
    return h


def encode_slot(path, first_seen=0, title="", author="", series="", index="",
                file_size=0):
    name = path.rsplit("/", 1)[-1].encode("utf-8")
    path_b = path.encode("utf-8")
    title_b = title.encode("utf-8")
    author_b = author.encode("utf-8")
    series_b = series.encode("utf-8")
    index_b = index.encode("utf-8")
    slot = bytearray(SLOT_BYTES)
    slot[0] = 1
    slot[1] = len(name)
    slot[2] = len(title_b)
    slot[3] = len(author_b)
    slot[4] = len(series_b)
    slot[5] = len(index_b)
    slot[6:8] = len(path_b).to_bytes(2, "little")
    slot[8:16] = fnv1a(path_b).to_bytes(8, "little")
    slot[16:20] = first_seen.to_bytes(4, "little")
    slot[20:24] = file_size.to_bytes(4, "little")
    slot[PATH_OFF:PATH_OFF + len(path_b)] = path_b
    slot[NAME_OFF:NAME_OFF + len(name)] = name
    slot[TITLE_OFF:TITLE_OFF + len(title_b)] = title_b
    slot[AUTHOR_OFF:AUTHOR_OFF + len(author_b)] = author_b
    slot[SERIES_OFF:SERIES_OFF + len(series_b)] = series_b
    slot[INDEX_OFF:INDEX_OFF + len(index_b)] = index_b
    return bytes(slot)


def encode_meta(book_count, next_first_seen, tree_hash_value):
    meta = bytearray(32)
    meta[0:4] = b"CAT3"
    meta[4] = 3
    meta[8:10] = book_count.to_bytes(2, "little")
    meta[12:16] = next_first_seen.to_bytes(4, "little")
    meta[16:24] = tree_hash_value.to_bytes(8, "little")
    return bytes(meta)


def fold_ascii(text):
    out = []
    pending_space = False
    for ch in text:
        if ch.isascii() and ch.isalnum():
            if pending_space and out:
                out.append(" ")
            pending_space = False
            out.append(ch.lower())
        elif out:
            pending_space = True
    return "".join(out)


def author_sort_key(author):
    folded = fold_ascii(author)
    if not folded:
        return ""
    last_space = folded.rfind(" ")
    if last_space < 0 or last_space + 1 >= len(folded):
        return folded
    return folded[last_space + 1:] + " " + folded[:last_space]


def encode_perm(order):
    return b"".join(ordinal.to_bytes(2, "little") for ordinal in order)


def encode_groups(starts):
    return len(starts).to_bytes(2, "little") + encode_perm(starts)


def descending_groups(starts, count):
    out = []
    group_end = count
    row = 0
    for start in reversed(starts):
        out.append(row)
        row += group_end - start
        group_end = start
    return out


def write_cached_catalogue(app, cards):
    """Write a complete valid v2 app-folder cache for `cards` (plain books,
    no series). `cards` are (path, first_seen, title, author, file_size).
    The orders/groups replicate catalog.rs for these simple fabricated books."""
    count = len(cards)
    paths = [card[0] for card in cards]
    shard = b"".join(
        encode_slot(path, first, title, author, file_size=size)
        for path, first, title, author, size in cards
    )
    (app / "cat-rec-0").write_bytes(shard)
    next_seen = max(card[1] for card in cards) + 1 if cards else 1
    (app / "catalog-meta").write_bytes(encode_meta(count, next_seen, tree_hash(paths)))

    recent_asc = sorted(range(count), key=lambda i: (cards[i][1], i))
    recent_desc = list(reversed(recent_asc))
    (app / "cat-recent-asc").write_bytes(encode_perm(recent_asc))
    (app / "cat-recent-desc").write_bytes(encode_perm(recent_desc))

    def title_key(i):
        text = cards[i][2] or paths[i].rsplit("/", 1)[-1]
        return fold_ascii(text)

    title_asc = sorted(range(count), key=lambda i: (title_key(i), i))
    title_rank = {ordinal: row for row, ordinal in enumerate(title_asc)}
    title_groups = []
    previous = None
    for row, ordinal in enumerate(title_asc):
        key = title_key(ordinal)
        initial = key[0] if key and key[0].isalpha() else "#"
        if initial != previous:
            title_groups.append(row)
            previous = initial
    title_desc = list(reversed(title_asc))
    title_desc_groups = descending_groups(title_groups, count)
    (app / "cat-title-asc").write_bytes(encode_perm(title_asc))
    (app / "cat-title-desc").write_bytes(encode_perm(title_desc))
    (app / "cat-groups-title-asc").write_bytes(encode_groups(title_groups))
    (app / "cat-groups-title-desc").write_bytes(encode_groups(title_desc_groups))

    author_keys = [author_sort_key(cards[i][3]) for i in range(count)]
    author_asc = sorted(
        range(count),
        key=lambda i: (author_keys[i], title_rank[i], i),
    )
    author_groups = []
    previous = None
    for row, ordinal in enumerate(author_asc):
        key = author_keys[ordinal]
        if key != previous:
            author_groups.append(row)
            previous = key
    author_desc = list(reversed(author_asc))
    author_desc_groups = descending_groups(author_groups, count)
    (app / "cat-author-asc").write_bytes(encode_perm(author_asc))
    (app / "cat-author-desc").write_bytes(encode_perm(author_desc))
    (app / "cat-groups-author-asc").write_bytes(encode_groups(author_groups))
    (app / "cat-groups-author-desc").write_bytes(encode_groups(author_desc_groups))

    series_asc = sorted(range(count), key=lambda i: (title_rank[i], i))
    (app / "cat-series-asc").write_bytes(encode_perm(series_asc))
    (app / "cat-series-desc").write_bytes(encode_perm(series_asc))
    (app / "cat-groups-series-asc").write_bytes(encode_groups([0] if count else []))
    (app / "cat-groups-series-desc").write_bytes(encode_groups([0] if count else []))

    records = []
    for ordinal, path in enumerate(paths):
        records.append(
            fnv1a(path.encode("utf-8")).to_bytes(8, "big")
            + ordinal.to_bytes(2, "big")
        )
    records.sort()
    (app / "cat-hashes").write_bytes(b"".join(records))


def write_rescan_fixture():
    """A card whose app folder holds a full valid catalogue from an older tree:
    alpha/gamma survive, beta was deleted and delta is new. Cached startup uses
    the old orders; Refresh sees the tree changed, keeps alpha/gamma's
    first_seen values, gives delta the next one, and drops beta."""
    books = [
        Book("alpha.epub", "Alpha Book", "Author One", "", "", "/"),
        Book("gamma.epub", "Gamma Book", "Author Two", "", "", "/"),
        Book("delta.epub", "Delta Book", "Author Three", "", "", "/"),
    ]
    write_epubs("rescan", books)
    beta = Book("beta.epub", "Beta Book", "Author Two", "", "", "/")
    old_cards = [
        ("/alpha.epub", 1, "Alpha Book", "Author One", books[0].file_size),
        ("/beta.epub", 2, "Beta Book", "Author Two", len(epub_bytes(beta))),
        ("/gamma.epub", 3, "Gamma Book", "Author Two", books[1].file_size),
    ]
    app = FIXTURES / "rescan" / "app"
    app.mkdir(parents=True, exist_ok=True)
    write_cached_catalogue(app, old_cards)
    shelf = FIXTURES / "rescan" / ".dessen" / "shelf.tsv"
    shelf.parent.mkdir(parents=True, exist_ok=True)
    shelf.write_text("")
    print("wrote rescan: 3 books + full stale catalogue")

    # The same old catalogue over a card whose tree is unchanged: cached
    # startup and an unchanged explicit Refresh must validate/keep it.
    same_books = [
        Book("alpha.epub", "Alpha Book", "Author One", "", "", "/"),
        Book("beta.epub", "Beta Book", "Author Two", "", "", "/"),
        Book("gamma.epub", "Gamma Book", "Author Two", "", "", "/"),
    ]
    write_epubs("rescan-unchanged", same_books)
    same_cards = [
        (book.path, i + 1, book.title, book.author, book.file_size)
        for i, book in enumerate(same_books)
    ]
    app = FIXTURES / "rescan-unchanged" / "app"
    app.mkdir(parents=True, exist_ok=True)
    write_cached_catalogue(app, same_cards)
    shelf = FIXTURES / "rescan-unchanged" / ".dessen" / "shelf.tsv"
    shelf.parent.mkdir(parents=True, exist_ok=True)
    shelf.write_text("")
    print("wrote rescan-unchanged: 3 books + matching catalogue")

    # Same path, rewritten EPUB: the old cached slot has no series and the
    # old file size; Refresh sees the size change and re-reads its metadata
    # while keeping first_seen.
    old_alpha = Book("alpha.epub", "Alpha Book", "Author One", "", "", "/")
    new_alpha = Book("alpha.epub", "Alpha Book", "Author One", "Alpha Cycle", "1", "/")
    write_epubs("rescan-changed", [new_alpha])
    app = FIXTURES / "rescan-changed" / "app"
    app.mkdir(parents=True, exist_ok=True)
    write_cached_catalogue(
        app, [("/alpha.epub", 1, "Alpha Book", "Author One", len(epub_bytes(old_alpha)))]
    )
    shelf = FIXTURES / "rescan-changed" / ".dessen" / "shelf.tsv"
    shelf.parent.mkdir(parents=True, exist_ok=True)
    shelf.write_text("")
    print("wrote rescan-changed: 1 rewritten EPUB + stale catalogue")


def write_recover_cache_fixture():
    """Cached startup with a same-length corrupt Recent permutation (duplicate
    ordinal) must invalidate the app-folder cache and auto-rescan instead of
    showing a permanent error."""
    books = [
        Book("alpha.epub", "Alpha Book", "Author One", "", "", "/"),
        Book("beta.epub", "Beta Book", "Author Two", "", "", "/"),
        Book("gamma.epub", "Gamma Book", "Author Two", "", "", "/"),
    ]
    write_epubs("recover-cache", books)
    cards = [
        (book.path, i + 1, book.title, book.author, book.file_size)
        for i, book in enumerate(books)
    ]
    app = FIXTURES / "recover-cache" / "app"
    app.mkdir(parents=True, exist_ok=True)
    write_cached_catalogue(app, cards)
    (app / "cat-recent-desc").write_bytes(b"\x00\x00\x00\x00\x01\x00")
    shelf = FIXTURES / "recover-cache" / ".dessen" / "shelf.tsv"
    shelf.parent.mkdir(parents=True, exist_ok=True)
    shelf.write_text("")
    print("wrote recover-cache: 3 books + corrupt cached permutation")


def write_scan_failure_fixture():
    """A root folder whose listing exceeds the app's 48 KiB buffer: scan fails
    with the problem state while Refresh stays available to retry."""
    write_fixture("listing-too-big", [])
    folder = FIXTURES / "listing-too-big"
    for i in range(200):
        name = f"fabricated-long-book-name-{i:03d}-" + "x" * 220 + ".txt"
        (folder / name).write_bytes(b"")
    print("wrote listing-too-big: 200 long names (root listing > 48 KiB)")


def main():
    if FIXTURES.exists():
        shutil.rmtree(FIXTURES)
    FIXTURES.mkdir(parents=True)

    full = full_books()
    write_fixture("full", full)

    write_fixture("v2", v2_books())
    write_fixture("v2-series", full_books())

    meta_off = metadata_off_books()
    write_fixture("metadata-off", meta_off)

    write_sidecar_fixture()

    # Depth-3 cold scan with enough books for progress-shard popup updates
    # inside the walk recursion: guards the app stack headroom.
    write_fixture(
        "deep-stack",
        [
            Book(f"book-{i:02d}.epub", f"Deep Book {i:02d}", "Rowan Hale", "", "", "/Deep/Author/Series")
            for i in range(1, 13)
        ],
    )

    # Recently opened books (desktop runner shelf fixture: progress 0..100 =
    # opened, in newest-read-first order; -1 = added only).
    shelf_full = (
        "/Series/the-glass-tide.epub\tThe Glass Tide\tRowan Hale\t42\n"
        "/night-orchard.epub\tNight Orchard\tNell Okoro\t10\n"
        "/Series/lantern-coast-stories.epub\tLantern Coast Stories\tRowan Hale\t100\n"
    )
    write_fixture("recent-full", full_books(), shelf=shelf_full)
    shelf_extra = (
        "/night-orchard.epub\tNight Orchard\tNell Okoro\t10\n"
        "/Archive/beyond-the-shelf.epub\tBeyond the Shelf\tAda Quill\t25\n"
    )
    write_fixture("recent-extra", full_books(), shelf=shelf_extra)
    shelf_added = (
        "/Series/the-glass-tide.epub\tThe Glass Tide\tRowan Hale\t-1\n"
        "/Standalone/seven-lanterns.epub\t7 Lanterns\tNell Okoro\t-1\n"
    )
    write_fixture("recent-added-only", full_books(), shelf=shelf_added)
    shelf_meta = (
        "/amber.epub\tamber.epub\t\t5\n"
        "/birch.epub\tbirch.epub\t\t40\n"
    )
    write_fixture("recent-meta-off", metadata_off_books(), shelf=shelf_meta)

    # Plugin-owned PINNED section: a persisted `<app>/pins` path plus a
    # firmware recent row (for progress fallback and duplicates across
    # sections).
    shelf_pinned = "/Series/between-tides.epub\tBetween Tides\tRowan Hale\t42\n"
    write_fixture(
        "pinned",
        full_books(),
        {"app/pins": "/Series/between-tides.epub\n"},
        shelf=shelf_pinned,
    )

    # Stale firmware recent entry for a path deleted by an earlier run: the
    # plugin's `<app>/deleted` tombstone hides it while keeping live recents.
    shelf_stale = (
        "/Series/tidewright.epub\tTidewright\tRowan Hale\t0\n"
        "/Archive/gone.epub\tGone Book\tNobody\t50\n"
    )
    write_fixture(
        "stale-recent",
        full_books(),
        {"app/deleted": "/Archive/gone.epub\n"},
        shelf=shelf_stale,
    )

    # Persisted app-local settings in the desktop runner's app folder (/app):
    # v1 <visible mask> <active tab> <descending mask> <collapsed>
    write_fixture("config-series", full_books(), {"app/settings": "v1 15 3 9 0\n"})
    write_fixture("config-collapsed", full_books(), {"app/settings": "v1 15 3 9 1\n"})
    write_fixture("config-meta-author", metadata_off_books(),
                  {"app/settings": "v1 7 2 0 0\n"})
    write_fixture("config-v2-fallback", full_books(),
                  {"app/settings": "v1 15 3 9 0\n"})

    # Empty card.
    write_fixture("no-books", [])

    # Damaged EPUB alongside valid books: fallback metadata comes from the
    # filename and the rest of the card stays usable.
    damaged = damaged_books()
    write_fixture("damaged-books", damaged)
    truncated = epub_bytes(damaged[0])[:120]
    (FIXTURES / "damaged-books" / "alder-key.epub").write_bytes(truncated)

    # Stale app catalogue + changed card tree: exercises rescan reuse.
    write_rescan_fixture()
    # Corrupt cached order: auto-invalidates and rescans.
    write_recover_cache_fixture()
    # Root listing over the 48 KiB buffer: scan problem + Refresh retry.
    write_scan_failure_fixture()

    # Larger fabricated card for grouped views.
    write_fixture("large", large_books(120))


if __name__ == "__main__":
    main()
