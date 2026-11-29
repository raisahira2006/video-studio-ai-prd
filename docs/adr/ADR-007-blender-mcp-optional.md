# ADR-007 — Animasi 3D Blender via MCP, opsional
**Status:** diterima · **Tanggal:** 2026-11-29 · **Terkait:** D7, FR-08

## Konteks
Pengguna meminta integrasi Blender melalui MCP. Blender MCP komunitas (MIT, ~36k★) sudah matang sebagai addon + server. Namun Blender adalah aplikasi pihak ketiga yang tidak selalu terinstal.

## Keputusan
- Integrasi Blender **deteksi-opsional**: aplikasi mendeteksi instalasi Blender + addon MCP; bila tidak ada, fitur dinonaktifkan dengan panduan pemasangan.
- Komunikasi lewat MCP stdio/socket; aplikasi **menyediakan** klien MCP sendiri (tidak bergantung pada Claude/Codex).
- Perintah yang mengubah/menghapus data Blender wajib konfirmasi pengguna; sandbox path proyek.
- Output (render PNG/EXR/video) diimpor sebagai asset Blender.

## Konsekuensi
- (+) Kemampuan 3D nyata tanpa menulis engine 3D.
- (−) Ketergantungan eksternal (versi Blender, addon) → matriks kompatibilitas & health-check.
- (−) Render 3D bisa sangat lama; job harus bisa di-pause/resume.
