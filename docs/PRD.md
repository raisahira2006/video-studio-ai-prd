# PRD — Video Studio Desktop
**Versi:** 1.1 · **Tanggal:** 2026-11-29 · **Status:** draft untuk review
**Sumber riset:** [RESEARCH.md](RESEARCH.md) v1.1 · **Keputusan:** [DECISIONS.md](DECISIONS.md), [ADR-001..020](adr/)
**Nama kerja:** `video-studio` (kode) / "Video Studio" (produk)

Dokumen ini adalah **sumber kebenaran**. Dokumen turunan (FSD, TRD, DATABASE, CLOUD, FLOWS, RBAC, QA, SECURITY, OPS, ROADMAP) mengutip ID di sini dan **kalah** jika berbeda.

---

## 1. Ringkasan & masalah

Pembuat konten menggunakan **5–8 alat** untuk satu video: LLM untuk script, TTS untuk suara, generator gambar/video untuk visual, editor untuk potong-tempel, dan marketplace untuk affiliate. Riset komunitas menemukan hambatan utamanya bukan kualitas AI, melainkan **fragmentasi** dan **biaya tidak transparan** `[R31]`, ditambah risiko baru: aturan platform yang mematikan komisi bila video berlabel AI `[R46]`.

**Video Studio Desktop** menyatukan alur menjadi satu aplikasi lokal (Tauri): tambah provider & model → pilih model per task → pilih kategori → pilih asset → pilih template → review script → render → cek kepatuhan per platform → ekspor. Semua memakai **API key pengguna (BYOK)**, data di mesin pengguna, dan harga provider ditampilkan apa adanya.

## 2. Persona

| ID | Persona | Kebutuhan utama | Batasan |
|---|---|---|---|
| P1 | **Kreator Short solo** (TikTok/Reels/Shorts) | cepat, template, caption otomatis | non-teknis, budget sensitif |
| P2 | **YouTuber long-form faceless** | script panjang, konsistensi visual, narasi | butuh kontrol kualitas, regenerasi per scene |
| P3 | **Afiliator Shopee** | import produk, demo produk nyata, patuh aturan Shopee | **tidak boleh** video AI penuh di Shopee Video |
| P4 | **Agency multi-brand** ("Multy") | banyak klien, brand kit, varian platform, laporan biaya | butuh jejak audit & batas biaya |
| P5 | **Hacker/power user** | MCP, scene kode, Three.js/Blender | menuntut kontrol penuh, tanpa vendor lock |

## 3. Tujuan terukur

| ID | Tujuan | Metrik | Target |
|---|---|---|---|
| G1 | Satu alur, satu app | waktu dari ide → MP4 30 detik | ≤ 12 menit (short, 6 shot, setelah provider terkonfigurasi) |
| G2 | Biaya transparan | selisih estimasi vs aktual | median ≤ 15% |
| G3 | Kualitas script terkendali | proyek ter-render dengan script `approved` | 100% |
| G4 | Kepatuhan | video dengan temuan `error` yang lolos ke render | 0 |
| G5 | Lokal & privat | panggilan ke server kami | 0 |
| G6 | Regenerasi murah | biaya regenerasi 1 shot dibanding full render | ≤ 1/N shot |
| G7 | Keandalan | render gagal yang tidak dapat di-resume | 0 |

## 4. Ruang lingkup

**Termasuk v1.0**
- Registry provider & model (built-in + custom OpenAI-compatible), mapping model per task, uji koneksi.
- Kategori kelas satu: **Short**, **Long**, **Shopee Affiliate** (ADR-010). v1.0 juga menyediakan 5 kategori turunan berbasis Three.js (`explainer3d`, `explainer2d`, `comparison`, `teardown`, `howto` — `NEW-CATEGORIES.md`), dengan `explainer3d` sebagai satu-satunya yang wajib penuh (FR-15); empat sisanya boleh menyusul pada rilis patch. Alasan pemisahan: kategori turunan berbagi mesin scene dengan `explainer3d`; menahannya tidak menambah risiko, tetapi menahan `explainer3d` menunda nilai utama.
- Asset: upload, stok (Pexels/Pixabay via key), hasil AI, scene Three.js, render Blender.
- Template video berparameter (HTML/React compositions).
- Generator & editor script termasuk shot list, prompt visual, VO, hook/CTA.
- **Review gate** + versi script.
- Render deterministik per shot, queue, resume, estimasi & ledger biaya.
- **Compliance Checker** (Shopee ID, YouTube, Instagram, Facebook, TikTok) + checklist posting.
- Wizard & Kanban.
- Workspace multi-brand, varian delivery per platform.
- Klien MCP (Blender, three.js) + MCP server eksposur.
- **Library reusable**: resep flow produksi & script siap pakai (simpan, pakai ulang, edit, hapus).
- **Paket berversi**: skill, resep, dan **playbook algoritma** yang dapat diperbarui, difork, ditambah, dipin, dan di-rollback tanpa rilis app.
- **Instalasi berbasis pemeriksaan**: cek requirement sebelum pasang, persetujuan pengguna per item, hanya yang kurang dipasang (INSTALL.md).
- **Kategori 3D Explainer**: cutaway mesin/sistem, cue menempel pada kata, precheck sebelum render (pola dipelajari dari skill komunitas, lihat CASE-3D-ENGINEERING.md).
- **Loop adaptif**: impor metrik nyata → eksperimen satu variabel → usul revisi kerangka → setujui/rollback (kerangka berubah mengikuti lapangan).

