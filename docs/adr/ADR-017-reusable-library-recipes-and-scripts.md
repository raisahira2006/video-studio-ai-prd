# ADR-017 — Library reusable: resep flow & script
**Status:** diterima · **Tanggal:** 2026-11-29 · **Terkait:** FR-12, D17

## Konteks
Produksi yang berhasil diulang terus-menerus (resep langkah, model, template) dan script yang sudah disetujui punya nilai. Selama ini proyek baru selalu mulai dari nol.

## Keputusan
1. **Resep flow** (`pipeline_recipe`) menyimpan konfigurasi: urutan langkah, skill per langkah, model per task, template, parameter skill. **Tanpa** key, media, atau hasil render.
2. **Script library** (`script_library` + `script_library_version`) menyimpan script beserta metadata (kategori, bahasa, durasi, kata, tags) dan riwayat versi.
3. **Apply selalu menyalin**, tidak menautkan. Script hasil salin berstatus `edited` sehingga approval wajib diulang — library tidak pernah menyebar approval diam-diam.
4. **Hapus = soft delete** (`deleted_at`) lalu purge eksplisit; hapus script mencascade riwayat versi; hapus resep membuat `project.recipe_id` NULL tanpa menghapus proyek.
5. Nama unik per workspace (index pada `COALESCE(workspace_id,'')` + `name`).
6. Resep bawaan (`is_builtin=1`) disediakan untuk tiga kategori dan dapat diduplikasi, tidak dapat dihapus.

## Alternatif yang ditolak
- **Menyimpan proyek sebagai template penuh** (termasuk media): berat, duplikasi asset, dan bocor lintas brand.
- **Menautkan script library langsung ke proyek**: proyek akan berubah ketika library diedit — berbahaya karena approval terikat hash.
- **Hard delete langsung**: riwayat pemakaian hilang dan sulit diaudit.

## Konsekuensi
- (+) Produksi berulang cepat; approval tetap jujur; jejak pemakaian tercatat.
- (−) Dua tempat menyimpan script (proyek & library) → wajib aturan salin yang jelas (INV-08/INV-09).
- (−) Perlu UI pemilih library yang membedakan arsip vs hapus.
