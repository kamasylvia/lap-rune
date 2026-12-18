#!/usr/bin/env python3
"""Generate a synthetic Lap Rune benchmark library (no official Lap data).

Creates <out>/library.db (afiles/albums/afolders/athumbs, 10,000 rows),
<out>/thumbs/ (8 procedural PNGs) and
<out>/cache/default/1/aa/aabbcc.png for file id 1.

Usage: python3 scripts/make_rune_bench_fixture.py [out_dir] [rows]
Default out_dir: /tmp/lap-bench-lib, default rows: 10000.
"""
import sqlite3
import struct
import sys
import zlib
from pathlib import Path


def chunk(tag: bytes, data: bytes) -> bytes:
    body = tag + data
    return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body) & 0xFFFFFFFF)


def png(width: int, height: int, rgb: tuple) -> bytes:
    row = b"\x00" + bytes(rgb) * width
    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0))
        + chunk(b"IDAT", zlib.compress(row * height))
        + chunk(b"IEND", b"")
    )


def main() -> int:
    out = Path(sys.argv[1] if len(sys.argv) > 1 else "/tmp/lap-bench-lib")
    rows = int(sys.argv[2]) if len(sys.argv) > 2 else 10_000
    out.mkdir(parents=True, exist_ok=True)
    thumbs = out / "thumbs"
    thumbs.mkdir(exist_ok=True)
    colors = [
        (255, 0, 0), (0, 255, 0), (0, 0, 255), (255, 255, 0),
        (255, 0, 255), (0, 255, 255), (128, 64, 32), (32, 64, 128),
    ]
    for i, color in enumerate(colors):
        (thumbs / f"thumb_{i}.png").write_bytes(png(200, 120, color))
    db = out / "library.db"
    if db.exists():
        db.unlink()
    conn = sqlite3.connect(db)
    conn.executescript(
        """
        CREATE TABLE afiles(id INTEGER PRIMARY KEY, name TEXT, folder_id INTEGER,
            file_type INTEGER, width INTEGER, height INTEGER, taken_date INTEGER,
            hash TEXT, content_identifier TEXT, live_photo_video_id INTEGER);
        CREATE TABLE albums(id INTEGER PRIMARY KEY, name TEXT, path TEXT,
            total INTEGER, display_order_id INTEGER);
        CREATE TABLE afolders(id INTEGER PRIMARY KEY, album_id INTEGER, name TEXT, path TEXT);
        CREATE TABLE athumbs(file_id INTEGER, thumb_key TEXT);
        CREATE TABLE faces(id INTEGER PRIMARY KEY, file_id INTEGER, person_id INTEGER);
        CREATE TABLE persons(id INTEGER PRIMARY KEY, name TEXT);
        CREATE TABLE acollections(id INTEGER PRIMARY KEY, name TEXT, sort_order INTEGER);
        CREATE TABLE acollections_files(collection_id INTEGER, file_id INTEGER);
        CREATE TABLE atags(id INTEGER PRIMARY KEY, name TEXT);
        CREATE TABLE afile_tags(tag_id INTEGER, file_id INTEGER);
        """
    )
    conn.execute("INSERT INTO albums VALUES(1,'Trip','/photos/trip',?,0)", (rows // 2,))
    conn.execute("INSERT INTO albums VALUES(2,'Family','/photos/family',?,1)", (rows - rows // 2,))
    conn.execute("INSERT INTO afolders VALUES(10,1,'Photos','/photos')")
    conn.executemany(
        "INSERT INTO afiles VALUES(?,?,?,?,?,?,?,NULL,NULL,NULL)",
        [
            (
                i,
                f"IMG_{i:05d}.jpg",
                10,
                1,
                4000,
                3000,
                1_700_000_000 + i,
            )
            for i in range(1, rows + 1)
        ],
    )
    conn.execute("INSERT INTO athumbs VALUES(1,'aabbcc')")
    conn.execute("UPDATE afiles SET content_identifier='cid-bench-1', live_photo_video_id=2 WHERE id=1")
    conn.execute("INSERT INTO persons VALUES(1,'Alice'),(2,'Bob')")
    conn.execute("INSERT INTO faces VALUES(1,1,1),(2,2,1),(3,2,2)")
    conn.execute("INSERT INTO acollections VALUES(1,'Favs',0)")
    conn.execute("INSERT INTO acollections_files VALUES(1,1)")
    conn.execute("INSERT INTO atags VALUES(1,'sunset'),(2,'family')")
    conn.execute("INSERT INTO afile_tags VALUES(1,1),(1,2),(2,2)")
    conn.commit()
    conn.close()
    cache_file = out / "cache" / "default" / "1" / "aa" / "aabbcc.png"
    cache_file.parent.mkdir(parents=True, exist_ok=True)
    cache_file.write_bytes(png(400, 300, (255, 0, 0)))
    print(f"fixture={out} rows={rows} db={db} thumbs={thumbs} cache={cache_file}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
