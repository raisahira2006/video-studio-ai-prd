# ADR-001 — Shell desktop: Tauri 2
**Status:** diterima · **Tanggal:** 2026-11-29 · **Terkait:** D1

## Konteks
Aplikasi harus ringan, lintas OS (Windows/macOS/Linux), dapat memanggil binari native (FFmpeg, encoder, Blender) tanpa menumpuk Chromium penuh, dan menyimpan data di mesin pengguna. Riset menunjukkan Tauri v2 dipakai editor video nyata (Clypra: GPU decode, timeline per frame) dan Tauri 2.13.0 adalah rilis stabil saat ini.

## Keputusan
Gunakan **Tauri 2.13+** dengan frontend React 19 + Vite/TypeScript, dan Rust untuk media core. Webview memakai WebView2 (Win), WKWebView (macOS), WebKitGTK (Linux).

## Alternatif yang ditolak
- **Electron**: bundle besar, memori tinggi, tetapi Chromium penuh lebih seragam untuk WebGL. Ditolak karena biaya distribusi dan memori.
- **Qt/C++/egui**: tidak bisa memakai komponen web (template HTML, Remotion) tanpa menulis ulang dua kali.

## Konsekuensi
- (+) Bundle kecil, proses native dekat dengan media core, sidecar resmi.
- (−) Tiga engine webview → **wajib** matriks uji render per WebView (R-03).
- (−) WebGL2 di WebKitGTK/WebView2 tidak identik dengan Chromium (lihat ADR-015).
- (−) Sertifikasi & notarisasi macOS serta penandatanganan Windows menjadi kerja rilis.
