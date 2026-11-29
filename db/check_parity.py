#!/usr/bin/env python3
"""Uji paritas requirement instalasi antar-OS (FR-16.11).

Menjalankan schema.sql + seed.sql ke memori, lalu memastikan setiap OS punya
cek pada kategori inti. Keluar dengan kode 1 bila ada OS yang tertinggal.

Pemakaian:  python3 db/check_parity.py
"""
import os
import sqlite3
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
CORE = ["os_version", "arch", "disk", "binary"]          # wajib semua OS
PKG_OPTIONAL_FOR = {"macos"}                             # WKWebView = bagian OS


def load():
    con = sqlite3.connect(":memory:")
    con.execute("PRAGMA foreign_keys=ON")
    for name in ("schema.sql", "seed.sql"):
        with open(os.path.join(HERE, name), encoding="utf-8") as fh:
            con.executescript(fh.read())
    return con


def main() -> int:
    con = load()
    rows = con.execute("SELECT platform, check_kind FROM requirement").fetchall()
    ok = True
    counts = {}
    for platform in ("windows", "macos", "linux"):
        have = {kind for p, kind in rows if p in (platform, "all")}
        need = list(CORE)
        if platform not in PKG_OPTIONAL_FOR:
            need.append("package")
        missing = [k for k in need if k not in have]
        counts[platform] = sum(1 for p, _ in rows if p == platform)
        state = "PASS" if not missing else "FAIL"
        print(f"{state}  {platform:8} kategori={len(have)}"
              + (f"  kurang={missing}" if missing else ""))
        ok = ok and not missing

    spread = max(counts.values()) - min(counts.values())
    balance = "PASS" if spread <= 1 else "FAIL"
    print(f"{balance}  keseimbangan jumlah per OS: {counts} (selisih {spread})")
    ok = ok and spread <= 1

    total = con.execute("SELECT COUNT(*) FROM requirement").fetchone()[0]
    print(f"     total requirement: {total}")
    print("HASIL:", "LULUS" if ok else "GAGAL")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