**Tidak termasuk v1.0**
- Upload/auto-post ke platform (termasuk Shopee Video) — v1.2, menunggu API resmi.
- Timeline NLE presisi tinggi (trim/keyframe manual lanjutan) — v1.1 minimal (trim, swap, caption).
- Render cloud/farm, kolaborasi real-time, akun tim server-side.
- Model lokal berat (video diffusion lokal) — v2 (butuh GPU).
- Pembelian kredit/langganan — selamanya tidak (ADR-003).

## 5. Peran

| Peran | Deskripsi | Data scope |
|---|---|---|
| **Owner** | pemilik instalasi | semua workspace |
| **Editor** (v1.1, opsional multi-user lokal) | membuat/mengedit proyek | workspace yang di-assign |
| **Viewer** | melihat & memberi komentar | hanya proyek yang dibagikan |

v1.0: instalasi single-user (Owner). Multi-user lokal ditunda ke v1.1 (RBAC.md).

## 6. Aturan inti

### 6.1 Provider & model
- Provider = `{id, kind, base_url, auth_ref, capabilities[]}`. `kind` ∈ `openai_compatible | anthropic | google | fal | replicate | openrouter | elevenlabs | minimax | local_openai`.
- Model = `{id, provider_id, display_name, task_capabilities[], pricing, limits}`.
- `task_capabilities` ∈ `script | research | image | video | tts | music | subtitle | vision | scene3d`.
- **Model aktif per task** disimpan per workspace (default) dan bisa ditimpa per proyek.

### 6.2 Kategori video (ADR-010)

| Kategori | Rasio | Durasi target | Jumlah shot | Struktur | Template | Compliance profile |
|---|---|---|---|---|---|---|
| Short | 9:16 | 15–60 s | 4–10 | hook (0–3 s) → body → CTA | vertical-fast, caption-bold, split-screen | `short_generic` |
| Long | 16:9 | 3–15 menit | 20–80 (bab) | cold open → bab → recap → CTA | chaptered, documentary, explainer | `long_generic` |
| Shopee Affiliate | 9:16 **dan** 1:1 | 15–60 s (Shopee Video) | 3–8 | hook → masalah → demo produk → manfaat → CTA | shopee-demo, unboxing, before-after | **`shopee_id`** |

### 6.3 Tingkat AI (konsep kunci)

| Level | Definisi | Contoh | Label AI platform | Komisi Shopee |
|---|---|---|---|---|
| **L0** | AI hanya membantu pra-produksi (riset, script, caption, editing) — frame akhir berbasis footage asli | footage produk diambil kamera, VO AI, caption AI | tidak perlu (platform) | **aman** |
| **L1** | AI menghasilkan elemen non-realistis/grafis (grafik, teks, transisi, background abstrak) | motion graphic penjelas | tergantung platform | **aman** jika tidak dianggap "konten dihasilkan AI" |
| **L2** | AI menghasilkan media realistis (orang/adegan/produk sintetis, I2V dari foto produk) | presenter AI, demo produk hasil AI | **wajib** | **komisi Shopee dimatikan** `[R46]` |

Aturan sistem:
- **R-6.3a** Proyek dengan target Shopee Video: `ai_level` maksimum **L1** dan `must_use_real_product_footage = true`; L2 memicu `error` (FR-08.3).
- **R-6.3b** `ai_level` dihitung dari komposisi shot (`shot_kind` + `source_kind`), bukan dipilih bebas; pengguna dapat melihat rincian per shot.

### 6.4 Review script (ADR-008)
- `script.status` ∈ `draft | generated | edited | approved | rejected`.
- Render tidak bisa dimulai jika status ≠ `approved`.
- Approval menyimpan `approved_hash = sha256(canonical_script)`, `approved_at`, `model_id`, `prompt_version`.
- Perubahan apa pun yang mengubah hash → status kembali `edited`.

### 6.5 Keputusan tentang asset
- Asset content-addressed (`sha256`), dengan `license`, `source`, `platform_clearance[]`, `ai_level`, `has_watermark`.
- Asset yang `has_watermark = true` atau `ai_level = 2` tidak boleh dipakai pada proyek bertarget Shopee (R-8.4).

