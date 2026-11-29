# BLOKIR — S5-E (assembly) membutuhkan keputusan lisensi

**Tanggal:** 2026-11-30 · **Slice:** S5-E · **Status:** HARD STOP (keputusan manusia)

## Temuan

S5 memerlukan tiga kemampuan assembly (IMPLEMENTATION.md baris 27): **mixing
audio AAC**, **burn subtitle ASS**, dan **concat**.

Build FFmpeg yang dipakai sekarang (`build/ffmpeg-7.1.1-linux-x86_64/`, dibangun
oleh `scripts/build-ffmpeg-lgpl.sh`) **tidak memiliki filter `ass`/`subtitles`**:

```
$ ffmpeg -hide_banner -h filter=ass
Unknown filter 'ass'.
```

Penyebabnya: `--enable-filter=...,ass,...` meminta filter `ass`, tetapi FFmpeg
mewajibkan `libass` untuk filter itu. Tautan `--enable-libass` tidak ada, dan
`libass` tidak terpasang (`pkg-config --exists libass` → gagal). `--disable-autodetect`
membuat FFmpeg **membuang filter yang dependensinya tidak ada tanpa galat** —
maka build tetap "sukses" tetapi kehilangan kemampuan yang diminta, dan
`-buildconf` tetap menampilkan `ass` di daftar yang diminta sehingga gate
kepatuhan lisensi tidak melihat masalahnya.

## Mengapa ini bukan keputusan saya

Burn subtitle ASS menuntut salah satu dari tiga hal, dan ketiganya mengubah
keputusan distribusi/lisensi yang sudah dikunci:

| Opsi | Konsekuensi | Bertentangan dengan |
|---|---|---|
| A. Tautkan `libass` (ISC, tapi bergantung pada FreeType — FTL/GPLv2 pilihan —, HarfBuzz — MIT —, FriBiDi — LGPL-2.1 —, Fontconfig — MIT) | Menambah komponen pihak ketiga ke biner rilis; perlu NOTICE, penilaian lisensi, dan bukti provenance baru | ADR-004 (daftar komponen rilis), keputusan distribusi 2026-11-29 |
| B. Burn subtitle tanpa libass (render teks sendiri ke frame, mis. via renderer/skia) | FFmpeg hanya menerima video jadi; pipeline subtitle keluar dari "burn ASS" sebagaimana tertulis | Spesifikasi S5 (burn ASS) |
| C. Ubah kontrak: soft-sub (mux track `mov_text`/`srt`) bukan burn-in | Mengubah acceptance criteria produk | IMPLEMENTATION.md S5, kemungkinan requirement produk |

Selain itu `ASS` adalah format subtitle milik **libass**; tidak ada di FFmpeg
tanpa libass. Jadi "burn ASS" tanpa libass berarti menulis renderer ASS sendiri —
pekerjaan besar dan tetap harus keputusan produk.

## Kebutuhan sebelum S5-E bisa dikerjakan

1. Keputusan lisensi/distribusi: bolehkah `libass` + dependensinya ikut dalam
   biner rilis? (butuh pembaruan ADR-004 + NOTICE + provenance)
2. Bila tidak: apakah burn subtitle boleh diganti soft-subtitle, atau dirender
   oleh renderer aplikasi (strategy berbeda untuk S2/S7)?
3. Apa pun pilihannya, gate kepatuhan FFmpeg harus **gagal-tertutup pada fitur
   yang hilang** — bukan hanya pada GPL/nonfree. Usulan: `REQUIRED_FEATURES`
   yang memeriksa keluaran nyata (`-filters`, `-encoders`), karena `-buildconf`
   berbohong (mencantumkan filter yang dibuang).

## Yang tetap bisa dikerjakan tanpa keputusan ini

- Audio mixing (`amix`) dan AAC encode/mux — keduanya **ada** di build sekarang.
- Concat (`concat` filter) — **ada**.
- Hanya burn-in ASS yang terblokir.

S5-E dipecah: E1 = mix audio + AAC + concat (bisa selesai sekarang), E2 =
subtitle burn-in (menunggu keputusan di atas).
