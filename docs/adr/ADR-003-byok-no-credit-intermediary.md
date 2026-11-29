# ADR-003 — BYOK: tanpa perantara tagihan
**Status:** diterima · **Tanggal:** 2026-11-29 · **Terkait:** D3, FR-03

## Konteks
Riset komunitas: pengguna menolak langganan bulanan dan markup kredit yang tidak transparan; pengembang tool juga enggan menjadi perantara tagihan. Regulator dan praktik pasar menuntut transparansi biaya.

## Keputusan
1. Aplikasi **tidak pernah menjual kredit**. Setiap panggilan model berjalan dari API key/akun pengguna langsung ke provider.
2. Aplikasi berlisensi **sekali beli** (dengan trial), bukan langganan.
3. Estimasi biaya **sebelum** eksekusi dan biaya aktual **setelah** eksekusi ditampilkan; keduanya disimpan.
4. Tidak ada proxy server milik kami di jalur data.

## Konsekuensi
- (+) Biaya pengguna = harga provider; tidak ada risiko kami menanggung kuota.
- (−) Onboarding lebih berat (pengguna harus membuat API key) → wizard onboarding + panduan per provider.
- (−) Tidak ada telemetri pemakaian dari server; metrik kualitas harus lokal (opt-in).
