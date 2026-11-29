# SLICE-S1 — Media core (probe, encode H.264, gate FFmpeg)

**Status:** PARTIAL · **Tanggal:** 2026-11-29 · **Slice:** S1 (IMPLEMENTATION.md §1)
**ADR:** ADR-004 (FFmpeg LGPL-only) · ADR-005 (render deterministik per frame) · keputusan distribusi 2026-11-29 (build FFmpeg dari sumber di CI)

## 1. Lingkup & bukti yang diminta

| Bukti S1 yang diminta | Status |
|---|---|
| render 5 detik warna solid → MP4 valid | **PASS** (diuji ulang dengan ffprobe) |
| `ffprobe` cocok | **PASS** (durasi 5.0 s, 192×336, h264, 30 fps, 150 frame) |
| `ffmpeg -version` LGPL gate | **PASS**, dan **lebih ketat**: gate memakai `-buildconf` + provenance, bukan string versi |
| decode + pipe frame streaming | **PASS** (frame → stdin `rawvideo`, tanpa menampung video di RAM) |
| mux (audio/subtitle) | **DEFERRED → S5** (assembly) |
| license gate + notis pihak ketiga | **PASS (gate)** / **DEFERRED (THIRD_PARTY_NOTICES di installer → S12)** |

## 2. Implementasi

| Modul | Isi |
|---|---|
| `crates/media-core/src/ffmpeg_gate.rs` | `evaluate_configuration` (murni), `read_configuration` (`-buildconf`), `check` → `Compliant`/`Unverified`/`Violation`/`Unavailable`, `ProvenanceRecord`, `file_sha256` |
| `crates/media-core/src/probe.rs` | `ffprobe -print_format json`, validasi ketat (dimensi > 0 & ≤ 16384, fps dari `avg_frame_rate`, durasi > 0 & ≤ 6 jam, batas output 4 MB), `ProbeError` bertipe |
| `crates/media-core/src/encode.rs` | `EncodeSpec` + validasi (genap, fps ≤ 240, pix_fmt whitelist), pemilihan encoder dari daftar (libopenh264 → vt → mf → nvenc → vaapi → qsv), pipe frame, `.part-<pid>` + rename atomik, verifikasi exit status |
| `scripts/build-ffmpeg-lgpl.sh` | build dari tarball resmi yang dipin + SHA-256 diverifikasi sebelum ekstrak; `--disable-gpl --disable-nonfree`; tidak menulis biner ke repo |
| `scripts/ffmpeg_provenance.py` | tulis/verifikasi `provenance.json` (sumber, SHA-256 sumber + biner, konfigurasi, platform, `reproducible_build_verified: false`) |

## 3. Gate FFmpeg — apa yang dibuktikan (dan tidak)

Dibuktikan dari biner nyata (`-buildconf`, exit code, baris per baris):
- konfigurasi memuat `--disable-gpl` **dan** `--disable-nonfree`;
- tidak memuat `--enable-gpl`, `--enable-nonfree`, `--enable-libx264`, `--enable-libx265`, `--enable-libx264rgb`, `--enable-libfdk-aac`;
- SHA-256 biner = SHA-256 di `provenance.json` yang dihasilkan pipeline build;
- **gagal-tertutup**: tanpa provenance → `Unverified`; biner `--enable-gpl` → `Violation`.

Tidak dibuktikan (tidak diklaim): kewajiban paten/royalti H.264, legalitas distribusi per yurisdiksi, dan reproducibility build. `provenance.json` mencatat eksplisit `"reproducible_build_verified": false`.

## 4. Bukti build FFmpeg (fakta, bukan klaim)

```
source      ffmpeg-7.1.1 (https://ffmpeg.org/releases/ffmpeg-7.1.1.tar.xz)
sha256 src  733984395e0dbbe5c046abda2dc49a5544e7e0e1e2366bba849222ae9e3a03b1
pipeline    scripts/build-ffmpeg-lgpl.sh
configure   --disable-gpl --disable-nonfree ... --enable-libopenh264
binary sha  7577ba0cd9bbb94bc93b3f120eafddae1bc1030b66546fde38722dc8da1faf7c
ffprobe      b90645bd08166491be2fc5e3cedddfe6a22810aee5f6b3cba9abe819277acb4c
encoder      libopenh264 (OpenH264 2.4.1 dari distro, bukan unduhan runtime)
```

Biner **tidak** masuk repo (`build/` di-gitignore). Biner FFmpeg milik Hermes/9router **tidak** dipakai sebagai bukti maupun sebagai encoder aplikasi.

## 5. Uji (dijalankan)

| Uji | Hasil |
|---|---|
| `cargo test -p media-core --test ffmpeg_gate` | **8/8 lulus** |
| `cargo test -p media-core --test media_s1` | **8/8 lulus** |
| `cargo test --workspace --all-targets` | 32+ lulus (S0 tetap hijau) |
| `bash scripts/verify.sh` | LULUS |

Uji negatif yang dijalankan: konfigurasi ber-`--enable-gpl`, `--enable-libx264`, hilangnya `--disable-nonfree`, biner palsu tanpa H.264 (`NoH264Encoder`, tidak fallback ke codec lain), ukuran frame salah, `EncodeSpec` tidak valid, berkas bukan media, berkas terpotong, dan biner tanpa provenance (`Unverified` → `is_release_compliant() == false`).

## 6. Cacat yang ditemukan & diperbaiki selama S1

| Tingkat | Cacat | Perbaikan |
|---|---|---|
| **High** | Parser konfigurasi hanya membaca stdout; ffmpeg 7.1.1 mencetak header `configuration:` ke **stderr** dan argumen ke stdout → gate salah membaca build sah | Kedua stream digabung & diuji terhadap biner nyata |
| **High** | Nama output `.part-<pid>` menghapus ekstensi → ffmpeg tidak bisa memilih muxer | `-f <muxer>` eksplisit dari ekstensi tujuan; ekstensi tak dikenal ditolak |
| Medium | `FrameEncoder` tanpa `Debug` / berkas sementara bisa tertinggal | `Debug` impl; `finish()` menghapus `.part` saat gagal, dan uji memeriksa tidak ada sisa |

## 7. Keterbatasan & ditunda

- **Encoder H.264 hanya libopenh264** (dari paket distro). Biner tanpa libopenh264 → `NoH264Encoder`, bukan fallback.
- **Encode hardware** (VideoToolbox/MF/VAAPI/NVENC) belum diuji di mesin nyata — daftar preferensi ada, tapi bukti hanya Linux x86_64 software.
- **Reproducibility build belum dibuktikan** dan tidak diklaim.
- **Mux audio/subtitle, sinkronisasi, assembly** → S5.
- `THIRD_PARTY_NOTICES.md` final & penawaran sumber LGPL → S12 (installer).
- Windows/macOS: build FFmpeg belum dijalankan → **NOT VERIFIED**.

## 8. Penilaian gerbang

S1 **belum COMPLETE**. Kekurangan terhadap bukti yang diminta IMPLEMENTATION §1: "mux" dan cross-platform. Saya **tidak** melanjutkan ke S2 karena aturan slice mewajibkan bukti slice sebelumnya ada; bukti S1 di dua OS lain belum ada dan mux ditunda ke S5, sehingga slice ini berstatus **PARTIAL** sampai Anda memutuskan apakah:
1. mux dipindah resmi ke S5 (ubah tabel bukti di IMPLEMENTATION.md), dan
2. cross-platform S1 cukup dibuktikan lewat CI (butuh push/CI aktual yang tidak saya lakukan tanpa izin).
