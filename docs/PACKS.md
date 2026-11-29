# PACKS.md — Paket yang Dapat Diperbarui & Ditambah (Skill, Resep, Playbook Algoritma)
**Versi:** 1.0 · **Tanggal:** 2026-11-29 · **Turunan dari:** [PRD.md](PRD.md) FR-13 · [SKILLS.md](SKILLS.md) · [COMPLIANCE.md](COMPLIANCE.md)
**Menggantikan sebagian ADR-017:** item bawaan **dapat diperbarui, diubah, dan ditambahkan** (lihat ADR-018).

Inti dokumen ini: tidak ada satu pun skill, resep, atau playbook algoritma yang "dibekukan di dalam biner". Semuanya adalah **paket berversi** yang bisa diperbarui, ditambal, ditimpa lokal, atau ditambah oleh pengguna sendiri — tanpa merilis ulang aplikasi.

---

## 1. Tiga jenis paket

| Jenis | Isi | Contoh |
|---|---|---|
| **Skill pack** (`skill`) | instruksi + manifest mesin + eval | `hook-lab@1.2.0` |
| **Recipe pack** (`recipe`) | resep flow: langkah, skill, model, template, parameter | `shopee-demo-30s@1.1.0` |
| **Playbook pack** (`playbook`) | **algoritma/sinyal platform** → aturan yang memengaruhi hook, pacing, CTA, caption | `tiktok-fyp@2026.11`, `yt-shorts@2026.11` |

Ketiganya berbagi mekanisme distribusi yang sama (semver, kanal, pin, riwayat, rollback), tetapi playbook punya peran khusus: ia **memberi bobot** ke `retention-audit`.

## 2. Model versi & identitas

- ID paket: `vendor/name` (contoh `videostudio/hook-lab`) — memakai notasi reverse-DNS agar tidak bentrok dengan paket pihak ketiga.
- Semver: `MAJOR.MINOR.PATCH`.
  - `MAJOR` — perubahan kontrak (`manifest.inputs/outputs` berubah, aturan keras berubah).
  - `MINOR` — penambahan formula/aturan baru.
  - `PATCH` — perbaikan teks, contoh, bobot numerik.
- **Tidak ada `latest` mutable.** Pemilihan versi selalu eksplisit; `latest` hanya alias yang diresolusi saat install dan dicatat sebagai versi konkret.

## 3. Kanal

| Kanal | Sumber | Risiko | Default |
|---|---|---|---|
| `bundled` | ikut installer, selalu tersedia offline | rendah | ya |
| `stable` | manifest jarak jauh (bertanda tangan) | sedang | tidak |
| `beta` | manifest jarak jauh, lebih cepat, bisa berubah | tinggi | tidak |
| `local` | buatan pengguna / impor ZIP | ditanggung pengguna | ya |

Pengguna memilih kanal per jenis paket. `bundled` **tidak pernah** hilang walau paket jarak jauh gagal.

## 4. Aturan pembaruan (jujur & aman)

1. **Tidak ada auto-update di latar.** Aplikasi hanya memeriksa (maks 1×/hari) dan menampilkan badge "3 pembaruan tersedia". Ini mengikuti praktik distribusi skill yang mapan: skill tidak diperbarui di belakang layar agar perilaku agent reprodusibel.
2. **Pembaruan MINOR/PATCH** bisa diterapkan satu klik. **MAJOR** menampilkan diff ringkas (input/output berubah) dan wajib konfirmasi.
3. **Pembaruan tidak pernah menimpa salinan lokal pengguna.** Item `local` disimpan sebagai fork; ada tombol "ambil pembaruan upstream" yang menampilkan diff.
4. **Pin & lock.** Setiap proyek menyimpan `lock` (paket + versi + hash) sehingga render ulang menghasilkan perilaku sama walau ada pembaruan.
5. **Rollback.** Versi lama tetap tersimpan; pengguna dapat kembali ke versi sebelumnya kapan saja.
6. **Revokasi.** Paket yang ditarik (bermasalah/keliru) ditandai `revoked` di manifest; aplikasi memperingatkan dan memblokir pemakaian baru, tetapi tidak menghapus data proyek.
7. **Offline tetap jalan.** Semua paket terpasang disimpan lokal; tanpa jaringan aplikasi tetap berfungsi penuh dengan versi terakhir.

## 5. Menambah paket sendiri (termasuk algoritma viral baru)

Alur pengguna (tanpa menulis kode):

```
Library → Paket → + Paket baru
  1. Pilih jenis: Playbook algoritma
  2. Platform + wilayah + tanggal berlaku
  3. Sumber: tempel URL / catatan / kutipan thread kreator
  4. Aturan: isi tabel sinyal (lihat §6) + bobot
  5. Uji pada 3 script contoh → lihat skor berubah
  6. Simpan sebagai local@1.0.0
```

Selain UI, bisa impor ZIP atau folder:
```
mypack-playbook/
├── PACK.md            # instruksi + sumber + tanggal
├── pack.json          # manifest mesin
└── evals/cases.json   # uji regresi
```

