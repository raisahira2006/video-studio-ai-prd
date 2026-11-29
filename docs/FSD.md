# FSD.md — Functional Specification per Layar
**Versi:** 1.1 · Turunan dari [PRD.md](PRD.md) · [FLOWS.md](FLOWS.md) · [COMPLIANCE.md](COMPLIANCE.md)

Setiap layar memuat: tujuan, elemen, validasi, state (loading/empty/error), dan rujukan FR. Kode error stabil dipakai di UI & QA.

## Daftar layar

| Kode | Layar | FR |
|---|---|---|
| S-00 | Pemeriksaan sistem & persetujuan dependensi | FR-16 |
| S-01 | Onboarding wizard | FR-01.2 |
| S-02 | Dashboard | FR-01, FR-09.4 |
| S-03 | Settings → Provider | FR-02 |
| S-04 | Settings → Model per Task | FR-03 |
| S-05 | Project Wizard | FR-04, FR-07.1 |
| S-06 | Kanban Board | FR-07.2 |
| S-07 | Asset Library | FR-04.2, FR-04.4–04.6 |
| S-08 | Script Editor | FR-05 |
| S-09 | Template Picker | FR-04.1 |
| S-10 | Timeline & Preview | FR-06 |
| S-11 | Render Queue & Log | FR-06.5–06.8 |
| S-12 | Compliance Panel | FR-08 |
| S-13 | Export & Post Checklist | FR-11, FR-08.8 |
| S-14 | Cost Dashboard | FR-09 |
| S-15 | 3D / Animation Panel | FR-10 |
| S-16 | Library (resep & script) | FR-12 |
| S-17 | Paket (skill, resep, playbook algoritma) | FR-13 |
| S-18 | Adaptif: metrik, eksperimen, revisi kerangka | FR-14 |
| S-19 | 3D Explainer (spec, cue, precheck) | FR-15 |

---

## S-00 Pemeriksaan sistem (first run)

- **Tujuan:** memastikan lingkungan siap sebelum aplikasi dipakai, dengan persetujuan eksplisit.
- **Elemen:** tabel status (nama, versi dideteksi, status: siap/kurang/opsional), ukuran unduhan, sumber, tombol **Lihat perintah**, centang per item (hanya opsional), tombol **Pasang yang dipilih**, **Lewati opsional**, **Keluar**.
- **Validasi:** item wajib tanpa centang → tombol "Lanjut" nonaktif dengan alasan; setelah pemasangan, verifikasi ulang otomatis.
- **Error:** `E_DEP_MISSING`, `E_DEP_INSTALL_FAILED`, `E_PERMISSION`, `E_FFMPEG_GPL`, `E_OFFLINE`.
- **State:** memeriksa (progress per item) · siap · sebagian (opsional dilewati) · gagal.
- **Aksesibilitas:** seluruh alur dapat dioperasikan keyboard; status tidak hanya warna.
- **Catatan:** setelah selesai, masuk ke S-01 (onboarding provider).

## S-01 Onboarding

- **Tujuan:** memberi pengguna minimal satu LLM + satu TTS yang teruji.
- **Elemen:** langkah 1 workspace (nama, logo, warna), 2 provider LLM (pilih jenis, base URL, key), 3 uji koneksi, 4 provider TTS, 5 model per task (dengan default pintar), 6 ringkasan.
- **Validasi:** base URL harus `https://` (kecuali `local_openai` yang boleh `http://localhost`); key tidak boleh kosong; uji koneksi harus sukses untuk melanjutkan.
- **State:** loading saat uji (spinner + latensi); error `E_AUTH_401`, `E_NET`, `E_INVALID_URL`; empty jika katalog gagal (boleh manual).
- **Catatan:** key tidak pernah ditampilkan ulang; UI hanya "key tersimpan".

## S-02 Dashboard
- **Elemen:** kartu workspace (biaya bulan ini vs batas), proyek aktif per stage, ruleset kepatuhan aktif + umur, tombol "Proyek baru".
- **State:** empty (belum ada proyek) → CTA wizard; error baca DB → layar pemulihan.

## S-03 Provider (Settings)
- **Elemen:** tabel provider (nama, jenis, status uji terakhir, tombol uji, aktif/nonaktif), tambah provider, hapus.
- **Validasi:** hapus provider yang dipakai `task_model` → tawarkan model pengganti; estimasi tidak boleh hilang.
- **Error:** `E_TEST_FAILED`, `E_KEYCHAIN_LOCKED` (minta buka kunci OS), `E_PROVIDER_IN_USE`.