### 6.6 Render
- Unit kerja: `render_job` per proyek, terbagi `render_unit` per shot.
- Resumable, retry eksponensial (maks 5, jitter), rate limit per provider.
- Output: `shot_N.mp4` (atau PNG-seq) → concat → audio mix → subtitle burn (opsional) → `final.mp4`.

## 7. Alur pengguna

### 7.1 Wizard (P1/P3, proyek baru)
1. **Pilih workspace** (brand) → 2. **Kategori** → 3. **Target platform** (multi) → 4. **Brief** (topik/produk) → 5. **Pilih model per task** (dengan estimasi biaya) → 6. **Asset** → 7. **Template** → 8. **Script** (generate → edit → **approve**) → 9. **Preflight kepatuhan** → 10. **Render** → 11. **Ekspor & checklist posting**.

### 7.2 Kanban (P2/P4)
Kolom: `Ide · Script · Asset · Template · Review · Render · Selesai`. Drag-and-drop mengubah `pipeline_stage` dengan validasi identik dengan wizard.

### 7.3 Shopee Affiliate (P3) — alur khusus
1. Import produk (manual: nama, harga, kategori, gambar/foto yang pengguna miliki; URL opsional untuk referensi).
2. Pilih template `shopee-demo`.
3. Rekam/upload **footage produk asli** (wajib ≥ 3 shot: produk, penggunaan, manfaat).
4. AI menulis hook/body/CTA + paragraf manfaat **dari fakta listing** (tanpa menambah klaim).
5. Approve script (klaim diverifikasi).
6. Preflight: cek AI level ≤ L1, tidak ada watermark, ada produk + demo, tidak ada still/GIF, durasi 15–60 s.
7. Render 9:16 dan/atau 1:1, caption + `#BuatanAI` bila ada elemen AI.
8. Checklist posting: toggle Konten Dihasilkan AI di Shopee Video (bila perlu), toggle komersial + musik CML di TikTok, Paid partnership di IG, deklarasi di YouTube.

## 8. Kebutuhan fungsional

Format: `ID | Kebutuhan | Kriteria penerimaan (terukur)`.

### FR-01 Onboarding & Workspace
| ID | Kebutuhan | Kriteria penerimaan |
|---|---|---|
| FR-01.1 | Buat workspace (brand) dengan nama, logo, warna, font, voice default | Workspace tersimpan; brand kit dipakai otomatis oleh template |
| FR-01.2 | Wizard onboarding pertama kali: tambah ≥1 provider LLM dan ≥1 provider TTS | Tidak bisa lanjut tanpa minimal LLM; status "Siap" tampil setelah uji koneksi sukses |
| FR-01.3 | Import/ekspor konfigurasi workspace (tanpa key) | Ekspor JSON valid; impor meminta key kembali; tidak ada key di file |
| FR-01.4 | Batas biaya per workspace (bulanan & per proyek) | Job ditolak dengan pesan jelas jika estimasi melewati batas |

### FR-02 Provider & Model
| ID | Kebutuhan | Kriteria penerimaan |
|---|---|---|
| FR-02.1 | Tambah provider (built-in: OpenAI, Anthropic, Google, fal, Replicate, OpenRouter, ElevenLabs, MiniMax; custom OpenAI-compatible) | Form memvalidasi base URL; key disimpan di OS keychain; uji koneksi mengembalikan status & latensi |
| FR-02.2 | Katalog model per provider dari manifest JSON | Model tampil dengan kapabilitas & harga; harga bisa diperbarui tanpa rilis app |
| FR-02.3 | Tambah model custom (id, kapabilitas, pricing unit) | Model custom bisa dipilih di mapping task |
| FR-02.4 | Uji model: 1 call minimal (mis. "ping") dengan estimasi biaya | Hasil sukses/gagal + biaya tercatat di ledger |
| FR-02.5 | Nonaktifkan/hapus provider | Job berjalan yang memakai provider itu ditandai terblokir, tidak crash |

### FR-03 Model per Task
| ID | Kebutuhan | Kriteria penerimaan |
|---|---|---|
| FR-03.1 | Mapping `task → model` di level workspace | Tersimpan per task: script, research, image, video, tts, music, subtitle, scene3d |
| FR-03.2 | Override per proyek | Override tersimpan di proyek; nilai workspace tidak berubah |
| FR-03.3 | Validasi kapabilitas | Model tanpa `tts` tidak bisa dipilih untuk task tts (dropdown menolak) |
| FR-03.4 | Mode "Pilih termurah per task" (opt-in) | Bila aktif, sistem memilih model dengan harga terendah **yang kapabel**; pilihan akhir terlihat sebelum eksekusi |
| FR-03.5 | Estimasi biaya pra-eksekusi | Panel menampilkan total & rincian per task/shot; konfirmasi wajib |
| FR-03.6 | Fallback model | Bila provider gagal (5xx/timeout) setelah retry, sistem menawarkan model fallback yang dikonfigurasi; tidak pernah diam-diam mengganti model |
| FR-03.7 | Rate limit & retry | Retry eksponensial maks 5; queue per provider; permintaan yang ditolak 429 dijadwalkan ulang, bukan dibuang |

