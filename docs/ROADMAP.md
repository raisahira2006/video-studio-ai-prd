# ROADMAP.md — Versi & Metrik Gerbang
**Versi:** 1.1 · Turunan dari [PRD.md](PRD.md) §4 · [DECISIONS.md](DECISIONS.md)

Setiap versi punya **metrik gerbang**: versi berikutnya tidak dimulai sebelum metrik ini terpenuhi. Ini mencegah rilis terasa "sudah fitur" tetapi belum terpakai dengan benar.

## v1.0 — Alur inti & kepatuhan (target: 10 minggu)

**Cakupan:** provider & model per task, 3 kategori (Short/Long/Shopee Affiliate), asset library, template, script + approval gate, render deterministik per shot, compliance checker 5 platform, wizard & kanban, workspace multi-brand, animasi Three.js + Blender MCP, biaya & ledger.

| Gerbang | Metrik | Ambang |
|---|---|---|
| G-1.1 | 5 pengguna pilot menyelesaikan 1 short end-to-end tanpa bantuan | ≥ 4 dari 5 |
| G-1.2 | Render dengan blokir kepatuhan yang lolos ke publikasi | 0 |
| G-1.3 | Median selisih estimasi vs aktual | ≤ 15% |
| G-1.4 | Crash per sesi render | ≤ 1 |
| G-1.5 | Waktu produksi short (6 shot, provider siap) | ≤ 12 menit |

## v1.1 — Kontrol produksi (target: +6 minggu)

- Timeline minimal: trim, swap shot, ubah durasi, caption style.
- Multi-user lokal (Owner/Editor/Viewer, `RBAC.md`).
- Riwayat versi script berdampingan (diff).
- Preset platform & template komunitas (impor/ekspor).
- Linter klaim lebih pintar (kategori produk).

**Gerbang:** 30% proyek diedit di timeline sebelum ekspor; RBAC-01..05 lulus.

## v1.2 — Publikasi (target: +8 minggu)

- Integrasi API resmi untuk platform yang mengizinkan (mulai dari yang punya API stabil).
- **Upload Shopee Video menunggu kebijakan API resmi** (O1).
- Jadwal & antrean posting, penanda status publikasi.

**Gerbang:** 1 platform terintegrasi penuh; 0 pelanggaran ToS yang dilaporkan.

## v2.0 — Lokal & skala (target: kuartal berikut)

- Model video/gambar lokal (ComfyUI/GGUF) sehingga 0 biaya API.
- Render terdistribusi di LAN (opsional).
- Pustaka musik berlisensi bawaan (O5 keputusan).
- Plugin/extension untuk template & adapter.

**Gerbang:** render 30 s lokal berhasil pada GPU 8 GB; biaya variabel per video < $0.10.

## Aturan roadmap

- Fitur yang aturannya belum stabil (upload otomatis, deteksi watermark otomatis) **tidak** masuk roadmap sebelum keputusan di `DECISIONS.md` O1–O6 diambil.
- Setiap versi wajib memperbarui ruleset kepatuhan dan menambah uji regresi aturan.
