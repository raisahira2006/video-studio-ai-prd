# CASE-3D-ENGINEERING.md — Studi Kasus: Skill "3D Engineering Video" yang Sedang Viral
**Versi:** 1.0 · **Tanggal:** 2026-11-29 · **Sumber yang dipelajari:** `davidalfasunarna/3d-engineering-video-claude-skills` (GPL-3.0-or-later, 104 ★, commit `8978568` 2026-11-23)
**Peran dokumen:** analisis pola → diturunkan menjadi kapabilitas produk ini ([NEW-CATEGORIES.md](NEW-CATEGORIES.md), paket `video-studio/eng3d-*`).

> **Kewajiban lisensi:** repo sumber berlisensi **GPL-3.0**. Dokumen ini hanya mengambil **pola, urutan kerja, dan angka hasil ukur** (fakta & metodologi), **bukan** teks, kode, atau scene script mereka. Tidak ada satu baris kode/teks mereka yang disalin. Jika kelak ada bagian yang ingin dipakai langsung, itu harus dipisah sebagai komponen GPL terpisah dengan konsekuensi lisensi yang disadari.

---

## 1. Apa yang dibuat skill itu

Video vertikal 9:16, **60–75 detik**, menjelaskan **cara kerja satu mesin/sistem** lewat **cutaway 3D yang dibangun dari kode Blender**, narasi suara AI, caption per kata, dan **setiap gerakan mengikuti kata yang sedang diucapkan**.

Contoh nyata: "How a Septic System Works" (EN, 66 s), "Cara kerja kolam renang" (ID, 68,4 s), "Mesin CR-V tembus seribu tenaga kuda" (ID, 75,9 s, dibuat dari video referensi EN).

## 2. Urutan kerja (yang membuatnya disiplin)

Urutan ini **tidak bisa dibolak-balik**, karena tiap langkah menghasilkan bahan untuk langkah berikutnya:

```
script → cek fakta → tabel visual → [GERBANG KREDIT] → suara → timing kata → scene (kode) → cek scene tanpa render → preview CPU → render GPU → scan frame → caption+burn → QA final → laporan & arsip
```

Yang menonjol dibanding pipeline biasa:

1. **Gerbang kredit sebelum uang keluar.** Satu pesan berisi script final, rencana visual, voice, estimasi durasi, estimasi biaya per item, dan batas keras. Tidak ada kredit dibelanjakan sebelum pengguna menyetujui batas. Ini persis prinsip `D9` kita (estimasi wajib + batas), tapi mereka menerapkannya sebagai *gate percakapan*, bukan sekadar tombol.
2. **Timing kata adalah sumbu waktu.** Semua cue animasi ditulis sebagai `T(sentence, word, nth)` — bukan detik. Kalau script di-render ulang dengan durasi berbeda, animasi **tetap sinkron** karena cue menempel pada kata. Cue diturunkan dari ASR + alignment (`words.json`), dengan toleransi yang diukur (median offset ≈ 0,00 s, p95 < 0,1 s).
3. **Scene = kode, bisa diperiksa tanpa render.** `scene_check.py` melaporkan dalam ~30 detik: lompatan kamera, objek yang kembali/tidak pernah pergi, dan kilatan yang hanya bertahan 1–2 frame beserta detik puncaknya. Ini mencegah *rework* yang mahal — dan diakui bahwa 2 dari 3 video butuh render ulang parsial.
4. **Preview berlapis di CPU, dilihat manusia.** Contact sheet + *motion strip* 5–7 frame berurutan di sekitar setiap pergantian objek (karena lubang kosong 2 frame tidak terlihat di still), + *peak frame* untuk setiap kilatan.
5. **Angka di layar hanya boleh berasal dari tabel cek fakta.** Kalau tidak ada angka terverifikasi, pakai label tanpa angka.
6. **Render GPU = biaya per detik.** Box dimatikan segera setelah file terbukti, dan biaya nyata diperiksa setelahnya.
7. **Jujur di laporan akhir.** Mereka menyatakan eksplisit: "Claude tidak bisa mendengar dan menonton" — yang diperiksa hanya frame, format, loudness, md5, sinkron; kata-kata yang salah didengar ASR **didaftar dengan detiknya** agar pengguna tahu di mana harus mendengar.

## 3. Pola yang saya adopsi (dan alasannya)

| # | Pola sumber | Diadopsi sebagai | Alasan |
|---|---|---|---|
| P1 | Cue waktu = `T(sentence, word, nth)` | `time_binding` di skema `shot` + skill `eng3d-cue-timing` | Animasi tetap sinkron saat script berubah; tanpa ini, "motion mengikuti kata" mustahil |
| P2 | Cek scene tanpa render | Skill `scene-precheck` + tool `scene.check` | Rework render 3D adalah biaya terbesar; cek 30 detik menghemat puluhan menit GPU |
| P3 | Motion strip & peak frame | Jenis preview di FSD S-15 | Cacat 1–2 frame tidak terlihat di still |
| P4 | Angka hanya dari cek fakta | Mapper `viz_number` (nol sumber → tolak) | Kepatuhan & kepercayaan; juga mencegah AI mengarang spesifikasi |
| P5 | Teardown video referensi → "format grammar" saja | Paket `video-studio/ref-teardown` | Meniru struktur legal; menyalin isi tidak |
| P6 | Gerbang biaya sebagai gate eksplisit | `render.estimate` + `approval` | Sudah ada di D9, kini diperkuat di alur 3D |
| P7 | Laporan "apa yang tidak bisa dicek" | Bagian wajib di `retention-audit` & laporan render | Kejujuran operasional |
| P8 | Perpustakaan jebakan (pitfall library) | `references/pitfalls.md` per skill | Pengetahuan mahal yang tidak boleh hilang |
| P9 | Angka hasil ukur (fps, biaya, waktu) | `evals/benchmarks.json` | Estimasi biaya 3D butuh dasar nyata, bukan tebakan |

