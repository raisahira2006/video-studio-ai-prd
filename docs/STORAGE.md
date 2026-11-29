# STORAGE.md — Storage & Filesystem Schema
**Versi:** 1.1 · Turunan dari [DECISIONS.md](DECISIONS.md) D2/D9/D12 · ADR-012

Database menyimpan **metadata** ([DATABASE.md](DATABASE.md)); dokumen ini mengatur **file di disk**: tata letak, penamaan, siklus hidup, integritas, backup, dan migrasi.

## 1. Struktur root

```
<AppDataDir>/                       (Win: %APPDATA%\space.<org>.videostudio
                                     macOS: ~/Library/Application Support/space.<org>.videostudio
                                     Linux: ~/.local/share/video-studio)
├── app.db                          SQLite (WAL: app.db-wal, app.db-shm)
├── app.db.backup                   snapshot harian (rotasi 7)
├── config/
│   ├── settings.json               tema, bahasa, telemetri opt-in
│   ├── catalogs/<provider>.json    katalog model (bisa diganti tanpa rilis)
│   └── compliance/ruleset-<ver>/   ruleset JSON bertanda tangan + signature
├── assets/                         CONTENT-ADDRESSED (read-mostly)
│   └── <sha[0:2]>/<sha256>.<ext>
│       └── <sha256>.json           sidecar metadata turunan (probe, prompt, seed)
├── media/                          LIBRARY pengguna (boleh dipindah)
│   ├── <workspace-slug>/
│   │   ├── projects/<project-id>/
│   │   │   ├── project.json        ekspor portabel (tanpa key, referensi asset)
│   │   │   ├── script/v<N>.md
│   │   │   ├── renders/<job-id>/
│   │   │   │   ├── shot-000.mp4
│   │   │   │   ├── shot-001.mp4
│   │   │   │   ├── audio/mix.wav
│   │   │   │   ├── subs/final.srt
│   │   │   │   └── final-<variant>.mp4
│   │   │   └── exports/<platform>-<aspect>-<timestamp>.mp4
│   │   └── brand/                  logo, font, warna (asset juga terdaftar di DB)
├── cache/
│   ├── frames/<job-id>/<shot>/     frame PNG sementara (dihapus setelah assembly)
│   ├── thumbs/<sha>.jpg
│   └── providers/                  respons JSON mentah (TTL 7 hari, untuk audit biaya)
├── scenes/
│   ├── three/<scene-id>/index.ts   scene kode
│   └── blender/<scene-id>/scene.blend + render/
├── logs/
│   ├── app.log                     rotasi 10 MB × 5
│   └── jobs/<job-id>.log
└── secrets.ref                     HANYA referensi keychain, bukan key
```

## 2. Aturan penamaan & integritas asset

| Aspek | Aturan |
|---|---|
| Path | `assets/<2 huruf pertama sha256>/<sha256 penuh>.<ext>` |
| Hash | SHA-256 dihitung saat impor/download; diverifikasi ulang saat dibaca (opsional `--verify`) |
| Dedupe | File identik = path sama; DB boleh punya beberapa baris `asset` dengan `sha` sama untuk konteks berbeda (mis. lisensi berbeda) |
| Immutability | File asset **tidak pernah diubah**. Perubahan = asset baru |
| Ext | Mengikuti container: `mp4, webm, mov, png, jpg, webp, wav, mp3, flac, srt, tsx, json` |
| Sidecar | `<sha256>.json`: `{probe:{w,h,fps,dur}, generated:{provider,model,prompt,seed}, license, watermark}` |
| Watermark | Dideteksi saat impor (manual flag, OCR opsional); menggerakkan SH-08/TT-09 |

## 3. Siklus hidup & garbage collection

```mermaid
flowchart LR
    A[Impor/Generate] --> B[Hash + tulis assets/]
    B --> C[INSERT asset]
    C --> D[Dipakai: INSERT asset_usage]
    D -->|dihapus dari proyek| E[DELETE asset_usage]
    E --> F{Ada usage lain?}
    F -- ya --> G[Tetap disimpan]
    F -- tidak --> H[Kandidat GC: umur > 30 hari]
    H --> I[Konfirmasi pengguna + laporan ruang]
    I --> J[Hapus file + row]
```

