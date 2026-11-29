# RESEARCH.md — Riset Pasar, Komunitas, Repo, Stack & Kepatuhan Platform
**Versi:** 1.1 · **Tanggal:** 2026-11-29 · **Status:** dasar untuk [PRD.md](PRD.md) v1.1
**Produk:** Aplikasi desktop video maker berbasis AI (Tauri, BYOK, lokal)
**Perubahan v1.1:** kategori Affiliate dipersempit ke **Shopee** (Indonesia), dan ditambahkan §7 Kepatuhan Platform (YouTube, Instagram, Facebook, TikTok, Shopee) yang menjadi dasar modul Compliance Checker.

Setiap klaim dari luar diberi sitasi `[n]`; daftar URL ada di **Sources**. Angka pasar/harga adalah kondisi **November 2026**.

---

## 1. Metode

| Jalur | Alat | Cakupan |
|---|---|---|
| Web & dokumen vendor | `web_search`, `web_extract` | halaman produk kompetitor, tabel harga, help center platform |
| Halaman kebijakan resmi | `web_extract` langsung | Shopee ID/SG/MY, TikTok, Meta/Instagram, YouTube |
| Komunitas | pencarian terarah Reddit/Threads/YouTube | keluhan, penalti, praktik nyata kreator |
| Repo Git | `gh search repos`, `gh api` | editor video OSS, pipeline AI, MCP Blender/Three.js |
| Stack | `web_search` + registry | Tauri, FFmpeg, Remotion/Three.js, TTS |
| Harga provider | tabel harga pihak ketiga yang menyitir harga resmi | fal, TTS, model video |

Batasan yang harus diakui:
- **Reddit dibaca lewat hasil pencarian**, bukan API langsung (`reddit-reading` tidak terpasang). Kutipan komentar diambil dari hasil ekstraksi pencarian.
- **Kebijakan platform berubah.** Tanggal berlaku dicatat per aturan; validator di produk harus ber-versi dengan tanggalnya, bukan diasumsikan permanen.
- **Harga** dari tabel pihak ketiga (`[19]`, `[22]`, `[42]`), bukan dashboard akun. Re-verifikasi sebelum dipakai menghitung margin.

---

## 2. Kategori produk & kompetitor

### 2.1 Desktop BYOK — klaster terdekat

| Produk | Platform | Model bisnis | Cakupan | Celah |
|---|---|---|---|---|
| **BYOK Studio** | Win/mac/Linux | $49 sekali, trial 14 hari | 63 model via fal/Gemini/Higgsfield/OpenAI/OpenRouter; library lokal SQLite; key di OS vault `[1]` | generator klip saja: tanpa script, kategori, timeline, kepatuhan platform |
| **Cliptude Unlimited** | Win/mac/Linux | lisensi sekali | pipeline format + timeline multi-track; Remotion + FFmpeg lokal; BYOK `[3]` | preset tertutup; model-per-task tidak dapat dikonfigurasi |
| **YouArt Desktop** | macOS/Win | langganan + BYOK opsional | agent yang mengoperasikan AE/Premiere/Resolve/CapCut/Blender; canvas + chat-to-edit; smart routing termurah `[2]` | bukan BYOK murni; tertutup; bergantung aplikasi lain |
| **Asset Lab** | macOS, Linux | $49 sekali | model frontier via fal key sendiri; vault lokal `[4]` | satu provider, generator saja |
| **VideoAIStudio** | Win/macOS | gratis + BYOK / $199 | faceless pipeline end-to-end `[9]` | satu alur, tanpa multi-kategori & tanpa kepatuhan |
| **Studio for Replicate** | Win/mac/Linux | gratis, BYOK | 100+ model Replicate, harga per render ditampilkan `[10]` | satu provider |
| **Jutsu Studio** | macOS | MIT | 14 model Higgsfield; MCP server untuk Claude Code `[8]` | satu provider, macOS |

**Kesimpulan:** pasar BYOK desktop memilih **satu sumbu** — banyak model *atau* pipeline jadi *atau* agent. Tidak ada yang menggabungkan **multi-provider + model-per-task + kategori (Short/Long/Shopee Affiliate) + template + review script + kepatuhan platform + animasi (Blender/Three.js)** dalam satu aplikasi lokal.

### 2.2 Pipeline SaaS & format acuan

