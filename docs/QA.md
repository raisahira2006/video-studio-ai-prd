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

### 2.1 Traceability lanjutan (v1.2 — menutup FR yang tadinya tanpa uji)

Versi QA.md sebelumnya hanya mencakup 69 dari 116 FR; paket (FR-13) dan loop
adaptif (FR-14) **tidak punya satu pun uji** padahal keduanya disebut di DoD.
Tabel ini menutup sisanya. Kolom "Jenis" memisahkan uji yang bisa diotomasi
(U) dari yang butuh penilaian manusia (M) — supaya tidak ada yang diklaim
"teruji" padahal hanya checklist.

| FR | Uji | Jenis |
|---|---|---|
| FR-01.1 | WS-01: buat workspace → brand kit terbawa ke template saat proyek dibuat | U |
| FR-01.3 | WS-02: ekspor workspace → `grep` key/PAT/token di JSON = 0; impor menolak bila key tidak ada | U |
| FR-02.3 | PRV-04: model custom (id + kapabilitas `tts`) bisa dipilih untuk task tts | U |
| FR-02.4 | PRV-05: uji model menulis tepat 1 baris `cost_ledger` dengan status ok/gagal | U |
| FR-02.5 | PRV-06: nonaktifkan provider saat job berjalan → job `paused` + `E_PROVIDER_IN_USE`, app tidak crash | U |
| FR-03.2 | MAP-02: override proyek tidak mengubah `task_model` workspace (baca ulang setelah simpan) | U |
| FR-04.2 | AST-01: filter (jenis, sumber, lisensi, ai_level, watermark) → himpunan hasil = himpunan ekspektasi | U |
| FR-04.4 | AST-02: stok search tanpa key → `E_AUTH_401` yang menjelaskan cara menambah key; dengan key → hasil + lisensi | U |
| FR-04.6 | AST-03: upload file sama dua kali → 1 asset, `dedupe=true`; probe mengisi w/h/fps/durMs | U |
| FR-05.1 | SCR-03: generate memuat hook+body+CTA+prompt visual per shot; model tidak kapabel → ditolak sebelum biaya | U |
| FR-05.2 | SCR-04: edit VO shot 2 → total durasi estimasi berubah sesuai perhitungan | U |
| FR-05.3 | SCR-05: edit → versi baru (bukan overwrite); bisa kembali ke versi sebelumnya | U |
| FR-05.6 | SCR-06: generate `en` → `language='en-EN'` tersimpan; linter memakai blocklist bahasa yang sesuai | U |
| FR-06.2 | REN-04: TTS per shot menghasilkan file per shot + word timestamps; kata tanpa timestamp dicatat | U |
| FR-06.4 | REN-05: concat 6 shot → durasi final = jumlah shot ±1 frame; audio mix + ducking terukur (RMS musik −12 dB saat VO) | U |
| FR-06.7 | REN-06: progress per unit naik monoton; log bisa diekspor & memuat kode error tanpa key | U |
| FR-07.1 | WIZ-01: lompat ke langkah Render tanpa approve → tombol nonaktif + pesan alasan | U |
| FR-07.3 | KBN-03: filter kategori+platform+workspace → kartu yang tampil = hasil query | U |
| FR-08.2 | CP-08: satu proyek 3 varian → 3 hasil terpisah dengan ruleset per platform | U |
| FR-08.9 | CP-09: setiap temuan memuat `sourceUrl` + `sourceDate` non-kosong; 0 temuan tanpa sumber | U |
| FR-09.1 | CST-01: panel estimasi tampil **sebelum** `render.start`, memuat rincian per task | U |
| FR-09.3 | CST-05: setiap panggilan provider menulis 1 baris ledger; jumlah baris = jumlah request di log fake provider | U |
| FR-10.3 | ANI-03: scene dari template diubah parameternya → preview berubah; `scene.check` penyelesaian < 60 s | U |
| FR-10.4 | ANI-04: render scene → asset `source_kind='three_scene'`/`'blender_render'` + params tersimpan | U |
| FR-10.5 | MCP-01: MCP server eksternal memanggil `project.list` → hanya proyek di allowlist; tool destruktif tanpa konfirmasi ditolak | U |
| FR-11.4 | EXP-04: preset platform (bitrate/resolusi/fps) menghasilkan file dengan metadata yang diminta (`ffprobe`) | U |
| FR-11.5 | CAT-02: proyek kategori `short` + target `shopee_video` → `warning` dengan konsekuensi C-01/C-02; tidak diam-diam lolos | U |
| FR-13.1 | PK-01: skill/resep/playbook tampil sebagai `vendor/name@semver` dengan kanal & tanggal berlaku | U |
| FR-13.2 | PK-02: update MINOR sekali klik; MAJOR menampilkan diff kontrak dan menunggu konfirmasi | U |
| FR-13.3 | PK-03: biarkan app offline 30 hari (waktu dimajukan) → tidak ada versi paket berubah tanpa aksi; lock proyek utuh | U |
| FR-13.4 | PK-04: fork paket bawaan → `origin='user'`, upstream tidak berubah; diff upstream tersedia | U |
| FR-13.5 | PK-05: impor folder tanpa `manifest.json` valid → ditolak dengan alasan; ZIP berisi path traversal (`../`) → ditolak | U |
| FR-13.6 | PK-06: playbook baru tanpa `source_url` → `E_PACK_NO_SOURCE`; dengan sumber sekunder → `community_claim` + confidence low | U |
| FR-13.7 | PK-07: UI menampilkan confidence & label "klaim komunitas" untuk tiap playbook | U |
| FR-13.8 | PK-08: rollback mengembalikan versi perilaku semula; paket dicabut (`revoked_at`) tidak bisa dipakai baru, data proyek tetap | U |
| FR-13.9 | PK-09: render ulang dengan `project_pack_lock` berbeda → peringatan versi; dengan lock sama → hash output sama | U |
| FR-13.10 | PK-10: lepas jaringan → semua paket terpasang tetap bisa dipakai (app tidak mencoba memanggil remote) | U |
| FR-14.1 | AD-01: daftar akun kanal per workspace; proyek bisa ditautkan ke akun | U |
| FR-14.2 | AD-02: impor CSV metrik TikTok → baris terbaca; CSV rusak → `rows_skipped` dicatat, tidak crash | U |
| FR-14.3 | AD-03: kolom metrik kosong → NULL + masuk `unavailable_json`; **tidak pernah** diisi estimasi | U |
| FR-14.4 | AD-04: eksperimen dua variabel → `E_EXP_MULTI_VARIABLE`; hipotesis wajib diisi sebelum arm dibuat | U |
| FR-14.5 | AD-05: n=9 → `insufficient_data`, bobot tidak berubah; n=10 → boleh dihitung | U |
| FR-14.6 | AD-06: α = n/(n+k) dihitung benar untuk n≪k dan n≫k; `effective` = prior×(1−α)+observed×α (uji angka) | U |
| FR-14.7 | AD-07: revisi hasil analisis berstatus `proposed` — tidak ada `framework_revision` otomatis berstatus `approved` | U |
| FR-14.8 | AD-08: approve/reject tersimpan dengan evidence; revisi ditolak tidak mengubah perilaku | U |
| FR-14.9 | AD-09: rollback kerangka → bobot kembali ke versi sebelumnya; `video_metric` lama tetap ada | U |
| FR-14.10 | AD-10: perbandingan memakai jendela waktu sama (7v7), bukan 7 hari vs 30 hari | U |
| FR-16.6 | INS-16: matikan item opsional di dialog → item itu tidak dipasang, item wajib tetap dipasang; fitur terkait nonaktif | U |