### FR-04 Kategori & Asset
| ID | Kebutuhan | Kriteria penerimaan |
|---|---|---|
| FR-04.1 | Pilih kategori (Short/Long/Shopee Affiliate) | Rasio, durasi target, template, dan profil kepatuhan otomatis terkunci |
| FR-04.2 | Asset library per workspace: filter jenis, sumber, lisensi, level AI, watermark | Filter & pencarian menghasilkan subset yang benar |
| FR-04.3 | Import produk Shopee (manual) | Produk punya nama, harga, kategori, deskripsi; dipakai generator script |
| FR-04.4 | Cari stok (Pexels/Pixabay) dengan key pengguna | Hasil tampil dengan lisensi; pencarian gagal menampilkan error yang jelas |
| FR-04.5 | Asset animasi: scene Three.js dan render Blender | Scene/prerender diimpor sebagai asset `three_scene`/`blender_render`; metadata menyimpan sumber & parameter |
| FR-04.6 | Upload media lokal | Hash dihitung; duplikat terdeteksi; probe menyimpan resolusi, durasi, fps |

### FR-05 Script
| ID | Kebutuhan | Kriteria penerimaan |
|---|---|---|
| FR-05.1 | Generate script dari brief + kategori + template | Script berisi hook, body per shot, CTA, prompt visual per shot, teks VO |
| FR-05.2 | Editor script dengan struktur per shot | Edit teks VO & prompt visual; total durasi perkiraan diperbarui |
| FR-05.3 | Versi script | Setiap generate/edit menyimpan versi; bisa dibandingkan & dikembalikan |
| FR-05.4 | Approval gate | Tombol render nonaktif sampai status `approved`; approval menyimpan hash, waktu, model |
| FR-05.5 | Pembatalan approval | Edit setelah approval mengembalikan status ke `edited` dan render dibatalkan |
| FR-05.6 | Translatif: script multi-bahasa | Pilih bahasa output (minimal id, en); script menyimpan `language` |

### FR-06 Render
| ID | Kebutuhan | Kriteria penerimaan |
|---|---|---|
| FR-06.1 | Render per shot | Setiap shot menghasilkan artefak terpisah; bisa dirender ulang sendiri |
| FR-06.2 | TTS per shot + alignment | Audio per shot dengan word-level timestamps; subtitle dibangkitkan dari alignment |
| FR-06.3 | Subtitle word-level | File SRT + overlay burn-in; sekurangnya 95% kata punya timestamp |
| FR-06.4 | Assembly | Concat shot + mix musik + ducking audio + burn subtitle → `final.mp4` dengan H.264 + AAC |
| FR-06.5 | Queue & resume | Bila app ditutup, job melanjutkan dari unit terakhir; state tidak hilang |
| FR-06.6 | Regenerasi parsial | Regenerasi satu shot tidak memanggil provider untuk shot lain (dibuktikan log & ledger) |
| FR-06.7 | Progress & log | Progress per unit, log yang bisa dibuka & diekspor |
| FR-06.8 | Batal & bersihkan | Pembatalan menghentikan proses, menandai unit, tidak meninggalkan file setengah jadi di library |

### FR-07 Wizard & Kanban
| ID | Kebutuhan | Kriteria penerimaan |
|---|---|---|
| FR-07.1 | Wizard stepper | Langkah tidak bisa dilompati bila prasarat belum terpenuhi (pesan jelas) |
| FR-07.2 | Kanban | Drag antar kolom memvalidasi guard; yang gagal kembali ke posisi semula dengan alasan |
| FR-07.3 | Filter & pencarian papan | Filter per kategori/workspace/platform/status |
| FR-07.4 | Duplikasi proyek | Duplikat mempertahankan struktur, membuang approval & artefak render |

### FR-08 Compliance Checker
| ID | Kebutuhan | Kriteria penerimaan |
|---|---|---|
| FR-08.1 | Ruleset ber-versi per platform & negara | UI menampilkan `ruleset_version` dan tanggal berlaku; checker menolak ruleset usang (> 180 hari) dengan warning |
| FR-08.2 | Cek multi-platform per variant | Checklist per platform: disclosure, label AI, musik, format, watermark, durasi |
| FR-08.3 | Guardrail Shopee | Target Shopee + AI Level 2 → `error` yang memblokir render final; pesan menjelaskan komisi dimatikan `[R46]` |
| FR-08.4 | Cek asset | Asset ber-watermark atau AI Level 2 pada proyek Shopee → `error` |
| FR-08.5 | Cek wajib shot Shopee | Target Shopee tanpa shot produk/demo → `error` |
| FR-08.6 | Cek Meta title card | Target IG/FB + title card di 3 detik pertama → `warning`/`error` sesuai ruleset |
| FR-08.7 | Cek musik commercial | Target TikTok + musik bukan CML/lisensi komersial ditandai → `error` |
| FR-08.8 | Checklist posting manual | Menghasilkan daftar toggle/label per platform yang bisa dicentang & disimpan sebagai bukti |
| FR-08.9 | Disclaimer | Setiap temuan menyertakan sumber URL & tanggal; app menyatakan bukan nasihat hukum |