- **HyperFrames (HeyGen)** — Apache-2.0, ~90k★, "tulis HTML, render MP4" + skills untuk agent `[14]`.
- **MoneyPrinterTurbo** — MIT, ~146k★, topik → video pendek `[15]`.
- **UGC/affiliate SaaS** — Arcads, Creatify (URL produk → batch iklan, $15/bln), MakeUGC, HeyGen, Topview ($36/bln), Higgsfield `[29][30]`. Semuanya berlangganan + kredit, dan **tidak menangani kepatuhan Shopee**.
- **Longform Studio** menonjolkan "regenerate satu scene, bukan seluruh video" `[32]` — fitur yang harus jadi bawaan, bukan jualan.

### 2.3 Editor NLE lokal (acuan teknis)

- **Clypra** — Tauri v2 + React 19, MIT, ~3.4k★; GPU decode (VideoToolbox/D3D11VA/VAAPI), timeline akurat per frame `[5]`.
- **filmcraft** — NLE murni Rust, ~19k★ `[20]`.
- **AVID** — Tauri 2, local-first, BYOM AI, undo berbasis command; masih Phase 0/1 `[18]`.
- **kerf** — Tauri + Svelte + MCP server `[7]`.
- Median bintang editor AI berbasis Tauri: 0–7 (`bhippi`, `foxscreen`, `palmier-win`, `AVID`) → **banyak percobaan, sedikit matang**.

### 2.4 Animasi 3D

- **Blender MCP** (`ahujasid/mcp-for-blender`) — MIT, **36.073★**, addon + server MCP, integrasi ke Claude Code/Codex/Cursor/OpenCode `[16]`.
- **Three.js headless deterministik**: Playwright + `--enable-unsafe-swiftshader` → `ffmpeg -framerate N -i frames/f%04d.png` `[26]`; **Cadra** (WebGPU + WebCodecs, byte-identik) `[25]`; **Remotion `@remotion/three`** dengan `useCurrentFrame()` + ANGLE/SwiftShader `[27]`.

---

## 3. Apa kata komunitas

| Sinyal | Bukti | Konsekuensi desain |
|---|---|---|
| Benci langganan & kredit hangus | "I really don't want to commit to another monthly subscription just for the occasional need to generate a few clips" `[12]` | lisensi sekali + BYOK (D3) |
| BYOK dipilih agar tidak jadi perantara tagihan | "the limit is determined by your own provider account… I won't ever have to inform you that you've exhausted your monthly quota" `[11]` | app tidak pernah menjual kredit |
| Markup kredit tidak transparan | "the actual unit price becomes obscure… credits vary with resolution but don't scale like token costs" `[11]` | estimator biaya + ledger nyata (FR-03.5, FR-09.4) |
| Regenerasi satu scene, bukan seluruh video | `[32]` | render per-shot (FR-06.6) |
| Hambatan utama = fragmentasi tool | "the main hurdle wasn't AI quality—it was fragmentation" `[31]` | satu app untuk seluruh alur |
| Konten AI massal merusak kepercayaan | "The YouTube algorithm is quite adept at recognizing low-quality content" `[35]` | review script wajib (D8) |
| Tanpa backoff, tool dibatasi provider | "tools get severely restricted because they lacked adequate backoff and retry" `[36]` | retry + queue per provider (FR-03.7) |
| Subtitle sering phrase-timed | `[37]` | word-level timestamps (FR-06.3) |
| Kreator Shopee kena penalti walau tak sengaja | Threads Malaysia: "Shopee memang guna sistem AI untuk tapis video affiliate… boleh jadi kena violation walaupun tak sengaja" `[43]` | Compliance Checker + preflight (FR-08) |

---

## 4. Bukti teknis stack

- **Tauri 2.13.0** (2026-11-28), CLI/API `@tauri-apps/cli` 2.13.0; sidecar `bundle.externalBin` + `ffmpeg-<target-triple>` + `Command.sidecar` `[34][39]`.
- **Lisensi FFmpeg adalah keputusan arsitektur**: build harus tanpa `--enable-gpl`/`--enable-nonfree` (LGPL-2.1+) `[23]`; proyek produksi lain **menggagalkan build** bila `configure` memuat GPL atau encoder wajib hilang `[24]`; kasus installer GPL dibahas publik sebagai pelanggaran `[38]`. → H.264 lewat **OpenH264 (BSD)** atau encoder hardware OS (D4).
- **Determinisme**: frame = fungsi dari `t`, tanpa wall-clock; render frame → FIFO ke FFmpeg `[25][26][27]`.
- **WebGPU/Three.js masih eksperimental** menurut Three.js & Remotion `[27]` → baseline WebGL2 (D15).