**Validasi wajib** sebelum paket lokal aktif:
- frontmatter/manifest lengkap;
- setiap klaim algoritma punya `source_url` **dan** `source_date` (paket tanpa sumber ditolak, kecuali ditandai `community_claim`);
- eval harus mencakup minimal 1 kasus yang menurunkan skor dan 1 yang menaikkan (agar terlihat efeknya);
- nama & versi tidak bentrok dengan paket bawaan pada MAJOR yang sama.

## 6. Struktur playbook algoritma

```json
{
  "id": "videostudio/tiktok-fyp",
  "version": "2026.11.1",
  "kind": "playbook",
  "platform": "tiktok",
  "region": "global",
  "effectiveDate": "2026-11-01",
  "checkedDate": "2026-11-29",
  "confidence": "medium",
  "sources": [
    {"url": "...", "date": "2026-11-20", "type": "creator_report"}
  ],
  "signals": [
    {"id": "completion", "weight": 0.35, "note": "video ditonton sampai selesai"},
    {"id": "rewatch",    "weight": 0.20},
    {"id": "save",       "weight": 0.15},
    {"id": "share",      "weight": 0.15},
    {"id": "comment",    "weight": 0.10},
    {"id": "first_frame", "weight": 0.05}
  ],
  "hardRules": [
    {"id": "hook_window", "value": {"maxSec": 1.2}, "why": "jendela swipe tercepat"}
  ],
  "softRules": [
    {"id": "ideal_length", "value": {"minSec": 45, "maxSec": 90}, "note": "laporan kreator, bukan angka resmi"}
  ],
  "notes": "Platform tidak mempublikasikan bobot. Angka ini prior, bukan fakta resmi."
}
```

**Kolom yang wajib jujur:**
- `confidence` ∈ `high` (dokumen resmi platform) · `medium` (pernyataan staf/analisis data) · `low` (pendapat kreator).
- `community_claim: true` bila tidak ada sumber primer. UI menampilkan label "klaim komunitas" — **tidak boleh** dipresentasikan sebagai fakta platform.

## 7. Playbook yang dikirim sebagai contoh (`bundled`)

| Paket | Platform | `confidence` | Isi ringkas |
|---|---|---|---|
| `video-studio/tiktok-fyp` | TikTok | medium | completion & rewatch dominan; panjang ideal 45–90 s (klaim kreator); hook tercepat |
| `video-studio/yt-shorts` | YouTube Shorts | high (dari bantuan resmi) | sinyal: % memilih menonton, avg view duration, avg % viewed, likes & survei; **bobot tidak dipublikasikan** |
| `video-studio/yt-long` | YouTube long | medium | hook ≤ 30 s, re-hook menit 2–3, interrupt ≤ 90 s, target retensi per panjang |
| `video-studio/shopee-video` | Shopee Video | medium | 3 detik pertama krusial, produk dominan frame, CTA setelah momen "aha"; **dilarang** klaim berlebih |

**Catatan konflik yang harus terlihat di UI:** untuk YouTube Shorts ada dua klaim pasar yang saling bertentangan — (a) "swipe-away rate di awal adalah sinyal terbesar" dan (b) "watch time menggantikan swipe rate". Yang resmi hanya menyebut tiga sinyal tanpa bobot. Karena itu playbook `yt-shorts` mengisi bobot sebagai **prior dengan `confidence: low`** dan aplikasi menampilkan disclaimer, bukan menyajikan salah satunya sebagai kebenaran.

## 8. Bagaimana playbook memengaruhi hasil

```
playbook.signals ──► retention-audit (bobot skor)
playbook.hardRules ──► hard rule pipeline (mis. hook ≤ 1.2 s untuk TikTok)
playbook.softRules ──► saran & default (panjang ideal, jumlah blok)
recipe.flow ──► urutan skill yang dijalankan
```

Yang **tidak** boleh dilakukan playbook:
- mengubah aturan kepatuhan platform ([COMPLIANCE.md](COMPLIANCE.md) hanya berubah lewat ruleset resmi, bukan playbook);
- mengalahkan `max_ai_level` kategori;
- menonaktifkan approval script.

## 9. Siklus hidup & penyimpanan

- Tabel: `pack`, `pack_version`, `pack_source`, `pack_install`, `project_pack_lock` (lihat [DATABASE.md](DATABASE.md) §3.7).
- File: `packs/<vendor>/<name>/<version>/…` (immutable setelah terpasang) + `packs/local/<name>/` untuk kerja lokal.
- Hash sha256 per versi; verifikasi saat muat.
- Hapus paket → versi terpasang yang masih dipakai lock proyek **tetap** ada sampai proyek itu dihapus atau di-unlock.

## 10. Risiko & batas

| Risiko | Mitigasi |
|---|---|
| Paket jarak jauh berisi instruksi berbahaya | tanda tangan + review; paket tanpa sumber ditolak; tidak ada eksekusi shell |
| Playbook "algoritma" berisi takhayul | wajib `source_url` + `confidence` + label klaim komunitas; skor hanya saran |
| Kebingungan versi | pin per proyek + tampilan "versi dipakai" di setiap hasil |
| Peningkatan skor tanpa bukti | eval wajib; skor tidak pernah diklaim sebagai prediksi tayangan |