### FR-09 Biaya
| ID | Kebutuhan | Kriteria penerimaan |
|---|---|---|
| FR-09.1 | Estimasi pra-render | Total + rincian; wajib konfirmasi |
| FR-09.2 | Snapshot harga | Record job menyimpan harga & unit saat eksekusi; perubahan harga tidak mengubah job lama |
| FR-09.3 | Ledger biaya | Semua panggilan tercatat (model, unit, qty, biaya, waktu, status) |
| FR-09.4 | Dashboard biaya | Aggregasi per workspace/proyek/provider/model/bulan |
| FR-09.5 | Ekspor CSV | CSV bisa diimpor ke spreadsheet tanpa pembersihan |

### FR-10 Animasi (Blender & Three.js)
| ID | Kebutuhan | Kriteria penerimaan |
|---|---|---|
| FR-10.1 | Deteksi Blender & addon MCP | Status terdeteksi/tidak; panduan instalasi tampil bila tidak ada |
| FR-10.2 | Jalankan tool MCP Blender | Perintah `scene.*` berjalan; operasi destruktif butuh konfirmasi |
| FR-10.3 | Editor scene Three.js | Scene dapat dibuat dari template, diubah parameter, dipratinjau, dan dirender |
| FR-10.4 | Render animasi ke asset | Output masuk asset library dengan `source_kind` benar |
| FR-10.5 | Ekspos MCP server | Agent eksternal bisa memanggil `project.*`, `asset.*`, `render.*` dengan izin |

### FR-12 Library Reusable (resep flow & script)

| ID | Kebutuhan | Kriteria penerimaan |
|---|---|---|
| FR-12.1 | Simpan proyek sebagai **resep flow**: urutan langkah, skill per langkah, model per task, template, parameter skill | Resep tersimpan tanpa media & tanpa key; bisa dipakai pada proyek baru |
| FR-12.2 | Simpan script (approved atau draft) ke **library script** | Tersimpan dengan nama, kategori, bahasa, jumlah kata, durasi estimasi, tags |
| FR-12.3 | Pakai ulang resep saat proyek baru | Proyek baru mengisi langkah, model mapping, template & parameter dalam sekali aksi; stage dimulai di `idea` |
| FR-12.4 | Pakai ulang script ke proyek | Script disalin sebagai **versi baru** (`status=edited`), tidak menempel ke library → perubahan proyek tidak mengubah library |
| FR-12.5 | Edit item library | Rename, ubah isi script, ubah langkah resep; setiap simpan menaikkan `version` dan menyimpan riwayat |
| FR-12.6 | Hapus item library | Hapus script library ikut menghapus riwayat versinya (cascade); proyek yang pernah memakainya **tidak** terhapus, hanya kehilangan tautan |
| FR-12.7 | Arsip vs hapus | Arsip menyembunyikan dari pemilih tanpa menghapus; hapus = `deleted_at` (soft) lalu purge permanen via aksi eksplisit |
| FR-12.8 | Pencarian & filter library | Filter per kategori, bahasa, tag, status; pencarian nama/isi |
| FR-12.9 | Penghitung pemakaian | `use_count` & `last_used_at` diperbarui tiap pakai ulang |
| FR-12.10 | Nama unik per workspace | Menyimpan nama ganda menampilkan konflik dan menawarkan nama alternatif |

**Aturan:**
- Resep **tidak menyimpan** key, media, atau hasil render — hanya konfigurasi. Media tetap di asset library.
- Script library menyimpan `content_json` (sumber kebenaran); `content_md` hanya tampilan.
- Script yang dipakai ulang **wajib melalui approval lagi** (hash berbeda) — library tidak mewarisi approval.

### FR-13 Paket yang Dapat Diperbarui & Ditambah

