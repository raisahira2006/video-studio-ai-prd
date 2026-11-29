# QA.md — Rencana Pengujian & Definition of Done
**Versi:** 1.1 · Turunan dari [PRD.md](PRD.md) §13 · [COMPLIANCE.md](COMPLIANCE.md)

## 1. Piramida uji

| Lapis | Cakupan | Target |
|---|---|---|
| Unit (Rust `cargo test`, TS `vitest`) | adapter, queue, state machine, linter, ruleset evaluator | ≥ 80% baris pada media-core & compliance |
| Integrasi (SQLite nyata + fake provider) | FR-01..FR-11 end-to-end tanpa jaringan | semua kriteria penerimaan |
| Contract test provider | rekaman HTTP (VCR) per adapter | semua `ErrCode` |
| E2E UI (Playwright/Tauri driver) | wizard, kanban, editor, compliance panel | alur kritis per OS |
| Render determinisme | hash frame identik | 3 WebView × 2 backend (WebGL2, SwiftShader) |
| Manual/lapangan | uji naratif "Pengguna mengunggah video, lulus, lalu render tidak sinkron audio" - kanal masukan bug saat manual QA | min. 3 sesi |

## 2. Matriks traceability FR → uji

| FR | Uji utama |
|---|---|
| FR-01.2 | ONB-01: tanpa LLM tidak bisa lanjut |
| FR-01.4 | BUD-01: estimasi > batas → ditolak; BUD-02: owner bisa menaikkan |
| FR-02.1 | PRV-01: key masuk keychain, tidak di DB/log; PRV-02: uji gagal 401 tampil |
| FR-02.2/02.3 | PRV-03: katalog direfresh; PRV-04: model custom dipakai |
| FR-03.1/03.2 | MAP-01: mapping workspace; MAP-02: override proyek tidak mengubah workspace |
| FR-03.3 | MAP-03: model non-tts ditolak untuk tts |
| FR-03.4 | MAP-04: "termurah" tidak memilih model tidak kapabel |
| FR-03.5 | CST-01: estimasi tampil sebelum konfirmasi |
| FR-03.6 | RL-02: fallback ditawarkan, bukan otomatis |
| FR-03.7 | RL-01: 429 → retry terjadwal & tidak hilang |
| FR-04.1 | CAT-01: template tidak cocok kategori ditolak |
| FR-04.3 | SHP-01: produk import punya facts_json |
| FR-04.5 | ANI-01: scene three → asset; ANI-02: blender render → asset |
| FR-05.4 | SCR-01: render diblokir tanpa approve |
| FR-05.5 | SCR-02: edit setelah approve → `E_APPROVAL_STALE` |
| FR-06.1 | REN-01: artefak per shot ada |
| FR-06.3 | REN-02: ≥ 95% kata punya timestamp |
| FR-06.5 | RS-01: kill proses saat render → resume tanpa kehilangan |
| FR-06.6 | RS-02: regenerasi 1 shot → hanya 1 call provider (ledger) |
| FR-06.8 | REN-03: batal tidak meninggalkan file parsial |
| FR-07.2 | KBN-01: drag ke render tanpa approve ditolak |
| FR-07.4 | KBN-02: duplikat membuang approval |
| FR-08.1 | CP-01: ruleset > 180 hari → banner |
| FR-08.3 | CP-02: Shopee + AI L2 → error memblokir |
| FR-08.4 | CP-03: asset watermark di Shopee → error |
| FR-08.5 | CP-04: Shopee tanpa shot demo → error |
| FR-08.6 | CP-05: Meta title card < 3 s → error |
| FR-08.7 | CP-06: TikTok musik unknown → error |
| FR-08.8 | CP-07: checklist tersimpan dengan status |
| FR-09.2 | CST-02: ubah harga katalog, job lama tidak berubah |
| FR-09.4 | CST-03: dashboard = jumlah ledger |
| FR-09.5 | CST-04: CSV valid dibaca pandas |
| FR-10.1 | BL-01: Blender tidak ada → fitur nonaktif |
| FR-10.2 | BL-02: tool destruktif butuh konfirmasi |
| FR-11.1 | EXP-01: satu proyek → 3 rasio |
| FR-11.2 | EXP-02: frame sampel bebas watermark |
| FR-11.3 | EXP-03: metadata sidecar memuat disclosure |
| FR-12.1 | LIB-01: simpan resep dari proyek → config memuat model+template, tanpa key/media |
| FR-12.2 | LIB-02: simpan script → wordCount & estDuration terisi |
| FR-12.3 | LIB-03: apply resep → proyek baru stage `idea`, model & template terisi |
| FR-12.4 | LIB-04: apply script → `status=edited`, `approvalRequired=true`; edit di proyek tidak mengubah library |
| FR-12.5 | LIB-05: update script → version+1, entri riwayat bertambah |
| FR-12.6 | LIB-06: hapus script → versi ikut terhapus (cascade), proyek tetap ada |
| FR-12.7 | LIB-07: arsip menyembunyikan dari pemilih, data tetap; hapus resep → `project.recipe_id` NULL |
| FR-12.8 | LIB-08: filter kategori/bahasa/tag & pencarian isi script |
| FR-12.9 | LIB-09: `use_count` & `last_used_at` terbarui tiap apply |
| FR-12.10 | LIB-10: nama duplikat → `E_LIB_NAME_DUP` + saran; tidak menimpa |
| FR-15.1 | E3D-01: rantai dengan keputusan tanpa `newProblem` → `E_CHAIN_BROKEN` |
| FR-15.2 | E3D-02: angka tanpa `fact_claim` bersumber → `E_NUMBER_NO_FACT`; `doubtful` tidak bisa dipakai |
| FR-15.3 | E3D-03: semua shot 3D punya `time_binding`; grep scene untuk detik absolut = 0 temuan |
| FR-15.4 | E3D-04: token akronim ditandai `lowConfidence` dan muncul di daftar koreksi |
| FR-15.5 | E3D-05: `scene.check` < 60 s; `fail` → `render.start` ditolak |
| FR-15.6 | E3D-06: scene uji dengan objek kembali & kilatan 1 frame terdeteksi beserta detik puncak |
| FR-15.7 | E3D-07: preview memuat motion strip 5–7 frame di setiap pergantian objek |
| FR-15.8 | E3D-08: `needsRealMesh=true` + Blender tidak ada → `E_BLENDER_MISSING` dengan opsi Three.js |
| FR-15.9 | E3D-09: teardown tidak menyimpan script referensi; daftar diambil/tidak diambil terisi |
| FR-15.10 | E3D-10: laporan render memuat fps terukur, biaya, dan bagian "tidak diperiksa" |
| FR-16.1–16.3 | INS-01/02: mesin tanpa WebView2 → dialog; menolak → 0 berkas aplikasi tertulis |
| FR-16.4 | INS-09: mesin lengkap → tidak ada pemasangan apa pun |
| FR-16.5 | INS-11: perintah pemasangan tidak memuat `--accept-*-agreements` / `-y` untuk dependensi sistem |
| FR-16.7 | INS-12: setelah pemasangan, semua dependensi wajib diverifikasi ulang sebelum salin file |
| FR-16.8–16.9 | INS-06: Blender tidak ada → fitur 3D nonaktif, Three.js tetap jalan |
| FR-16.10 | INS-10: pemasangan gagal → `E_DEP_INSTALL_FAILED`, tidak melanjutkan |
| FR-16.11 | INS-13: **uji paritas** — untuk tiap OS (windows/macos/linux) ada cek pada 5 kategori: os_version, arch, disk, package/runtime, binary; skrip uji gagal bila ada OS yang kurang kategori |
| FR-16.12 | INS-14: macOS tanpa notarisasi → `E_NOTARIZATION` dengan panduan, tidak menonaktifkan Gatekeeper |
| FR-16.13 | INS-15: Linux AppImage tanpa root → `E_NO_SUDO`, menampilkan perintah salin |

