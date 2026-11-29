#!/usr/bin/env python3
"""Uji tautan internal dokumen & rujukan silang yang bisa basi.

Tiga kelas kesalahan yang tidak terlihat saat membaca dokumen:
  1. tautan markdown ke file yang tidak ada  (docs/adr/ADR-021.md)
  2. kutipan sumber riset `[n]` tanpa entri di RESEARCH.md  (atau sebaliknya)
  3. rujukan ADR di luar rentang file yang ada

Pemakaian: python3 docs/tests/check_links.py
"""
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, "..", ".."))


def md_files():
    for base, dirs, files in os.walk(ROOT):
        dirs[:] = [d for d in dirs if d not in (".git", "node_modules", "mockups")]
        for f in files:
            if f.endswith(".md"):
                yield os.path.join(base, f)


def main() -> int:
    problems = []
    files = list(md_files())
    for path in files:
        body = open(path, encoding="utf-8").read()
        for target in re.findall(r"\]\(([^)#]+?)(?:#[^)]*)?\)", body):
            if target.startswith(("http://", "https://", "mailto:")):
                continue
            resolved = os.path.normpath(os.path.join(os.path.dirname(path), target))
            if not os.path.exists(resolved):
                problems.append(f"{os.path.relpath(path, ROOT)}: tautan mati -> {target}")

    # Sumber riset [n]
    research = os.path.join(ROOT, "docs", "RESEARCH.md")
    listed = set(re.findall(r"^\[(\d+)\]", open(research, encoding="utf-8").read(), re.M))
    cited = set()
    for path in files:
        body = open(path, encoding="utf-8").read()
        cited |= set(re.findall(r"(?<![\w\[])\[(\d{1,2})\](?!\()", body))
    orphan = sorted(cited - listed, key=int)
    unused = sorted(listed - cited, key=int)
    if orphan:
        problems.append(f"sumber dikutip tetapi tidak ada di RESEARCH: {orphan}")
    if unused:
        problems.append(f"sumber terdaftar tetapi tidak pernah dikutip: {unused}")

    # Rujukan ADR
    adr_dir = os.path.join(ROOT, "docs", "adr")
    have = {int(n) for n in re.findall(r"ADR-(\d{3})", " ".join(os.listdir(adr_dir)))}
    for path in files:
        body = open(path, encoding="utf-8").read()
        for num in re.findall(r"ADR-(\d{3})", body):
            if int(num) not in have:
                problems.append(f"{os.path.relpath(path, ROOT)}: ADR-{num} tidak ada")

    # Angka dokumen yang bisa basi: ADR count & rule count.
    adr_n = len([f for f in os.listdir(os.path.join(ROOT, "docs", "adr")) if f.endswith(".md")])
    readme = open(os.path.join(ROOT, "README.md"), encoding="utf-8").read()
    for claimed in re.findall(r"(\d+) ADR", readme):
        if int(claimed) != adr_n:
            problems.append(f"README.md menyebut {claimed} ADR, file sebenarnya {adr_n}")

    # Rule count: seed vs COMPLIANCE.md
    import sqlite3
    con = sqlite3.connect(":memory:")
    for name in ("schema.sql", "seed.sql"):
        con.executescript(open(os.path.join(ROOT, "db", name), encoding="utf-8").read())
    rule_n = con.execute("SELECT COUNT(*) FROM compliance_rule").fetchone()[0]
    for claimed in re.findall(r"\*\*(\d+) rule", readme):
        if int(claimed) != rule_n:
            problems.append(f"README.md menyebut {claimed} rule, seed berisi {rule_n}")

    if problems:
        for p in problems:
            print(f"FAIL  {p}")
        print(f"{len(problems)} masalah")
        print("HASIL: GAGAL")
        return 1
    print(f"PASS  {len(files)} dokumen, semua tautan & rujukan valid")
    print("HASIL: LULUS")
    return 0


if __name__ == "__main__":
    sys.exit(main())
