# THIRD_PARTY_NOTICES

Dokumen ini mencatat **komponen pihak ketiga yang benar-benar didistribusikan**
dalam biner aplikasi, bukan "semua yang mungkin dipakai". Setiap entri diverifikasi
dari sumber yang dipin atau paket sistem yang dipasang, dengan lisensi dibaca dari
berkas copyright paket — bukan dari ingatan atau asumsi.

**Status dokumen:** sebagian — hanya komponen media (FFmpeg dan dependensinya).
Komponen UI (Tauri, React, WebView) dan paket JS belum diaudit dan **tidak
boleh** dianggap tercakup. Item yang belum selesai ditandai `TODO`.

## 1. FFmpeg dan dependensi media

Build dihasilkan `scripts/build-ffmpeg-lgpl.sh` dari sumber resmi yang dipin.
Sifat lisensi: **LGPL-2.1-or-later, tanpa GPL, tanpa nonfree** (`--disable-gpl
--disable-nonfree` diverifikasi lewat `-buildconf` **dan** kemampuan biner).

| Komponen | Versi | Hulu | SHA-256 | Lisensi | Linkage | Kewajiban redistribusi |
|---|---|---|---|---|---|---|
| FFmpeg (ffmpeg, ffprobe) | 7.1.1 | https://ffmpeg.org/releases/ffmpeg-7.1.1.tar.xz | `733984395e0dbbe5c046abda2dc49a5544e7e0e1e2366bba849222ae9e3a03b1` | LGPL-2.1+ (tanpa `--enable-gpl`) | statis (biner aplikasi) | Sertakan lisensi; sediakan sumber yang dipakai + cara memperoleh; pengguna boleh mengganti dengan versi FFmpeg lain (lihat §4) |
| libass | 0.17.1 | https://github.com/libass/libass | paket sistem Ubuntu Noble `libass9`/`libass-dev` (lihat catatan) | **ISC** (berkas `ass_strtod.c`: NTP; `wyhash.h`: Unlicense) | statis | Sertakan teks ISC/NTP/Unlicense |
| FreeType | 2.13.2 | https://freetype.org | paket sistem `libfreetype-dev` | **FTL** (FreeType License) — **bukan** GPLv2 menurut keputusan 2026-11-30 | statis | Sertakan teks FTL ("FreeType Project LICENSE") |
| HarfBuzz | 8.3.0 | https://github.com/harfbuzz/harfbuzz | paket sistem `libharfbuzz-dev` | **MIT** | statis | Sertakan teks MIT |
| FriBidi | 1.0.13 | https://github.com/fribidi/fribidi | paket sistem `libfribidi-dev` | **LGPL-2.1+** | statis | Sertakan lisensi + sumber + izin penggantian (§4) |
| OpenH264 | 2.4.1 | https://github.com/cisco/openh264 | paket sistem `libopenh264-dev` | **BSD-2-Clause** (binary bebas royalti dari Cisco) | statis | Sertakan teks BSD; catat bahwa lisensi paten Cisco berlaku untuk **biner dari Cisco**, bukan build sendiri (lihat §5) |

### Catatan provenance yang harus diselesaikan sebelum rilis

1. **SHA-256 sumber libass/FreeType/HarfBuzz/FriBidi/OpenH264 belum dipin.**
   Build saat ini mengambil header/library dari paket sistem, bukan tarball
   hulu dengan checksum. Ini **melemahkan** provenance dibanding FFmpeg.
   `TODO`: pin tarball hulu + SHA-256, atau pin paket Debian beserta versinya
   di CI. Selama belum, klaim "provenance lengkap" TIDAK berlaku.

2. **Fontconfig sengaja tidak dipakai.** libass dipanggil dengan
   `ass_set_fonts(..., NULL, "sans-serif", ...)` sehingga memakai font default
   aplikasi. Font yang dibundel (mis. Noto Sans) adalah komponen terpisah yang
   perlu entri sendiri + lisensi OFL. `TODO` saat bundling font.

## 2. Konfigurasi build FFmpeg (dipin di skrip)

```
--disable-gpl --disable-nonfree --disable-doc --disable-debug --disable-autodetect
--enable-static --disable-shared --enable-ffmpeg --enable-ffprobe --disable-ffplay
--enable-avformat --enable-avcodec --enable-avfilter --enable-swscale --enable-swresample
--enable-protocol=file,pipe
--enable-demuxer=mov,matroska,wav,image2,mjpeg,lavfi,srt
--enable-muxer=mp4,matroska,wav,mov,image2,srt
--enable-encoder=aac,libopenh264,mjpeg,ppm,rawvideo
--enable-decoder=h264,aac,mjpeg,png,rawvideo
--enable-filter=scale,crop,ass,fps,format,aresample,pad,setsar,null
--enable-libass --enable-libharfbuzz --enable-libfribidi
--enable-libopenh264
```

Kemampuan yang **diverifikasi ada** pada biner hasil (bukan sekedar diminta):
filter `ass subtitles amix concat aresample`, encoder `aac libopenh264`,
decoder `h264 aac`.

## 3. Komponen yang TIDAK didistribusikan

- libx264, libx265, libfdk-aac — tidak ada (GPL/nonfree).
- Fontconfig — tidak ditautkan.
- FFmpeg biner sistem / biner milik toolchain lain — tidak pernah dipakai
  sebagai biner aplikasi atau bukti kepatuhan (gate `Unverified` gagal-tertutup).

## 4. Pemenuhan kewajiban LGPL (FFmpeg + FriBidi)

Karena FFmpeg dan FriBidi ditautkan **statis**:

- Sumber lengkap versi yang dipakai disediakan (URL + SHA-256 di tabel), termasuk
  cara memperoleh dan membangun ulang; skrip build ada di repo.
- Pengguna tetap dapat mengganti pustaka dengan versi modifikasinya: proses
  build ulang terdokumentasi (`scripts/build-ffmpeg-lgpl.sh`) dan aplikasi
  dijalankan dengan biner hasil build tersebut (`OPS.md`).
- **TODO rilis:** skrip/instruksi "cara memperoleh sumber" harus ikut terpasang
  di installer, bukan hanya di repo.

## 5. Klarifikasi lisensi OpenH264

OpenH264 aman-royalti **untuk biner yang didistribusikan Cisco**. Bila kita
membangun OpenH264 sendiri dan mendistribusikannya, kita **tidak** otomatis
memperoleh perlindungan itu. Build saat ini memakai paket sistem (build
distribusi), **bukan** biner resmi Cisco → klaim bebas royalti TIDAK boleh
dibuat. `TODO`: putuskan apakah memakai biner resmi Cisco atau menanggung
risiko paten H.264 sendiri. Ini risiko hukum terbuka, bukan sesuatu yang bisa
diselesaikan secara teknis.
