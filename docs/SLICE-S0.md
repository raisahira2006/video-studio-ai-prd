# SLICE-S0 — Fondasi (traceability & bukti)

**Status:** COMPLETE · **Tanggal:** 2026-11-29 · **Slice:** S0 (IMPLEMENTATION.md §1)
**ADR terkait:** ADR-001 (Tauri 2), ADR-002 (monorepo), ADR-012 (SQLite lokal), **ADR-021 (mekanisme migrasi)**

## 1. Lingkup S0

Dari IMPLEMENTATION.md §1:

| Isi S0 | Bukti selesai yang diminta |
|---|---|
| Monorepo, `cargo workspace`, Tauri 2 shell, SQLite + migrasi `001`, `schema.sql` dimuat apa adanya, CI 3 OS | `db/tests/conformance.py` lulus di CI semua OS; app membuka window kosong |

S0 **tidak** mencakup: media core (probe/encode), renderer, provider, UI produk, library, paket.
Semua itu slice S1–S12 dan sengaja tidak disentuh.

## 2. Traceability requirement → implementasi → uji

| # | Persyaratan S0 | Implementasi | Uji (bukti) |
|---|---|---|---|
| S0-1 | Monorepo + workspace | `Cargo.toml`, `package.json` workspaces, `apps/`, `crates/`, `packages/contracts` | `cargo test --workspace` mengompilasi 2 crate; `npm test` memakai workspace |
| S0-2 | Shell Tauri 2 | `apps/desktop/src-tauri/{tauri.conf.json,capabilities/main.json,src/lib.rs}` | `cargo build -p video-studio`; `scripts/smoke-desktop.sh` T1 |
| S0-3 | App membuka window (kosong) | window `main` di `tauri.conf.json`; boot debug memakai bundel `../dist` | smoke T1 "proses hidup 10 detik" + T3 page-load (IPC jalan ⇒ webview memuat) |
| S0-4 | SQLite + skema baseline dimuat apa adanya | `crates/media-core/src/db.rs` `include_str!("db/schema.sql")` | `fresh_db_installs_embedded_schema_exactly_as_on_disk` (objek DB = objek berkas + hanya objek migrasi 002) |
| S0-5 | Migrasi `001` + jalur migrasi ber-versi | `SCHEMA_BASELINE_VERSION`, `MIGRATIONS`, `check_migration_plan`, `apply_in_tx` | `baseline_db_is_upgraded_by_migrations_without_data_loss`, `new_migration_is_recorded_after_schema_objects`, `migration_plan_is_checked` |
| S0-6 | Migrasi aditif + backward compatible | `db/migrations/002_item_library.sql` (2 tabel + 2 indeks, `IF NOT EXISTS`) | `migration_is_additive_compared_to_baseline`, `migration_002_forbids_unknown_actions` |
| S0-7 | Migrasi idempoten | `INSERT ... SELECT ... WHERE NOT EXISTS`; `IF NOT EXISTS` di SQL | `reopen_is_idempotent`, loop re-open di `baseline_db_...` |
| S0-8 | Tidak ada inferensi baseline dari objek | `db.rs` — posisi = `MAX(schema_migrations)` | `migration_state_is_deterministic_across_paths` |
| S0-9 | Tidak ada re-baseline diam-diam | `DbError::SchemaMismatch` bila tabel ada tanpa history | `empty_history_with_existing_tables_is_refused` |
| S0-10 | History ↔ skema tidak cocok ⇒ gagal eksplisit | `Migration.verify_objects` + `reconcile()` | `recorded_migration_missing_objects` (negatif) |
| S0-11 | Integritas DB independen dari history | `PRAGMA integrity_check` → `DbStatus.integrity_ok` | `integrity_is_validated_independently_of_history` (+ negative control) |
| S0-12 | DB lebih baru dari aplikasi ditolak | `DbError::SchemaTooNew` | `newer_db_is_refused_instead_of_guessed` |
| S0-13 | Gerbang repo tetap lulus | `scripts/verify.sh` | dijalankan: 5/5 LULUS |
| S0-14 | CI 3 OS | `.github/workflows/verify.yml` (matriks ubuntu/windows/macos) | **belum dijalankan di GitHub** — lihat §6 |
| S0-15 | IPC: status DB & info app | `commands::db_status`, `commands::app_info` | logika: `boot.rs`; **IPC nyata**: smoke T3 |
| S0-16 | Payload IPC sesuai kontrak TS | `packages/contracts/src/index.ts` (zod) | `npm test` (7 uji), `payload_serializes_to_camel_case_contract` |
| S0-17 | Kegagalan DB tampil, bukan crash | `DbStatusPayload{ok:false,error}`, banner di UI | `db_status_before_init_is_a_banner_not_a_panic`, `db_status_surfaces_open_failure` |

## 3. Perintah verifikasi & hasil aktual

Dijalankan 2026-11-29 di host Linux (Ubuntu 24.04, Rust 1.100.1, Node 26.12, Python 3.14).

| Perintah | Hasil |
|---|---|
| `cargo test --workspace --all-targets` | **22 lulus, 0 gagal** (media-core 16, desktop 6) |
| `cargo fmt --all -- --check` | lulus |
| `cargo clippy --workspace --all-targets -- -D warnings` | lulus (0 warning) |
| `bash scripts/verify.sh` | **LULUS** — skema 22/22, paritas 3 OS, skill 9/9, traceability 117/117, tautan 68 dokumen |
| `npm test` (kontrak) | 7/7 |
| `npm run build` (typecheck + vite) | lulus |
| `bash scripts/smoke-desktop.sh` | **LULUS** — T1+T2+T3 (lihat §4) |

