# ADR-004 — FFmpeg LGPL-only + encoder H.264 berlisensi bebas
**Status:** diterima · **Tanggal:** 2026-11-29 · **Terkait:** D4

## Konteks
Bundling FFmpeg build ber-GPL (libx264/libx265) ke installer proprietary menularkan kewajiban GPL. Kasus serupa dibahas publik sebagai pelanggaran lisensi. Repo produksi lain memasang *gate* build yang menggagalkan bundling bila `--enable-gpl`/`--enable-nonfree` ada.

## Keputusan
- Bundel **hanya FFmpeg build LGPL-2.1+** tanpa `--enable-gpl`, `--enable-nonfree`, libx264, libx265.
- H.264 lewat **OpenH264 (BSD, binary bebas royalti dari Cisco)** untuk software encode, dan encoder hardware OS (VideoToolbox / Media Foundation / VAAPI/NVENC bila tersedia).
- H.265/AV1 hanya lewat hardware encoder, atau tidak ditawarkan.
- CI memasang gate: `ffmpeg -version` harus menyebut LGPL dan tidak memuat `--enable-gpl`; daftar filter/encoder wajib diperiksa.
- `THIRD_PARTY_NOTICES.md` disertakan di installer.

## Konsekuensi
- (+) Distribusi proprietary aman; patuh pada penawaran sumber LGPL (tautan sumber + cara memperoleh).
- (−) Encoder software terbatas pada OpenH264 (kualitas/kecepatan di bawah x264 slow); beberapa codec premium tidak tersedia.
- (−) Wajib uji per platform bahwa hardware encoder tersedia; fallback software harus ada.
