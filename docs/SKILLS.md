# SKILLS.md — Katalog Skill Video (inti kualitas)
**Versi:** 1.0 · **Tanggal:** 2026-11-29 · **Turunan dari:** [SKILLS-RESEARCH.md](SKILLS-RESEARCH.md) · [PRD.md](PRD.md) · [COMPLIANCE.md](COMPLIANCE.md)

Skill di produk ini **bukan tips di dokumentasi** — semuanya file yang dieksekusi pipeline dan bisa dibaca agent eksternal. Tanpa skill, aplikasi hanya "generator"; dengan skill, output punya struktur yang terbukti menahan penonton.

```
skills/
├── _shared/anchor-style.md            # aturan konsistensi visual
├── research-brief/SKILL.md + manifest.json
├── hook-lab/…
├── script-short/…
├── script-long/…
├── script-shopee/…
├── visual-shotlist/…
├── visual-prompt/…
├── voice-director/…
├── caption-composer/…
├── claim-lint/…
├── affiliate-compliance-map/…
└── retention-audit/…
```

Setiap skill: frontmatter `name`+`description` (Agent Skills), body < 500 baris, detail di `references/`, `manifest.json` untuk mesin, `evals/` untuk uji regresi.

---

## 1. `research-brief`

**Kapan:** sebelum menulis apa pun.
**Input:** topik / produk / fakta listing. **Output:** `brief.json`

```json
{
  "audience": "pemilik dapur kecil di kos, 20-30 th",
  "buyerQuestion": "muat di meja sempit dan aman untuk anak?",
  "angle": "bukan yang termurah, tapi yang tidak memakan ruang",
  "evidence": [{"claim":"dimensi 18×12 cm","source":"listing"}],
  "untestedClaims": ["tahan 5 tahun"],
  "counterAngles": ["harga lebih mahal Rp30rb dari generik"]
}
```

Aturan: setiap `evidence` punya `source` ∈ `listing|footage|observation|external`. `untestedClaims` **tidak boleh** masuk VO (dipakai `claim-lint`).

---

## 2. `hook-lab`

**Kapan:** setelah brief, sebelum script.
**Output:** tepat **3 varian**, masing-masing 3 lapis (line lisan, teks layar, visual).

| Formula | Bentuk | Kategori |
|---|---|---|
| Result-first | tampilkan hasil, lalu janji caranya | Short, Shopee |
| Curiosity gap | buka loop yang harus ditutup | Short, Long |
| Contrarian | "berhenti lakukan X kalau mau Y" | Short |
| Specific number | angka konkret + tenggat | Short, Long |
| Direct callout | sebut audiens spesifik | Shopee, Short |
| Common mistake | kesalahan yang sering dilakukan | Long, Shopee |

Aturan keras:
- Line lisan **≤ 12 kata**; teks layar **≤ 7 kata** dan **berbeda** kata dengan line lisan (karena banyak menonton tanpa suara).
- Larangan: sapaan ("hai semuanya"), perkenalan channel, "di video kali ini".
- Pemilihan varian dicatat beserta `goal` (completion / save / comment / share).

---

## 3. `script-short`

**Struktur:** Hook (0–3 s) → Konteks (3–8 s) → Nilai (8–`durasi−5`) → CTA (5 s terakhir).

```json
{
  "category":"short","durationTargetS":30,"wpm":150,
  "scenes":[
    {"i":1,"role":"hook","t":3,"vo":"Rak ini bikin dapur 40cm lebih lega.","onScreen":"DAPUR LEGA","visual":"rak lipat terpasang, produk mengisi frame"},
    {"i":2,"role":"body","t":5,"vo":"…","onScreen":"…","visual":"…"},
    {"i":5,"role":"cta","t":5,"vo":"Cek detailnya di keranjang.","onScreen":"KERANJANG","visual":"tangan menunjuk ikon keranjang"}
  ],
  "wordBudget": 78, "actualWords": 76
}
```

Aturan: 2–4 detik per shot; jumlah kata ≤ `durationTargetS × wpm/60`; satu CTA; setiap scene punya `visual` konkret (bukan "b-roll relevan").

