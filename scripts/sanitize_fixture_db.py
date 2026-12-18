#!/usr/bin/env python3
"""Sandbox a lap-core fixture DB: copy, rewrite absolute paths under a /tmp root, verify containment.

Usage:
  uv run python3 scripts/sanitize_fixture_db.py SOURCE DEST --root /tmp/lap-rune-fixture-...
  uv run python3 scripts/sanitize_fixture_db.py --check-only DB --root /tmp/...
Optional: --settings SOURCE_SETTINGS --settings-dest SANDBOX_SETTINGS (rewrites absolute JSON strings).
Exit 0 only when no path value remains outside the sandbox root.
"""
import argparse
import json
import os
import shutil
import sqlite3
import sys
from pathlib import Path

PATH_HINTS = ("path", "dir", "folder", "file", "library", "cache", "root", "dest", "source", "thumb")


def is_path_value(v: str) -> bool:
    return v.startswith("/") or v.startswith("file:///")


def rewrite_value(v: str, root: str) -> str:
    if v.startswith("file:///"):
        rest = v[len("file:///"):]
        return "file://" + root.rstrip("/") + "/fs/" + rest.lstrip("/")
    return root.rstrip("/") + "/fs/" + v.lstrip("/")


def table_columns(conn: sqlite3.Connection):
    tables = [r[0] for r in conn.execute(
        "SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%'"
    )]
    for t in tables:
        cols = [r[1] for r in conn.execute(f'PRAGMA table_info("{t}")')]
        yield t, cols


def scan_outside(conn: sqlite3.Connection, root: str):
    root = root.rstrip("/")
    offenders = []
    for table, cols in table_columns(conn):
        for col in cols:
            try:
                rows = conn.execute(
                    f'SELECT rowid, "{col}" FROM "{table}" WHERE "{col}" IS NOT NULL'
                ).fetchall()
            except sqlite3.DatabaseError:
                continue
            for rowid, val in rows:
                if isinstance(val, str) and is_path_value(val):
                    if not (val.startswith(root + "/") or val == root or val.startswith("file://" + root + "/")):
                        offenders.append((table, col, rowid, val))
                if isinstance(val, str) and ("/Volumes/" in val or "/Users/" in val):
                    if root not in val:
                        offenders.append((table, col, rowid, val))
                elif isinstance(val, str) and "/" in val and not is_path_value(val):
                    # Catch embedded absolute paths outside the sandbox root.
                    import re
                    for m in re.finditer(r'(?:file://)?/(?:Volumes|Users|private|Applications)/[^"\'\s:]+', val):
                        hit = m.group(0)
                        if not hit.startswith(root) and root not in hit:
                            offenders.append((table, col, rowid, val))
                            break
    return offenders


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("source", nargs="?")
    ap.add_argument("dest", nargs="?")
    ap.add_argument("--root", required=True)
    ap.add_argument("--check-only", action="store_true")
    ap.add_argument("--settings")
    ap.add_argument("--settings-dest")
    args = ap.parse_args()

    root = os.path.realpath(args.root)
    if not (root == "/tmp" or root.startswith("/tmp/") or root.startswith("/private/tmp/")):
        print(f"SANITIZE FAIL: sandbox root must be under /tmp (got {root})", file=sys.stderr)
        return 1
    os.makedirs(root + "/fs", exist_ok=True)

    if args.check_only:
        if not args.source:
            ap.error("--check-only needs DB path")
        conn = sqlite3.connect(f"file:{args.source}?mode=ro", uri=True)
        offenders = scan_outside(conn, root)
        conn.close()
        if offenders:
            print(f"SANITIZE FAIL: {len(offenders)} outside path(s); first={offenders[0]}", file=sys.stderr)
            return 1
        print(f"SANITIZE PASS check-only root={root}")
        return 0

    if not args.source or not args.dest:
        ap.error("SOURCE DEST required")
    dest = os.path.abspath(args.dest)
    if not (dest.startswith("/tmp/") or dest.startswith("/private/tmp/")):
        print(f"SANITIZE FAIL: dest must be under /tmp (got {dest})", file=sys.stderr)
        return 1
    shutil.copy2(args.source, dest)
    conn = sqlite3.connect(dest)
    rewritten = 0
    for table, cols in table_columns(conn):
        for col in cols:
            try:
                rows = conn.execute(
                    f'SELECT rowid, "{col}" FROM "{table}" WHERE "{col}" IS NOT NULL'
                ).fetchall()
            except sqlite3.DatabaseError:
                continue
            for rowid, val in rows:
                if not isinstance(val, str):
                    continue
                new_val = None
                if is_path_value(val) and not val.startswith(root + "/"):
                    new_val = rewrite_value(val, root)
                elif "/Volumes/" in val or "/Users/" in val:
                    # Fingerprints/meta blobs may embed absolute paths; rewrite every occurrence.
                    new_val = val.replace("/Volumes/", root.rstrip("/") + "/fs/Volumes/").replace(
                        "/Users/", root.rstrip("/") + "/fs/Users/"
                    )
                if new_val is not None and new_val != val:
                    conn.execute(
                        f'UPDATE "{table}" SET "{col}"=? WHERE rowid=?',
                        (new_val, rowid),
                    )
                    rewritten += 1
    conn.commit()
    offenders = scan_outside(conn, root)
    conn.close()
    if offenders:
        print(f"SANITIZE FAIL: {len(offenders)} outside path(s) after rewrite; first={offenders[0]}", file=sys.stderr)
        return 1
    if args.settings:
        src = Path(args.settings)
        dst = Path(args.settings_dest or (root + "/settings.json"))
        data = json.loads(src.read_text()) if src.exists() else {}
        for k, v in list(data.items()):
            if isinstance(v, str) and is_path_value(v):
                data[k] = rewrite_value(v, root)
        dst.parent.mkdir(parents=True, exist_ok=True)
        dst.write_text(json.dumps(data))
        for v in data.values():
            if isinstance(v, str) and is_path_value(v) and not v.startswith(root):
                print(f"SANITIZE FAIL: settings path outside root: {v}", file=sys.stderr)
                return 1
    print(f"SANITIZE PASS dest={dest} root={root} rewritten={rewritten} outside=0")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
