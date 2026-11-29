# ADR-019 — Loop umpan balik adaptif (kerangka mengikuti lapangan)
**Status:** diterima · **Tanggal:** 2026-11-29 · **Terkait:** FR-14, D19, ADAPTIVE.md

## Konteks
Kerangka video bergantung pada kondisi lapangan: aturan platform berubah (TikTok pilot program, label AI Shopee), tren bergeser, dan performa berbeda antar akun. Paket berversi (ADR-018) membuat perubahan *mungkin*; yang belum ada adalah **mekanisme** yang memutuskan kapan kerangka harus berubah dan berdasarkan bukti apa.

## Keputusan
1. Hasil nyata diimpor sebagai `video_metric` — otomatis hanya lewat API yang tersedia (YouTube/IG/FB); TikTok & Shopee lewat CSV/manual. Metrik yang tidak dilaporkan dibiarkan **NULL** dan dicatat di `unavailable_json`.
2. Eksperimen **satu variabel**, hipotesis & `min_sample` ditetapkan sebelum render.
3. Bobot adaptif: `α = n/(n+k)` (default k=30), `effective = prior×(1−α) + observed×α`.
4. **Sampel < 10 tidak pernah menghasilkan keputusan.**
5. Sistem hanya **mengusulkan** revisi (`framework_revision.status='proposed'`); persetujuan pengguna diperlukan, kecuali bobot skor saran.
6. Revisi **tidak boleh** menyentuh ruleset kepatuhan, `max_ai_level`, atau approval script.
7. Rollback tersedia; riwayat & evidence disimpan.

## Alternatif yang ditolak
- **Auto-tune penuh (otomatis mengubah kerangka)**: data kecil mudah menyesatkan; juga berbahaya bila menyentuh kepatuhan.
- **Tanpa loop (kerangka statis)**: melanggar asumsi bahwa lapangan berubah; pengguna harus mengedit manual setiap kali.
- **Menebak metrik yang tidak dilaporkan**: menciptakan angka palsu dan keputusan salah.

## Konsekuensi
- (+) Kerangka berevolusi dari bukti; keputusan tetap di tangan pengguna.
- (−) Bergantung pada kualitas ekspor manual untuk TikTok/Shopee → butuh pemetaan kolom & pratinjau.
- (−) Butuh volume (10.000 tayangan/varian untuk uji hook) agar keputusan dianggap sah; banyak akun kecil harus bersabar.