### 4.1 Harga video (snapshot, per detik, fal list price) `[19]`

| Model | 720p | 1080p | Durasi |
|---|---|---|---|
| Kling 4.0 | $0.157 | $0.235 | 3–30 s |
| Kling 3.0 Pro | $0.168 (audio) | — | 3–15 s |
| Veo 3.1 / Fast / Lite | $0.40 / $0.15 / $0.05 | sama / sama / $0.08 | 4/6/8 s |
| Seedance 2.5 | $0.47 | $1.16 | 4–30 s |
| Wan 3.0 | $0.10 | $0.20 | 2–30 s |
| Grok Imagine 1.5 Lite | $0.03 | $0.14 | 1–15 s |

Selisih antar-reseller bisa sampai 5× `[42]`; satu vault bisa berubah tanpa pemberitahuan → harga **disimpan per record job** (D9).

### 4.2 Harga voice `[22][41]`

| Model | Harga | Catatan |
|---|---|---|
| ElevenLabs Flash v2.5 | $40/1M char ≈ $2.16/jam | latensi ~75 ms |
| ElevenLabs v4 / Multilingual v2 | $80/1M char ≈ $4.32/jam | kualitas tertinggi |
| MiniMax Speech 2.8 Turbo/HD | $60 / $100 per 1M char | kloning $1.50/suara |
| Kokoro 82M | **$0 lokal** | Apache-2.0, CPU-able |
| Whisper | $0 lokal / $0.36/jam hosted | word-level timestamps |

---

## 5. Keadaan open source

| Repo | ★ | Status |
|---|---|---|
| `memegyanfactory-gif/bhippi-Video-editor` | 7 | Tauri v2 + Rust + React NLE |
| `Sma1lboy/foxscreen` | 1 | transcript-driven edit |
| `Jasowills/AVID` | 1 | Phase 0 selesai `[18]` |
| `davurpi/palmier-win` | 0 | Tauri 2 + FFmpeg + MCP |
| `Clypra` / `HyperFrames` / `MoneyPrinterTurbo` | 3.4k / 90k / 146k | framework matang |

**Kesimpulan:** komponen keras (decode, timeline, render) sudah tersedia open source. Nilai produk ada di **orkestrasi alur, kualitas review, kepatuhan platform, dan kepercayaan lokal** (key, biaya, data).

---

## 6. Kesempatan (dari §2–§5)

| # | Celah | Bukti | Jawaban di PRD |
|---|---|---|---|
| G1 | BYOK desktop hanya generator klip | `[1][4][10]` | kategori → template → review → render (FR-04, FR-05) |
| G2 | Pipeline lengkap tapi bukan BYOK / bukan model-per-task | `[2][3]` | registry provider & mapping model per task (FR-02, FR-03) |
| G3 | Gagal saat dipakai rutin | `[31]` | proyek persisten + queue + resume (FR-07) |
| G4 | Animasi 3D hanya di tool mahal | `[2][16][25]` | modul animasi Blender-MCP & Three.js (FR-08) |
| G5 | Kredit tidak transparan | `[11][12]` | estimator + ledger (FR-03.5, FR-09.4) |
| G6 | Affiliate Shopee hanya ditempuh manual & rawan penalti | `[43][44][45]` | kategori Shopee + Compliance Checker (FR-04.3, FR-08) |
| G7 | Tidak ada kanban produksi + asset lokal + template | `[31]` | wizard & kanban satu model data (FR-07) |

---

## 7. Kepatuhan platform — **inti riset ini** (Affiliate = Shopee)

Ini bagian yang mengubah desain. Untuk video affiliate Shopee yang dipublikasikan ke YouTube/Instagram/Facebook/TikTok, **tiga lapis aturan bertumpuk**: aturan Shopee (program affiliate), aturan platform distribusi, dan hukum (FTC/UU PDP & perlindungan konsumen). Aplikasi harus bisa memeriksa ketiganya *sebelum* render/post.

### 7.1 Ringkasan lintas platform

