#!/usr/bin/env python3
"""Uji traceability FR → QA.

Celah yang ditangkap skrip ini sebelumnya tidak terlihat siapa pun: QA.md v1.1
mencakup hanya 69 dari 116 FR, dan seluruh paket FR-13 serta loop adaptif FR-14
tidak punya satu pun uji — padahal keduanya disebut di DoD.

Aturan: setiap `FR-xx.y` di docs/PRD.md harus muncul di docs/QA.md, baik
sebagai baris tunggal (`FR-03.1`) maupun bagian dari rentang (`FR-16.1–16.3`).

Pemakaian: python3 docs/tests/check_traceability.py [-v]
"""
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
DOCS = os.path.dirname(HERE)
VERBOSE = "-v" in sys.argv


def main() -> int:
    prd = open(os.path.join(DOCS, "PRD.md"), encoding="utf-8").read()
    qa = open(os.path.join(DOCS, "QA.md"), encoding="utf-8").read()

    declared = []
    for line in prd.splitlines():
        m = re.match(r"\|\s*(FR-\d{2}\.\d+)\s*\|", line)
        if m:
            declared.append(m.group(1))

    covered = set(re.findall(r"FR-\d{2}\.\d+", qa))
    for a, b, c in re.findall(r"(\d{2})\.(\d+)\s*[–-]\s*\d{2}\.(\d+)", qa):
        for i in range(int(b), int(c) + 1):
            covered.add(f"FR-{a}.{i}")

    missing = [f for f in declared if f not in covered]
    dupes = sorted({f for f in declared if declared.count(f) > 1})

    if VERBOSE:
        print(f"FR di PRD: {len(declared)} (unik {len(set(declared))})")
        print(f"FR tercakup di QA: {len(set(declared) & covered)}")
    if dupes:
        print(f"PERINGATAN  FR didefinisikan ganda di PRD: {dupes}")
    if missing:
        print(f"FAIL  {len(missing)} FR tanpa uji di QA.md:")
        for f in missing:
            print(f"      - {f}")
        print("HASIL: GAGAL")
        return 1
    print(f"PASS  {len(set(declared))}/{len(set(declared))} FR punya uji")
    print("HASIL: LULUS")
    return 0


if __name__ == "__main__":
    sys.exit(main())
