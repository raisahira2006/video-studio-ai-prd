---
name: script-shopee
description: Menulis script Shopee Affiliate 15-60 detik dengan struktur hook, demo produk nyata, manfaat, dan CTA keranjang, memakai hanya fakta listing dan observasi perekam. Gunakan untuk kategori Shopee Affiliate.
license: MIT
metadata:
  version: 1.0.0
  applies-to: [shopee_affiliate]
  stage: script
---

# Script Shopee Affiliate

Tujuan video ini bukan menghibur, tetapi **menjawab pertanyaan pembeli yang sudah punya niat beli**. Bukti lebih berharga daripada narasi.

## Struktur 5 blok

| Blok | Durasi | Isi |
|---|---|---|
| Hook | 0–3 s | pertanyaan pembeli atau pain yang spesifik |
| Demo 1 | 3–8 s | detail yang paling sering ditanyakan (ukuran, bahan, cara pakai) |
| Demo 2 | 8–15 s | bukti penggunaan nyata |
| Manfaat/harga | 15–22 s | satu manfaat utama + harga bila relevan |
| CTA | ≤ 5 s | arahkan ke keranjang dengan bahasa halus |

## Aturan fakta (wajib)

Pisahkan tiga jenis pernyataan:
1. **Fakta listing** — boleh diucapkan apa adanya (`source: listing`).
2. **Observasi perekam** — boleh, dengan label ("di dapurku…").
3. **Klaim belum teruji** — **dilarang** masuk VO.

Blocklist: `instan`, `100%`, `permanen`, `sembuh`, `dijamin`, `nomor 1`, `terbaik`, `tanpa efek samping`, `tidak akan gagal`.

Dilarang pula: cerita krisis fiktif (kemiskinan, sakit, bencana), perbandingan menyerang brand lain, tokoh/figur publik.

## Aturan produksi

- Shot wajib: `product`, `usage`, `benefit` — semuanya footage asli (`is_real_product: true`).
- AI level maksimal **1**. Level 2 mematikan komisi Shopee.
- Minimal 3 detik konten bergerak; tidak boleh still/slideshow.
- Tanpa watermark platform lain.
- CTA halus: "cek detail produk", "linknya aku taruh" — bukan memaksa membeli.

## Format output

```json
{
  "category": "shopee_affiliate",
  "durationTargetS": 30,
  "aiLevel": 1,
  "scenes": [
    {"i":1,"role":"hook","t":3,"vo":"Rak ini muat 12 botol di meja 40cm?","onScreen":"MUAT 12 BOTOL?",
     "visual":"rak terpasang di meja sempit, botol mengisi","factSource":"listing"}
  ],
  "claims": [{"text":"muat 12 botol","source":"listing","verified":true}],
  "cta": {"text":"Cek detail produk di keranjang.","style":"soft"}
}
```

## Referensi

- `references/shopee-rules.md` — aturan Shopee Video & affiliate (ringkas dari COMPLIANCE.md).
- `references/question-angles.md` — 12 sudut pertanyaan pembeli.