| Platform | Wajib untuk video affiliate? | Mekanisme | Aturan yang menyentuh **video** secara langsung | Sumber |
|---|---|---|---|---|
| **Shopee (Affiliate/Video)** | Ya, jika video diunggah ke **Shopee Video** | toggle **Konten dihasilkan AI**; label manual bila toggle belum tersedia | **Label AI mematikan komisi Shopee** (AMS tetap); video produk harus menampilkan produk fisik + penggunaan & manfaat; tidak boleh hasil AI; `#BuatanAI`/`#AI` | `[44][45][46][47]` |
| **YouTube** | Ya (komersial) | deklarasi **paid promotion / Branded Content** di Studio + label **AI use** untuk konten realistis | Label AI otomatis (C2PA/SynthID); pelanggaran → penghapusan/Penalti YPP; Shorts: label tampil sebagai overlay | `[48][49][50]` |
| **Instagram** | Ya | label **Paid partnership** (affiliate link = exchange of value; tak perlu tag partner) | Wajib aktifkan branded content tools; label hanya bisa di app; konten berbayar+AI butuh dua label | `[51][52][53]` |
| **Facebook** | Ya (fan page, bukan profil pribadi untuk Shopee) | Branded content tool + label partner | **Larangan title card di 3 detik pertama**; kartu interstitial ≤ 3 detik; larangan pre/mid/post-roll di video branded | `[54][55][56]` |
| **TikTok** | Ya | toggle **Disclose commercial content** ("Paid partnership"/"Promotional content") + label **AI-generated** | Toggle komersial **wajib** (hashtag saja tidak cukup); AI label untuk media sintetis; **musik wajib dari Commercial Music Library** untuk konten komersial; LIVE dilarang AI voice/prerecorded; minimal 3 detik konten dinamis, bukan still/loop | `[57][58][59][60][61]` |

### 7.2 Shopee — aturan yang paling menentukan

**(a) Konten AI wajib dilabeli.** Kreator wajib melabeli konten yang sepenuhnya atau signifikan dihasilkan AI, lewat toggle **"Konten dihasilkan AI"**; bila belum tersedia, label manual "Dihasilkan AI"/"Buatan AI" atau `#BuatanAI`. Shopee juga bisa menempel label otomatis (`Postingan dilabeli oleh Shopee`) yang **tidak bisa dihapus** walau video tidak dibuat AI — banding hanya lewat CS `[44][45]`.

**(b) Label AI = komisi Shopee dimatikan.** Halaman resmi Shopee MY: *"For creators who label their content as AI-generated, Shopee commissions will be turned off. However, you remain eligible to receive AMS commissions."* `[46]` Ringkasan pihak ketiga mengonfirmasi tabel yang sama: "AI video, label on → Shopee commissions off, AMS commissions still eligible" `[47]`.

> **Konsekuensi produk (paling penting untuk Shopee):** membuat video Shopee yang sepenuhnya AI adalah jalan buntu ekonomi. Video Shopee harus **berbasis footage produk asli**; AI hanya untuk script, voice, caption, grafik, atau editing yang tidak membuat konten dianggap "AI-generated". Aplikasi wajib membedakan **Tingkat AI 0/1/2** (lihat PRD §6.3) dan memperingatkan bahwa Tingkat 2 pada target Shopee = kehilangan komisi.

**(c) Kualitas konten Shopee Video.** Program Creator Levelling mensyaratkan: video orisinal (bukan konten curian, rekaman live, **konten AI**, atau bervideo watermark pihak ketiga); video produk wajib **menampilkan produk fisik** dan mendemonstrasikan **penggunaan dan manfaat**; video repetitif/gaya seragam tidak valid; still image/GIF tidak valid `[45]`.

**(d) Program Afiliasi Shopee (termasuk Indonesia).** Konten yang dilarang: ilegal, tembakau/judi/senjata, pornografi, kekerasan berlebihan, pencemaran nama baik, diskriminasi/ujaran kebencian, malware `[44][62]`. Khusus Facebook: **hanya fan page**, bukan profil pribadi `[63]`. Dilarang menggunakan merek/logo Shopee tanpa izin tertulis, SEM keyword bermerek "Shopee", atau mengubah/membuat turunan Affiliate Link `[63]`. Konten yang dilarang juga tidak boleh dipasangi affiliate link.
- **Aturan Indonesia:** S&K Program Afiliasi Shopee untuk Individu/Perusahaan memuat definisi "Konten yang Dilarang" yang sama `[62]`. Pitch di situs Shopee ID: komisi hingga 4% + Komisi XTRA `[64]`; kategori & rate berbeda per negara, jadi aplikasi **tidak** boleh meng-hardcode angka komisi.

