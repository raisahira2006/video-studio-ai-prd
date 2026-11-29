# NEW-CATEGORIES.md — Kategori Baru & Skill "3D Engineering Explainer"
**Versi:** 1.0 · **Tanggal:** 2026-11-29 · **Turunan dari:** [CASE-3D-ENGINEERING.md](CASE-3D-ENGINEERING.md) · [SKILLS.md](SKILLS.md) · [PRD.md](PRD.md) FR-15

Dokumen ini menjawab permintaan "contoh skill untuk video 3D engineering yang sedang viral": pola repo itu diterjemahkan menjadi **kategori kelas satu** + **paket skill** yang bisa dijalankan produk ini (lokal, BYOK), tanpa menyalin kode GPL-nya.

---

## 1. Kategori baru: `explainer3d`

| Atribut | Nilai |
|---|---|
| Nama | **3D Explainer** (mesin/sistem engineering) |
| Rasio & durasi | 9:16 · **60–75 detik** (juga 16:9 untuk Long) |
| Jumlah shot | 12–18 (satu keputusan desain per beat) |
| Struktur | `masalah → keputusan → masalah baru → … → hasil`, hook 0–3 s, penutup kembali ke hook |
| Skill wajib | `eng3d-brief`, `eng3d-script-chain`, `eng3d-visual-spec`, `eng3d-cue-timing`, `scene-precheck` |
| Jenis asset | `three_scene` (jalur cepat) **atau** `blender_render` (cutaway nyata) |
| Aturan keras | tidak ada angka tanpa baris fakta; tidak ada detik yang diketik manual; scene harus lolos `scene.check` sebelum render |
| Compliance profile | `short_generic` (bisa juga `shopee_id` → tapi AI level maks 1) |

Variasi kategori yang ditambahkan sekaligus (karena murah dan jelas nilainya):

| ID | Nama | Durasi | Struktur |
|---|---|---|---|
| `explainer2d` | Explainer animasi 2D | 30–60 s | sama, tanpa 3D |
| `comparison` | Perbandingan A vs B | 30–60 s | `test → ukur → hasil → putusan` |
| `teardown` | Bongkar/review produk | 45–90 s | `bukti → masalah → perbaikan → hasil` |
| `howto` | Tutorial langkah | 30–90 s | `janji → langkah 1..n → hasil` |

## 2. Skill pack untuk `explainer3d`

### `eng3d-brief`
Menentukan **satu mekanisme**, bukan daftar fakta. Output: `brief.json` berisi `mechanism`, `audience`, `language`, `inputMode` (`script | reference | topic`), `durationTargetS`, `factTable[]`.

- Tolak brief yang berisi >1 mekanisme (mis. "cara kerja mesin + cara merawatnya") → pecah.
- `factTable[]` = `{claim, value, unit, source, sourceDate, checkedBy}`. **Semua angka di layar harus berasal dari sini.**

### `eng3d-script-chain`
Menulis script dalam bentuk **rantai keputusan**, bukan daftar poin:

```json
{"beats":[
  {"i":1,"role":"hook","problem":"flush harus dibuang, tidak ada saluran","decision":null},
  {"i":2,"role":"decision","problem":null,"decision":"gali lubang, alirkan limbah","newProblem":"meresap ke tanah"},
  {"i":3,"role":"decision","problem":"meresap ke tanah","decision":"segel dengan beton","newProblem":"tidak ada yang keluar"}
]}
```

Aturan:
- Setiap `decision` wajib menghasilkan `newProblem` (kecuali beat terakhir) — validator menolak rantai yang tidak nyambung.
- Satu baris = satu perubahan di layar.
- Angka ditulis sebagai kata ("seribu tiga puluh delapan") agar ASR/caption tidak pecah; angka digit hanya di overlay grafis.

### `eng3d-visual-spec`
Mengubah beat menjadi spec visual per scene:

```json
{"scene":4,"object":"tangki","verbs":["segel","isi"],"enter":"lantai beton tumbuh","exit":"noda memudar","numbers":["DAY 1-5"],"tag":"FULL","camera":"static","durationS":4.2}
```

