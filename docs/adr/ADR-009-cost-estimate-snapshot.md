# ADR-009 — Estimasi biaya + snapshot harga per job
**Status:** diterima · **Tanggal:** 2026-11-29 · **Terkait:** D9, FR-03.5

## Konteks
Harga provider berubah dan bervariasi antar-reseller hingga berkali lipat. Pengguna mencurigai markup tersembunyi.

## Keputusan
- Setiap model punya `pricing_unit` dan `price_table` (per detik/karakter/gambar) yang dapat diperbarui dari katalog.
- Sebelum eksekusi: estimasi (durasi × harga + jumlah call) ditampilkan; pengguna mengonfirmasi.
- Saat job dibuat: harga & unit disalin ke record job (`price_snapshot`), tidak dirujuk ke tabel hidup.
- Setelah selesai: biaya aktual (dari respons provider bila ada) vs estimasi dicatat di ledger.
- Dashboard bulanan menampilkan biaya per provider/model/proyek.

## Konsekuensi
- (+) Transparansi; laporan biaya stabil walau harga berubah.
- (−) Tabel harga harus dirawat; ada risiko estimasi meleset (diakui, ditandai `estimate_confidence`).