**(e) Penalti Shopee Video (SG, efektif 6 Nov 2026):** gagal mengaktifkan toggle AI = **12 poin penalti + video dihapus**. ≥3 poin: video dihapus; 4–14: video tidak muncul di rekomendasi/discovery; ≥15: **ban permanen + kehilangan hak komisi**; poin reset tiap kuartal `[46]`.

### 7.3 YouTube

- **Branded content / paid promotion.** Sejak Sep 2026 istilah resmi berubah dari "Paid Product Placements" ke **Branded Content Policy**; deklarasi di Studio memunculkan label penonton; YouTube menjalankan **deteksi otomatis** dan dapat menerapkan label sendiri bila kreator tidak mendeklarasikan `[48][49]`.
- **AI disclosure.** Wajib untuk konten yang *secara realistis* dibuat/diubah AI (orang nyata seolah berkata/berbuat sesuatu, peristiwa/ tempat nyata diubah, adegan realistis yang tidak terjadi, musik yang jadi fokus). **Tidak wajib** untuk script/outline AI atau koreksi warna — penting untuk aplikasi: AI script *tidak* memicu label YouTube, tapi visual realistis *memicu*. Label AI sendiri **tidak** menurunkan jangkauan/monetisasi `[50][66]`.
- **Automatic detection**: C2PA + SynthID bisa melabeli tanpa pilihan kreator; risiko tidak melabeli: penghapusan konten, suspensi YPP `[50][67]`.
- **Affiliate**: YouTube tidak menyebut "affiliate link" secara eksplisit, tapi FTC mewajibkan pengungkapan; praktik aman = deklarasi paid promotion + disclosure verbal/deskripsi `[65][68]`.
- **Musik**: konten berbayar tetap tunduk pada Content ID; jangan pakai musik berhak cipta — pakai library berlisensi komersial.

### 7.4 Instagram & Facebook (Meta)

- **Affiliate link = branded content.** "Posts featuring affiliate links earn commissions on sales and constitute an exchange of value" → **wajib label Paid partnership**; label untuk affiliate **tidak perlu** menandai partner `[51][52]`.
- **Hanya bisa via aplikasi Instagram** untuk menambah label; mitra harus punya akun profesional; jika ditolak mitra, label dihapus `[53]`.
- **Format video branded content (Facebook Branded Content Policies)**: **title card dalam 3 detik pertama dilarang**; kartu interstitial maksimum **3 detik**; **tanpa pre/mid/post-roll ads** di dalam video/suara; konten branded hanya di surface yang mendukung tool (Pages, grup, profil professional, akun IG profesional) `[54]`.
- **Eligibility**: wajib punya presence terverifikasi, patuh Community Standards, bukan misinformation; kategori tertentu butuh pre-authorization & age-gating `[55][56]`.
- **Shopee menyilang**: jika distribusi via Facebook, aturan Shopee **mewajibkan fan page**, bukan profil pribadi `[63]`.

### 7.5 TikTok

- **Toggle komersial wajib.** Branded Content Policy (berlaku 30 Okt 2026; TikTok Shop Creator Terms 28 Agu 2026) menyatakan branded content termasuk "a product or service for which you will receive a commission on any sales" → **wajib mengaktifkan "Disclose commercial content"**; hashtag saja **tidak** memicu label Paid partnership `[57][58][59][60]`.
- **Label AI.** Media realistik hasil AI harus dilabeli (on-screen text, watermark, stiker, deskripsi, atau setting AI-generated); TikTok juga bisa melabeli otomatis dari metadata/C2PA `[60][69]`.
- **Musik.** Hampir **seluruh konten komersial** (termasuk affiliate) hanya boleh memakai musik dari **Commercial Music Library** atau lisensi yang dimiliki kreator; personal account kehilangan akses library normal begitu ada deklarasi berbayar `[61][70]`.
- **Format video Shopee/TikTok Shop.** Butuh ≥3 detik konten dinamis (bukan still/loop); AI harus menampilkan produk nyata dan hasil yang realistis; **AI voice/prerecorded dilarang di LIVE**; jangan pakai watermark platform lain `[69][71]`.
- **Konsekuensi**: video dengan watermark platform lain (mis. "terlihat direpost dari TikTok") ditolak Shopee `[45]`; aplikasi harus memastikan **export bersih watermark** dan menyimpan asset per platform.

