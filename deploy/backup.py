#!/usr/bin/python3
"""Create private SQLite snapshots or restore an explicitly selected one."""
import argparse
import os
import sqlite3
import tempfile
from contextlib import closing
from datetime import datetime, timezone
from pathlib import Path


def copy_checked(source, target):
    with closing(sqlite3.connect(source.resolve().as_uri() + "?mode=ro", uri=True)) as src:
        with closing(sqlite3.connect(target)) as dst:
            src.backup(dst, pages=256)
            if dst.execute("PRAGMA integrity_check").fetchall() != [("ok",)]:
                raise ValueError("Invalid SQLite snapshot")
            if dst.execute("PRAGMA foreign_key_check").fetchone():
                raise ValueError("Invalid foreign keys")
            dst.execute("SELECT id FROM installation LIMIT 1").fetchone()


def snapshot(db, rotate=True):
    directory = db.parent / "backups"
    directory.mkdir(mode=0o700, exist_ok=True)
    name = datetime.now(timezone.utc).strftime("snapshot-%Y%m%dT%H%M%S%fZ.sqlite")
    with tempfile.TemporaryDirectory(dir=directory) as tmp:
        target = Path(tmp) / "copy"
        copy_checked(db, target)
        target.replace(directory / name)
    if rotate:
        for old in sorted(directory.glob("snapshot-????????T????????????Z.sqlite"))[:-14]:
            old.unlink()
    return directory / name


def main():
    os.umask(0o077)
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--db", type=Path, default=Path.home()/".local/share/devorchestrator/devorchestrator.sqlite")
    parser.add_argument("--restore", type=Path)
    parser.add_argument("--confirm-offline", action="store_true")
    args = parser.parse_args()
    db = args.db
    if not args.restore:
        print(snapshot(db))
        return
    if not args.confirm_offline:
        parser.error("Stop the service and pass --confirm-offline")
    if any(Path(str(db)+suffix).exists() for suffix in ("-wal", "-shm", "-journal")):
        parser.error("Check for a running database or uncheckpointed journal")
    with tempfile.TemporaryDirectory(dir=db.parent) as tmp:
        target = Path(tmp) / "verified"
        copy_checked(args.restore, target)
        if db.exists():
            print("Pre-restore snapshot", snapshot(db, rotate=False))
        target.replace(db)


if __name__ == "__main__":
    main()
