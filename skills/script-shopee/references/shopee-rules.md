# Aturan Shopee Video untuk Video Affiliate (ringkas)

Ringkasan ini untuk dipakai **di dalam skill**, bukan pengganti `docs/COMPLIANCE.md`. Bila berbeda, COMPLIANCE.md (dan ruleset di DB) yang menang.

## Yang membuat komisi hilang

- Video dilabeli "Konten dihasilkan AI" → **komisi Shopee dimatikan**, AMS tetap. Karena itu kategori Shopee dikunci `max_ai_level = 1`.
- Konten AI yang mengubah atribut produk (warna, ukuran, bahan, bentuk, berat).
- Video tanpa produk fisik yang terlihat dan dipakai.

## Syarat lolos

| Syarat | Ambang |
|---|---|
| Durasi Shopee Video | 15–60 detik |
| Shot wajib | product, usage, benefit — footage asli |
| Konten dinamis | ≥ 3 detik, bukan still/GIF/slideshow |
| Watermark | tanpa watermark pihak ketiga |
| Klaim | dari fakta listing, tanpa klaim berlebih |
| Individu | tidak menampilkan anak di bawah 18 tahun tanpa consent |

## Saat menyusun script

1. Hook = pertanyaan pembeli, bukan label produk.
2. Satu manfaat utama per video; jangan menumpuk klaim.
3. CTA halus ("cek detail produk"), bukan tekanan membeli.
4. Bila ada angka di layar, angka itu harus berasal dari `fact_claim` bersumber.

## Bila ragu

Lebih baik memotong klaim daripada menambah label AI. Satu klaim berlebih dapat menghapus seluruh video; satu label AI mematikan komisi sepanjang video itu.
