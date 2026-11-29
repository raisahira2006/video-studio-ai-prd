# ADR-012 — Penyimpanan: SQLite (metadata) + content-addressed asset store
**Status:** diterima · **Tanggal:** 2026-11-29 · **Terkait:** D12

## Konteks
Proyek berisi ribuan asset besar; perlu integritas, dedupe (shot yang sama dipakai ulang), dan portabilitas.

## Keputusan
- **SQLite** (WAL) untuk metadata, dengan migrasi berversi.
- **Asset store** di disk: `assets/<sha256[0:2]>/<sha256>.<ext>` (content-addressed), dengan `.json` sidecar berisi metadata turunan.
- Proyek menyimpan referensi ke asset, bukan salinan.
- API key di **OS keychain** (Credential Manager/Keychain/libsecret), **tidak** di SQLite.

## Konsekuensi
- (+) Dedupe otomatis, integritas terverifikasi, backup mudah (salin folder + DB).
- (−) Garbage collection wajib (asset tanpa referensi).
- (−) Rename/relokasi library perlu reindex.