| ID | Kebutuhan | Kriteria penerimaan |
|---|---|---|
| FR-13.1 | Semua skill, resep, dan playbook algoritma disimpan sebagai **paket berversi** (`vendor/name@semver`) | Paket tampil di Library → Paket dengan versi, kanal, dan tanggal berlaku |
| FR-13.2 | Perbarui paket dari kanal `stable`/`beta` | Pemeriksaan manual/terjadwal menampilkan daftar pembaruan; MINOR/PATCH sekali klik, MAJOR wajib konfirmasi diff kontrak |
| FR-13.3 | **Tidak ada auto-update di latar** | Paket terpasang tidak berubah tanpa aksi pengguna; proyek menyimpan `lock` versi |
| FR-13.4 | Ubah paket bawaan | Duplikat/fork menjadi `local`; upstream tetap utuh; ada diff "ambil pembaruan upstream" |
| FR-13.5 | Tambah paket baru | UI "Paket baru" (playbook/skill/resep) atau impor folder/ZIP; validasi wajib sebelum aktif |
| FR-13.6 | Tambah **playbook algoritma viral baru** | Form sinyal + bobot + sumber; wajib `source_url` & `source_date`; tanpa sumber primer ditandai `community_claim` |
| FR-13.7 | Tingkat keyakinan terlihat | UI menampilkan `confidence` high/medium/low dan label "klaim komunitas" |
| FR-13.8 | Rollback & revokasi | Kembali ke versi sebelumnya; paket dicabut tidak bisa dipakai baru tetapi tidak menghapus data proyek |
| FR-13.9 | Lock per proyek | Render ulang memakai versi terkunci; perubahan versi menampilkan peringatan |
| FR-13.10 | Offline penuh | Semua paket terpasang bisa dipakai tanpa jaringan |

**Batas keras:** playbook **tidak** boleh mengubah aturan kepatuhan platform, `max_ai_level` kategori, atau melewati approval script.

### FR-14 Kerangka Beradaptasi dengan Keadaan Lapangan

| ID | Kebutuhan | Kriteria penerimaan |
|---|---|---|
| FR-14.1 | Catat akun kanal per workspace (platform, handle, sumber metrik) | Akun tersimpan; satu proyek dapat ditautkan ke akun |
| FR-14.2 | Impor metrik hasil nyata | Dua jalur: API (YouTube/IG/FB) dan impor CSV/manual (TikTok, Shopee Video, Shopee Affiliate) |
| FR-14.3 | Tandai metrik yang tidak dilaporkan | Kolom kosong tetap kosong + masuk `unavailable_json`; tidak pernah ditebak |
| FR-14.4 | Jalankan eksperimen satu variabel | 2–3 varian, hipotesis ditulis sebelum render, `min_sample` ditetapkan lebih dulu |
| FR-14.5 | Tolak kesimpulan dari sampel kecil | `< 10` sampel → status `insufficient_data`, bobot tidak berubah |
| FR-14.6 | Hitung bobot adaptif | `α = n/(n+k)`, `effective = prior×(1−α) + observed×α`; nilai α terlihat di UI |
| FR-14.7 | Usulkan revisi kerangka | Sistem **hanya mengusulkan**: bobot, default hook, panjang ideal; aturan keras & kepatuhan tidak pernah otomatis |
| FR-14.8 | Persetujuan revisi | Revisi berstatus `proposed` → `approved`/`rejected`; jejak evidence disimpan |
| FR-14.9 | Rollback kerangka | Kembali ke versi paket sebelumnya; hasil lama tetap tersimpan |
| FR-14.10 | Bandingkan dengan periode sebanding | Analisis memakai jendela waktu yang sama (mis. 7 hari) untuk menghindari musiman |

**Batas keras:** `framework_revision` tidak boleh menyentuh ruleset kepatuhan, `max_ai_level`, atau approval script.

### FR-15 Kategori 3D Explainer & Sinkronisasi Kata

| ID | Kebutuhan | Kriteria penerimaan |
|---|---|---|
| FR-15.1 | Kategori `explainer3d` (60–75 s, 9:16) dengan struktur rantai keputusan | Rantai divalidasi: setiap `decision` punya `newProblem` (kecuali menjelang hasil) |
| FR-15.2 | Tabel fakta per proyek | Angka di layar tanpa baris `fact_claim` bersumber → `error` |
| FR-15.3 | Cue waktu menempel pada kata, bukan detik | `shot.time_binding_json` terisi untuk setiap shot 3D; 0 detik absolut di spec gerak |
| FR-15.4 | Koreksi token berisiko | Angka/akronim ditandai `lowConfidence` lalu dikoreksi sebelum scene dikunci |
| FR-15.5 | Precheck scene tanpa render | `scene.check` < 60 s; status `fail` memblokir `render.start` |
| FR-15.6 | Deteksi cacat spesifik | Objek kembali, lompatan kamera, kilatan 1–2 frame dilaporkan dengan detik puncak |
| FR-15.7 | Motion strip & peak frame | Preview wajib menyertakan 5–7 frame berurutan di pergantian objek |
| FR-15.8 | Pemilihan jalur render | `needsBoolean`/`needsRealMesh` → Blender; selebihnya Three.js; terlihat di UI |
| FR-15.9 | Teardown referensi | Menghasilkan angka gaya + daftar diambil/tidak diambil; script referensi tidak disimpan |
| FR-15.10 | Laporan jujur | Laporan render menyebut apa yang tidak diperiksa (audio/tontonan manusia) |