## S-04 Model per Task
- **Elemen:** 9 baris task; dropdown model (hanya kapabel), dropdown fallback, indikator harga satuan, tombol "Termurah otomatis" (opt-in).
- **Validasi:** model tanpa kapabilitas tidak muncul (FR-03.3); fallback tidak boleh sama dengan utama.
- **State:** warning bila task wajib (script, tts, video) belum punya model.

## S-05 Project Wizard
- **Langkah:** kategori → platform (multi) → brief → model per task (override) → asset → template → script → preflight → render.
- **Validasi per langkah:** kategori menentukan rasio & durasi; platform menentukan profil kepatuhan; brief wajib topik; template harus cocok kategori & rasio (FR-04.1).
- **Error:** `E_CATEGORY_BLOCKED` (template tidak cocok), `E_BUDGET_EXCEEDED` (estimasi > batas), `E_NO_ASSET_REQUIRED_SHOT` (Shopee tanpa shot produk).

## S-06 Kanban
- **Kolom:** Idea, Script, Asset, Template, Review, Render, Done.
- **Interaksi:** drag; drop yang melanggar guard ditolak dengan toast alasan (FR-07.2).
- **Filter:** workspace, kategori, platform, status biaya.

## S-07 Asset Library
- **Elemen:** grid + filter (jenis, sumber, lisensi, AI level, watermark), pencarian stok, impor drag-drop, detail asset.
- **Validasi:** impor duplikat → tampilkan "sudah ada (dipakai N proyek)"; asset ber-watermark diberi label merah.
- **State:** empty → CTA impor atau cari stok; loading thumbnail skeleton.

## S-08 Script Editor
- **Elemen:** panel kiri shot list, tengah editor VO & prompt visual, kanan estimasi durasi & biaya, tombol Generate/Approve/Reject, perbandingan versi.
- **Validasi:** approve hanya bila semua shot punya VO atau visual prompt; bahasa terisi.
- **Error:** `E_SCRIPT_EMPTY`; `E_APPROVAL_STALE` bila konten berubah.
- **Aturan linter:** klaim berlebih ditandai inline dengan saran (COMPLIANCE §7).

## S-09 Template Picker
- **Elemen:** kartu template (preview animasi, rasio, slot wajib), filter kategori.
- **Validasi:** `tpl.meta` untuk target Meta/Shopee memaksa `title_card_after_s ≥ 3`.

## S-10 Timeline & Preview
- **Elemen:** track video, audio (VO), musik, subtitle; preview `seek`; tombol regenerasi per shot.
- **Validasi:** shot tanpa sumber asset ditandai; total durasi vs target kategori.
- **State:** preview memakai proxy 540p bila ada.

## S-11 Render Queue
- **Elemen:** daftar job, progress per unit, log live, tombol pause/resume/cancel/retry.
- **Error:** `E_RATE_LIMITED` (tampil dengan waktu coba ulang), `E_DISK_FULL`, `E_PROVIDER_FATAL`.

## S-12 Compliance Panel
- **Elemen:** pilihan varian (shopee_video, tiktok, instagram, facebook, youtube), daftar temuan per severity, tautan sumber + tanggal, tombol "Perbaiki" yang melompat ke editor terkait.
- **Aturan:** temuan `error` memblokir tombol "Render final" pada varian tersebut (FR-08.3–08.5).
- **State:** ruleset usang → banner kuning + tombol perbarui.

## S-13 Export & Checklist
- **Elemen:** daftar varian, preset codec, tombol ekspor, checklist posting bercentang, unggah bukti.
- **Validasi:** ekspor final butuh compliance `pass`/`warning` (bukan `fail`).
- **Output:** `final-<platform>-<aspect>.mp4` + `metadata.json`.

## S-14 Cost Dashboard
- **Elemen:** total bulan ini, grafik per provider/model, tabel transaksi, ekspor CSV.
- **Aturan:** angka berasal dari `cost_ledger` (bukan estimasi).

## S-15 3D / Animation
- **Elemen:** daftar scene, editor kode/parameter, pratinjau, tombol render, status integrasi Blender MCP.
- **Error:** `E_BLENDER_MISSING`, `E_MCP_UNAVAILABLE`, `E_SCENE_SYNTAX`.

## S-16 Library (resep flow & script)

- **Tujuan:** menyimpan produksi yang sudah berhasil agar bisa dipakai ulang, diedit, atau dihapus.
- **Tab:** `Resep flow` · `Script`.
- **Elemen resep:** kartu (nama, kategori, jumlah langkah, model yang dipetakan, `use_count`, terakhir dipakai), tombol **Pakai**, **Edit**, **Duplikat**, **Arsipkan**, **Hapus**.
- **Elemen script:** daftar (nama, kategori, bahasa, durasi estimasi, jumlah kata, tag, level AI, sumber proyek), tombol **Pakai di proyek**, **Edit**, **Lihat versi**, **Arsipkan**, **Hapus**.
- **Alur simpan:** dari proyek → `Simpan ke library` → pilih jenis (resep/script) → isi nama + tag → konfirmasi (nama unik dicek).
- **Validasi:**
  - Nama wajib, unik per workspace → `E_LIB_NAME_DUP` dengan saran nama.
  - Simpan resep dari proyek tanpa model per task lengkap → `E_LIB_INCOMPLETE` (tawarkan isi dari workspace).
  - Pakai script ke proyek → hasil `status=edited`, banner "approval perlu diulang".
