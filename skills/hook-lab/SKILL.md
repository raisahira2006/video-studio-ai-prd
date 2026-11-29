---
name: hook-lab
description: Menghasilkan 3 varian hook 3 detik (line lisan, teks layar, visual pembuka) untuk video Short, Long, dan Shopee Affiliate. Gunakan sebelum menulis script.
license: MIT
metadata:
  version: 1.0.0
  applies-to: [short, long, shopee_affiliate]
  stage: hook
---

# Hook Lab

Menulis hook **terakhir** setelah brief ada, tetapi dijalankan **sebelum** script: hook yang dipilih menentukan isi body.

## Aturan keras

1. Keluarkan **tepat 3 varian**, bukan satu. Minimal satu varian berbeda arah (contrarian atau result-first).
2. Setiap varian punya **3 lapis** dan ketiganya berbeda kata:
   - `line` — yang diucapkan, maksimal **12 kata**.
   - `onScreen` — teks di layar, maksimal **7 kata**; harus tetap bermakna bila suara dimatikan.
   - `visual` — satu aksi/tindakan yang terlihat di 1 detik pertama.
3. Dilarang: sapaan ("hai semuanya"), perkenalan channel, "di video kali ini", "jangan lupa subscribe" di awal.
4. Tandai `goal`: `completion` | `save` | `comment` | `share`. Untuk konten jualan, bias ke `save`/`share`.
5. Untuk Shopee: hook berupa **pertanyaan pembeli** ("muat di meja sempit?"), bukan label produk ("review rak bumbu").

## Format output

```json
{
  "variants": [
    {
      "formula": "result_first",
      "goal": "completion",
      "line": "Dapur 40cm lebih lega karena satu rak ini.",
      "onScreen": "40CM LEBIH LEGA",
      "visual": "rak lipat terbuka, botol mengisi rak, satu gerakan",
      "why": "hasil terlihat sebelum penjelasan"
    }
  ],
  "chosen": 0
}
```

## Referensi

- `references/hook-formulas.md` — 10 formula 2026 beserta tujuan engagement.
- `references/bahasa-id.md` — pola kalimat Indonesia yang tidak terasa terjemahan.