---

## 4. `script-long`

**Struktur:** Hook ≤ 30 s (anchor → biaya tidak bertindak → kredibilitas → roadmap 3 poin) → bab 2–4 menit → re-hook menit 2–3 dan tiap 3–4 menit → recap → CTA di 80–90% durasi.

```json
{
  "category":"long","durationTargetS":600,"wpm":155,
  "chapters":[{"title":"Kenapa kopi terasa pahit","startS":32,"endS":190,"promise":"…","payoff":"…"}],
  "reHooks":[{"atS":180,"line":"…"}],
  "patternInterrupts":[{"atS":95,"kind":"broll"},{"atS":150,"kind":"text_card"}],
  "timestamps":["0:00 hook","0:32 bab 1"],
  "retentionTargetPct":45
}
```

Aturan: maks 6 bab; setiap bab punya `promise` yang dibayar `payoff`; jarak pattern interrupt ≤ 90 s; `timestamps` wajib (dipakai deskripsi & naik AVD).

---

## 5. `script-shopee`

**Struktur 5 blok:** Hook (pertanyaan pembeli) → Demo 1 (detail yang paling sering ditanyakan) → Demo 2 (bukti pakai) → Harga/manfaat → CTA keranjang.

Aturan khusus (mengunci risiko komisi):
- `requiredShots = ["product","usage","benefit"]`, semuanya `is_real_product = true`.
- VO hanya boleh memakai `facts_json` + `observation`; `untestedClaims` dilarang.
- Blocklist klaim: `instan`, `100%`, `permanen`, `sembuh`, `dijamin`, `tanpa efek samping`, `nomor 1`, `terbaik di dunia`.
- Larangan narasi krisis fiktif (kemiskinan, sakit, bencana).
- `aiLevel` maksimal 1; jika 2 → blokir (SH-02).
- CTA halus: "cek detail produk", "aku taruh linknya", bukan "wajib beli sekarang".
- Minimal 3 detik konten bergerak di awal.

---

## 6. `visual-shotlist`

Memecah script menjadi shot dengan durasi eksplisit dan peran.

| Aturan | Nilai |
|---|---|
| Durasi shot Short | 2–4 s |
| Durasi shot Long | 4–8 s, maks 12 s untuk wawancara |
| Durasi Shopee | 2–4 s, tapi shot produk ≥ 2.5 s agar nyaman dilihat |
| Setiap shot | `role`, `framing`, `subject`, `aspect` |
| Tidak boleh | shot "stok generik" untuk blok demo Shopee |

Output menyertakan `totalS` dan validasi terhadap `durationTargetS`.

---

## 7. `visual-prompt`

Prompt berskema **7 bagian**, dikeluarkan sebagai objek JSON (bukan prosa), lalu dirender ke string per provider:

```json
{
  "subject": "rak bumbu lipat kayu, sisi kiri terbuka",
  "action": "tangan dewasa membuka rak satu gerakan",
  "setting": "dapur kecil, meja kayu, pagi",
  "camera": {"size":"medium close-up","move":"slow push-in","angle":"eye-level"},
  "lighting": "soft daylight from camera left, gentle shadow",
  "lens": {"focal":"50mm","depth":"shallow"},
  "style": "natural color, warm neutral grade",
  "audio": "room tone, no music"
}
```

Aturan:
- **Satu aksi per shot.**
- **Anchor wajib** (`_shared/anchor-style.md`): deskripsi karakter/produk/gaya identik diulang di setiap shot agar konsisten antar-generasi.
- **Dual-pass**: jika `shot.needsPrecision`, langkah 1 hasilkan still (image) → langkah 2 animasikan dengan still sebagai referensi.
- Prompt tidak boleh memuat klaim produk, harga, atau teks panjang (teks ditangani caption).
- Larangan menampilkan wajah mirip publik figur / anak / deepfake tanpa consent (SH-12/13).

---

## 8. `voice-director`

Menghasilkan instruksi TTS, bukan sekadar "baca teks".

