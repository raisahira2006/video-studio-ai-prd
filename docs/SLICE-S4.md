# SLICE-S4 — Pipeline script & approval gate

**Status:** COMPLETE (linux) · **Tanggal:** 2026-11-29 · **Slice:** S4 (IMPLEMENTATION.md §1)
**ADR:** ADR-008 (review script gate) · DATABASE.md §2.2 (mesin status) · INV-01/INV-05/INV-08

## 1. Bukti yang diminta vs hasil

| Bukti S4 | Status |
|---|---|
| brief → hook → script → shot | **PARTIAL** — brief tersimpan di DB (S0), script & shot divalidasi/disimpan; **generasi via LLM tidak dijalankan** (BYOK, tidak ada kunci; S3 menyediakan adapter) |
| approval gate + hash | **PASS** |
| **INV-01 diuji: render ditolak tanpa hash sama** | **PASS** — `render_gate` + uji tamper |
| hash kanonik sama di Rust & TS | **PASS** — fixture bersama diperiksa kedua sisi |

## 2. Implementasi

| Berkas | Isi |
|---|---|
| `crates/media-core/src/canon.rs` | kanonikalisasi (kunci terurut, tanpa spasi, bulat→int, null dibuang, kedalaman maks 64, NaN ditolak), `content_hash`, `normalize_nfc` |
| `crates/media-core/src/script.rs` | `validate_content`, `insert_generated`, `update_content` (versi baru), `approve`, `reject`, `render_gate`, `import_from_library` |
| `packages/contracts/src/canonical.ts` | implementasi TS identik (tanpa `node:crypto`, tanpa `@types/node`) |
| `packages/contracts/fixtures/canonical-hash.json` | fixture bersama (4 kasus) |

## 3. Uji (dijalankan)

| Uji | Hasil |
|---|---|
| `cargo test --test script_s4` | **17/17 lulus** |
| `cargo test --test canon_fixture_s4` | **1/1 lulus** |
| `npm test -w @videostudio/contracts` | **19/19 lulus** (termasuk 9 uji kanonik baru) |
| `tsc -p packages/contracts` | bersih |

Negative control: konten tidak valid (`hook` kosong, `shots` kosong, `vo` spasi) tidak tersimpan; transisi tidak sah (approve 2×, reject versi approved) ditolak; konten diubah langsung di baris `approved` → `E_APPROVAL_STALE`; nesting > 64 → error bukan stack overflow; NaN ditolak.

## 4. Cacat / keterbatasan

| Tingkat | Hal |
|---|---|
| Medium | `normalize_nfc` hanya memetakan ~9 pasangan gabungan Latin (bukan tabel Unicode penuh). Cukup untuk fixture & teks Indonesia, **belum umum**. Dicatat sebagai keterbatasan; sebelum rilis internasional perlu tabel lengkap atau crate `unicode-normalization`. |
| Low | `insert_generated` menurunkan id dari 16 hex pertama hash: dua script identik di proyek berbeda akan bentrok bila id dipakai lintas proyek (saat ini PK global). Dibiarkan karena belum ada jalur yang membutuhkannya — dicatat. |

## 5. Penilaian

S4 **COMPLETE (linux)** untuk approval gate & pipeline penyimpanan script. **Generasi script lewat provider** (FR-05.1) belum dijalankan end-to-end karena memerlukan kunci BYOK pengguna — tercatat di ledger.
