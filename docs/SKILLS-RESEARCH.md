# SKILLS-RESEARCH.md — Riset & Analisis Skill Video
**Versi:** 1.0 · **Tanggal:** 2026-11-29 · **Status:** dasar untuk [SKILLS.md](SKILLS.md) v1.0

Dokumen ini menjawab satu pertanyaan: **skill apa yang membuat video yang dihasilkan aplikasi ini maksimal**, dan bagaimana skill itu disusun agar bisa dieksekusi mesin (LLM + renderer), bukan hanya jadi teori.

**Temuan inti:** kualitas video AI bukan ditentukan model yang dipilih, tetapi oleh **struktur instruksi per tahap**. Tiga kategori video (Short, Long, Shopee Affiliate) membutuhkan *struktur hook, pacing, target durasi, dan bukti* yang berbeda — satu prompt generik untuk semuanya menghasilkan video yang "rapi tapi rata".

---

## 1. Kesimpulan riset (yang langsung mengubah desain)

| # | Temuan | Bukti | Konsekuensi |
|---|---|---|---|
| F1 | Hook 0–3 detik menentukan distribusi; **teks layar dan ucapan harus berbeda** karena sebagian besar menonton dengan suara mati | `[S1][S2]` | Skill hook harus mengeluarkan **tiga lapis**: line lisan, teks layar, visual pembuka |
| F2 | Short-form: struktur Hook → Context/Problem → Value → CTA, 75–150 kata untuk 15–60 detik | `[S1][S3][S4]` | Skill Short mengunci rasio kata/detik |
| F3 | Scene harus berganti tiap **2–4 detik**; video < 30 detik punya completion jauh lebih tinggi | `[S3][S4]` | Shot list Short: durasi shot diturunkan dari target, bukan sebaliknya |
| F4 | Long-form: hook selesai **≤ 30 detik**, re-hook pada menit 2–3, pattern interrupt tiap **45–90 detik**, bab **2–4 menit** | `[S5][S6][S7]` | Skill Long punya template bab + re-hook eksplisit |
| F5 | Target retensi bervariasi panjang: 1–3 mnt 60%+, 5–10 mnt 45%+, 10–20 mnt 40%+; rata-rata platform ~23.7% | `[S6][S8]` | Metrik QA skill, bukan janji UI |
| F6 | Chapter/timestamp menaikkan AVD (+10.3% AVD, +3.3% APV pada uji 50 video) | `[S9]` | Skill Long wajib menghasilkan daftar bab bertimestamp |
| F7 | Narasi long-form ~150–160 WPM; short lebih cepat | `[S6]` | Skill voice mengatur WPM per kategori |
| F8 | Prompt visual AI butuh struktur tetap: **subject, action, setting, camera (size+move), lighting, lens/depth, style** (+ audio) | `[S10][S11][S12]` | Skill visual mengeluarkan prompt berskema, bukan prosa bebas |
| F9 | Konsistensi antar-shot dicapai dengan **anchor** (deskripsi karakter/gaya/environment yang sama diulang) | `[S13]` | Modul anchor lintas shot |
| F10 | Workshop pattern: kunci komposisi lewat image dulu, baru animasi (dual-pass) | `[S14]` | Skill visual punya jalur pass-1 (still) → pass-2 (motion) |
| F11 | Caption short: **2–4 kata** per blok, baris ~25 karakter, 7–9% tinggi frame, word-level, hindari zona UI | `[S15][S16][S17]` | Skill caption diparameterisasi per rasio & platform |
| F12 | BBC: 160–180 WPM, ≥0.3 s per kata, maks 3 baris di 9:16, line height 3.9–4.5% | `[S15][S18]` | Validator waktu tampil caption |
| F13 | Shopee affiliate: hook → problem → demo → benefit → CTA; **produk harus tampil nyata** | `[S19][S20][S21]` | Skill Shopee menolak shot tanpa produk fisik |
| F14 | Shopee/DM platform: label AI mematikan komisi, klaim berlebih & cerita krisis dilarang | `[R46][R47]` | Skill Shopee memakai blocklist klaim |
| F15 | Format skill agent sudah distandarkan (Agent Skills): `SKILL.md` + frontmatter `name`/`description`, progressive disclosure, referensi terpisah | `[S22][S23][S24]` | Skill disimpan sebagai file yang bisa dibaca app **dan** agent eksternal |

---

## 2. Analisis per kategori video

### 2.1 Short (9:16, 15–60 s)

Analisis: satu ide, satu CTA. Yang membunuh video adalah 2 detik pertama (intro, logo, "hai semuanya"). Yang menahan penonton adalah **janji spesifik yang langsung dibayar**.

