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


def fnv1a(data):
    h = 0xCBF29CE484222325
    for byte in data:
        h ^= byte
        h = (h * 0x100000001B3) & 0xFFFFFFFFFFFFFFFF
    return h or 1


def encode_slot(path, first_seen=0, title="", author=""):
    name = path.rsplit("/", 1)[-1].encode("utf-8")
    path_b = path.encode("utf-8")
    title_b = title.encode("utf-8")
    author_b = author.encode("utf-8")
    slot = bytearray(SLOT_BYTES)
    slot[0] = 1
    slot[1] = len(name)
    slot[2] = len(title_b)
    slot[3] = len(author_b)
    slot[6:8] = len(path_b).to_bytes(2, "little")
    slot[8:16] = fnv1a(path_b).to_bytes(8, "little")
    slot[16:20] = first_seen.to_bytes(4, "little")
    slot[PATH_OFF:PATH_OFF + len(path_b)] = path_b
    slot[NAME_OFF:NAME_OFF + len(name)] = name
    slot[TITLE_OFF:TITLE_OFF + len(title_b)] = title_b
    slot[AUTHOR_OFF:AUTHOR_OFF + len(author_b)] = author_b
    return bytes(slot)


def encode_meta(book_count, next_first_seen, tree_hash):
    meta = bytearray(32)
    meta[0:4] = b"CAT1"
    meta[4] = 1
    meta[8:10] = book_count.to_bytes(2, "little")
    meta[12:16] = next_first_seen.to_bytes(4, "little")
    meta[16:24] = tree_hash.to_bytes(8, "little")
    return bytes(meta)


def write_rescan_fixture():
    """A card whose app folder holds a stale catalogue: alpha/gamma survive,
    beta was deleted and delta is new. Refresh must keep alpha/gamma's
    first_seen values, give delta the next one, and drop beta."""
    books = [
        Book("alpha.epub", "Alpha Book", "Author One", "", "", "/"),
        Book("gamma.epub", "Gamma Book", "Author Two", "", "", "/"),
        Book("delta.epub", "Delta Book", "Author Three", "", "", "/"),
    ]
    write_epubs("rescan", books)
    app = FIXTURES / "rescan" / "app"
    app.mkdir(parents=True, exist_ok=True)
    old_paths = [
        ("/alpha.epub", 1, "Alpha Book", "Author One"),
        ("/beta.epub", 2, "Beta Book", "Author Two"),
        ("/gamma.epub", 3, "Gamma Book", "Author Two"),
    ]
    shard = b"".join(encode_slot(path, first, title, author) for path, first, title, author in old_paths)
    (app / "cat-rec-0").write_bytes(shard)
    (app / "catalog-meta").write_bytes(encode_meta(len(old_paths), 4, 0x1122334455667788))
    # Old catalogue's Recent descending order: gamma, beta, alpha.
    old_order = [2, 1, 0]
    (app / "cat-recent-desc").write_bytes(
        b"".join(ordinal.to_bytes(2, "little") for ordinal in old_order)
    )
    shelf = FIXTURES / "rescan" / ".dessen" / "shelf.tsv"
    shelf.parent.mkdir(parents=True, exist_ok=True)
    shelf.write_text("")
    print("wrote rescan: 3 books + stale catalogue")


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

    # Larger fabricated card for grouped views.
    write_fixture("large", large_books(120))


if __name__ == "__main__":
    main()