Aturan gerak yang diambil dari pola sumber (dirumuskan ulang):
- **Objek muncul saat namanya diucapkan**, tidak sebelumnya.
- Sebab-akibat digambar sebagai gerak (air mengalir, level naik, dinding runtuh).
- **Pergantian bagian: yang baru tumbuh dulu, baru yang lama hilang** (urutan sebaliknya menyisakan lubang beberapa frame).
- Objek yang tampil <0,4 s harus disingkat durasi pop/hide-nya agar tidak "kembali".

### `eng3d-cue-timing`
Inti pola: **cue = kata, bukan detik.**

```
t_boost  = T('S05', 'bar')          // saat kata "bar" diucapkan
t_crack  = T('S06', 'retak')
t_hit    = T('S15', 'dihantam') + 0.12
```

Implementasi produk:
1. Narasi dihasilkan dengan **timestamp per kata** (dari provider TTS bila ada; kalau tidak, ASR lokal Whisper).
2. `shot.time_binding` menyimpan `{sentenceId, word, nth, offsetS}`.
3. Renderer menyelesaikan cue → detik saat build, bukan saat tulis.
4. **Koreksi angka/akronim**: token yang terdiri dari digit atau akronim dieja ("CR-V") punya timing interpolasi → ditandai `low_confidence` dan wajib dikoreksi sebelum scene dikunci.

### `scene-precheck`
Pemeriksa tanpa render (target < 60 s):
- lompatan kamera per frame (deteksi lonjakan);
- objek yang muncul kembali setelah hilang / tidak pernah hilang;
- kilatan yang puncaknya hanya 1 frame;
- tabrakan sederhana bila `constraints[]` diisi (mis. katup tidak menembus piston);
- teks/angka yang tidak ada di `factTable` → error.

### `ref-teardown` (paket terpisah)
Mengubah video referensi menjadi **angka gaya** (pace kata/detik, panjang kartu caption, jumlah cut/gerak kamera, struktur beat) dan **daftar "format yang boleh diikuti vs karya yang tidak boleh disalin"**.

Aturan yang dipakai produk (meniru etika sumber):
- Yang boleh diambil: panjang, pace, gaya caption, pola kamera, fungsi beat.
- Yang **tidak**: kalimat, analogi khas, karakter, footage, audio, tata letak set.
- Fakta dari video referensi adalah **petunjuk, bukan sumber**; semua angka harus dicek ulang ke sumber primer.

## 3. Dua jalur render (keputusan produk)

| Jalur | Kapan | Kelebihan | Kekurangan |
|---|---|---|---|
| **Three.js** (default) | animasi penjelas, bentuk relatif sederhana, 9:16 pendek | cepat, in-app, tanpa Blender, preview real-time | boolean/mesh nyata terbatas; tidak untuk cutaway detail |
| **Blender via MCP** | cutaway teknik, potongan boolean, material nyata, 700+ objek | kualitas teknis tinggi | butuh Blender terpasang; lambat; wajib `scene-precheck` |

Aturan: Blender hanya dipakai bila spec menyatakan `needsBoolean | needsRealMesh`; selebihnya Three.js. Ini menjaga pengguna tanpa GPU tetap bisa memakai kategori ini.

## 4. Skema: penambahan kolom

