# ADR-020 — Cue menempel pada kata + precheck scene sebelum render (kategori 3D)
**Status:** diterima · **Tanggal:** 2026-11-29 · **Terkait:** FR-15, D20 · **Sumber pola:** CASE-3D-ENGINEERING.md

## Konteks
Produksi video 3D penjelas yang dipelajari (repo skill komunitas, GPL-3.0) menunjukkan dua praktik yang menghemat biaya besar: (1) semua waktu animasi diikat ke **kata** narasi, bukan detik; (2) scene diperiksa **tanpa render** sebelum GPU dipakai. Dari 3 video mereka, 2 memerlukan render ulang parsial karena cacat yang hanya muncul setelah render penuh.

## Keputusan
1. Setiap shot pada kategori 3D menyimpan `time_binding_json` (`sentenceId`, `word`, `nth`, `offsetS`, `lowConfidence`). Detik absolut dilarang di spec gerak.
2. Token berisiko (angka, akronim) ditandai `lowConfidence` dan dikoreksi **sebelum** scene dikunci; `words.json` dikunci dengan hash agar tidak berubah di tengah jalan.
3. `scene.check` (tanpa render) wajib lulus sebelum `render.start`: lompatan kamera, objek kembali, kilatan 1–2 frame, angka tanpa `fact_claim`, cue yang tidak menemukan kata.
4. Angka di layar hanya boleh berasal dari `fact_claim` bersumber.
5. Hanya **pola & metodologi** yang diadopsi. Kode/teks sumber GPL tidak disalin; implementasi kita (Three.js/Blender-MCP, skema, skill) ditulis sendiri di bawah MIT.

## Alternatif yang ditolak
- **Detik manual di scene** (praktik umum): animasi meleset setiap narasi berubah; tidak bisa diregenerasi per shot.
- **Render dulu, periksa kemudian**: biaya GPU + waktu berlipat; cacat 1–2 frame tidak terlihat di still.
- **Menyalin scene script GPL**: menularkan copyleft ke produk.

## Konsekuensi
- (+) Animasi tetap sinkron saat script berubah; rework berkurang; angka di layar dapat dipertanggungjawabkan.
- (−) Bergantung pada kualitas timestamp kata (TTS/ASR); butuh langkah koreksi token.
- (−) Precheck baru menangkap kelas cacat yang diperiksa — bukan jaminan bebas cacat visual; laporan wajib menyebut batas ini.