## 4. Pola yang **tidak** saya adopsi (dan alasannya)

| # | Pola sumber | Kenapa tidak | Yang kita pakai |
|---|---|---|---|
| N1 | Blender Python (`bpy`) langsung sebagai satu-satunya jalur scene | Mengikat ke satu renderer, 1 GB dependensi, sulit di-preview di UI | **Dua jalur**: Three.js (cepat, in-app) untuk animasi penjelas; Blender-MCP untuk cutaway teknik yang butuh boolean/mesh nyata |
| N2 | GPU sewaan per menit + kredit Higgsfield | Bertentangan dengan **BYOK tanpa perantara** (D3) | Render lokal (Three.js) atau provider pengguna sendiri; GPU sewa hanya opsional lewat akun pengguna |
| N3 | Format tunggal 1080×1920/30 fps | Kategori kita mencakup Short/Long/Shopee | Rasio & fps per kategori, 3D sebagai **sumber shot** |
| N4 | Tanpa musik/SFX | Pengguna kita butuh musik (dengan aturan lisensi platform) | Musik tetap ada + cek lisensi komersial (TT-05) |
| N5 | Narasi & caption dari ASR saja | ASR salah pada angka/akronim (diakui di sumber) | TTS dengan timestamp provider bila tersedia, ASR hanya fallback, plus langkah koreksi angka |
| N6 | Kode/teks GPL disalin | Kewajiban copyleft | Pola & metodologi saja |

## 5. Angka nyata dari repo (untuk kalibrasi, bukan janji)

| Item | Video #1 (66 s) | #2 (68,4 s) | #3 (75,9 s) |
|---|---|---|---|
| Objek scene | 710 | 834 | 771 |
| Render 3 proses di 1× L40S | 1,2 fps | 0,74 fps | 0,60 fps (≈262.000 keyframe) |
| Box berjalan | 37 mnt | 1 j 52 m | 1 j 34 m |
| Biaya GPU (kredit) | 43,72 | 132,29 (1 render dibuang + 1 parsial) | 110,90 (2 parsial) |
| Biaya suara | 4,37 | 16,66 (audisi + 2 take) | 6,44 (1 take) |
| Preview CPU (still) | 2–3 s | 2–3 s | 11–15 s |

**Pelajaran biaya:** 2 dari 3 video butuh render ulang parsial → anggaran cadangan ≈1,6× estimasi. Itu alasan P2/P3 (cek sebelum render) menjadi wajib di produk ini, bukan opsional.

## 6. Pola "satu keputusan desain per beat"

Struktur naratif yang mereka pakai (dan saya adopsi sebagai template `explain-chain`):

```
masalah → keputusan kecil → masalah baru yang muncul dari keputusan itu → keputusan berikutnya → … → hasil akhir
```

Contoh aslinya (tangki septik): *lubang → tangki disegel → tidak ada yang keluar → pipa outlet → padatan ikut keluar → sekat → endapan mengapung/tenggelam → bidang resapan → gas → penyedotan*. Setiap langkah **memperbaiki masalah langkah sebelumnya**. Ini jauh lebih kuat daripada daftar fakta, dan cocok dipetakan ke cutaway 3D karena setiap langkah adalah **satu perubahan visual**.

Konsekuensi untuk skill kita: template `explain-chain` menyimpan `problem → decision → newProblem` per scene, sehingga validator bisa menolak scene yang tidak menutup masalah sebelumnya.

## 7. Yang saya ambil sebagai "checklist mutu" (masuk ke evals)

1. Setiap cue menempel pada kata, bukan detik; 0 detik yang diketik manual.
2. `scene.check` bersih sebelum render (0 lompatan kamera tak wajar, 0 objek yang kembali setelah hilang).
3. Setiap angka di layar punya baris di tabel fakta.
4. Motion strip diperiksa di setiap pergantian objek.
5. Caption tidak menutupi subjek; zona aman dihormati.
6. Offset kata↔caption diukur (target p95 < 0,1 s).
7. Laporan menyebut apa yang **tidak** bisa diperiksa sistem.

## 8. Catatan kejujuran

- Repo itu sendiri menyatakan "**it is young**": hanya 3 video, dan hanya video #3 yang memakai kit + skill dari awal sampai akhir. Jadi pola ini **belum** tervalidasi luas — saya memasukkannya sebagai hipotesis kuat, bukan kebenaran pasti.
- Angka fps/biaya di atas berasal dari lingkungan mereka (Claude workspace + Higgsfield). Di produk kita (render lokal/Three.js atau provider pengguna), angka itu **tidak berlaku langsung**; estimasi harus diukur ulang di mesin pengguna dan disimpan sebagai benchmark.
