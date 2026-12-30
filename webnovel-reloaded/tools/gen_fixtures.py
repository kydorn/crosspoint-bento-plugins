#!/usr/bin/env python3
"""Build the Web Novels test fixtures (storage card + net fixtures)."""
from __future__ import annotations
import base64, json, os, shutil, struct, zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
COVER_JPG = base64.b64decode("/9j/4AAQSkZJRgABAQAAAQABAAD/2wBDAAUDBAQEAwUEBAQFBQUGBwwIBwcHBw8LCwkMEQ8SEhEPERETFhwXExQaFRERGCEYGh0dHx8fExciJCIeJBweHx7/wAALCAB4AFoBAREA/8QAGwABAQADAQEBAAAAAAAAAAAAAAgGBwkFBAP/xABBEAABAgUBAgwCCAILAAAAAAABAAIDBAUGEQcSIQgTFBcYMVdnlaXS5AlRFRYiIzJBcqFSgTM3QkdidoWTorTE/9oACAEBAAA/AIyRERERERERFlOl1g3JqPd0vbNryfHzcUbcWI8lsKWhAgOixHYOywZHzJJAAJIBvPSHgq6cWdJwJm4JJl2VoAGJGnmZlmO35DIH4S3ePx7ZyMjGcLd1Lo9IpcnyKmUuRkZXGOJl5dkNmP0tACwy+9FNL7zlIsKtWdSxGiZPK5SCJaYa4j8XGQ8E468OyPmCoj4S/BurelrIlw0WPFrVpuibJjub9/JZOGiMAACDkARBgE7iGktDtCIiIiLprwQ9MJbTnSaSfHl9mvVuFDnanEcMOaXDMODvAIDGuwRv+0Xn81uNEXzVSQk6pTJqmVGWhzUnNwXwJiDEGWxIbgWuaR8iCQuV3CC0/fppqxWLWaYj5KHEEenxH7y+WiDaZk4GSN7CcY2mOWAoiIsg00pMGvajWzQ5jAg1GrykpEz/AAxIzWH9iuvCIiKIPiW0mDBuqza43HHTcjMyj/0wXse3947lIyIiL7qBUo9GrtPq8qcTEjNQ5mEf8THBw/cBdfqFU5OtUSQrNOi8bJT8tDmpeJjG1DiNDmn+YIX2IiKAfiKXLCqmr1Nt2XjbbaJTWiM3+CNGO2R/tiCf5qZURERWhwENb5KHT4Gld1TrJeKx5FBmIpAbEDnEmWc78nbRJZnryW5BDAbIRFr/AF31UoGlNkx63VY0OLPxWuZTJAO+8m4wG4Y6wwZBc7qA+ZLQeXNz1upXJcVQr9YmDMVCozD5mYiYxtPeSTgDcBv3AbgMALzURERBuOQqC0h4WOoNlScClVuHBuulQQGw2zkQsmobRn7LY4ySN/8Aba84AAIC3fS+G5YcST26nadyy01j+jl+IjMz+tz2H/isMvvhuVSZlIstZdnwKfFdkNnKlMcc5oIxkQmhoDh173OHzBUt3pdVw3lcEevXPVpmqVGOftxozuoZJDWtG5jRk4a0AD8gvFREVmdBbvR8g9wnQW70fIPcJ0Fu9HyD3CdBbvR8g9wnQW70fIPcJ0Fu9HyD3CdBbvR8g9wnQW70fIPcJ0Fu9HyD3CdBbvR8g9wnQW70fIPcJ0Fu9HyD3CsxERERERERFGfxNv7vv9S/8qjNERFmehH9eFh/5kp3/ZhrrKiIi8a57Sta6OT/AFmtqi1vk21yf6QkYUxxW1ja2dtp2c7Lc468D5LxeabSzs1szwKW9Cc02lnZrZngUt6E5ptLOzWzPApb0JzTaWdmtmeBS3oTmm0s7NbM8ClvQv3kNMdNpCegT0jp9aUrNy0VsWBHg0aXZEhPacte1wZlrgQCCN4IWWIiIpN+IhaV03R9RvqzbVarfJvpDlH0fIxZjitrk2ztbDTs52XYz14PyUmc02qfZrefgUz6E5ptU+zW8/Apn0JzTap9mt5+BTPoTmm1T7Nbz8CmfQusqIiIiIiIiIiIiIiIiIiIiIiIiIiL/9k=")
FIX = ROOT / "tests" / "fixtures"

