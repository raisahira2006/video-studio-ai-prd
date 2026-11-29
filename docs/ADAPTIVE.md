# ADAPTIVE.md — Kerangka yang Berubah Mengikuti Keadaan Lapangan
**Versi:** 1.0 · **Tanggal:** 2026-11-29 · **Turunan dari:** [PACKS.md](PACKS.md) · FR-13 · FR-14
**Dasar riset:** [SKILLS-RESEARCH.md](SKILLS-RESEARCH.md), riset analytics & A/B di bawah

Kerangka video **tidak pernah final**. Yang diajarkan komunitas hari ini bisa sudah basi bulan depan, dan yang berhasil di satu akun bisa gagal di akun lain. Karena itu produk ini memperlakukan kerangka sebagai **hipotesis berversi** yang diuji dengan hasil nyata — bukan resep mati.

---

## 1. Tiga sumber perubahan kerangka

| Sumber | Bentuk | Contoh | Kecepatan |
|---|---|---|---|
| **Aturan platform berubah** | ruleset kepatuhan & playbook algoritma | TikTok mengubah batas posting kreator pilot; YouTube mengubah cara hitung view; label AI mematikan komisi Shopee | mingguan–bulanan |
| **Tren pasar/kompetitor** | paket playbook baru | format baru, panjang ideal bergeser, gaya hook baru | mingguan |
| **Data akun sendiri** | hasil terukur dari video yang sudah tayang | akun A: hook result-first menang; akun B: contrarian menang | per batch |

Tiga sumber ini punya jalur berbeda: (1) dan (2) masuk sebagai **paket** (PACKS.md), (3) masuk sebagai **evidence** yang menimpa prior hanya untuk workspace/akun terkait.

## 2. Hierarki bobot (dari umum ke spesifik)

```
playbook global (bundled)            ← prior awal, confidence jelas
   └─ paket komunitas/kanal stable    ← pengalaman orang lain
        └─ evidence workspace         ← akun & niche Anda
             └─ evidence akun+format ← paling spesifik, menang
```

Aturan: **semakin spesifik, semakin besar bobotnya, tetapi tidak pernah 100%.** Prior tetap dipertahankan sebagai penahan agar satu video kebetulan bagus tidak langsung mengubah strategi.

- `effective_weight = prior_weight × (1 − α) + observed_weight × α`
- `α` naik mengikuti jumlah sampel: `α = n / (n + k)`, dengan `k` = ambang sampel (default 30 video/varian per format).
- Dengan n = 0 → α = 0 (prior murni). Dengan n = 90 → α = 0.75.
- **Tidak ada perubahan kerangka dari sampel < 10** (ditolak sistem, ditampilkan sebagai "belum cukup data").

## 3. Umpan balik: apa yang bisa diambil otomatis (jujur soal batasnya)

| Platform | Bisa via API | Tidak tersedia via API | Jalur produk |
|---|---|---|---|
| YouTube | views, average view duration, average % viewed, likes, comments, shares, subscribers gained; **retention curve** (audienceWatchRatio, elapsedVideoTimeRatio) | impressions & impressions CTR per video (butuh ekspor Studio CSV) | OAuth + impor CSV Studio |
| TikTok | view/like/comment/share count pada video (field terbatas) | watch time, completion rate, saves, impressions, reach | **impor CSV ekspor analitik** |
| Instagram | views, reach, likes, comments, saved, shares, avg watch time, skip rate (Reels) | impressions untuk Reels baru | OAuth + impor |
| Facebook | video views, avg time watched, klik | metrik unique tertentu sudah deprecated | OAuth |
| TikTok Shop / Shopee | performa video commerce (GMV, klik, CTR produk) untuk seller via Analytics API/ekspor | data komisi kreator per video tidak terbuka | impor CSV dari dashboard |
| **Shopee Video** | — tidak ada API publik yang stabil | hampir semua | **impor manual** (screenshot/CSV) |

**Konsekuensi desain:** tidak ada "sinkron otomatis penuh". Yang otomatis hanya yang platform izinkan; sisanya impor manual dengan pemetaan kolom. Aplikasi **tidak pernah menebak** metrik yang tidak dilaporkan — kolom kosong tetap kosong dan ditandai `unavailable`.

## 4. Struktur eksperimen (A/B satu variabel)

Mengikuti praktik yang konsisten di sumber: satu variabel per uji, 2–3 varian hook, aturan berhenti ditentukan **sebelum** melihat angka.

```
experiment
├─ variabel       : hook_formula | length | cta_style | caption_style | first_frame
├─ kontrol        : script/versi saat ini
├─ varian         : 2–3 (struktur berbeda, bukan parafrase)
├─ metrik utama   : 1 (mis. 3s view rate / average % viewed / klik produk)
├─ metrik pendukung: maks 2
├─ aturan berhenti: min sampel (default 10.000 tayangan/varian untuk 3s view rate;
│                   untuk CTR: min 300 klik; untuk konversi: 100/varian bila beda > 30%)
├─ hipotesis      : ditulis sebelum render
└─ keputusan      : menang / kalah / belum cukup data
```

