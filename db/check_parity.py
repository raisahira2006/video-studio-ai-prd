#!/usr/bin/env python3
"""Uji paritas requirement instalasi antar-OS (FR-16.11).

Memperbaiki kelemahan versi sebelumnya: kategori diambil juga dari baris
`platform = 'all'`, sehingga sebuah OS bisa "lulus" tanpa satu pun cek miliknya
sendiri. Sekarang ada dua laporan:

  OWN      — cek yang benar-benar milik OS itu (gerbang LULUS/GAGAL)
  BERLAKU  — cek yang berlaku di OS itu (own + 'all'), untuk konteks

Setiap OS wajib punya baris `os_version` miliknya sendiri (versi minimum berbeda
tiap OS) dan minimal 2 baris miliknya sendiri. Cek arch/disk/binary boleh turun
dari baris 'all' — itu memang berlaku universal — tetapi harus wajib.

Pemakaian:  python3 db/check_parity.py [-v]
"""
import os
import sqlite3
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
OSES = ("windows", "macos", "linux")
VERBOSE = "-v" in sys.argv

# Wajib punya baris MILIK SENDIRI (bukan 'all'): versi minimum OS selalu khas.
MUST_OWN = ["os_version"]
# Wajib berlaku (boleh dari 'all'), karena universal.
MUST_APPLY = ["os_version", "arch", "disk", "binary"]


def load():
    con = sqlite3.connect(":memory:")
    con.execute("PRAGMA foreign_keys=ON")
    for name in ("schema.sql", "seed.sql"):
        with open(os.path.join(HERE, name), encoding="utf-8") as fh:
            con.executescript(fh.read())
    return con


def main() -> int:
    con = load()
    rows = con.execute("SELECT platform, check_kind, is_required FROM requirement").fetchall()
    ok = True
    counts = {}
    for platform in OSES:
        own_all = {k for p, k, _ in rows if p == platform}
        applies = {k for p, k, req in rows if p in (platform, "all") and req == 1}
        own_req = {k for p, k, req in rows if p == platform and req == 1}
        counts[platform] = sum(1 for p, _, _ in rows if p == platform)

        missing_own = [k for k in MUST_OWN if k not in own_req]
        missing_apply = [k for k in MUST_APPLY if k not in applies]
        thin = len(own_all) < 2
        state = "PASS" if not (missing_own or missing_apply or thin) else "FAIL"
        ok = ok and state == "PASS"

        print(f"{state}  {platform:8} milik_sendiri={len(own_all)} berlaku={len(applies)}")
        if VERBOSE:
            print(f"        own={sorted(own_all)}")
            print(f"        berlaku={sorted(applies)}")
        if missing_own:
            print(f"        kurang cek milik sendiri: {missing_own}")
        if missing_apply:
            print(f"        kurang cek wajib berlaku: {missing_apply}")
        if thin:
            print("        hanya < 2 baris milik sendiri — cek OS ini terlalu ringan")

    spread = max(counts.values()) - min(counts.values())
    balance = "PASS" if spread <= 2 else "WARN"
    print(f"{balance}  jumlah baris per OS: {counts} (selisih {spread})")

    total = con.execute("SELECT COUNT(*) FROM requirement").fetchone()[0]
    univ = con.execute("SELECT COUNT(*) FROM requirement WHERE platform='all'").fetchone()[0]
    print(f"     total requirement: {total} (universal 'all': {univ})")
    print("HASIL:", "LULUS" if ok else "GAGAL")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
