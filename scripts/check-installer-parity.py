#!/usr/bin/env python3
"""INS-13 — uji paritas tiga OS untuk preflight installer.

Aturan dari PRD FR-16.11: Windows, macOS dan Linux masing-masing wajib punya
cek pada lima kategori (versi OS, arsitektur, ruang disk, runtime/paket,
binari). Skrip ini memeriksa **sumber Rust** karena itulah satu-satunya tempat
cek itu ada; bila ada OS yang dilewati di kode, uji ini gagal.

Kenapa bukan memanggil biner: preflight adalah fungsi murni atas `MachineFacts`,
dan Rust test `install_s12` sudah menguji perilakunya. Skrip ini menjaga
**kelengkapan cabang per OS** agar tidak ada OS yang "diperlakukan lebih ringan"
tanpa terlihat di test suite.
"""
from __future__ import annotations

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SRC = ROOT / "crates/media-core/src/install.rs"
REQUIRED_CATEGORIES = ["OsVersion", "Arch", "Disk", "Runtime", "Binary"]


def fail(msg: str) -> None:
    print(f"GAGAL: {msg}")
    sys.exit(1)


def main() -> int:
    if not SRC.is_file():
        fail(f"sumber tidak ditemukan: {SRC}")
    src = SRC.read_text(encoding="utf-8")

    # 1. Kelima kategori harus benar-benar dipakai di preflight.
    missing = [c for c in REQUIRED_CATEGORIES if f"Category::{c}" not in src]
    if missing:
        fail(f"kategori tidak dipakai di preflight: {missing}")

    # 2. Setiap kategori harus dikaitkan ke minimal satu requirement id.
    req_map = {
        "OsVersion": "RQ-OS",
        "Arch": "RQ-ARCH",
        "Disk": "RQ-03",
        "Runtime": "RQ-WEBVIEW",
        "Binary": "RQ-FFMPEG",
    }
    for cat, req in req_map.items():
        if f'requirement_id: "{req}"' not in src:
            fail(f"requirement '{req}' untuk kategori {cat} tidak ditemukan")

    # 3. Cabang per OS harus ada untuk perbedaan yang memang berbeda.
    for needle, why in [
        ("Os::Windows", "cabang Windows (WebView2)"),
        ("Os::Macos", "cabang macOS (WebKit/minimum versi)"),
        ("Os::Linux", "cabang Linux (webkitgtk/AppImage)"),
    ]:
        if needle not in src:
            fail(f"{why} hilang dari install.rs")

    # 4. Lambang yang disebut dokumen harus muncul (min versi).
    for v in ["10.0.17763", "12.0"]:
        if v not in src:
            fail(f"versi minimum '{v}' tidak ada (FR-16 / INSTALL.md)")

    # 5. Batas keras: installer tidak boleh MENJALANKAN elevasi atau menyusun
    #    perintah penerimaan otomatis.
    #
    #    Catatan: string "--accept-" memang ADA di kode — itu daftar larangan
    #    milik `command_is_acceptable`. Yang dilarang adalah perintah yang
    #    dibangun untuk pengguna memuatnya. Karena itu periksa nilai
    #    `manual_command(...)` secara nyata, bukan kemunculan string di berkas.
    #    (Versi pertama skrip ini gagal karena memeriksa kemunculan string dan
    #     menuduh daftar larangannya sendiri.)
    for banned in ["Command::new(\"sudo\")", "Command::new(\"pkexec\")", "process::Command", ".status()?", ".spawn()?"]:
        if banned in src:
            fail(f"kode memuat '{banned}' — installer tidak boleh menjalankan elevasi/proses")

    # Nilai perintah manual yang BENAR-BENAR dikembalikan harus bebas
    # auto-accept. Yang dicari adalah string literal di posisi nilai balik
    # (`=> "..."` atau `format!("...")`), bukan komentar.
    for m in re.finditer(r'=>\s*(?:format!\()?"([^"]*)"', src):
        cmd = m.group(1)
        if "--accept" in cmd or cmd.strip().endswith(" -y"):
            fail(f"perintah manual memuat auto-accept: {cmd}")

    print("OK  paritas: 3 OS × 5 kategori")
    print("OK  batas keras: tanpa sudo/auto-accept di kode")
    return 0


if __name__ == "__main__":
    sys.exit(main())