def std_hash32(s: str) -> int:
    b = s.encode()
    M = 0x5BD1E995
    h = (0xC70F6907 ^ len(b)) & 0xFFFFFFFF
    i = 0
    n = len(b)
    while n >= 4:
        k = int.from_bytes(b[i:i+4], "little")
        k = (k * M) & 0xFFFFFFFF
        k ^= k >> 24
        k = (k * M) & 0xFFFFFFFF
        h = (h * M) & 0xFFFFFFFF
        h ^= k
        i += 4
        n -= 4
    if n == 3:
        h ^= b[i+2] << 16
    if n >= 2:
        h ^= b[i+1] << 8
    if n >= 1:
        h ^= b[i]
        h = (h * M) & 0xFFFFFFFF
    h ^= h >> 13
    h = (h * M) & 0xFFFFFFFF
    h ^= h >> 15
    return h

CSS = ("body{margin:0 4%;line-height:1.45}h1,h2{text-align:center;margin:1em 0 .8em}"
       "p{margin:0 0 .7em}.center{text-align:center}table{border-collapse:collapse}"
       "td,th{border:1px solid #888;padding:.2em .4em}.meta{text-align:center;font-size:.9em}"
       "img{max-width:100%;height:auto}img.cover{max-height:100%}")

def page(title, body):
    return ('<?xml version="1.0" encoding="utf-8"?>\n<!DOCTYPE html>\n'
            '<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops" lang="en" xml:lang="en">\n'
            f'<head><meta charset="utf-8"/><title>{title}</title><link rel="stylesheet" type="text/css" href="style.css"/></head>\n'
            f'<body>\n{body}\n</body>\n</html>\n')

def book_epub(path: Path, meta: dict, chapter_bodies: dict, cover: bytes | None):
    files = {}
    files["mimetype"] = b"application/epub+zip"
    files["META-INF/container.xml"] = ('<?xml version="1.0" encoding="utf-8"?>\n'
        '<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">'
        '<rootfiles><rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/>'
        '</rootfiles></container>\n').encode()
    files["META-INF/royalroad.json"] = json.dumps(meta, separators=(",", ":")).encode()
    files["OEBPS/style.css"] = CSS.encode()
    items = ['<item id="css" href="style.css" media-type="text/css"/>',
             '<item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/>',
             '<item id="ncx" href="toc.ncx" media-type="application/x-dtbncx+xml"/>']
    spine = []
    if cover:
        files["OEBPS/cover.jpg"] = cover
        files["OEBPS/cover.xhtml"] = page("Cover", '<div class="center"><img class="cover" src="cover.jpg" alt="Cover"/></div>').encode()
        items += ['<item id="cover-img" href="cover.jpg" media-type="image/jpeg" properties="cover-image"/>',
                  '<item id="cover" href="cover.xhtml" media-type="application/xhtml+xml"/>']
        spine.append('<itemref idref="cover"/>')
    files["OEBPS/title.xhtml"] = page(meta["title"],
        f'<h1>{meta["title"]}</h1><p class="meta">by {meta["author"]}</p>'
        f'<p class="meta">{meta["status"]} · {len(meta["chapters"])} chapters · updated 2026-01-01</p>'
        f'<p class="meta">{meta["url"]}</p><hr/><p>An old description.</p>').encode()
    items.append('<item id="title" href="title.xhtml" media-type="application/xhtml+xml"/>')
    spine.append('<itemref idref="title"/>')
    for i, ch in enumerate(meta["chapters"]):
        files[f'OEBPS/{ch["file"]}'] = chapter_bodies[ch["id"]].encode()
        items.append(f'<item id="c{i}" href="{ch["file"]}" media-type="application/xhtml+xml"/>')
        spine.append(f'<itemref idref="c{i}"/>')
    opf = ('<?xml version="1.0" encoding="utf-8"?>\n<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="uid">\n'
           '<metadata xmlns:dc="http://purl.org/dc/elements/1.1/">'
           f'<dc:identifier id="uid">royalroad-{meta["fictionId"]}</dc:identifier>'
           f'<dc:title>{meta["title"]}</dc:title><dc:creator>{meta["author"]}</dc:creator>'
           '<dc:language>en</dc:language>'
           f'<meta property="dcterms:modified">2026-01-01T00:00:00Z</meta>'
           + ('<meta name="cover" content="cover-img"/>' if cover else '') +
           '</metadata>\n<manifest>' + "".join(items) + '</manifest>\n<spine toc="ncx">' + "".join(spine) + '</spine>\n</package>\n')
    files["OEBPS/content.opf"] = opf.encode()
    files["OEBPS/nav.xhtml"] = page("Contents", '<nav epub:type="toc" id="toc"><h2>Contents</h2><ol></ol></nav>').encode()
    files["OEBPS/toc.ncx"] = ('<?xml version="1.0" encoding="utf-8"?>\n<ncx xmlns="http://www.daisy.org/z3986/2005/ncx/" version="2005-1">'
        f'<head><meta name="dtb:uid" content="royalroad-{meta["fictionId"]}"/></head><docTitle><text>{meta["title"]}</text></docTitle><navMap></navMap></ncx>\n').encode()
    path.parent.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(path, "w") as z:
        z.writestr("mimetype", files.pop("mimetype"), compress_type=zipfile.ZIP_STORED)
        for name, data in files.items():
            z.writestr(name, data, compress_type=zipfile.ZIP_DEFLATED)

