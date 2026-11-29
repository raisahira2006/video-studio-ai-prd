# ADR-005 — Render deterministik: frame = f(t)
**Status:** diterima · **Tanggal:** 2026-11-29 · **Terkait:** D5, FR-06

## Konteks
Video harus bisa diregenerasi per-shot tanpa menyentuh shot lain, dan hasil harus sama saat di-render ulang. Capture layar real-time rentan drop frame.

## Keputusan
- Setiap komposisi mengekspos `seek(t)` murni: tidak ada wall-clock, tidak ada state akumulatif, RNG ber-seed.
- Renderer headless menelusuri `frame = 0..N-1`, memotret frame (screenshot/WebCodecs), lalu menyatukannya dengan FFmpeg (`-framerate N -i frames/f%04d.png`).
- Preview di UI memakai jalur yang sama (`seek`) sehingga WYSIWYG dengan hasil render.
- Setiap shot menghasilkan artefak terpisah (`shot_N.mp4`) sebelum digabung, sehingga regenerasi per shot mungkin.

## Konsekuensi
- (+) Reproduksibel, bisa diuji (frame ke-i identik di dua render), regenerasi murah.
- (−) Render lebih lambat daripada real-time capture (dapat diparalelkan per shot).
- (−) Wajib disiplin: semua animasi harus fungsi dari `t`; library yang memakai `requestAnimationFrame` tidak boleh dipakai di jalur render.
