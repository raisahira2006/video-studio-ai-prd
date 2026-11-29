# COMPLIANCE.md — Aturan Platform untuk Video Affiliate (Shopee, YouTube, Instagram, Facebook, TikTok)
**Versi:** 1.1 · **Tanggal:** 2026-11-29 · **Ruleset:** `compliance-ruleset@2026.11`
**Turunan dari:** [PRD.md](PRD.md) FR-08 · **Bukti riset:** [RESEARCH.md](RESEARCH.md) §7

> **Bukan nasihat hukum.** Dokumen ini merangkum kebijakan publik platform per November 2026 agar aplikasi bisa memeriksa risiko sebelum publikasi. Pengguna bertanggung jawab atas kontennya; platform dapat mengubah aturan kapan saja.

---

## 1. Model kepatuhan

Setiap **varian delivery** (proyek × platform) dievaluasi terhadap ruleset platform + negara.

```
Input  : project, variant(platform, aspect, duration), assets[], shots[], ai_level, music_license, disclosure_config
Output : findings[] { id, severity: error|warning|info, rule_id, field, message, fix, source_url, source_date }
Exit   : error > 0 → render final diblokir (FR-08.3..08.5)
```

Severity ditentukan **ruleset**, bukan aplikasi. Setiap rule punya `sumber_url` dan `berlaku_sejak` yang ditampilkan di UI (FR-08.9).

## 2. Aturan Shopee (profil `shopee_id`)

| ID | Aturan | Severity | Penerapan | Sumber |
|---|---|---|---|---|
| SH-01 | Konten yang sepenuhnya/signifikan dihasilkan AI wajib label "Konten dihasilkan AI" | error (jika tidak disiapkan) | Varian Shopee wajib memuat `ai_disclosure_config`; checklist posting memberi instruksi toggle | `[R44]` |
| SH-02 | **Video berlabel AI → komisi Shopee dimatikan** (AMS tetap) | **error** untuk AI Level 2 | Guardrail: `ai_level = 2` + target Shopee → blokir render final | `[R46][R47]` |
| SH-03 | Video produk wajib menampilkan produk fisik & mendemonstrasikan penggunaan **dan** manfaat | error | Shot wajib: `product_shot`, `usage_shot`, `benefit_shot` | `[R45]` |
| SH-04 | Konten AI tidak boleh mengubah fitur/warna/ukuran/bahan/bentuk/berat/desain produk | error | Asset AI Level 2 yang menampilkan produk → blokir | `[R46]` |
| SH-05 | Klaim hasil harus realistis, bukan before/after berlebihan | warning | Linter klaim script (kata berlebih: "instan", "100%", "permanen") | `[R46]` |
| SH-06 | Tidak boleh cerita emosional/krisis fiktif | warning | Linter narasi (kedukaan, bencana, darurat) | `[R46]` |
| SH-07 | Tidak boleh masih/GIF/slideshow; butuh konten dinamis | error | Validator: ≥ 3 detik konten dinamis, bukan still/loop | `[R45]` |
| SH-08 | Tidak boleh watermark pihak ketiga / konten repost | error | `asset.has_watermark = true` diblokir; export bersih watermark | `[R45]` |
| SH-09 | Video orisinal, bukan repetitif/gaya seragam antar-akun | warning | Deteksi duplikat visual antar-proyek dalam workspace | `[R45]` |
| SH-10 | Durasi Shopee Video 15–60 detik | error | Validator durasi bila target Shopee Video | `[R45][R72]` |
| SH-11 | Produk digital/tiket/jasa tidak valid | error | Flag kategori produk | `[R45]` |
| SH-12 | Tidak boleh menampilkan individu tampak di bawah 18 tahun | error | Flag asset berisi anak (manual + warning) | `[R44]` |
| SH-13 | Tidak meniru orang/ publik figur / deep fake tanpa izin | error | Asset wajah sintetis wajib punya consent record | `[R44]` |
| SH-14 | Konten yang dilarang (ilegal, tembakau, judi, senjata, pornografi, kekerasan, ujaran kebencian) | error | Klasifikasi kategori produk + linter script | `[R62]` |
| SH-15 | Konten harus bisa dipasangi affiliate link sesuai aturan (bukan profil pribadi FB) | info | Checklist posting: gunakan fan page untuk Facebook | `[R63]` |
| SH-16 | Label AI otomatis Shopee tidak bisa dihapus → banding lewat CS | info | Panduan banding ditampilkan bila label otomatis menempel | `[R44]` |

### 2.1 Alur ekonomi Shopee yang harus dipahami pengguna