| Parameter | Short | Long | Shopee |
|---|---|---|---|
| WPM | 160–180 | 150–160 | 165–180 |
| Emosi | energik, dekat | tenang, jelas | ramah, percakapan |
| Jeda | 0.2–0.4 s antar blok | 0.4–0.7 s antar bab | 0.2–0.3 s sebelum CTA |
| Kalimat | ≤ 14 kata | ≤ 22 kata | ≤ 14 kata |

Aturan: angka & satuan dinormalisasi ("Rp 89 ribu" bukan "Rp89.000"), akronim dieja, jeda ditandai `<break>`, larangan emosi berlebih pada klaim produk.

---

## 9. `caption-composer`

| Aturan | 9:16 | 16:9 | 1:1 |
|---|---|---|---|
| Kata per blok | 2–4 | 4–7 | 3–5 |
| Karakter/baris | ~25 | ~42 | ~30 |
| Maks baris | 3 | 2 | 2 |
| Tinggi teks | 7–9% tinggi frame | 5–7% | 6–8% |
| Posisi | 60–70% dari atas, aman dari UI | lower third | lower third |
| Sinkronisasi | word-level, toleransi ≤ 250 ms | phrase-level | word-level |

Aturan tambahan: kalimat penuh dilarang tampil sekaligus; waktu tampil ≥ 0.3 s/kata; potong di batas frasa alami; hindari area tombol platform (bawah 20–25%, atas 12–15%).

---

## 10. `claim-lint`

Memeriksa teks sebelum approval.

| Kelas | Contoh | Aksi |
|---|---|---|
| Klaim absolut | "100%", "selalu", "tidak pernah gagal" | error |
| Klaim hasil medis | "sembuh", "menghilangkan sakit" | error |
| Klaim berjangka | "permanen", "seumur hidup" | warning |
| Cerita krisis fiktif | "aku hampir bangkrut karena ini" | error (Shopee) |
| Perbandingan menyerang | "brand X jelek" | error (TikTok) |
| Observasi pribadi | "di dapurku, rak ini muat 12 botol" | lolos (beri label `observation`) |

Output: daftar `{span, class, severity, suggestion}` yang ditampilkan inline di editor.

---

## 11. `affiliate-compliance-map`

Menerjemahkan [COMPLIANCE.md](COMPLIANCE.md) menjadi checklist per varian: toggle yang harus dinyalakan, musik yang diizinkan, larangan title card, umur ruleset. Skill ini **memblokir render final** pada `error` (Shopee L2, tanpa shot produk, watermark, musik non-CML).

---

## 12. `retention-audit`

Skor struktur (0–100) + saran, tanpa menjanjikan views.

| Komponen | Bobot Short | Bobot Long | Kriteria |
|---|---|---|---|
| Hook kekuatan | 30 | 25 | ≤ 3 s, ≤ 12 kata, teks berbeda dari VO |
| Pacing | 25 | 20 | shot 2–4 s (Short), interrupt ≤ 90 s (Long) |
| Janji dibayar | 25 | 25 | setiap promise punya payoff |
| CTA tunggal | 10 | 10 | satu aksi jelas |
| Kepatuhan | 10 | 20 | tanpa temuan error |

Aturan UI: skor ditampilkan sebagai "kualitas struktur", **bukan** prediksi performa; skor < 60 memunculkan saran perbaikan sebelum approval.

---

## 13. Evals (uji regresi skill)

Setiap skill punya `evals/*.json` dengan kasus wajib lulus:

| Skill | Kasus uji |
|---|---|
| hook-lab | 3 varian, line ≤ 12 kata, teks ≠ line |
| script-short | jumlah kata dalam ±10% budget; 1 CTA |
| script-long | hook ≤ 30 s; re-hook ada; timestamps valid |
| script-shopee | tanpa klaim di luar facts; 3 shot wajib |
| visual-prompt | 7 field terisi; 1 aksi; anchor konsisten |
| caption-composer | ≤ 4 kata/blok; 9:16 dalam safe area |
| claim-lint | mendeteksi 100% & "sembuh" |
| retention-audit | skor stabil untuk input identik |

PR yang mengubah skill tanpa memperbarui eval **ditolak** (aturan sama dengan ruleset kepatuhan).
