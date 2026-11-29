# OPS.md — Build, Rilis, Backup & Runbook
**Versi:** 1.1 · Turunan dari [STORAGE.md](STORAGE.md) §6 · [SECURITY.md](SECURITY.md) · ADR-004

## 1. Prasyarat build

| Komponen | Versi |
|---|---|
| Node.js | 22 LTS |
| Rust | stable (edition 2021), `rust-toolchain.toml` dipin |
| Tauri CLI | 2.13+ |
| FFmpeg build | LGPL-2.1+ tanpa `--enable-gpl` (dipin per target triple) |
| OpenH264 | versi dipin, checksum terverifikasi |
| Playwright Chromium | dipin, diunduh saat build renderer |

## 2. Gate build (gagal = build berhenti)

```
1. ffmpeg -version | grep -q "--enable-gpl"      → GAGAL
2. ffmpeg -version | grep -q "LGPL"              → WAJIB ada
3. daftar filter/encoder wajib ada (ass, aac, h264 via openh264)
4. npm ci && cargo build --release
5. cargo audit && npm audit --audit-level=high
6. grep -r "(sk-[A-Za-z0-9]{20,}|AIza[0-9A-Za-z_-]{35})" → 0 temuan
7. tauri build per target
```

## 2b. Pemeriksaan sebelum instalasi (gerbang A & B)

Detail lengkap di [INSTALL.md](INSTALL.md). Ringkas untuk rilis:

| Gerbang | Implementasi | Kegagalan |
|---|---|---|
| A — installer | `src-tauri/windows/hooks.nsh` (`NSIS_HOOK_PREINSTALL`) untuk Windows; skrip pra-instal macOS/Linux; `.deb` mendeklarasikan `Depends` | hentikan sebelum menyalin file |
| B — first run | `preflight.run` (Rust) → FFmpeg LGPL, encoder, Blender opsional, folder library, wizard API key | fitur terkait dinonaktifkan dengan banner |

**Wajib di CI:** uji INS-01..INS-10 pada mesin bersih (VM tanpa WebView2 / tanpa ffmpeg) — lihat [QA.md](QA.md).

## 3. Target & artefak

| OS | Artefak | Catatan |
|---|---|---|
| Windows 10/11 x64/arm64 | `.msi`, `.exe` (NSIS) | Authenticode |
| macOS 13+ arm64/x64 | `.dmg`, `.app` | notarization + hardened runtime |
| Linux x86_64/arm64 | `.AppImage`, `.deb` | libwebkit2gtk-4.1 |

Sidecar diberi nama `<bin>-<target-triple>` (ADR-001). `chmod +x` saat build.

## 4. Rilis

1. Bump versi (semver) di `package.json`, `Cargo.toml`, `tauri.conf.json`.
2. CI: uji → build matriks → tanda tangan → GitHub Release (checksum + notes).
3. Notis pihak ketiga & sumber LGPL (tautan arsip sumber) dilampirkan.
4. Announce perubahan ruleset kepatuhan (jika ada).

## 5. Backup pengguna (dua jalur)

| Jalur | Cara | Frekuensi |
|---|---|---|
| Otomatis | snapshot DB `VACUUM INTO` saat app ditutup + rotasi 7 | harian |
| Manual | Ekspor proyek zip (STORAGE §7) | per milestone |
| Full | salin folder AppData + library | mingguan |

## 6. Runbook (masalah umum)

| Gejala | Diagnosis | Tindakan |
|---|---|---|
| Render "provider auth failed" | key dicabut/kedaluwarsa | `Settings → Provider → Uji`; perbarui key |
| "Rate limited" berulang | kuota/tier provider | Turunkan concurrency, jadwal ulang, ganti model |
| Video tanpa suara | audio track hilang setelah concat | Periksa `final.mp4` dengan ffprobe; jalankan ulang assembly unit |
| Subtitle tidak muncul | filter `ass` tidak tersedia di FFmpeg build | Periksa gate build; pasang build lengkap |
| Export H.264 gagal di Linux | OpenH264 tidak ditemukan | Periksa `openh264` terpasang; fallback hardware |
| Apa pun "database is locked" | proses lain membuka DB | Tutup instance ganda; WAL recovery otomatis |
| Blender tidak terdeteksi | path tidak ada | Set path manual di Settings → 3D |
| Shopee menempel label AI | deteksi otomatis | Ajukan banding; simpan metadata produksi |
| Video diblokir preflight | temuan `error` | Buka Compliance Panel → Perbaiki |

## 7. Observabilitas lokal

- Log terstruktur JSON, rotasi 10 MB ×5, redaksi key.
- `Help → Diagnostics` menghasilkan zip: versi app, probe encoder, status provider (tanpa key), 100 baris log terakhir.
- Tidak ada pengiriman telemetri otomatis.

## 8. Dukungan versi

| Versi | Dukungan |
|---|---|
| v1.0.x | bugfix + ruleset |
| v1.1.x | timeline minimal, multi-user lokal |
| v2.x | model lokal, upload API |

Ruleset kepatuhan dapat diperbarui di luar siklus rilis aplikasi (file JSON berversi).
