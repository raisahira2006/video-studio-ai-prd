#!/usr/bin/env python3
"""Verifikasi provenance build FFmpeg (ADR-004 + keputusan distribusi).

Menulis/memeriksa `provenance.json` di samping biner hasil `build-ffmpeg-lgpl.sh`.
Dipisah dari bash supaya parsing output ffmpeg bisa diuji dan tidak bergantung
pada awk/sed.

Pemakaian:
    python3 scripts/ffmpeg_provenance.py write  <bin_dir> <source_tarball> [configure...]
    python3 scripts/ffmpeg_provenance.py verify <bin_dir>
"""
import hashlib
import json
import os
import subprocess
import sys

FORBIDDEN = ("--enable-gpl", "--enable-nonfree", "--enable-libx264",
             "--enable-libx264rgb", "--enable-libx265", "--enable-libfdk-aac")
REQUIRED = ("--disable-gpl", "--disable-nonfree")


def sha256_file(path: str) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as fh:
        for chunk in iter(lambda: fh.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def read_configuration(ffmpeg: str) -> str:
    """Gabungkan blok `configuration:` (argumen ada di baris-baris berikutnya)."""
    out = subprocess.run([ffmpeg, "-hide_banner", "-buildconf"],
                         capture_output=True, text=True, timeout=60)
    if out.returncode != 0:
        raise SystemExit(f"GAGAL: `-buildconf` exit {out.returncode}: {out.stderr[:200]}")
    # ffmpeg mencetak header ini ke stderr, argumennya ke stdout; gabungkan.
    parts, on = [], False
    text = out.stdout + "\n" + out.stderr
    for line in text.splitlines():
        stripped = line.strip()
        if stripped.startswith("configuration:"):
            on = True
            parts.append(stripped[len("configuration:"):].strip())
        elif on and line[:1] == " ":
            parts.append(line.strip())
        elif on:
            break
    conf = " ".join(p for p in parts if p)
    if not conf:
        raise SystemExit("GAGAL: output tidak memuat blok configuration")
    return conf


def check_config(conf: str) -> list[str]:
    toks = set(conf.split())
    problems = [f"memuat {t}" for t in FORBIDDEN if t in toks]
    problems += [f"tidak memuat {t}" for t in REQUIRED if t not in toks]
    return problems


def main(argv: list[str]) -> int:
    if len(argv) < 2:
        print(__doc__)
        return 2
    cmd, out_dir = argv[0], argv[1]
    ffmpeg = os.path.join(out_dir, "ffmpeg")
    if not os.path.isfile(ffmpeg):
        print(f"GAGAL: {ffmpeg} tidak ada")
        return 1
    conf = read_configuration(ffmpeg)
    problems = check_config(conf)
    if problems:
        print("GAGAL: konfigurasi melanggar ADR-004: " + "; ".join(problems))
        return 1

    if cmd == "write":
        if len(argv) < 3:
            print("GAGAL: butuh path tarball sumber")
            return 2
        tarball = argv[2]
        version = os.path.basename(tarball).removeprefix("ffmpeg-").removesuffix(".tar.xz")
        rec = {
            "source_version": f"ffmpeg-{version}",
            "source_url": f"https://ffmpeg.org/releases/{os.path.basename(tarball)}",
            "source_sha256": sha256_file(tarball),
            "pipeline": "scripts/build-ffmpeg-lgpl.sh",
            "platform": f"{sys.platform}-{os.uname().machine if hasattr(os, 'uname') else 'unknown'}",
            "configure": conf,
            "binary_sha256": sha256_file(ffmpeg),
            "ffprobe_sha256": sha256_file(os.path.join(out_dir, "ffprobe")),
            # Jujur: reproducibility belum diuji; tidak diklaim.
            "reproducible_build_verified": False,
        }
        with open(os.path.join(out_dir, "provenance.json"), "w") as fh:
            json.dump(rec, fh, indent=2)
        print(f"OK   provenance: source={rec['source_version']} sha256={rec['source_sha256']}")
        print(f"OK   binary_sha256={rec['binary_sha256']}")
        return 0

    if cmd == "verify":
        path = os.path.join(out_dir, "provenance.json")
        if not os.path.isfile(path):
            print(f"GAGAL: {path} tidak ada (jalankan mode `write`)")
            return 1
        rec = json.load(open(path))
        actual = sha256_file(ffmpeg)
        if actual != rec.get("binary_sha256"):
            print(f"GAGAL: SHA-256 biner ({actual}) ≠ provenance ({rec.get('binary_sha256')})")
            return 1
        print(f"OK   provenance cocok: {rec['source_version']} sha256={rec['binary_sha256']}")
        return 0

    print(f"GAGAL: perintah tidak dikenal: {cmd}")
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