| Skenario | Hasil |
|---|---|
| Footage asli + VO AI + caption AI (L0) | aman, komisi normal `[R45]` |
| Footage asli + grafik/animasi AI (L1) | aman bila tidak diklasifikasikan konten AI oleh Shopee |
| Video AI penuh, dilabeli toggle | **komisi Shopee dimatikan**, AMS tetap `[R46][R47]` |
| Video AI tanpa label | 12 poin penalti + video dihapus (SG) `[R46]` |
| Akumulasi ≥ 15 poin | ban permanen Shopee Video + kehilangan hak komisi `[R46]` |

## 3. Aturan YouTube (profil `youtube`)

| ID | Aturan | Severity | Penerapan | Sumber |
|---|---|---|---|---|
| YT-01 | Branded content / paid promotion **wajib dideklarasikan** di Studio | error (jika target affiliate) | Checklist: deklarasi "Paid promotion"; metadata simpan status | `[R48][R49]` |
| YT-02 | Konten realistis yang dibuat/diubah AI wajib label "AI use" | error untuk L2 | Varian YouTube dengan `ai_level = 2` wajib `ai_disclosure_config` | `[R50]` |
| YT-03 | AI script/outline, koreksi warna, minor edit **tidak** wajib label | info (mengurangi false block) | Jangan blokir proyek L0/L1 tanpa media realistis | `[R66]` |
| YT-04 | Deteksi otomatis (C2PA/SynthID) bisa melabeli walau tidak dipilih | info | Sertakan guidance: periksa label di Studio setelah upload | `[R50][R67]` |
| YT-05 | Konten tidak melabeli → risiko penghapusan/suspensi YPP | warning | Checklist kegagalan | `[R50]` |
| YT-06 | Pengungkapan affiliate (FTC) idealnya verbal + deskripsi | warning | Template disclosure teks + saran kalimat verbal | `[R65][R68]` |
| YT-07 | Musik berhak cipta tunduk Content ID | error bila asset musik tak berlisensi | Registry lisensi musik per asset | — |

## 4. Aturan Instagram & Facebook (profil `meta`)

| ID | Aturan | Severity | Penerapan | Sumber |
|---|---|---|---|---|
| IG-01 | Post dengan affiliate link **wajib label "Paid partnership"** | error | Checklist: aktifkan branded content + label | `[R51][R52]` |
| IG-02 | Label affiliate **tidak perlu** menandai partner bisnis | info | Jangan memaksa tag partner untuk affiliate | `[R52]` |
| IG-03 | Label hanya bisa ditambahkan dari aplikasi Instagram | info | Checklist tidak menjanjikan otomasi | `[R53]` |
| IG-04 | Akun harus profesional & memenuhi eligibility | warning | Precheck akun pengguna (manual) | `[R55]` |
| FB-01 | **Title card di 3 detik pertama dilarang** pada branded content | error | Deteksi kartu judul pada 0–3 s; sarankan mulai dengan footage | `[R54]` |
| FB-02 | Kartu interstitial maksimum 3 detik; interstitial state | warning | Validator durasi kartu | `[R54]` |
| FB-03 | **Tanpa pre/mid/post-roll ads** di dalam video | warning | Flag overlay iklan internal | `[R54]` |
| FB-04 | Distribusi Shopee via Facebook hanya lewat **fan page** | error | Konfigurasi platform menyimpan tipe akun | `[R63]` |
| META-05 | Konten sensitif butuh age-gating/pre-authorization | warning | Daftar kategori memicu peringatan | `[R56]` |

## 5. Aturan TikTok (profil `tiktok`)

| ID | Aturan | Severity | Penerapan | Sumber |
|---|---|---|---|---|
| TT-01 | Konten affiliate = branded content → **toggle "Disclose commercial content" wajib** | error | Checklist: toggle "Paid partnership" | `[R57][R58][R59]` |
| TT-02 | Hashtag saja **tidak** cukup memicu label | error | Template menambahkan `#ad` di caption **plus** instruksi toggle | `[R58][R60]` |
| TT-03 | Media realistik sintetis wajib label AI-generated | error untuk L2 | Sama seperti YT-02 | `[R60][R69]` |
| TT-04 | Dobel pengungkapan: komersial **dan** AI | error bila L2 + affiliate | Checklist dua label | `[R58]` |
| TT-05 | Musik wajib dari **Commercial Music Library** atau lisensi sendiri (konten komersial) | error | Asset musik harus ber-tag `commercial_cleared` atau `cml` | `[R61][R70]` |
| TT-06 | Konten ≥ 3 detik dinamis, bukan still/loop | error | Validator seperti SH-07 | `[R69][R71]` |
| TT-07 | AI voice/prerecorded dilarang di **LIVE** | error (jika format live) | Format live mematikan TTS AI | `[R69]` |
| TT-08 | Klaim produk harus akurat; AI tidak boleh mengubah produk | error | Sama seperti SH-04 | `[R60]` |
| TT-09 | Repost/stock footage berisiko | warning | Deteksi konten stok + watermark | `[R58]` |