### 7.6 Aturan Lintas Platform yang Harus Menjadi Fitur Aplikasi

| # | Aturan | Platform | Penerapan di produk |
|---|---|---|---|
| C1 | Affiliate = iklan, harus diungkap | Semua + FTC | template disclosure + checklist posting |
| C2 | Label AI wajib untuk media realistis | Shopee, YouTube, TikTok, Meta (`[44][50][60]`) | Compliance Checker mendeteksi shot realistis & menyarankan level AI |
| C3 | Label AI mematikan komisi Shopee | Shopee `[46]` | **Guardrail**: target Shopee → AI maks Tingkat 1, peringatan keras bila Tingkat 2 |
| C4 | TikTok: musik dari CML | TikTok `[61]` | library musik berlisensi saja + warning |
| C5 | Facebook: tanpa title card 3 detik pertama | Meta `[54]` | template validator per platform |
| C6 | Video Shopee: produk fisik + penggunaan & manfaat | Shopee `[45]` | template wajib shot produk + demo |
| C7 | Video harus orisinal, tanpa watermark pihak ketiga | Shopee, TikTok `[45][69]` | export bersih watermark; deteksi watermark |
| C8 | Tidak boleh still/GIF | Shopee `[45]` | validator konten dinamis ≥3 detik |
| C9 | Penalti poin & ban | Shopee `[46]` | preflight warning + penjelasan konsekuensi |
| C10 | Segmentasi asset per platform (16:9, 9:16, 1:1) & per caption | Semua | asset graph & variant render |

### 7.7 Yang **tidak** boleh diasumsikan aplikasi

- Bahwa label AI otomatis memenuhi kewajiban hukum — platform tetap bertanggung jawab penuh atas kontennya.
- Bahwa aturan Shopee ID = Shopee SG/MY (program, komisi, dan definisi berbeda; jangan hardcode).
- Bahwa "video buatan AI" dilarang total — tidak; yang dilarang adalah **dugaan nilai/ketidaksesuaian produk**, dan konsekuensinya pada komisi.
- Bahwa lintas-platform satu export cukup — masing-masing punya aturan disclosure, musik, dan format.

---

## 8. Rekomendasi riset → keputusan

1. Tauri 2.13 + FFmpeg LGPL + Remotion/Three.js + MCP Blender (D1, D4, D5, D6, D7).
2. BYOK tanpa perantara (D3).
3. Review script = gate (D8).
4. Estimasi & snapshot biaya (D9).
5. Tiga kategori: Short, Long, **Shopee Affiliate** (D10).
6. **Kepatuhan platform sebagai fitur inti** (D11) — tanpa ini, produk menghasilkan video yang bisa kena penalti Shopee.
7. Animasi sebagai modul asset, opt-in (D7, D15).

## 9. Riset lanjutan yang belum ditutup

| Topik | Kenapa belum | Cara menutup |
|---|---|---|
| Shopee Video API/upload resmi | Kebijakan upload boleh berubah; belum ada dokumentasi publik yang stabil | Cek program mitra API Shopee |
| Klaim AMS commission tetap jalan saat label AI | Baru dari dokumentasi MY/SG, bukan ID | Uji akun uji (jangan dijanjikan di UI) |
| Deteksi watermark otomatis | Belum ada model terbuka yang akurat untuk semua platform | Spike: klasifikasi watermark dengan CLIP/OCR |
| Kualitas lip-sync per provider untuk Affiliate | Belum ada uji A/B | Spike: 5 model × 3 skrip, ukur drift |
| WebGL2 di WebView OS | WebView2/WKWebView berbeda dari Chromium | Spike: 100 frame identik-byte |
| Blender headless (`-b`) + MCP addon | Addon butuh GUI untuk beberapa operator | Spike: `blender -b -P` |

---

## Sources

