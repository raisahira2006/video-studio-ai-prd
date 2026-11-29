# ADR-021 — Mekanisme migrasi SQLite untuk aplikasi desktop
**Status:** diterima · **Tanggal:** 2026-11-29 · **Terkait:** D2, D13 · **Slice:** S0
**Implementasi:** `crates/media-core/src/db.rs` · **Uji:** `crates/media-core/tests/bootstrap.rs`

## Konteks
`db/schema.sql` + `db/seed.sql` adalah baseline terverifikasi (57 tabel, 6 view, 8 trigger).
Tiga kenyataan tidak bisa dihindari pada aplikasi desktop yang menyimpan data pengguna lokal:

1. `schema.sql` memuat `PRAGMA synchronous = NORMAL`, yang **ditolak SQLite bila
   dieksekusi di dalam transaksi** ("Safety level may not be changed inside a transaction").
   Padahal baseline + seed + pencatatan versi harus atomik.
2. Sebagian `CREATE TABLE`/`CREATE INDEX` baseline **tidak** memakai `IF NOT EXISTS`,
   sehingga menjalankan ulang baseline tidak idempoten — dan memang tidak boleh dijalankan ulang.
3. `seed.sql` menulis `schema_migrations(1)`; tabel itu juga milik mekanisme migrasi.
   Dua sumber kebenaran untuk "posisi skema" adalah bug menunggu terjadi.

Dipertimbangkan: crate migrasi pihak ketiga (`rusqlite_migration`/`refinery`), menyalin DDL
ke kode Rust, atau mekanisme kecil yang memuat berkas apa adanya. Dipilih yang ketiga
karena DDL harus tetap satu sumber yang bisa diaudit.

## Keputusan

1. **`schema_migrations` adalah satu-satunya sumber kebenaran status migrasi.**
   Posisi skema = `MAX(version)` di tabel itu. Tidak ada sumber lain.
2. **Tidak ada inferensi baseline dari objek.** Keberadaan tabel/view/index tidak pernah
   dipakai untuk menebak versi. Uji `migration_state_is_deterministic_across_paths`
   membuktikan DB fresh dan DB hasil upgrade berakhir pada history identik.
3. **Tidak ada re-baseline diam-diam.** DB yang berisi objek tetapi **tanpa** tabel
   `schema_migrations` ditolak dengan `DbError::SchemaMismatch`.
   Uji: `empty_history_with_existing_tables_is_refused`.
4. **Ketidakcocokan history ↔ skema gagal eksplisit.** Setiap `Migration` membawa
   `verify_objects`; `reconcile()` menolak bila:
   - versi tercatat tetapi objeknya hilang, atau
   - versi tidak tercatat tetapi sebagian objeknya ada.
   Tidak ada perbaikan otomatis. Uji:
   `recorded_migration_with_missing_objects_is_refused_not_repaired`.
5. **Rekonsiliasi hanya untuk migrasi yang mendeklarasikan `verify_objects`.** Migrasi tanpa
   deklarasi objek tidak diverifikasi — konservatif, agar tidak ada pola nama yang ditebak.
   Setiap migrasi baru wajib mengisi daftar ini bila ia membuat objek.
6. **Integritas diperiksa independen dari history.** `PRAGMA integrity_check` dijalankan pada
   koneksi nyata dan dilaporkan di `DbStatus.integrity_ok`; nilainya tidak diturunkan dari
   `schema_migrations`. Uji `integrity_is_validated_independently_of_history` memakai
   negative control: bila query integrity dipalsukan, uji **gagal** (terbukti dijalankan).
7. **Baseline hanya dijalankan saat tabel history belum ada**, dalam satu transaksi
   `BEGIN IMMEDIATE` bersama seed, fingerprint SHA-256, dan baris versi 1.
8. **Berkas baseline yang memuat tabel history tetapi tidak mencatat baris versi 1**
   (mis. berkas pra-v1.1 yang seed-nya tanpa baris) dilengkapi **satu baris** versi 1 —
   rekonsiliasi eksplisit dengan dua prasyarat: tabel `schema_migrations` sudah ada
   (artinya baseline memang dipasang) dan skema tidak kosong. Bukan tebakan dari objek
   fungsional. Uji: `baseline_without_migration_row_is_completed_then_migrated`.
9. **Baris `PRAGMA <setting> = ...` dibuang saat eksekusi di dalam transaksi**; koneksi sudah
   memasang `journal_mode=WAL`, `synchronous=NORMAL`, `foreign_keys=ON` sebelum DDL.
   `PRAGMA foreign_keys` sengaja dipertahankan (aman di dalam transaksi, bukti audit jelas).
   Uji: `pragma_stripping_keeps_all_ddl`.
10. **DB lebih baru dari aplikasi** → `DbError::SchemaTooNew`; aplikasi berhenti dan UI
    menampilkan banner. Uji: `newer_db_is_refused_instead_of_guessed`.
11. **Migrasi wajib aditif** (DATABASE.md §7), ditegakkan uji
    `migration_is_additive_compared_to_baseline` (semua objek baseline masih ada, 0 FK rusak).
12. **Setiap migrasi idempoten** (`CREATE ... IF NOT EXISTS`) dan pencatatan versi memakai
    `INSERT ... SELECT ... WHERE NOT EXISTS`.
13. **Migrasi diletakkan di `db/migrations/NNN_nama.sql`**, di-embed lewat `include_str!`,
    nomor berurutan tanpa celah (`check_migration_plan`), dan dicatat dalam transaksi yang sama
    dengan DDL-nya. Uji: `new_migration_is_recorded_after_schema_objects`.

## Konsekuensi
- (+) Tidak ada dependensi baru untuk fondasi; SQL dapat diaudit sebagai teks.
- (+) Baseline dan migrasi memakai jalur transaksi yang sama; crash = rollback utuh.
- (+) Skema tidak konsisten berhenti dengan pesan yang bisa ditindaklanjuti, bukan data rusak senyap.
- (−) Tanpa checksum/`refinery`: integritas versi bergantung pada review migrasi yang aditif.
  Bila jumlah migrasi melewati ~30 atau butuh migrasi data dua fase, tinjau lewat ADR baru.
- (−) `seed.sql` masih menulis baris versi 1 (dipakai uji Python conformance). Jalur Rust
  melengkapi baris itu secara idempoten; konsistensi kedua jalur diuji, tidak diasumsikan.
- (−) `verify_objects` harus dirawat setiap kali migrasi baru menambah objek wajib.