**Batas keras:** scene 3D yang `check_status != 'pass'` tidak bisa dirender; angka tanpa `fact_claim` bersumber tidak bisa masuk overlay.

### FR-16 Pemeriksaan Requirement Sebelum Instalasi

| ID | Kebutuhan | Kriteria penerimaan |
|---|---|---|
| FR-16.1 | Installer memeriksa OS, arsitektur, ruang disk, dan dependensi wajib **sebelum** menyalin aplikasi | Bila cek gagal, 0 berkas aplikasi tertulis ke sistem |
| FR-16.2 | Dependensi yang kurang ditampilkan lengkap | Dialog memuat nama, versi minimum, ukuran, sumber, metode (detail di INSTALL.md §6) |
| FR-16.3 | Pemasangan dependensi **menunggu persetujuan** | Tanpa persetujuan → `E_DEP_MISSING`, instalasi berhenti |
| FR-16.4 | Hanya yang belum ada yang dipasang | Mesin yang sudah lengkap → tidak ada pemasangan apa pun (INS-09) |
| FR-16.5 | Tidak ada penerimaan EULA/ToS otomatis | Tidak memakai `--accept-*-agreements`; EULA installer pihak ketiga tampil ke pengguna |
| FR-16.6 | Persetujuan per item | Item opsional (mis. Blender) bisa dicentang/dimatikan; item wajib tidak bisa dimatikan |
| FR-16.7 | Verifikasi ulang setelah pemasangan | Semua dependensi wajib dicek lagi sebelum penyalinan file dimulai |
| FR-16.8 | First-run memeriksa runtime yang tidak layak dipaksa installer | FFmpeg, encoder hardware, Blender, folder library, API key (wizard) |
| FR-16.9 | Degradasi jelas untuk item opsional | Blender tidak ada → fitur 3D Blender nonaktif, jalur Three.js tetap jalan; ada banner penjelasan |
| FR-16.10 | Gagal = berhenti dengan panduan | `E_DEP_INSTALL_FAILED` menampilkan log + perintah manual, tidak melanjutkan |

| FR-16.11 | **Paritas tiga OS** | Windows, macOS, dan Linux masing-masing punya cek pada lima kategori (versi OS, arsitektur, disk, runtime/paket, binari); uji otomatis gagal bila ada OS yang kurang satu kategori |
| FR-16.12 | Kekhususan macOS | Gatekeeper/notarisasi terdeteksi; panduan tanpa menyuruh menonaktifkan proteksi sistem |
| FR-16.13 | Kekhususan Linux | `.deb` menangani dependensi; AppImage menampilkan perintah; aplikasi tidak menjalankan `sudo` |

**Batas keras:** installer tidak boleh menjalankan `sudo`/elevation sendiri tanpa penjelasan; tidak boleh mengunduh tanpa verifikasi checksum/tanda tangan.

### FR-11 Ekspor & Variant
| ID | Kebutuhan | Kriteria penerimaan |
|---|---|---|
| FR-11.1 | Varian per platform dari satu proyek | Varian 9:16, 16:9, 1:1 dari timeline sama; caption & disclosure per varian |
| FR-11.5 | Gerbang keputusan target sebelum skrip dibangkitkan | Target Shopee Video dengan kategori selain `shopee_affiliate` (mis. `short`, `explainer3d`) → `warning` yang menjelaskan konsekuensi (tanpa shot demo = C-02; L2 = C-01), bukan diam-diam mengizinkan |
| FR-11.2 | Clean export tanpa watermark | Output tidak mengandung watermark aplikasi; dapat diverifikasi pada frame sampel |
| FR-11.3 | Metadata sidecar | Setiap ekspor punya JSON: platform, disclosure yang diperlukan, sumber asset |
| FR-11.4 | Presets platform | Preset bitrate/resolusi/fps sesuai platform; preset custom |

## 9. Non-fungsional

| ID | Area | Target |
|---|---|---|
| NFR-01 | Kinerja | UI responsif (< 100 ms) saat render berjalan; render berjalan di proses terpisah |
| NFR-02 | Startup | Cold start ≤ 4 s di SSD kelas menengah |
| NFR-03 | Memori | ≤ 1.5 GB idle; streaming frame, tidak memuat seluruh video ke RAM |
| NFR-04 | Keandalan | Job resumable; tidak ada kehilangan data proyek saat crash (WAL SQLite) |
| NFR-05 | Cross-platform | Windows 10/11, macOS 13+, Ubuntu 22.04+ (x86_64 & arm64) |
| NFR-06 | Keamanan | Key hanya di OS keychain; tidak ada key di log/telemetri; CSP ketat |
| NFR-07 | Privasi | 0 request ke server kami; telemetri opt-in dan anonim |
| NFR-08 | Lisensi | FFmpeg LGPL-only; installer menyertakan notis pihak ketiga |
| NFR-09 | Aksesibilitas | Kontras WCAG AA; navigasi keyboard untuk wizard & kanban |
| NFR-10 | Ukuran installer | ≤ 120 MB (tanpa Blender/encoder GPU tambahan) |