[1] https://www.byokstudio.com
[2] https://www.reuters.com/press-releases/youart-launches-desktop-app-ai-video-agent-2026-11-13
[3] https://cliptude.com/offline-ai-video-editor
[4] https://assetlab.coastalcreativelab.com/blog/ai-image-and-video-generator-no-subscription
[5] https://github.com/AIEraDev/Clypra
[7] https://github.com/OrellBuehler/kerf
[8] https://takemyrepo.com/gh/jutsuhq/jutsu-studio
[9] https://www.photoaistudio.com/blog/videoaistudio-free-ai-video-automation-desktop-app
[10] https://www.producthunt.com/products/studio-for-replicate
[11] https://www.reddit.com/r/SideProject/comments/1w3eom0/
[12] https://www.reddit.com/r/generativeAI/comments/1vmexwd/
[13] https://www.reddit.com/r/generativeAI/comments/1uhzeqa/
[14] https://github.com/heygen-com/hyperframes
[15] https://github.com/harry0703/MoneyPrinterTurbo
[16] https://github.com/ahujasid/blender-mcp
[18] https://github.com/Jasowills/AVID
[19] https://assetlab.coastalcreativelab.com/models
[20] https://storytold.dev
[22] https://rakazo.com/voice-providers/
[23] https://github.com/kreokit/captions
[24] https://github.com/selvin-puce/framescale
[25] https://github.com/YASSERRMD/Cadra
[26] https://github.com/matinsizen/ai-3d-animator-skill
[27] https://convert.remotion.dev/docs/three-webgpu-canvas
[29] https://en.ai-pedias.com/blog/ai-ugc-video-ads-complete-comparison-2026
[30] https://fieldnotes-guide.com/en/ai-ugc-video-generator
[31] https://www.reddit.com/r/Easytubers/comments/1q12qcv/
[32] https://longformstudio.app/articles/is-youtube-automation-legit
[33] https://github.com/DmitriyGolub/threejs-devtools-mcp
[34] https://www.reddit.com/r/tauri/comments/1ftu1y7/
[35] https://www.reddit.com/r/SideProject/comments/1k3xzoc/
[36] https://www.reddit.com/r/SaaS/comments/1riercp/
[37] https://dev.to/fun_fun_19313eced54af3c68/reddit-to-youtube-automation-in-n8n-the-7-stage-blueprint-2ckg
[38] https://www.reddit.com/r/macapps/comments/1lxxaq8/
[39] https://github.com/FisiFla/replayed/blob/main/docs/packaging.md
[41] https://csuite.so/blog/best-ai-voice-models-text-to-speech
[42] https://apipricing.ai/platforms/fal
[43] https://www.threads.com/@meta.ai/post/DZkKJi5jtw2/
[44] https://help.shopee.co.id/portal/10/article/197077
[45] https://help.shopee.sg/portal/10/article/199073
[46] https://help.shopee.sg/portal/10/article/201777
[47] https://gotchaa-lab.com/blog/2026-08-18-ai-product-video-malaysia
[48] https://support.google.com/youtube/answer/10008196
[49] https://ppc.land/youtube-will-label-brand-deals-that-creators-fail-to-disclose/
[50] https://support.google.com/youtube/answer/14328491
[51] https://help.instagram.com/616901995832907
[52] https://help.instagram.com/1317960375957564/
[53] https://help.instagram.com/1109894795810258
[54] https://business.facebook.com/policies/brandedcontent/
[55] https://help.instagram.com/1372533836927082
[56] https://en-gb.facebook.com/business/help/653146638176520
[57] https://ads.us.tiktok.com/resources/help/article/about-the-content-disclosure-setting-for-creators
[58] https://ugc.live/tiktok-faceless-affiliate-policy
[59] https://seller-us.tiktok.com/university/essay?knowledge_id=6314510387906350&lang=en
[60] https://moras.ai/blog/tiktok-ai-content-rules
[61] https://www.soundstripe.com/blogs/tiktok-music-licensing-rules
[62] https://help.shopee.co.id/portal/4/article/71217
[63] https://help.shopee.sg/portal/4/article/77189-Shopee-Affiliate-Program
[64] https://shopee.co.id/m/affiliates
[65] https://subforsub.org/blog/YouTube%20Brand%20Deal%20Disclosure:%202026%20Ultimate%20Compliance%20Guide
[66] https://support.google.com/youtube/blog/424874071/updates-to-ai-content-disclosure-and-labels
[67] https://support.google.com/youtube/thread/458476782
[68] https://www.socialmediatoday.com/news/youtube-updates-branded-content-sourcing-and-disclosures/829643/
[69] https://seller-us.tiktok.com/university/essay?knowledge_id=4984474064766737&lang=en
[70] https://ads.us.tiktok.com/resources/help/article/about-music-copyright-for-tiktok-one-creator-collaborations
[71] https://seller-us.tiktok.com/university/essay?knowledge_id=7224606040442645&lang=en