Aturan GC:
- **Tidak pernah otomatis menghapus** asset yang punya `asset_usage`.
- Kandidat = `source_kind` apa pun, tidak dipakai, umur > `gc_ttl_days` (default 30), bukan bagian dari ekspor terakhir.
- Cache frame dihapus otomatis setelah job selesai; cache provider TTL 7 hari.
- Laporan GC: jumlah file, ukuran, daftar yang akan dihapus → konfirmasi eksplisit.

## 4. Penempatan & relokasi library

- Library default di `media/`; pengguna bisa menunjuk folder lain (external drive) — `app_settings['library_root']`.
- Pindah library = copy + verifikasi hash + update path di DB (atomik setelah verifikasi).
- Bila drive tidak tersedia saat start: mode **read-only offline** — UI menandai asset hilang, render diblokir, data proyek tidak dihapus.

## 5. Kuota & perkiraan ukuran

| Item | Perkiraan |
|---|---|
| 1 menit 1080p H.264 (8 Mbps) | ~60 MB |
| 1 shot 6 detik 720p | ~6–9 MB |
| Frame cache 30 fps 1080p (sementara) | ~1.5 MB/frame → dihapus per shot |
| Proyek Shopee (5 shot, 45 s) | ~150 MB workdir |
| 100 proyek aktif | ~15–30 GB |
| DB metadata | < 50 MB |

UI menampilkan pemakaian disk: `assets/`, `media/<ws>`, `cache/`.

## 6. Backup & restore (dijalankan, bukan sekadar ditulis)

| Jenis | Isi | Frekuensi | Verifikasi |
|---|---|---|---|
| DB snapshot | `VACUUM INTO app.db.backup` | harian saat app ditutup | `PRAGMA integrity_check` |
| Proyek portabel | `project.json` + script + referensi asset + `manifest.json` berisi hash semua asset | manual / ekspor | hash cocok semua |
| Full backup | `app.db` + `assets/` + `media/` + `config/` | manual | restore ke mesin kedua |

Prosedur restore (wajib diuji di OPS.md):
1. Tutup app. 2. Salin folder backup. 3. `PRAGMA integrity_check`. 4. Buka app → reindex asset (`sha` → path). 5. Buka proyek sampel, render 1 shot.

## 7. Ekspor portabel

`exports/project-<id>.zip`:
```
project.json          schema_version, workspace, kategori, varian, setelan
script/v1.md
assets.manifest.json  [{sha256, ext, role, license, ai_level, has_watermark}]
exports/*.mp4
compliance/check-<variant>.json + checklist.json
```
Aturan: **tidak berisi API key**; asset besar opsional (manifest saja = proyek ringan); impor meminta asset yang hilang.

## 8. Keamanan penyimpanan

- Permission direktori: `0700` (Linux/macOS); Windows: ACL pengguna.
- Tidak ada key di `config/`, `logs/`, atau ekspor — unit test memindai regex `sk-`/`AIza`/token provider.
- Log dirotasi dan **diredaksi**: header `Authorization` diganti `***`.
- Scene Three.js adalah kode → dieksekusi di sandbox tanpa akses `fs`/network kecuali diizinkan.

## 9. Strategi encoding & ruang

| Kegunaan | Codec/Container | Catatan |
|---|---|---|
| Shot intermediate | H.264 high, CRF 18, AAC 192k | cepat, kualitas didukung regenerasi |
| Preview | proxy 540p | dibuat lazy, dihapus saat tidak dipakai |
| Final export | H.264 + AAC, bitrate per preset platform | OpenH264/hardware (ADR-004) |
| Frame cache animasi | PNG | hapus setelah assembly |
| ProRes (opsional) | hanya untuk hand-off eksternal (macOS) | besar, tidak default |