- **Hapus:**
  - Konfirmasi menyebut dampak: "N proyek pernah memakai item ini; proyek tidak dihapus."
  - Arsip ≠ hapus (arsip menyembunyikan tanpa menghapus riwayat).
  - Hapus script menghapus seluruh versi (`cascade`); hapus resep mengosongkan `project.recipe_id` pada proyek terkait.
- **State:** empty ("Belum ada resep — simpan proyek pertama"), loading skeleton, error baca DB.
- **Pencarian:** nama + isi script; filter kategori, bahasa, tag, status.

## S-17 Paket (skill, resep, playbook)

- **Tujuan:** memperbarui/menambah perilaku produksi (termasuk algoritma viral terbaru) tanpa rilis aplikasi.
- **Tab:** `Terpasang` · `Tersedia (pembaruan)` · `Playbook algoritma` · `Lokal`.
- **Kolom tabel:** nama (`vendor/name`), jenis, versi aktif, kanal, `confidence`, tanggal berlaku, umur cek, status (pin/revoked).
- **Aksi:** `Perbarui` (MINOR/PATCH), `Tinjau & perbarui` (MAJOR, tampil diff input/output), `Pin`, `Rollback`, `Fork & edit`, `Nonaktifkan`, `+ Paket baru`.
- **Form Paket baru (playbook):**
  1. platform + wilayah + tanggal berlaku;
  2. daftar sinyal + bobot (boleh `unpublished`);
  3. aturan keras/lembut;
  4. sumber: URL + tanggal + jenis; centang "klaim komunitas" bila tanpa sumber primer;
  5. uji pada 3 script contoh → tampil perubahan skor;
  6. simpan sebagai `local@1.0.0`.
- **Validasi:**
  - `E_PACK_NO_SOURCE` — playbook tanpa `source_url`/`source_date` (kecuali ditandai klaim komunitas).
  - `E_PACK_CONTRACT` — MAJOR tanpa konfirmasi diff.
  - `E_PACK_REVOKED` — versi dicabut dipakai pada proyek baru.
  - `E_PACK_CONFLICT` — ID/versi bentrok dengan paket bawaan.
  - `E_PACK_EVAL` — eval tidak menunjukkan efek (semua skor sama).
- **State:** offline → banner "pembaruan tersedia saat online"; paket dasar tetap bisa dipakai.
- **Indikator di layar lain:** setiap hasil script/render menampilkan "versi dipakai" (mis. `hook-lab@1.2.0`), dan badge jika proyek terkunci pada versi lama.

## S-18 Adaptif (metrik lapangan)

- **Tujuan:** kerangka berubah karena data nyata, bukan asumsi.
- **Tab:** `Akun kanal` · `Impor metrik` · `Eksperimen` · `Usulan revisi`.
- **Impor:** pilih akun → sumber (API/CSV/manual) → petakan kolom → pratinjau baris gagal → impor. Kolom yang tidak ada ditandai `unavailable` (abu-abu, bukan 0).
- **Eksperimen:** variabel tunggal, hipotesis wajib, `min_sample` wajib diisi sebelum dimulai; tabel varian menampilkan n, metrik primer, dan status.
- **Usulan revisi:** kartu berisi "sebelum → sesudah", bukti (n, α, confidence), dan tombol **Setujui / Tolak / Lihat riwayat**.
- **Validasi:**
  - `E_EXP_SMALL_SAMPLE` — n < 10 per arm → status `insufficient_data`.
  - `E_EXP_MULTI_VARIABLE` — lebih dari satu variabel diubah.
  - `E_METRIC_UNMAPPED` — kolom wajib tidak dipetakan.
  - `E_REV_FORBIDDEN` — usulan menyentuh ruleset kepatuhan / `max_ai_level` → ditolak sistem.
- **State:** belum ada akun → CTA; impor kosong → pesan jelas; offline → impor manual tetap jalan.
- **Transparansi:** setiap angka menampilkan sumber (`api/csv/manual`) dan tanggal ukur.

## S-19 3D Explainer