Aturan anti-ngawur:
- Eksperimen dinyatakan "belum cukup data" sampai ambang tercapai — sistem menolak menaikkan bobot.
- Satu eksperimen tidak boleh mengubah lebih dari satu variabel.
- Hasil yang menang menjadi **varian baru** (`V2`) untuk diuji lagi, bukan dogma.

## 5. Loop yang dijalankan aplikasi

```mermaid
flowchart LR
    A[Kerangka aktif: playbook + recipe] --> B[Render varian]
    B --> C[Tayang di platform]
    C --> D{Metrik}
    D -- API --> E[Impor otomatis<br/>YouTube/IG/FB]
    D -- ekspor --> F[Impor CSV/Manual<br/>TikTok/Shopee]
    E --> G[Normalisasi metrik<br/>+ tandai unavailable]
    F --> G
    G --> H{Cukup sampel?}
    H -- tidak --> I[Tandai 'belum cukup data']
    H -- ya --> J[Hitung observed weight]
    J --> K[Evidence workspace/akun]
    K --> L[Usul revisi kerangka:<br/>bobot, hard rule, template blok]
    L --> M{Persetujuan pengguna}
    M -- ya --> N[Paket baru / fork local<br/>version+1 + eval]
    M -- tidak --> O[Tetap seperti semula]
    N --> A
```

## 6. Apa yang boleh direvisi otomatis vs manual

| Objek | Revisi otomatis | Persetujuan manual |
|---|---|---|
| Bobot `retention-audit` (saran) | ya, setelah ambang sampel | — |
| Urutan template blok / panjang ideal | usulan otomatis | **wajib** |
| Aturan keras (hook ≤ N detik) | tidak pernah | wajib + alasan bersumber |
| Ruleset kepatuhan platform | **tidak pernah** | hanya lewat pembaruan ruleset resmi |
| `max_ai_level` kategori | **tidak pernah** | tetap |

Sistem hanya **mengusulkan** perubahan kerangka. Keputusan tetap di pengguna, karena data kecil mudah menyesatkan.

## 7. Bukti & jejak

- Setiap revisi kerangka menyimpan: `experiment_id`, sampel, metrik primer, delta, `confidence`, sumber data (`api|csv|manual`), dan tanggal.
- Riwayat revisi tampil berdampingan dengan hasil lama — kalau hasil memburuk, tombol **rollback kerangka** tersedia (paket kembali ke versi sebelumnya).
- Laporan "apa yang berubah dan kenapa" dihasilkan otomatis dalam bahasa manusia.

## 8. Batas yang diakui

| Batas | Kenyataan |
|---|---|
| Atribusi | Konversi affiliate tercampur faktor lain (harga, diskon, musim) — aplikasi **tidak** mengklaim kausalitas tunggal |
| Metrik tidak tersedia | TikTok & Shopee tidak memberi watch time/completion via API; kolom dibiarkan kosong |
| Data kecil | < 10 sampel → tidak ada perubahan; < `k` → perubahan parsial |
| Platform tidak transparan | Bobot algoritma tidak dipublikasikan; playbook selalu menyebut `confidence` |
| Deteksi AI/watermark | Heuristik; bisa salah |
| Musiman | Tren dibandingkan dengan periode yang sama (mis. 7 hari sebelum), bukan lintas musim |

## 9. Contoh konkret

Kasus: akun TikTok niche dapur, format 30 s, kerangka `hook-lab@1.2.0` + `tiktok-fyp@2026.11.1`.

1. Uji hook: `result_first` (kontrol) vs `direct_callout` vs `common_mistake` — 3 varian, satu variabel, ambang 10.000 tayangan/varian.
2. Setelah 2 minggu: `common_mistake` 3s-view 71%, `result_first` 58%, `direct_callout` 62%.
3. Sistem menghitung `observed_weight`; sampel 12 per varian → α = 12/42 = 0.29 → bobot hook bergeser sebagian, bukan total.
4. Usulan revisi: default hook untuk kategori ini menjadi `common_mistake`, disimpan sebagai fork `local` `hook-lab@1.2.1+acme`; riwayat & rollback tersedia.
5. Playbook global tidak berubah — perubahan hanya milik workspace ini.

## Sources

- YouTube Analytics API metrics & audience retention: developers.google.com/youtube/analytics/channel_reports
- Reporting API revision history (reach report & retention metrics baru): developers.google.com/youtube/reporting/revision_history
- Batas metrik per platform (TikTok API video: tanpa watch time/completion): social-api.ai/blog/social-media-analytics-api
- TikTok Shop Analytics API (video performance, CTR, GMV teratribusi): partner.tiktokshop.com/docv2/page/6az7iwe9
- A/B hook satu variabel & aturan berhenti: kompozy.io/how-to/test-short-form-video-hooks · aperture.london/blog/creative-testing-framework-2026 · versely.studio/blog/ab-testing-video-creative-properly
- Ukuran sampel per varian: adriselab.com/blog/meta-ads-ab-testing-guide-2026