| Aspek | Standar yang dipakai aplikasi |
|---|---|
| Blok | Hook 0–3 s · Konteks 3–8 s · Nilai 8–(durasi−5) s · CTA 5 s terakhir |
| Kata | 75–85 kata untuk 30 s (≈2.6 kata/detik); maks 150 kata untuk 60 s |
| Shot | 4–10 shot; 2–4 detik per shot |
| Hook | minimal 3 varian (curiosity gap, kontradiksi, angka/result-first) |
| Teks layar | ≤ 7 kata, beda kata dengan VO |
| CTA | satu aksi saja |

### 2.2 Long (16:9, 3–15 menit)

Analisis: penonton pergi di dua titik — awal (hook gagal) dan pertengahan (tidak ada loop terbuka). Solusinya struktur bab + janji yang belum dibayar.

| Aspek | Standar |
|---|---|
| Hook | ≤ 30 s: anchor visual-verbal → biaya tidak bertindak → kredibilitas → roadmap 3 poin |
| Bab | 2–4 menit, maks 5–6 bab |
| Re-hook | menit 2–3, lalu tiap 3–4 menit |
| Pattern interrupt | tiap 45–90 detik (B-roll, teks, perubahan visual) |
| Narasi | 150–160 WPM |
| Bab bertimestamp | wajib di output (untuk deskripsi) |

### 2.3 Shopee Affiliate (9:16 / 1:1, 15–60 s)

Analisis: ini bukan "video iklan", ini **bukti**. Penonton Shopee sudah punya niat beli; yang mereka butuhkan adalah jawaban atas pertanyaan spesifik (ukuran, cara pakai, apakah cocok). AI penuh berbahaya: label AI mematikan komisi `[R46]`.

| Aspek | Standar |
|---|---|
| Blok | Hook (pertanyaan/pain) → Demo 1 (detail penting) → Demo 2 (bukti pakai) → Harga/manfaat → CTA keranjang |
| Footage | **wajib asli**: hero produk, penggunaan, hasil |
| Klaim | hanya dari `product.facts_json`; **pisahkan tiga jenis pernyataan**: fakta listing, observasi perekam, dan klaim belum teruji (dilarang masuk VO) `[S21]`; blocklist: instan, 100%, permanen, menyembuhkan |
| Angle | mulai dari **pertanyaan pembeli** ("muat di samping laptop?") bukan label produk ("review kipas portabel") `[S21]` |
| AI level | maks L1 (grafik/teks), bukan L2 |
| CTA | halus & sesuai aturan ("cek detail produk", bukan memaksa) |

---

## 3. Peta skill (apa yang dibutuhkan tiap tahap)

```mermaid
flowchart LR
  R[research] --> H[hook]
  H --> SC[script-short / script-long / script-shopee]
  SC --> VS[visual-shotlist]
  VS --> VP[visual-prompt]
  VS --> VO[voice]
  SC --> CP[caption]
  SC --> CL[claim-lint]
  CL --> AV[affiliate-compliance]
  CP --> QA[retention-audit]
  AV --> QA
```

| Skill | Fungsi | Dipakai oleh kategori | Input | Output |
|---|---|---|---|---|
| `research-brief` | riset & angle | semua | topik/produk | brief: audiens, angle, 3 kontradiksi |
| `hook-lab` | 3 varian hook 3 lapis | Short, Shopee, Long | brief | hooks[] (line, onScreen, visual) |
| `script-short` | struktur Short | Short | hook + brief | shot list + VO + teks layar |
| `script-long` | struktur Long (bab, re-hook) | Long | hook + brief | bab, re-hook, timestamp |
| `script-shopee` | struktur Shopee | Shopee | fakta produk + footage | blok demo + CTA |
| `visual-shotlist` | memecah durasi → shot 2–4 s | semua | script | shot[] dengan durasi |
| `visual-prompt` | prompt berskema 7 bagian + anchor | semua | shot | prompt JSON |
| `voice-director` | WPM, jeda, emosi | semua | script | instruksi TTS + SSML ringan |
| `caption-composer` | 2–4 kata/blok, safe area | semua | VO + timestamps | SRT/ASS + zona aman |
| `claim-lint` | deteksi klaim berlebih | Shopee, semua | script | temuan klaim |
| `affiliate-compliance-map` | aturan platform → checklist | Shopee | target platform | checklist & temuan |
| `retention-audit` | skor struktur | semua | script final | skor + perbaikan |

---

## 4. Format penyimpanan skill (agar bisa dieksekusi mesin)

Skill mengikuti **Agent Skills** (frontmatter `name`, `description`; body markdown; referensi terpisah) `[S22][S23]`. Supaya aplikasi bisa menjalankannya dan menampilkannya di UI, tiap skill punya **manifest mesin** di samping SKILL.md:

```
skills/<skill-id>/
├── SKILL.md            # instruksi (dibaca LLM & manusia)
├── manifest.json       # mesin: input/output schema, task, model requirement, budget
├── references/         # formula, contoh, bloklist
└── evals/              # kasus uji + skor target
```

`manifest.json` minimal:
```json
{
  "id": "script-short",
  "version": "1.0.0",
  "task": "script",
  "appliesTo": ["short"],
  "requires": { "capabilities": ["script"], "minContextTokens": 8000 },
  "inputs": ["brief", "hooks", "durationTargetS"],
  "outputs": ["scenes[]", "voText", "onScreenText[]"],
  "budget": { "maxTokensOut": 3000, "maxUsdPerRun": 0.02 },
  "evals": ["evals/short-30s.json"]
}
```

**Progressive disclosure**: SKILL.md < 500 baris, detail di `references/` yang hanya dimuat bila dibutuhkan `[S24]`.

---

## 5. Bagaimana skill dipakai di pipeline (bukan opsional)

1. Pengguna memilih kategori → app memuat **hanya** skill yang `appliesTo` cocok (menghemat konteks & biaya).
2. Skill dieksekusi sebagai rantai: `research-brief → hook-lab → script-* → visual-shotlist → visual-prompt → voice-director → caption-composer → claim-lint → affiliate-compliance-map → retention-audit`.
3. Setiap langkah menyimpan output terstruktur (JSON) di proyek → bisa diaudit & diregenerasi per langkah.
4. Skor `retention-audit` tampil di UI sebelum tombol Approve; skor di bawah ambang memunculkan saran perbaikan, bukan blokir (kecuali pelanggaran kepatuhan, yang memblokir).

---

## 6. Risiko & batas yang harus jujur

| Risiko | Kenyataan | Mitigasi |
|---|---|---|
| Formula != jaminan viral | Formula menaikkan peluang, tidak menjamin | UI menampilkan skor struktur, bukan prediksi view |
| Data retensi cepat berubah | Angka 2026 bisa basi | Ambang disimpan di skill manifest berversi |
| Model AI menambah klaim | Halusinasi fakta produk | Klaim hanya dari `facts_json`; linter + approval |
| Skill terlalu panjang menghabiskan konteks | Biaya token | Progressive disclosure + hanya skill yang relevan |
| Skill harus tetap aman di platform | Aturan Shopee lebih keras | `affiliate-compliance-map` memblokir, bukan menyarankan |

---

## Sources

[S1] https://gapifi.com/blog/how-to-write-tiktok-scripts-that-hook-in-three-seconds
[S2] https://github.com/sergebulaev/tiktok-skills/blob/main/references/hook-formulas.md
[S3] https://eliro.pro/blog/short-form-video-hooks-script-guide-2026
[S4] https://gpt.social/blog/how-to-script-short-form-videos-2026
[S5] https://joingenius.com/content-creation/long-form-video-script/
[S6] https://github.com/aicodedecode/awesome-muse-skills/blob/main/skills-imported/long-form-video/SKILL.md
[S7] https://fluxnote.io/guides/youtube-long-form-script-template-2026
[S8] https://mysocial.io/blog/make-youtube-script.md
[S9] https://allin1panel.com/testing-youtube-chapters-on-50-videos/
[S10] https://ltx.io/blog/ai-video-prompt-guide
[S11] https://aistudio.works/blog-post-8
[S12] https://lumalabs.ai/news/cinematic-ai-video-prompts
[S13] https://genra.ai/blog/ai-video-prompts-that-actually-work-2026-guide
[S14] https://studiolist.co/guides/ai-video-prompt-engineering-2026/
[S15] https://captionrich.com/blog/best-caption-styles-for-short-form-video
[S16] https://falconvid.ai/blog/best-subtitle-style-for-youtube-shorts
[S17] https://highstyle.ai/insights/how-to-caption-short-form-videos
[S18] https://rhinehartstudio.com/guides/captions-short-form-video/
[S19] https://shopeenowatermark.com/blog/how-to-use-shopee-videos-for-affiliate-marketing
[S20] https://www.agensi.io/skills/affiliate-product-video-script-pack
[S21] https://myadlibrary.com/blog/shopee-affiliate-indonesia-content-ideas
[S22] https://platform.claude.com/docs/en/agents-and-tools/agent-skills/overview
[S23] https://code.claude.com/docs/en/skills
[S24] https://platform.claude.com/docs/en/agents-and-tools/agent-skills/best-practices

Rujukan platform (R-nomor) ada di [RESEARCH.md](RESEARCH.md) §7.
