# ADR-015 — WebGL2 baseline, WebGPU opt-in
**Status:** diterima · **Tanggal:** 2026-11-29 · **Terkait:** D15

## Konteks
WebGPU belum menjamin ketersediaan di semua WebView OS, dan Three.js/Remotion menandainya eksperimental.

## Keputusan
- Renderer default **WebGL2** dengan software fallback (SwiftShader) untuk lingkungan tanpa GPU.
- WebGPU diaktifkan lewat setting, dengan deteksi dukungan dan fallback otomatis.
- Uji determinisme harus lulus di kedua jalur sebelum rilis minor.

## Konsekuensi
- (+) Bisa jalan di mesin tanpa GPU modern.
- (−) Performa WebGPU tidak didapat pengguna default.