## 6. Matriks ringkas per platform

| Kebutuhan | Shopee | YouTube | Instagram | Facebook | TikTok |
|---|---|---|---|---|---|
| Pengungkapan affiliate | wajib (link/label) | deklarasi paid promotion | Paid partnership | Branded content tool | Toggle komersial + #ad |
| Label AI | toggle (mematikan komisi) | AI use | label AI (L2) | label AI (L2) | AI-generated (L2) |
| Musik | bebas sesuai hak cipta yang sah | Content ID | lisensi | lisensi | **CML/lisensi** |
| Title card awal | tidak diatur khusus | — | — | **dilarang di 3 s pertama** | `#ad` awal caption |
| Format | 15–60 s, dinamis, produk nyata | fleksibel + Shorts | Reels 9:16 | video/horizontal | 9:16, dinamis |
| Akun | Affiliate Shopee | channel | profesional | **fan page** untuk Shopee | business untuk komersial |

## 7. Linter teks (dijalankan saat review script)

Mendeteksi pola yang biasa memicu penalti:

| Kategori | Contoh pola | Aksi |
|---|---|---|
| Klaim berlebih | "instan", "100%", "permanen", "menghilangkan", "menyembuhkan" | warning + saran kalimat |
| Klaim medis/kesehatan | "obat", "sembuh", "terapi" | error untuk kategori produk non-kesehatan |
| Cerita krisis fiktif | "aku hampir kehilangan", "rumah kebakaran" | warning (SH-06) |
| Disparaging kompetitor | "lebih bagus dari X", "brand Y penipu" | error (TikTok malicious comparison) `[R69]` |
| Jaminan/garansi tak berdasar | "dijamin uang kembali" | warning |
| Framing ok (positif) | "produsen, beda dari standar" | tidak ada temuan |

## 8. Checklist posting (output FR-08.8)

Contoh untuk satu proyek Shopee Affiliate bertarget TikTok + Instagram:

```
[ ] TikTok — aktifkan "Disclose commercial content" → Branded content (Paid partnership)
[ ] TikTok — aktifkan label "AI-generated" (hanya jika ada elemen L2)
[ ] TikTok — caption mengandung #ad di awal
[ ] TikTok — musik dari Commercial Music Library
[ ] Instagram — aktifkan branded content tools, tambahkan "Paid partnership"
[ ] Instagram — pastikan akun profesional
[ ] Shopee Video — jika ada elemen AI: aktifkan toggle "Konten dihasilkan AI"
[ ] Shopee Video — tautan produk valid & produk terlihat dipakai
[ ] Simpan bukti (screenshot label) ke proyek
```

Checklist tersimpan per varian dengan status centang + timestamp (bukti audit).

## 9. Pembaruan ruleset

- Ruleset adalah file JSON berversi (`compliance-ruleset@YYYY.MM`), ditandatangani, dengan field `source_url`, `effective_date`, `checked_date` per rule.
- Checker menampilkan umur ruleset; > 180 hari → banner "ruleset perlu diperbarui".
- Perubahan aturan platform ditambahkan sebagai rule baru dengan versi baru; rule lama tidak dihapus tetapi ditandai `deprecated_on`.
- Uji regresi: setiap rule punya kasus uji positif & negatif di `QA.md`.

## 10. Yang aplikasi **tidak** lakukan

- Tidak menjamin video lolos moderasi platform (deteksi AI platform tidak sempurna).
- Tidak melakukan upload otomatis (O1 belum diputuskan; default ekspor manual).
- Tidak memberi saran hukum, pajak, atau komisi spesifik (angka komisi bervariasi per negara & kategori).
- Tidak menyalin aset bermerek tanpa lisensi; pengguna wajib punya hak atas logo, foto produk, dan model.

## Sources

Nomor R mengacu pada daftar Sources di [RESEARCH.md](RESEARCH.md). Rujukan utama:
- Shopee: `help.shopee.co.id/portal/10/article/197077`; `seller.shopee.co.id/edu/article/27618`; `help.shopee.sg/portal/10/article/201777`; `help.shopee.sg/portal/10/article/199073`; `seller.shopee.com.my/edu/article/27547`
- YouTube: `support.google.com/youtube/answer/14328491`; `answer/10008196`; `answer/17596007`
- Meta: `help.instagram.com/616901995832907`; `help.instagram.com/1109894795810258`; `business.facebook.com/policies/brandedcontent/`
- TikTok: `ads.us.tiktok.com/resources/help/article/about-the-content-disclosure-setting-for-creators`; `seller-us.tiktok.com` Branded Content Policy & Creator Terms
