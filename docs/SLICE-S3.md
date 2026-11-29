# SLICE-S3 — Provider & biaya

**Status:** COMPLETE (linux) · **Tanggal:** 2026-11-29 · **Slice:** S3 (IMPLEMENTATION.md §1)
**ADR:** ADR-003 (BYOK tanpa perantara) · ADR-009 (estimasi + snapshot harga) · ADR-012 (kunci di keychain) · TRD §4.1/§4.5

## 1. Bukti yang diminta vs hasil

| Bukti S3 | Status |
|---|---|
| adapter LLM/TTS/image | **PASS** — satu adapter kapabilitas (TRD §4.1), bukan tiga implementasi duplikat |
| keychain | **PARTIAL** — logika + validasi + redaksi diuji (`MemoryStore`); integrasi OS keychain (libsecret/DPAPI/Keychain) **NOT VERIFIED** |
| `render.estimate` | **PASS** — `pricing::estimate` + hash stabil |
| ledger | **PASS** — append-only, status enum DB, total = jumlah ledger |
| snapshot harga | **PASS** — perubahan katalog tidak mengubah baris lama |
| uji adapter dengan rekaman HTTP | **PASS** — 8 kelas status dipetakan & diuji |
| estimasi vs aktual pada 3 panggilan | **PARTIAL** — perbandingan estimasi/aktual diuji dengan nilai rekaman; **tidak** ada panggilan provider sungguhan (akan memakai biaya pengguna) |

## 2. Implementasi

| Modul | Isi |
|---|---|
| `provider.rs` | `HttpTransport` (pluggable), `classify()` status→`Retryable/RateLimited/AuthFailed/InvalidRequest/Fatal`, `ProviderConfig::validate()` (https wajib, localhost dikecualikan, tanpa query), kunci hanya di header |
| `pricing.rs` | `unit_price` (per_second/per_image/per_request/per_character/per_token/free), `default_key` **hanya** kunci netral, `estimate`, `cheapest_capable`, `PriceSnapshot`, `estimate_hash`, `actual_amount` |
| `keychain.rs` | format `keychain:<service>/<account>`, validasi kunci, `MemoryStore` untuk uji, `redact()` header & token |
| `provider_store.rs` | akses DB `provider`/`model`/`task_model`/`cost_ledger`, `model_for_task` (menolak model non-kapabel/provider mati/tanpa auth_ref), `insert_ledger` append-only |

## 3. Cacat yang ditemukan & diperbaiki (review independen)

| Tingkat | Cacat | Perbaikan |
|---|---|---|
| **High** | `per_character` + `{"per_1m":40}` dihitung **20.000×** terlalu mahal (kunci `per_1m` dipakai sebagai harga per karakter) | `per_1m` hanya dipakai lewat pembagian 1e6; kunci eksplisit dipakai apa adanya |
| **High** | `default_key()` memilih kunci harga **pertama menurut abjad** (mis. `480p` sebelum `720p`) — tebakan diam-diam yang melanggar ADR-009 | `default_key()` hanya mengembalikan kunci netral (`default`/`cost`/`per_1m`, dan `in` untuk token); model tanpa kunci netral → `NoCapableModel`/`MissingPriceKey` |
| Medium | `test_credentials` bisa memuat potongan kunci dari pesan provider | detail dibatasi ke kelas kesalahan + `redact()` diuji |

## 4. Uji (dijalankan)

| Berkas | Hasil |
|---|---|
| `crates/media-core/tests/provider_s3.rs` | **19/19 lulus** |
| `crates/media-core/tests/provider_store_s3.rs` | **10/10 lulus** (DB nyata, seed nyata) |

Negative control yang dijalankan: 401/403→AuthFailed, 429→RateLimited(+retry-after), 5xx→Retryable, 400→InvalidRequest, 404→Fatal, 2xx bukan JSON→Fatal, transport gagal→Retryable; `http://` non-lokal ditolak; kunci tidak muncul di URL; model non-kapabel ditolak di batas DB; ledger menolak qty 0 dan status di luar enum.

## 5. Keterbatasan

- **Tidak ada panggilan provider nyata** (BYOK: biaya milik pengguna; juga tidak ada kunci di lingkungan ini). Adapter diuji dengan respons terbentuk-rekaman, bukan trafik hidup.
- **Integrasi keychain OS** belum dijalankan: `keyring` crate belum ditambahkan karena butuh libsecret di Linux dan menghasilkan dialog di uji. `MemoryStore` hanya untuk logika.
- Rate limit token-bucket & retry/backoff **bukan** bagian S3 (S5).

## 6. Penilaian

S3 **COMPLETE (linux)** dengan dua butir eksplisit **NOT VERIFIED**: panggilan provider nyata dan keychain OS. Tercatat di `docs/VERIFICATION-LEDGER.md`.