def main():
    basic = FIX / "storage" / "basic"
    book_rel = "/Books/Test Novel.epub"
    url = "https://pawchive.pw/api/v1/patreon/user/123?q=Test%20Novel"
    book_id = "pw-patreon-123-2f0f4b53"
    chapters = [
        {"id": "pw1", "title": "Chapter 1", "file": "ch-pw1.xhtml"},
        {"id": "pw2", "title": "Chapter 2", "file": "ch-pw2.xhtml"},
    ]
    meta = {"fictionId": book_id, "url": url, "title": "My Custom Title", "author": "TestAuthor",
            "status": "ONGOING", "updated": "2026-01-01T00:00:00Z", "genres": ["Fantasy"],
            "range": None, "customCover": True, "chapters": chapters}
    epub_path = basic / book_rel.lstrip("/")
    book_epub(epub_path, meta,
              {"pw1": page("Chapter 1", '<section epub:type="chapter"><h2>Chapter 1</h2><p>One.</p></section>'),
               "pw2": page("Chapter 2", '<section epub:type="chapter"><h2>Chapter 2</h2><p>Two.</p></section>')},
              COVER_JPG)
    size = epub_path.stat().st_size
    lib = {book_id: {
        "title": "My Custom Title", "siteTitle": "Test Novel", "author": "TestAuthor",
        "url": url, "file": "Test Novel.epub", "dir": "/Books", "source": "pw",
        "status": "ONGOING", "chapters": 2, "online": 2, "genres": ["Fantasy"],
        "coverUrl": "", "range": None, "customTitle": "My Custom Title",
        "customCover": True, "thumb": False, "checked": "",
        "ids": ["pw1", "pw2"], "chNums": [1, 2], "hasCover": True,
        "size": size, "newCount": 0,
    }}
    (basic / ".webnovels").mkdir(exist_ok=True)
    (basic / "app").mkdir(exist_ok=True)
    (basic / ".webnovels" / "library.json").write_text(json.dumps(lib))
    # old cache with progress at spine 3 (chapter 2) and clippings
    cache_dir = basic / ".crosspoint" / f"epub_{std_hash32(book_rel)}_{size}_1545666560"
    cache_dir.mkdir(parents=True, exist_ok=True)
    (cache_dir / "progress.bin").write_bytes(struct.pack("<HHHI", 3, 1, 5, 100))
    (basic / ".crosspoint" / "clippings").mkdir(exist_ok=True)
    (basic / ".crosspoint" / "clippings" / f"epub_{std_hash32(book_rel)}.bin").write_bytes(b"")
    # network: creator feed has Chapter 3 (new), Chapter 2 (known) and Chapter 1
    posts = [
        {"id": 3, "user": "123", "service": "patreon", "title": "Test Novel — Chapter 3",
         "content": "<p>Chapter three text.</p>", "published": "2026-01-03T00:00:00"},
        {"id": 2, "user": "123", "service": "patreon", "title": "Test Novel — Chapter 2",
         "content": "<p>Two.</p>", "published": "2026-01-02T00:00:00"},
        {"id": 1, "user": "123", "service": "patreon", "title": "Test Novel — Chapter 1",
         "content": "<p>One.</p>", "published": "2026-01-01T00:00:00"},
    ]
    net = FIX / "net" / "pawchive.pw" / "api" / "v1" / "patreon" / "user"
    net.mkdir(parents=True, exist_ok=True)
    (net / "123%3Fq=Test%20Novel").write_text(json.dumps(posts))
    (FIX / "storage" / "empty" / ".webnovels").mkdir(parents=True, exist_ok=True)
    (FIX / "storage" / "empty" / "app").mkdir(parents=True, exist_ok=True)
    (FIX / "storage" / "empty" / ".webnovels" / ".keep").write_text("")
    (FIX / "storage" / "empty" / "app" / ".keep").write_text("")
    # RR and AO3 books for app-path check/update tests.
    multi = FIX / "storage" / "multi"
    (multi / ".webnovels").mkdir(parents=True, exist_ok=True)
    (multi / "app").mkdir(parents=True, exist_ok=True)
    (multi / "Books").mkdir(parents=True, exist_ok=True)
    rr_url = "https://www.royalroad.com/fiction/501/test-novel?source=webnovel"
    rr_id = "501"
    rr_ch = [
        {"id": "11", "title": "Chapter 1", "file": "ch-11.xhtml"},
        {"id": "12", "title": "Chapter 2", "file": "ch-12.xhtml"},
    ]
    rr_meta = {"fictionId": rr_id, "url": rr_url, "title": "My RR Title", "author": "RRAuthor",
               "status": "ONGOING", "updated": "2026-01-01T00:00:00Z", "genres": [],
               "range": None, "customCover": False, "chapters": rr_ch}
    book_epub(multi / "Books" / "RR Test.epub", rr_meta,
              {"11": page("Chapter 1", '<section epub:type="chapter"><h2>Chapter 1</h2><p>RR one.</p></section>'),
               "12": page("Chapter 2", '<section epub:type="chapter"><h2>Chapter 2</h2><p>RR two.</p></section>')},
              COVER_JPG)
    rr_size = (multi / "Books" / "RR Test.epub").stat().st_size
    ao_url = "https://archiveofourown.org/works/42"
    ao_id = "ao-42"
    ao_ch = [
        {"id": "ao100", "title": "Chapter 1: Start", "file": "ch-ao100.xhtml"},
        {"id": "ao101", "title": "Chapter 2: Next", "file": "ch-ao101.xhtml"},
    ]
    ao_meta = {"fictionId": ao_id, "url": ao_url, "title": "AO Test", "author": "AOAuthor",
               "status": "ONGOING", "updated": "2026-01-01T00:00:00Z", "genres": [],
               "range": None, "customCover": False, "chapters": ao_ch}
    book_epub(multi / "Books" / "AO Test.epub", ao_meta,
              {"ao100": page("Chapter 1: Start", '<section epub:type="chapter"><h2>Chapter 1: Start</h2><p>AO one.</p></section>'),
               "ao101": page("Chapter 2: Next", '<section epub:type="chapter"><h2>Chapter 2: Next</h2><p>AO two.</p></section>')},
              COVER_JPG)
    ao_size = (multi / "Books" / "AO Test.epub").stat().st_size
    lib_multi = {
        "rr-501": {
            "title": "My RR Title", "siteTitle": "RR Test", "author": "RRAuthor",
            "url": rr_url, "file": "RR Test.epub", "dir": "/Books", "source": "rr",
            "status": "ONGOING", "chapters": 2, "online": 2, "genres": [],
            "coverUrl": "", "range": None, "customTitle": "My RR Title",
            "customCover": False, "thumb": False, "checked": "",
            "ids": ["11", "12"], "chNums": [1, 2], "hasCover": True,
            "size": rr_size, "newCount": 0,
        },
        "ao-42": {
            "title": "AO Test", "siteTitle": "AO Test", "author": "AOAuthor",
            "url": ao_url, "file": "AO Test.epub", "dir": "/Books", "source": "ao",
            "status": "ONGOING", "chapters": 2, "online": 2, "genres": [],
            "coverUrl": "", "range": None, "customTitle": None,
            "customCover": False, "thumb": False, "checked": "",
            "ids": ["ao100", "ao101"], "chNums": [1, 2], "hasCover": True,
            "size": ao_size, "newCount": 0,
        },
    }
    (multi / ".webnovels" / "library.json").write_text(json.dumps(lib_multi))
    # Royal Road fixtures
    rr_dir = FIX / "net" / "www.royalroad.com" / "fiction" / "501" / "test-novel"
    (rr_dir / "chapter").mkdir(parents=True, exist_ok=True)
    (rr_dir).mkdir(parents=True, exist_ok=True)
    rr_page = ('<html><body><div class="fic-header"><span class="label">Ongoing</span></div>'
               '<script>window.chapters = ['
               '{"id": 11, "title": "Chapter 1", "url": "/fiction/501/test-novel/chapter/11", "order": 1},'
               '{"id": 12, "title": "Chapter 2", "url": "/fiction/501/test-novel/chapter/12", "order": 2},'
               '{"id": 13, "title": "Chapter 3", "url": "/fiction/501/test-novel/chapter/13", "order": 3}'
               '];</script></body></html>')
    (FIX / "net" / "www.royalroad.com" / "fiction" / "501" / "test-novel%3Fsource=webnovel").write_text(rr_page)
    (rr_dir / "chapter" / "13").write_text('<div class="chapter-inner chapter-content"><p>RR three.</p></div>')
    # AO3 fixtures
    ao_dir = FIX / "net" / "archiveofourown.org" / "works" / "42"
    (ao_dir / "chapters").mkdir(parents=True, exist_ok=True)
    work = ('<html><body><dl class="work meta"><dd class="chapters">3/3</dd></dl>'
            '<h2 class="title heading">AO Test</h2>'
            '<div id="chapters"><div class="userstuff" role="article"><p>AO three.</p></div></div>'
            '<ul id="chapter_index"><li class="chapter"></li></ul></body></html>')
    (FIX / "net" / "archiveofourown.org" / "works" / "42%3Fview_adult=true").write_text(work)
    nav = ('<html><body><ol class="chapter index">'
           '<li><a href="/works/42/chapters/100">1. Start</a></li>'
           '<li><a href="/works/42/chapters/101">2. Next</a></li>'
           '<li><a href="/works/42/chapters/102">3. Third</a></li>'
           '</ol></body></html>')
    (ao_dir / "navigate%3Fview_adult=true").write_text(nav)
    (ao_dir / "chapters" / "102%3Fview_adult=true").write_text(
        '<html><body><div id="chapters"><div class="userstuff" role="article"><p>AO three.</p></div></div></body></html>')

    # A card mid position-restore: the reader has created the new cache dir
    # and the sidecar/pending record wait for the app's next launch.
    pending = FIX / "storage" / "pending"
    shutil.copytree(basic, pending)
    h = std_hash32(book_rel)
    hx = f"{h:08x}"
    (pending / ".crosspoint" / f"epub_{h}_5000_1545666560").mkdir(parents=True, exist_ok=True)
    (pending / ".crosspoint" / f"epub_{h}_5000_1545666560" / ".keep").write_text("")
    (pending / "Books" / "Test Novel.epub.meta.json").write_text('{"webnovel_restore":"1"}\n')
    progress = bytes([4, 0, 1, 0, 5, 0, 100, 0, 0, 0]).hex()
    state = ("WNOVELRESTORE1\n"
             "path\t%2FBooks%2FTest%20Novel.epub\n"
             "folder\t%2FBooks\n"
             "filename\tTest%20Novel.epub\n"
             f"hash\t{hx}\n"
             "new_size\t5000\n"
             f"old_cache\tepub_{h}_3986_1545666560\n"
             f"progress\t{progress}\n"
             "clips\t0\nclips_deleted\t0\nsidecar_had_orig\t0\n")
    (pending / "app" / f"pending_{hx}.state").write_text(state)
    for keep in [basic / "app" / ".keep", multi / "app" / ".keep"]:
        keep.parent.mkdir(parents=True, exist_ok=True)
        keep.write_text("")
    print("fixtures written; epub size", size, "cache", cache_dir.name)

if __name__ == "__main__":
    main()
