# Negative Space & Bobot Prompt

## Apa yang dimaksud negative space

Dua hal berbeda yang sering tertukar:

1. **Negative space visual** — area kosong di frame (ruang negatif) yang memberi produk "napas". Untuk 9:16, sisakan area atas untuk caption dan bawah untuk CTA Shopee.
2. **Negative prompt** — daftar hal yang ingin **dihindari**.

Prompt terstruktur di skill ini memakai keduanya secara eksplisit.

## Aturan negative space visual

- Produk menempati 40–60% frame; lebih dari 80% terasa sesak, di bawah 30% tidak terbaca di layar kecil.
- Sisi kiri atas 9:16 sering tertutup UI platform → jangan taruh detail penting di sana.
- Untuk shot caption-bold, siapkan 25% ruang atas tanpa detail.
- Untuk 1:1 (Shopee), pusatkan produk; potongan tepi terlihat saat platform memotong.

## Negative prompt standar (aman dipakai di semua shot)

```
text, watermark, logo, low quality, blur, deformed hands, extra fingers,
duplicate product, inconsistent label, warped text, oversaturated skin,
cartoon render for realistic product
```

## Kapan menambah negative prompt

| Situasi | Tambahan |
|---|---|
| Produk bermerek | `misspelled label, altered logo` |
| Demo tangan | `extra fingers, fused objects, floating product` |
| Makanan | `plastic texture, uncanny steam` |
| Interior | `impossible perspective, warped window` |
| TV/furniture | `warped screen, inconsistent hinges` |

## Bobot token

- Beri bobot hanya pada **satu** hal: subjek produk. Menimbang lima frasa sekaligus membuat semuanya netral.
- Anchor (deskripsi produk identik) lebih kuat daripada bobot: pengulangan literal antar shot mengalahkan tuning angka.
- Jangan memakai angka bobot di `provider_prompt` universal — sintaks bobot berbeda antar provider. Simpan bobot di `params_json` per provider.

## Checker otomatis (bila diaktifkan)

- `provider_prompt` tidak boleh memuat kata `text`, `caption` (kecuali keterangan style "no text").
- Prompt tidak memuat harga atau klaim ("murah", "terbaik", "100%").
- Panjang `provider_prompt` 40–90 kata — di bawah 40 terlalu ambigu, di atas 90 sering terpotong.
