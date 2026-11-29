# ADR-008 — Review script adalah gate wajib
**Status:** diterima · **Tanggal:** 2026-11-29 · **Terkait:** D8, FR-05

## Konteks
Komunitas mengkritik konten AI massal yang menurunkan kualitas dan berisiko melanggar kebijakan platform. Platform menuntut akurasi klaim produk.

## Keputusan
- Status proyek tidak bisa masuk `rendering` sebelum `script_status = approved` oleh pengguna.
- Approval dicatat dengan hash script + waktu + versi prompt/model.
- Setiap perubahan script setelah approval membatalkan approval (hash berubah).
- Untuk kategori Affiliate, approval juga menandai klaim produk sudah diverifikasi terhadap listing.

## Konsekuensi
- (+) Kualitas & kepatuhan terkendali; jejak audit.
- (−) Tidak ada alur "full auto" tanpa manusia; opsi batch tetap butuh approval per proyek.