```sql
-- video_category: perilaku baru
ALTER TABLE video_category ADD COLUMN script_template TEXT;      -- 'explain-chain','howto',...
ALTER TABLE video_category ADD COLUMN scene_engine TEXT;         -- 'threejs' | 'blender' | 'both'
ALTER TABLE video_category ADD COLUMN max_shot_seconds REAL;     -- 3D: 8; long: 12
ALTER TABLE video_category ADD COLUMN check_profile TEXT;        -- 'eng3d' untuk precheck wajib

-- shot: waktu menempel pada kata + spesifikasi gerak
ALTER TABLE shot ADD COLUMN time_binding_json TEXT;   -- {sentenceId, word, nth, offsetS, lowConfidence}
ALTER TABLE shot ADD COLUMN motion_spec_json TEXT;    -- {verbs:[], enter, exit, numbers:[], tag, camera}
ALTER TABLE shot ADD COLUMN scene_engine TEXT;        -- 'threejs' | 'blender'
ALTER TABLE shot ADD COLUMN number_source TEXT;       -- factTable row id, wajib bila ada angka

-- scene_file: status precheck
ALTER TABLE scene_file ADD COLUMN check_status TEXT;  -- 'pending' | 'pass' | 'fail'
ALTER TABLE scene_file ADD COLUMN check_report_json TEXT;
ALTER TABLE scene_file ADD COLUMN rendered_fps REAL;
ALTER TABLE scene_file ADD COLUMN render_cost_usd REAL;
```

Semua kolom **nullable** dan additive (aturan migrasi DATABASE §7), jadi tidak merusak data lama.

## 5. Paket yang dikirim (bundled)

| Paket | Versi | Isi |
|---|---|---|
| `video-studio/eng3d-brief` | 1.0.0 | brief satu mekanisme + tabel fakta |
| `video-studio/eng3d-script-chain` | 1.0.0 | rantai keputusan + validator newProblem |
| `video-studio/eng3d-visual-spec` | 1.0.0 | spec visual per scene + aturan gerak |
| `video-studio/eng3d-cue-timing` | 1.0.0 | cue berbasis kata, koreksi angka |
| `video-studio/scene-precheck` | 1.0.0 | pemeriksa tanpa render |
| `video-studio/ref-teardown` | 1.0.0 | teardown referensi (angka gaya + batas etika) |
| `video-studio/recipe-explainer3d-65s` | 1.0.0 | resep 12–18 beat, 60–75 s, 9:16 |

Playbook baru: `video-studio/explainer-retention` (hook 3 s, satu keputusan per 4–6 s, penutup kembali ke hook) — `confidence: medium`, sumber: hasil produksi repo studi kasus + praktik long-form yang sudah ada.

## 6. Contoh end-to-end (ringkas)

Input: topik "cara kerja mesin CR-V tembus 1.000 hp" (ID), 75 detik.

1. `eng3d-brief` → mekanisme = "aliran udara–bahan bakar–tekanan"; tabel fakta 11 baris (semua bersumber).
2. `eng3d-script-chain` → 21 beat: turbo → boost naik → retak → blok diganti → napas habis → kepala silinder baru → injeksi etanol → 1.000 hp → kembali ke hook.
3. `eng3d-visual-spec` → 14 scene, tiap scene 1 objek utama + 2–3 verb.
4. Suara → timestamp per kata (`words.json`).
5. `eng3d-cue-timing` → semua cue dari kata; 2 token angka/akronim ditandai `low_confidence` lalu dikoreksi.
6. Jalur: `needsBoolean=true` → Blender. `scene-precheck` → 0 error, 3 peringatan kilatan.
7. Preview motion strip 5 frame di 4 pergantian bagian → 1 lubang terdeteksi → spec diperbaiki (tumbuh-dulu-baru-hilang).
8. Render → scan frame → caption burn → QA (md5, loudness −14 LUFS, offset kata p95 < 0,1 s) → laporan menyebut yang tidak bisa dicek.

## 7. Yang dijamin vs tidak

| Dijamin sistem | Tidak dijamin |
|---|---|
| Setiap cue menunjuk kata yang ada di script | Kualitas estetika 3D |
| Tidak ada angka tanpa sumber di `factTable` | Angka di `factTable` benar (pengguna tetap memverifikasi) |
| Scene gagal precheck tidak bisa dirender | Model AI tidak salah menafsirkan mekanisme |
| Harga & biaya terekam per render | Estimasi tepat (tetap ada selisih; disimpan untuk kalibrasi) |
| Laporan menyebut metrik yang tidak tersedia | Bebas tuntutan platform terhadap isi |
