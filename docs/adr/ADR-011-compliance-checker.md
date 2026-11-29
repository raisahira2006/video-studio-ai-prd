# ADR-011 — Compliance Checker sebagai modul inti
**Status:** diterima · **Tanggal:** 2026-11-29 · **Terkait:** D11, FR-08

## Konteks
Riset menemukan aturan keras: Shopee mematikan komisi untuk video berlabel AI, TikTok mewajibkan toggle komersial + musik CML, Meta melarang title card di 3 detik pertama, YouTube mensyaratkan deklarasi + label AI. Melanggar = penalti, ban, atau kehilangan komisi.

## Keputusan
- Modul **Compliance Checker** berbasis *ruleset* ber-versi (tanggal berlaku, sumber URL, negara).
- Input: kategori, target platform (multi-pilih), konfigurasi video (AI level, musik, watermark, shot), dan metadata.
- Output: daftar temuan `error` / `warning` / `info` + langkah perbaikan + checklist posting manual (toggle & label yang harus dinyalakan).
- **Guardrail keras**: target Shopee + AI Level 2 → `error` (blokir render final sampai pengguna mengubah atau menurunkan AI level).
- Ruleset diperbarui lewat file JSON bertanda tangan/bernomor versi; UI menampilkan tanggal berlaku.

## Konsekuensi
- (+) Mencegah kerugian nyata (kehilangan komisi/ban); pembeda kuat vs kompetitor.
- (−) Ruleset perlu perawatan & disclaimer: bukan nasihat hukum; pengguna tetap bertanggung jawab.
- (−) Tidak bisa menjamin platform tidak salah deteksi; sediakan panduan banding.
