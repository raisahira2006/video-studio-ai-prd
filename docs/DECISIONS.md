# DECISIONS.md — Tabel Keputusan
**Versi:** 1.1 · **Tanggal:** 2026-11-29 · **Sumber:** [RESEARCH.md](RESEARCH.md) · **Rujukan:** [PRD.md](PRD.md)

Semua dokumen turunan mengutip ID di tabel ini dan **tidak boleh** memutuskan ulang. Bila ada konflik, tabel ini menang atas dokumen turunan, dan PRD menang atas dokumen turunan lainnya.

## Keputusan terkunci

| ID | Keputusan | Alasan | Konsekuensi teknis | ADR |
|---|---|---|---|---|
| **D1** | Shell desktop **Tauri 2.13+**, frontend React 19, media core Rust | Ringan, sidecar native, dipakai editor video nyata (Clypra) | Tiga WebView harus diuji; notarisasi/signing wajib | ADR-001, ADR-002 |
| **D2** | Semua data lokal: SQLite + content-addressed asset store; key di OS keychain | Privasi, BYOK, portabilitas | Migrasi berversi, GC asset, reindex | ADR-012 |
| **D3** | **BYOK murni**: tanpa kredit, tanpa proxy, lisensi sekali beli | Komunitas menolak langganan & markup | Onboarding lebih berat; tanpa metrik server | ADR-003 |
| **D4** | FFmpeg **LGPL-only**; H.264 via OpenH264/hardware encoder | Menghindari kewajiban GPL saat bundling | Encoder software terbatas; gate di CI | ADR-004 |
| **D5** | Render **deterministik per frame** (`seek(t)`), artefak per shot | Regenerasi parsial, hasil reprodusibel | Animasi wajib fungsi `t`; render lebih lambat | ADR-005 |
| **D6** | Animasi **Three.js** sebagai asset, **WebGL2 baseline**, WebGPU opt-in | WebGPU masih eksperimental | Perlu sandbox scene; fallback software | ADR-006, ADR-015 |
| **D7** | Animasi **Blender via MCP**, opsional & terdeteksi | 3D nyata tanpa engine sendiri | Ketergantungan eksternal; health-check | ADR-007 |
| **D8** | **Review script adalah gate wajib** sebelum render | Kualitas & kepatuhan klaim | Tidak ada otomasi penuh; hash approval | ADR-008 |
| **D9** | Estimasi biaya pra-render + **snapshot harga per job** | Harga berubah, markup dicurigai | Tabel harga perlu dirawat; confidence flag | ADR-009 |
| **D10** | Tiga kategori kelas satu: **Short, Long, Shopee Affiliate** | Kategori mengubah rasio/template/aturan | Definisi kategori lengkap, bukan enum bebas | ADR-010 |
| **D11** | **Compliance Checker** modul inti, ruleset ber-versi, guardrail keras | Shopee mematikan komisi untuk video berlabel AI | Ruleset perlu perawatan; disclaimer hukum | ADR-011 |
| **D12** | **Tingkat AI L0/L1/L2** sebagai atribut proyek & asset | Dasar keputusan label & komisi | Dihitung dari komposisi shot | ADR-011 |
| **D13** | **Wizard + Kanban** di atas satu state machine | Pemula & volume dalam satu app | UI ganda, satu guard | ADR-013 |
| **D14** | **Multi-brand workspace** + varian delivery per platform | Pengguna "Multy" | Render per varian; estimasi per varian | ADR-014 |
| **D15** | **Affiliate = Shopee Indonesia** (profil `shopee_id`) | Permintaan pengguna | Ruleset per negara; jangan hardcode komisi | ADR-010, ADR-011 |
| **D16** | Aplikasi punya **klien MCP sendiri** dan **mengekspos MCP server** | Fitur mandiri & bisa diotomasi | Allowlist & batas path untuk keamanan | ADR-016 |

## Keputusan yang sengaja **belum** dikunci (Open Questions)

| ID | Pertanyaan | Opsi | Default yang dipakai sampai diputuskan | Pemilik keputusan |
|---|---|---|---|---|
| O1 | Upload otomatis ke Shopee Video/TikTok | (a) semi-otomatis via share sheet; (b) API resmi; (c) ekspor manual | (c) ekspor manual + checklist | Owner produk |
| O2 | Lisensi app: gratis OSS, sekali beli, atau open-core | (a) sekali beli; (b) MIT + donasi; (c) open-core (fitur komersial) | (a) sekali beli, sumber tertutup | Owner bisnis |
| O3 | Model lokal berat (video diffusion) | (a) dukung via ComfyUI/API lokal; (b) tunda v2 | (b) tunda | Owner teknis |
| O4 | Multi-user lokal (Editor/Viewer) | (a) v1.1; (b) tanpa kolaborasi | (a) v1.1 | Owner produk |
| O5 | Musik: pustaka sendiri vs CML-only | (a) pustaka berlisensi; (b) hanya daftar CML + lisensi pengguna | (b) hanya lisensi pengguna/CML | Owner legal |
| O6 | Deteksi watermark otomatis | (a) OCR/CLIP; (b) checklist manual | (b) checklist manual | Owner teknis |

**Aturan:** O1–O6 tidak boleh dijanjikan ke pengguna akhir sebelum diputuskan di sini. Produk berjalan dengan default pada kolom "default".

### 1.1 Tenggat keputusan (ditambahkan v1.2)

Pertanyaan terbuka tanpa tenggat akan menggantung sampai rilis. Setiap O punya
tanggal keputusan dan slice yang memaksanya; bila tanggal lewat, default menjadi
keputusan final sampai ditinjau ulang.

| ID | Harus diputuskan sebelum | Alasan tenggat | Bila lewat |
|---|---|---|---|
| O1 (upload otomatis) | awal slice S12 | menentukan apakah ada modul auth platform | pakai (c) ekspor manual untuk v1.0–v1.2 |
| O2 (lisensi app) | sebelum rilis beta pertama | menentukan artefak & notis rilis | pakai (a) sekali beli, sumber tertutup |
| O3 (model lokal) | awal slice S10 | menentukan apakah paket punya kind `model` | tunda ke v2 |
| O4 (multi-user) | awal slice S7 | menentukan apakah RBAC masuk skema v1.0 | v1.0 single-user, RBAC di v1.1 |
| O5 (musik) | awal slice S6 | `music_track.license_type` sudah mengasumsikan (b) | pakai (b) CML/lisensi pengguna |
| O6 (deteksi watermark) | awal slice S8 | menentukan apakah ada `check_kind` OCR | checklist manual |

**Catatan O2:** lisensi "sekali beli, sumber tertutup" bertabrakan dengan
`README.md` yang menyebut dokumen CC BY 4.0 dan kode contoh MIT. Keduanya bisa
hidup bersama, tetapi harus dinyatakan: **dokumen & skill** terbuka, **aplikasi**
tertutup. Bila O2 kelak diputuskan OSS penuh, bagian ini diperbarui.