**Negative control yang benar-benar dijalankan:**
bila `PRAGMA integrity_check` di `db.rs` diganti konstanta `"ok"`, uji integrity **gagal**
(`byte at 73642 corrupted but integrity reported ok`); dipulihkan, lalu lulus kembali.
Ini membuktikan uji itu menguji jalur yang benar, bukan lolos karena kosong.

## 4. Bukti smoke test (proses nyata, Xvfb)

```
PASS  T1 proses hidup 10 detik
PASS  T1 tidak ada panic di log
PASS  T3 marker IPC ditulis oleh smoke_marker
PASS  T3 marker IPC: {"appVersion":"0.1.0","at":"runtime","dbOk":true,"pid":697216,"schemaVersion":2}
PASS  T3 app_db_status → ok=true
PASS  T3 versi skema via IPC = 2
PASS  T3 app_info → versi 0.1.0
PASS  T2 tabel=60
PASS  T2 history versi=2
PASS  T2 migrasi 002 diterapkan
PASS  T1 shutdown tanpa crash (exit=143)
```

**Tingkat bukti — dibedakan tegas:**

| Tingkat | Apa yang dibuktikan | Bagaimana |
|---|---|---|
| Logika command (Rust) | payload/hasil command yang benar | `cargo test -p video-studio` memanggil helper murni |
| Proses (T1) | app hidup, webview terinisialisasi, shutdown bersih | proses nyata di Xvfb |
| Persistensi (T2) | DB dibuat saat startup dengan 60 tabel & history v2 | baca `app.db` dari luar proses |
| **IPC end-to-end (T3)** | webview memanggil `app_db_status` + `app_info` lewat `invoke` dan menerima jawaban | `smoke-marker.json` hanya ditulis command `smoke_marker` **setelah** kedua jawaban diterima; command itu hanya terdaftar di build debug (`cfg!(debug_assertions)`) |

**Batas:** tidak ada WebDriver di lingkungan ini, sehingga *interaksi UI* (klik/ketik) tidak diuji.
Yang diuji adalah startup → IPC → shutdown, bukan alur pengguna.

## 5. Temuan audit & perbaikan (selama S0)

| Tingkat | Temuan | Tindakan |
|---|---|---|
| High | `generate_handler!` menolak turbofish; command generik tidak bisa didaftarkan di builder generik | Command tetap generik (dibutuhkan `AppHandle<R>`); registrasi lewat `let b: Builder<Wry>` — build & uji lulus |
| High | `synchronous` PRAGMA di dalam transaksi membuat baseline gagal | Baris PRAGMA dibuang saat eksekusi transaksi; koneksi memasang setting yang sama lebih awal (ADR-021 §9) |
| High | Baseline berjalan ulang pada DB yang sudah punya skema (indeks `CREATE` tanpa `IF NOT EXISTS`) | Baseline hanya saat `schema_migrations` belum ada + `SchemaMismatch` (ADR-021 §3) |
| High | ADR-021 awal menyebut deteksi objek — bertentangan dengan keputusan yang disetujui | ADR ditulis ulang sesuai keputusan; kode & uji diselaraskan |
| Medium | README menyebut "20 ADR" setelah ADR-021 ditambah → gerbang tautan gagal | README diperbaiki ke 21 (gerbang tidak dilonggarkan) |
| Medium | Uji integrity awal rusak karena `dbstat` / halaman bebas | Fixture ditulis ulang: byte record nyata di halaman `video_category` |
| Low | Hitungan tabel di uji (59 vs 60) tidak konsisten antar berkas | Disatukan ke 60 dengan penjelasan komposisi |
| Low | `seed_meta` hilang pada berkas lama membuat `open` gagal | `open` menoleransi & melaporkan `None` |

## 6. Keterbatasan yang diketahui

1. **CI belum terbukti di GitHub.** Workflow ada di `.github/workflows/verify.yml` dan tervalidasi
   secara struktural (kunci wajib, matriks 3 OS, `permissions: contents: read`, tanpa soft-fail),
   tetapi belum pernah berjalan di runner GitHub pada commit ini. Jangan mengklaim "3 OS hijau".
2. **`cargo test` membutuhkan header WebKitGTK di Linux** (crate Tauri ikut dikompilasi).
   Workflow memasangnya; host tanpa dependensi itu akan gagal di tahap kompilasi, bukan di uji.
3. **Interaksi UI tidak diuji** (tanpa WebDriver).
4. **Windows/macOS hanya lewat CI**, tidak diuji di mesin lokal.
5. `cargo audit`/`npm audit` (OPS §2 langkah 5) **belum** termasuk gate S0 — dijadwalkan S12.

## 7. Ditunda (bukan bagian S0)

- Probe/encode/mux media core → S1.
- Renderer deterministik & `__seek(t)` → S2.
- Bundle/instalasi & notarisasi → S12.
- Signature/checksum migrasi (`refinery`) → ditinjau bila migrasi > ~30 (ADR-021 konsekuensi).

## 8. Penilaian gerbang

| Gerbang | Status |
|---|---|
| Semua kriteria penerimaan S0 yang dapat diverifikasi lokal | PASS |
| Uji slice (Rust workspace, Python, npm, smoke) | PASS |
| Gerbang repo `scripts/verify.sh` | PASS |
| Negative control dijalankan | PASS |
| ADR & dokumen konsisten | PASS |
| Tidak ada temuan Critical/High terbuka | PASS |
| CI 3 OS benar-benar hijau | **BELUM TERVERIFIKASI** (dideklarasikan sebagai keterbatasan, bukan klaim) |

**Kesimpulan:** S0 dinyatakan **COMPLETE** untuk lingkup lokal + workflow CI siap-jalan;
bukti CI lintas OS tetap harus diambil saat workflow pertama kali berjalan (butuh scope
`workflow` pada token GitHub, di luar kendali agent).