**Aturan:** bila suatu FR dinilai "M" (manual), ia tidak boleh jadi bagian dari
klaim DoD otomatis; harus dinyatakan di laporan rilis sebagai penilaian manusia.

## 3. Skenario beban

| ID | Skenario | Target |
|---|---|---|
| LOAD-01 | 8 render paralel 720p 30 s | UI tetap < 100 ms respons |
| LOAD-02 | 500 asset (10 GB) pencarian filter | hasil < 300 ms |
| LOAD-03 | Proyek Long 60 shot regenerasi parsial | hanya shot terkait yang dipanggil |
| LOAD-04 | Library 100 proyek: cold start | ≤ 4 s |

### 2.2 Traceability kelengkapan (dijaga skrip)

Traceability yang dirawat manual akan kembali bolong saat FR baru ditambah.
Skrip ini memeriksa **setiap** `FR-xx.y` di PRD punya baris di QA:

```bash
python3 docs/tests/check_traceability.py
```

Lulus bila 0 FR tanpa uji; gagal dengan daftar FR yang hilang.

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

## 6.1 Instrumen: cara mengukur klaim DoD

DoD menyebut angka ("≤ 15%", "≤ 12 menit", "≥ 4 dari 5"). Angka tanpa prosedur
pengukuran akan "terpenuhi" dengan definisi yang berubah. Ini prosedurnya.

### A. Selisih estimasi vs aktual (G2, DoD #5)

1. Sampel: **20 render** yang sama-sama sukses (status `completed`), lintas ≥ 3 provider dan ≥ 2 kategori.
2. `estimate_usd` = nilai yang dikonfirmasi pengguna (`estimateAck`), `estimateHash` cocok dengan yang ditampilkan.
3. `actual_usd` = `SUM(cost_ledger.amount_usd)` untuk `project_id` itu selama job berjalan.
4. Selisih = `(actual − estimate) / estimate`; **median** dari 20 nilai (bukan rata-rata — satu outlier 300% tidak boleh menutupi).
5. Dicatat di `docs/evidence/cost-2026-12.csv` (tanggal, provider, model, estimate, actual, selisih).
6. Render yang gagal di tengah **tidak** dihitung sebagai sampel (bukan masalah estimasi), tetapi biaya yang sudah terpakai tetap dihitung di samping untuk transparansi.

### B. Waktu ide → MP4 (G1)

Mulai: tombol "Proyek baru".
Selesai: `final.mp4` varian pertama selesai ditulis dan lolos `v_variant_readiness`.
Dikecualikan: waktu mengisi provider pertama kali, waktu menunggu antrean provider yang lambat **di luar** kendali app (dicatat terpisah, bukan dihabiskan).

### C. Pilot (G-1.1)

1. 5 peserta (3 non-teknis, 1 afiliator Shopee, 1 YouTuber). Provider sudah terisi sebelum sesi; tidak ada bantuan selama sesi selain tombol "Bantuan in-app".
2. Berhasil = video 15–30 detik 6 shot dengan script `approved` dan 0 temuan `error`.
3. Sesi direkam; bila peserta tersandung, dicatat pada timestamp sebagai bug — tidak dibantu lalu dihitung "berhasil".

### D. Regenerasi parsial (G6)

1. Render 6 shot selesai. Ubah prompt shot 3. Jalankan `render.regenerateShot`.
2. Ukur: jumlah baris `cost_ledger` baru, jumlah unit baru, jumlah panggilan provider (dari log adapter).
3. Lulus bila 1 ≤ baru ≤ N−1 (N = jumlah shot) dan mengganti satu shot tidak memanggil shot lain.

## 6. Hal yang **tidak** dijamin uji

- Lolos moderasi platform (deteksi AI platform tidak deterministik).
- Kualitas estetika vide (subjektif).
- Kompatibilitas semua build Blender (hanya versi yang diuji).