## 10. Aturan kepatuhan yang **memblokir** (ringkas)

| ID | Aturan | Aksi sistem |
|---|---|---|
| C-01 | Shopee: label AI → komisi dimatikan | Blokir AI Level 2 untuk target Shopee Video |
| C-02 | Shopee: video wajib menampilkan produk fisik + penggunaan & manfaat | Blokir tanpa shot demo |
| C-03 | Shopee/TikTok: tanpa watermark pihak ketiga | Blokir asset ber-watermark |
| C-04 | Shopee: still/GIF tidak valid | Blokir timeline tanpa konten dinamis ≥ 3 s |
| C-05 | TikTok: musik komersial wajib CML | Blokir musik tak berlisensi komersial |
| C-06 | Meta: title card di 3 detik pertama | Peringatkan kuat / blokir sesuai profil |
| C-07 | Semua: pengungkapan affiliate | Template wajib menyertakan disclosure; render tidak final tanpa itu |

Detail lengkap & sumber: [COMPLIANCE.md](COMPLIANCE.md) dan RESEARCH §7.

## 11. Permukaan API (internal & MCP)

IPC Tauri (JSON-RPC di atas commands) + MCP server. Bentuk lengkap: [API.md](API.md).

```
provider.list/create/update/test
model.catalog/sync
taskmap.get/set
project.create/list/get/update
script.generate/update/approve
asset.import/search/probe
template.list/apply
render.estimate/start/cancel/resume/status
compliance.check/variant
cost.ledger/dashboard/export
mcp.scene.run/asset.render
```

## 12. Risiko

| ID | Risiko | Dampak | Mitigasi |
|---|---|---|---|
| R-01 | Harga provider cepat berubah | Estimasi meleset | Snapshot + refresh katalog + label `estimate_confidence` |
| R-02 | Perubahan ToS platform | Fitur kepatuhan usang | Ruleset ber-versi + cek umur > 180 hari + changelog |
| R-03 | WebGL berbeda antar WebView | Render tidak identik | Matriks uji per WebView; software fallback |
| R-04 | Blender tidak terinstal | Fitur 3D tidak jalan | Deteksi + panduan; fitur opsional |
| R-05 | Pengguna mengabaikan warning komisi Shopee | Kerugian finansial | Guardrail `error` (blokir) bukan warning |
| R-06 | Render 3D/video panjang | Pengalaman buruk | Queue, progress, resume, estimasi waktu |
| R-07 | Deteksi AI platform salah menandai video nyata | Komisi/penalti | Panduan banding + `proof.png` (metadata produksi) |
| R-08 | Kebocoran key | Kritis | Keychain, redaksi log, tidak ada ekspor key |

## 13. Definisi selesai (v1.0)

1. Semua FR-01..FR-16 (117 kriteria) berstatus *done* dengan bukti uji (bukan sekadar kode); setiap FR punya baris traceability di `QA.md` §2. Rilis v1.0 wajib menutup FR-01..FR-11 + FR-16; FR-12..FR-15 wajib lulus uji tetapi satu kategori turunan (`explainer2d`, `comparison`, `teardown`, `howto`) boleh menyusul di patch 1.0.x tanpa menurunkan FR yang lain.
2. Alur P1 dan P3 dapat diselesaikan end-to-end pada tiga OS dengan provider sungguhan.
3. Compliance Checker memblokir dua skenario uji: Shopee + L2, dan Shopee tanpa shot demo.
4. Estimasi biaya vs aktual tercatat untuk 20 render uji; selisih median ≤ 15% (metode pengukuran & instrumen di `QA.md` §6.1).
5. Render dihentikan paksa lalu dilanjutkan tanpa kehilangan unit.
6. Audit lisensi: `ffmpeg -version` LGPL, notis pihak ketiga lengkap.
7. Dokumentasi turunan sinkron (tanpa nilai enum yang basi).
8. Paket: bisa menambah playbook algoritma baru (dengan sumber & confidence), memperbarui paket, rollback, dan render ulang dengan lock tanpa perubahan hasil.
9. Adaptif: eksperimen dengan sampel < 10 ditolak jadi kesimpulan; revisi kerangka hanya berstatus `proposed` sampai disetujui; rollback mengembalikan perilaku semula.
10. Instalasi: INS-01..INS-10 lulus — menolak persetujuan berarti 0 berkas aplikasi tertulis; mesin lengkap tidak memasang apa pun.
11. Library: resep dapat dipakai pada proyek baru (model + template + langkah terisi); script library dapat disalin, diedit, dihapus, dan riwayat versinya ikut terhapus saat item dihapus.