- **Tujuan:** membuat cutaway 3D penjelas dengan gerak yang mengikuti kata, aman dari kesalahan mahal sebelum render.
- **Tab:** `Rantai keputusan` · `Tabel fakta` · `Spec visual` · `Cue` · `Precheck`.
- **Rantai keputusan:** kartu beat dengan `problem → decision → newProblem`; beat dengan `newProblem` kosong ditandai merah.
- **Tabel fakta:** kolom claim, nilai, satuan, sumber + tanggal, status (checked/doubtful/rejected). Angka `doubtful` tidak bisa dipakai overlay.
- **Spec visual:** per scene: subjek, verb, enter, exit, numbers (harus tertaut fakta), tag, kamera, `needsBoolean/needsRealMesh` → jalur render ditampilkan (Three.js/Blender).
- **Cue:** daftar shot ↔ kata; token `lowConfidence` disorot untuk koreksi manual.
- **Precheck:** tombol "Periksa scene" → hasil per cek + detik puncak kilatan + tombol "Lihat frame puncak" dan "Motion strip 5 frame".
- **Validasi:**
  - `E_CUE_WORD_NOT_FOUND` — kata tidak ada di baris.
  - `E_NUMBER_NO_FACT` — angka tanpa `fact_claim` bersumber.
  - `E_SCENE_PRECHECK_FAILED` — render diblokir.
  - `E_CHAIN_BROKEN` — keputusan tanpa masalah baru.
- **State:** Blender tidak terpasang + `needsRealMesh` → `E_BLENDER_MISSING` dengan opsi jalur Three.js.
- **Laporan:** setelah render, panel menampilkan fps terukur, biaya, hasil scan, dan daftar "tidak diperiksa" (audio/tontonan).

---

## Kode error terkumpul

| Kode | Layar | Arti | Aksi UI |
|---|---|---|---|
| E_AUTH_401 | S-01, S-03 | Key ditolak provider | Tautan panduan key |
| E_NET | semua | Jaringan gagal | Coba lagi |
| E_KEYCHAIN_LOCKED | S-03 | Vault OS terkunci | Instruksi membuka | 
| E_BUDGET_EXCEEDED | S-05, S-11 | Estimasi > batas | Naikkan batas atau ubah model |
| E_CATEGORY_BLOCKED | S-05 | Template/kategori tidak cocok | Pilih ulang |
| E_NO_ASSET_REQUIRED_SHOT | S-05, S-12 | Shot wajib Shopee hilang | Arahkan ke S-07 |
| E_APPROVAL_STALE | S-08, S-11 | Script berubah setelah approve | Approve ulang |
| E_RATE_LIMITED | S-11 | Provider membatasi | Tunggu N detik |
| E_DISK_FULL | S-11 | Ruang habis | Bersihkan cache |
| E_PROVIDER_FATAL | S-11 | Error tak bisa diulang | Tawarkan fallback |
| E_RULESET_STALE | S-12 | Ruleset > 180 hari | Perbarui |
| E_BLENDER_MISSING | S-15 | Blender tidak terdeteksi | Panduan instalasi |
| E_LIB_NAME_DUP | S-16 | Nama library sudah dipakai di workspace | Tawarkan nama alternatif |
| E_LIB_INCOMPLETE | S-16 | Resep tanpa model/template lengkap | Isi dari workspace atau pilih manual |
| E_LIB_IN_USE | S-16 | Hapus item yang masih dirujuk proyek aktif | Tawarkan arsipkan |
| E_PACK_NO_SOURCE | S-17 | Playbook tanpa sumber | Minta URL+tanggal atau tandai klaim komunitas |
| E_PACK_CONTRACT | S-17 | Perubahan MAJOR belum dikonfirmasi | Tampilkan diff |
| E_PACK_REVOKED | S-17 | Versi dicabut | Tawarkan versi lain |
| E_PACK_EVAL | S-17 | Eval tidak menunjukkan efek | Wajibkan kasus naik/turun |
| E_EXP_SMALL_SAMPLE | S-18 | Sampel < 10 per varian | Tandai belum cukup data |
| E_EXP_MULTI_VARIABLE | S-18 | Lebih dari satu variabel | Minta pecah eksperimen |
| E_METRIC_UNMAPPED | S-18 | Kolom wajib tidak dipetakan | Kembali ke pemetaan |
| E_REV_FORBIDDEN | S-18 | Revisi menyentuh aturan kepatuhan | Ditolak sistem |
| E_CUE_WORD_NOT_FOUND | S-19 | Kata cue tidak ada di baris | Sorot baris script |
| E_CHAIN_BROKEN | S-19 | Keputusan tanpa masalah baru | Tampilkan beat |
| E_NUMBER_NO_FACT | S-19 | Angka tanpa sumber | Buka tabel fakta |
| E_SCENE_PRECHECK_FAILED | S-19 | Precheck gagal | Blokir render + daftar error |
