#!/usr/bin/env python3
"""Integritas skill: setiap artefak yang dijanjikan manifest/SKILL.md harus ada.

Versi sebelumnya hanya memeriksa "manifest.json bisa di-parse", sehingga
manifest bisa menunjuk `evals/x.json` dan SKILL.md bisa menunjuk
`references/y.md` yang tidak pernah ada — dan semuanya tetap "valid".

Pemakaian: python3 skills/check_skills.py [-v]
"""
import json
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
VERBOSE = "-v" in sys.argv


def main() -> int:
    skills = sorted(d for d in os.listdir(HERE)
                    if os.path.isdir(os.path.join(HERE, d)) and not d.startswith("_"))
    fails = []
    for name in skills:
        d = os.path.join(HERE, name)
        problems = []
        manifest = os.path.join(d, "manifest.json")
        skill = os.path.join(d, "SKILL.md")
        if not os.path.exists(manifest):
            problems.append("manifest.json tidak ada")
        if not os.path.exists(skill):
            problems.append("SKILL.md tidak ada")
        if problems:
            fails.append((name, problems))
            continue

        try:
            j = json.load(open(manifest, encoding="utf-8"))
        except json.JSONDecodeError as exc:
            fails.append((name, [f"manifest JSON tidak valid: {exc}"]))
            continue

        for required in ("id", "version", "task"):
            if required not in j:
                problems.append(f"manifest: field '{required}' tidak ada")
        if j.get("id") != name:
            problems.append(f"manifest id '{j.get('id')}' != nama folder '{name}'")

        for ev in j.get("evals", []):
            p = os.path.join(d, ev)
            if not os.path.exists(p):
                problems.append(f"eval hilang: {ev}")
            else:
                try:
                    json.load(open(p, encoding="utf-8"))
                except json.JSONDecodeError as exc:
                    problems.append(f"eval JSON rusak: {ev} ({exc})")

        body = open(skill, encoding="utf-8").read()
        for ref in re.findall(r"`(references/[^`]+)`", body):
            if not os.path.exists(os.path.join(d, ref)):
                problems.append(f"referensi hilang: {ref}")

        # Frontmatter minimal: name + description.
        fm = re.match(r"---\n(.*?)\n---", body, re.S)
        if not fm:
            problems.append("SKILL.md tanpa frontmatter YAML")
        else:
            for key in ("name", "description"):
                if not re.search(rf"^{key}:", fm.group(1), re.M):
                    problems.append(f"frontmatter: '{key}' tidak ada")

        if len(body.splitlines()) > 500:
            problems.append("SKILL.md > 500 baris")

        if problems:
            fails.append((name, problems))
        elif VERBOSE:
            print(f"PASS  {name:20} evals={len(j.get('evals', []))}")

    print("-" * 56)
    for name, problems in fails:
        print(f"FAIL  {name}")
        for p in problems:
            print(f"      - {p}")
    print(f"{len(skills) - len(fails)}/{len(skills)} skill utuh")
    print("HASIL:", "LULUS" if not fails else "GAGAL")
    return 0 if not fails else 1


if __name__ == "__main__":
    sys.exit(main())
