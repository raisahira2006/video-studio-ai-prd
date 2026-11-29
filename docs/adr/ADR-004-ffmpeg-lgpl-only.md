# ADR-004 — FFmpeg LGPL-only + encoder H.264 berlisensi bebas
**Status:** diterima · **Tanggal:** 2026-11-29 · **Direvisi:** 2026-11-30 (libass untuk burn subtitle) · **Terkait:** D4, S5-E

## Konteks
Bundling FFmpeg build ber-GPL (libx264/libx265) ke installer proprietary menularkan kewajiban GPL. Kasus serupa dibahas publik sebagai pelanggaran lisensi. Repo produksi lain memasang *gate* build yang menggagalkan bundling bila `--enable-gpl`/`--enable-nonfree` ada.

Revisi 2026-11-30 dipicu temuan saat S5-E: build FFmpeg yang ada **tidak memiliki filter `ass`**, karena `--enable-filter=ass` membutuhkan `libass` dan FFmpeg **membuang filter yang dependensinya tidak ada tanpa galat**. Build tetap "sukses" dan `-buildconf` tetap mencantumkan `ass` — sehingga gate kepatuhan lisensi tidak melihat kekurangan fungsional itu. Burn subtitle ASS mustahil tanpa libass.

## Keputusan
- Bundel **hanya FFmpeg build LGPL-2.1+** tanpa `--enable-gpl`, `--enable-nonfree`, libx264, libx265.
- H.264 lewat **OpenH264 (BSD)** untuk software encode, dan encoder hardware OS (VideoToolbox / Media Foundation / VAAPI/NVENC bila tersedia). **Catatan:** biner bebas royalti adalah biner resmi Cisco; build dari paket distribusi tidak membawa jaminan itu (lihat Risiko terbuka).
- H.265/AV1 hanya lewat hardware encoder, atau tidak ditawarkan.
- Gate build memeriksa **kemampuan biner hasil** (`-filters`, `-encoders`, `-decoders`), bukan hanya `-buildconf`: argumen yang diminta tidak sama dengan komponen yang benar-benar ada.
- `THIRD_PARTY_NOTICES.md` disertakan di installer.

### Revisi 2026-11-30 — libass untuk burn subtitle

Ditautkan ke biner FFmpeg (statis, mengikuti linkage FFmpeg):

| Komponen | Lisensi | Alasan diperlukan |
|---|---|---|
| libass 0.17.1 | ISC (`ass_strtod.c` NTP, `wyhash.h` Unlicense) | renderer ASS; satu-satunya jalan burn subtitle ASS |
| FreeType 2.13.2 | **FTL** (bukan GPLv2 — dipilih eksplisit) | rasterisasi glyph |
| HarfBuzz 8.3.0 | MIT | shaping teks non-Latin (Arab, Devanagari) |
| FriBidi 1.0.13 | **LGPL-2.1+** | urutan bidi untuk teks RTL |

Batasan yang tetap berlaku (keputusan pemilik produk 2026-11-30): `--disable-gpl`
dan `--disable-nonfree` dipertahankan; tidak ada komponen GPL-only; FreeType
tidak boleh versi GPLv2; setiap dependensi yang didistribusikan diaudit
lisensinya secara nyata; kewajiban LGPL (sumber, modifikasi, replaceability)
dipenuhi.

**Fontconfig tidak ditautkan.** libass dipanggil dengan font default aplikasi
(`ass_set_fonts(..., NULL, "sans-serif", ...)`); tanpa fontconfig build lebih
kecil dan dependensi rilis lebih sedikit.

## Konsekuensi
- (+) Distribusi proprietary aman; patuh pada penawaran sumber LGPL (tautan sumber + cara memperoleh).
- (+) Burn subtitle ASS tersedia di semua platform yang memakai biner ini.
- (−) Encoder software terbatas pada OpenH264 (kualitas/kecepatan di bawah x264 slow); beberapa codec premium tidak tersedia.
- (−) Wajib uji per platform bahwa hardware encoder tersedia; fallback software harus ada.
- (−) Empat dependensi tambahan pada biner rilis. FriBidi (LGPL-2.1+) menambah satu lagi komponen yang kewajiban sumber & replaceability-nya harus dipenuhi (lihat `THIRD_PARTY_NOTICES.md` §4).
- (−) Font untuk subtitle tidak lagi dicari dari sistem. Aplikasi wajib menyediakan font sendiri (dan mencatat lisensinya) atau teks memakai font default bawaan libass.

## Risiko terbuka (tidak diselesaikan oleh ADR ini)
1. **Provenance dependensi belum dipin.** libass/FreeType/HarfBuzz/FriBidi/OpenH264 diambil dari paket sistem, bukan tarball hulu + SHA-256. Harus dipin sebelum rilis.
2. **Royalty OpenH264.** Biner bebas royalti adalah biner resmi Cisco; build dari paket distribusi tidak membawa jaminan itu. Klaim bebas royalti tidak boleh dibuat sampai ada keputusan tersendiri.
3. **Font bundling** belum ada; entri NOTICE + OFL perlu ditambahkan saat font dibundel.
