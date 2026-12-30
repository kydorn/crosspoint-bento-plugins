#!/usr/bin/env python3
"""Generate gzip test fixtures (run from the crate folder or this folder)."""
import gzip
import json
import os
import random
import struct
import zlib

HERE = os.path.dirname(os.path.abspath(__file__))
rng = random.Random(7)
alphabet = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789 .,:;-_/"


def text(length):
    return "".join(rng.choice(alphabet) for _ in range(length))


posts = [
    {
        "id": 1000 + i,
        "title": f"Fixture Serial - Chapter {i + 1}",
        "content": f"<p>{text(90)}</p>",
        "published": f"2026-12-{(i % 28) + 1:02d}T12:00:00",
    }
    for i in range(70)
]
payload = (json.dumps(posts, separators=(",", ":")) + "\n").encode("utf-8")
with open(os.path.join(HERE, "plain.json"), "wb") as f:
    f.write(payload)

plain = gzip.compress(payload, compresslevel=9, mtime=0)
with open(os.path.join(HERE, "plain.json.gz"), "wb") as f:
    f.write(plain)

# Extract the raw DEFLATE payload and trailer from the gzip member, then put
# them behind a header with every optional RFC 1952 field present.
deflate = plain[10:-8]
trailer = plain[-8:]
header = bytearray([0x1F, 0x8B, 8, 0x1E])  # FEXTRA|FNAME|FCOMMENT|FHCRC
header += struct.pack("<I", 0)  # MTIME
header += bytes([0, 3])  # XFL, OS
header += struct.pack("<H", 5) + b"extra"
header += b"feed.json\0"
header += b"pawchive feed fixture\0"
header += struct.pack("<H", zlib.crc32(header) & 0xFFFF)
with open(os.path.join(HERE, "fields.json.gz"), "wb") as f:
    f.write(bytes(header) + deflate + trailer)

print(
    f"plain={len(payload)} plain.gz={len(plain)} fields.gz={len(header) + len(deflate) + len(trailer)}"
)