## 3. Skenario beban

| ID | Skenario | Target |
|---|---|---|
| LOAD-01 | 8 render paralel 720p 30 s | UI tetap < 100 ms respons |
| LOAD-02 | 500 asset (10 GB) pencarian filter | hasil < 300 ms |
| LOAD-03 | Proyek Long 60 shot regenerasi parsial | hanya shot terkait yang dipanggil |
| LOAD-04 | Library 100 proyek: cold start | ≤ 4 s |

## 4. Uji kepatuhan (regresi aturan)

Setiap rule punya **kasus positif** (harus lolos) dan **negatif** (harus ditandai). Contoh:

| Rule | Kasus positif | Kasus negatif |
|---|---|---|
| SH-02 | Proyek Shopee L1 → tidak ada error | L2 → `error` |
| SH-03 | Shot product+usage+benefit → lolos | hanya product → error |
| SH-07 | 4 s konten bergerak → lolos | 10 s still image → error |
| FB-01 | Title card di 3.5 s → lolos | Title card di 1 s → error |
| TT-05 | Track ber-tag CML → lolos | Track `unknown` → error |
| SH-08 | Asset tanpa watermark → lolos | Watermark platform lain → error |

**Aturan wajib:** setiap perubahan ruleset **harus** menambah uji positif & negatif yang sesuai; PR yang mengubah rule tanpa uji ditolak.

## 5. Definition of Done (v1.0)

1. Traceability §2 hijau dengan bukti CI (bukan checklist manual).
2. Tiga OS: installer terpasang, aplikasi jalan, render 1 short sukses dengan provider sungguhan.
3. Audit lisensi: `ffmpeg -version` LGPL, notis lengkap, checksum rilis.
4. Dua skenario blokir kepatuhan (Shopee L2; Shopee tanpa demo) terbukti memblokir render final.
5. 20 render: estimasi vs aktual median ≤ 15%.
6. Resume berhasil setelah kill paksa.
7. Dokumentasi turunan tidak memuat nilai enum basi (grep otomatis di CI).

## 6. Hal yang **tidak** dijamin uji

- Lolos moderasi platform (deteksi AI platform tidak deterministik).
- Kualitas estetika vide (subjektif).
- Kompatibilitas semua build Blender (hanya versi yang diuji).
