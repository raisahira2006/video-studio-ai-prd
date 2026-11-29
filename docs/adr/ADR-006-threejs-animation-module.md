# ADR-006 — Animasi 2D/3D: Three.js sebagai modul asset
**Status:** diterima · **Tanggal:** 2026-11-29 · **Terkait:** D7, FR-08

## Konteks
Pengguna meminta animasi bisa memakai Three.js. Three.js WebGPU masih eksperimental menurut vendor; Remotion menandai komponen WebGPU sebagai EXPERIMENTAL.

## Keputusan
- Animasi Three.js menjadi **jenis asset** (`asset_kind = 'three_scene'`) yang menghasilkan klip MP4/PNG-sequence, lalu dipakai sebagai shot di timeline — bukan jalur render utama.
- Baseline **WebGL2**; WebGPU opt-in dengan flag dan fallback.
- Scene disimpan sebagai kode (TS) + manifest parameter, sehingga bisa diedit AI (via MCP) maupun manual.
- Render memakai jalur deterministik ADR-005.

## Konsekuensi
- (+) Pilihan renderer terbuka (WebGL2 stabil), scene bisa di-diff (teks).
- (−) Scene kode sulit bagi pengguna non-teknis → disediakan template + editor parameter.
- (−) Perlu sandbox eksekusi scene (keamanan: scene adalah kode).
