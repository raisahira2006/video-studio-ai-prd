# Video Studio — PRD, Riset, Skema & Skill untuk Aplikasi Desktop Video Maker AI

Repo ini berisi **paket dokumen pra-implementasi** untuk aplikasi desktop (Tauri) pembuat video berbasis AI: alur provider/model → kategori → asset → template → review script → render, dengan **BYOK**, data lokal, **kepatuhan platform** (Shopee, YouTube, Instagram, Facebook, TikTok), dan **skill per jenis video** agar hasilnya maksimal.

Bukan kode aplikasi. Ini sumber kebenaran yang bisa langsung dipakai untuk implementasi (oleh manusia atau coding agent).

![Papan produksi](mockups/board.png)

## Isi repo

| Path | Isi |
|---|---|
| [`docs/PRD.md`](docs/PRD.md) | Product requirements: tujuan, persona, aturan, FR-01..FR-16, NFR, DoD |
| [`docs/RESEARCH.md`](docs/RESEARCH.md) | Riset pasar, komunitas, repo, stack, harga, **kepatuhan platform** |
| [`docs/COMPLIANCE.md`](docs/COMPLIANCE.md) | Aturan Shopee / YouTube / Instagram / Facebook / TikTok untuk video affiliate |
| [`docs/PACKS.md`](docs/PACKS.md) | Paket berversi: skill, resep, **playbook algoritma** — perbarui/fork/tambah/rollback |
| [`docs/ADAPTIVE.md`](docs/ADAPTIVE.md) | Loop umpan balik: metrik lapangan → eksperimen satu variabel → revisi kerangka |
| [`docs/CASE-3D-ENGINEERING.md`](docs/CASE-3D-ENGINEERING.md) | Studi kasus skill 3D engineering yang viral: pola, urutan, angka nyata, yang diadopsi vs tidak |
| [`docs/NEW-CATEGORIES.md`](docs/NEW-CATEGORIES.md) | Kategori baru (`explainer3d`, `comparison`, `teardown`, `howto`) + 6 skill 3D |
| [`docs/SKILLS-RESEARCH.md`](docs/SKILLS-RESEARCH.md) | Riset & analisis skill video (hook, retensi, visual, caption) |
| [`docs/SKILLS.md`](docs/SKILLS.md) | Katalog 12 skill + aturan per kategori + evaluasi |
| [`docs/DECISIONS.md`](docs/DECISIONS.md) | Tabel keputusan D1–D16 & pertanyaan terbuka O1–O6 |
| [`docs/TRD.md`](docs/TRD.md) | Arsitektur, alur data, encoder, keamanan, keterbatasan |
| [`docs/FSD.md`](docs/FSD.md) | Spesifikasi 18 layar (Library, Paket, Adaptif) + kode error |
| [`docs/API.md`](docs/API.md) | IPC, kontrak provider, MCP, event |
| [`docs/DATABASE.md`](docs/DATABASE.md) | Penjelasan skema, invariant, indeks, migrasi |
| [`docs/ERD.md`](docs/ERD.md) | ERD + diagram state (Mermaid) |
| [`docs/FLOWS.md`](docs/FLOWS.md) | User flow & activity diagram termasuk cabang gagal |
| [`docs/STORAGE.md`](docs/STORAGE.md) | Tata letak disk, asset content-addressed, GC, backup |
| [`docs/RBAC.md`](docs/RBAC.md) | Peran × aksi × data scope |
| [`docs/QA.md`](docs/QA.md) | Traceability FR→uji, skenario beban, DoD |
| [`docs/SECURITY.md`](docs/SECURITY.md) | Aset, ancaman, kontrol, respons insiden |
| [`docs/OPS.md`](docs/OPS.md) | Build gate, rilis, runbook |
| [`docs/INSTALL.md`](docs/INSTALL.md) | **Cek requirement sebelum pasang**, persetujuan user per item, alur installer & first-run |
| [`docs/DESIGN.md`](docs/DESIGN.md) | Token, komponen, aksesibilitas |
| [`docs/ROADMAP.md`](docs/ROADMAP.md) | Versi + metrik gerbang |
| [`docs/adr/`](docs/adr/) | 16 ADR (satu keputusan per file) |
| [`db/schema.sql`](db/schema.sql) | DDL SQLite (56 tabel + 2 view) — **sudah dieksekusi** |
| [`db/seed.sql`](db/seed.sql) | Seed: provider, model, 16 rule kepatuhan, kategori, template |
| [`skills/`](skills/) | 9 SKILL.md + manifest: hook-lab, script-shopee, visual-prompt, **eng3d-brief, eng3d-script-chain, eng3d-visual-spec, eng3d-cue-timing, scene-precheck, ref-teardown** |
| [`mockups/`](mockups/) | Mockup HTML/PNG (papan produksi, wizard) |

## Mockup UI

| Papan produksi (kanban) | Wizard + compliance gate |
|---|---|
| ![board](mockups/board.png) | ![wizard](mockups/wizard.png) |

Library reusable (resep flow & script):

![library](mockups/library.png)

Paket berversi & playbook algoritma (bisa diperbarui, difork, ditambah):

![packs](mockups/packs.png)

Pemeriksaan sistem sebelum instalasi (persetujuan per item):

![preflight](mockups/preflight.png)

Buka langsung di browser: `mockups/board.html`, `mockups/wizard.html`, `mockups/library.html`, `mockups/packs.html`, `mockups/preflight.html`.

## Tiga temuan yang membentuk desain ini

1. **Label AI mematikan komisi Shopee.** Video berlabel "Konten dihasilkan AI" → komisi Shopee dimatikan (AMS tetap). Karena itu kategori Shopee dibatasi **AI Level ≤ 1** dan render diblokir bila memakai video AI penuh. Sumber: help center Shopee MY/ID.
2. **Affiliate = iklan menurut semua platform.** TikTok mewajibkan toggle komersial (hashtag tidak cukup), Meta mewajibkan label *Paid partnership* untuk tautan affiliate, YouTube memakai deklarasi *paid promotion*, dan Meta melarang title card di 3 detik pertama.
3. **Kualitas berasal dari struktur, bukan model.** Hook 3 detik (ucapan ≠ teks layar), shot 2–4 detik, retensi long-form dengan re-hook, prompt visual 7 bagian, caption 2–4 kata — semuanya dikunci sebagai skill yang dieksekusi pipeline.

## Verifikasi yang sudah dijalankan

- `db/schema.sql` + `db/seed.sql`: dieksekusi di SQLite 3.53.1 → 58 objek, 8 kategori, 16 paket, **24 requirement instalasi**, 45 uji constraint lulus.
- `db/check_parity.py`: uji paritas Windows/macOS/Linux → **LULUS** (setiap OS punya cek di kategori inti; jumlah per OS seimbang).
- Skill: frontmatter `name`/`description` valid (format Agent Skills), `manifest.json` parse, SKILL.md < 500 baris.
- Mockup: dicek di browser headless (1440×900) — overflow horizontal 0, elemen terpotong 0.

Yang **belum** diverifikasi: build Tauri, render nyata dengan provider, paritas SQLite di dalam aplikasi, dan semua spike di `docs/RESEARCH.md` §9.

## Bukan nasihat hukum

`docs/COMPLIANCE.md` merangkum kebijakan publik platform per November 2026 untuk membantu pemeriksaan sebelum publikasi. Kebijakan dapat berubah; pengguna tetap bertanggung jawab atas kontennya.

## Lisensi

Dokumen: CC BY 4.0. Kode contoh (skema, skill manifest): MIT.
