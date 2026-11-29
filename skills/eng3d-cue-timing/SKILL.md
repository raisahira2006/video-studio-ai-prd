---
name: eng3d-cue-timing
description: Mengikat setiap gerakan scene ke kata yang sedang diucapkan (bukan ke detik) sehingga animasi tetap sinkron ketika script atau durasi berubah. Gunakan untuk video 3D/animasi penjelas yang butuh sinkronisasi kata.
license: MIT
metadata:
  version: 1.0.0
  applies-to: [explainer3d, explainer2d, comparison, teardown]
  stage: visual
---

# Cue Timing (kata sebagai sumbu waktu)

Sekali detik diketik manual, video akan meleset setiap kali narasi berubah. Skill ini memaksa semua waktu datang dari **kata**.

## Kontrak

```json
{"sentenceId":"S05","word":"bar","nth":1,"offsetS":0.0,"lowConfidence":false}
```

- `sentenceId` — nomor baris script (`S01`, `S02`, …), satu baris = satu perubahan di layar.
- `word` — kata persis seperti di script (bukan sinonim, bukan stem).
- `nth` — kemunculan ke-n kata itu **di dalam kalimat** (default 1).
- `offsetS` — geseran halus relatif terhadap kata (boleh negatif). **Detik absolut dilarang.**
- `lowConfidence` — `true` untuk token digit atau akronim yang timing-nya diinterpolasi.

## Prosedur

1. Minta narasi dalam bentuk baris `S01|...` (satu baris satu kalimat-pendek).
2. Hasilkan timestamp per kata dari **provider TTS** (prioritas) atau ASR lokal Whisper (fallback).
3. Cocokkan jumlah kata hasil transkripsi dengan script. Bila berbeda:
   - perbedaan ejaan saja → terima;
   - kata hilang/berlebih → **berhenti** dan perbaiki script, jangan menambal.
4. Tandai `lowConfidence` untuk: angka (termasuk angka yang ditulis kata), akronim tanpa huruf vokal ("CR-V"), dan kata yang dengarannya berbeda.
5. Untuk `lowConfidence`, bandingkan dengan timing mentah dan geser manual; catat di `notes` bahwa itu hasil koreksi.
6. Setelah scene mulai ditulis, **jangan menjalankan transkripsi ulang** (hasil bisa bergeser ~0,2 s). Kunci `words.json` dengan hash.

## Aturan yang mencegah kesalahan mahal

| Aturan | Kenapa |
|---|---|
| Angka di script ditulis sebagai kata ("seribu tiga puluh delapan") | digit dibaca sebagai beberapa kata sehingga cue tidak bisa menempel |
| Jangan menempelkan cue penting di tengah rangkaian angka | timing hasil interpolasi |
| Offset relatif saja (`T(S06,'retak') - 0.4`) | tetap benar walau durasi berubah |
| Satu baris script = satu perubahan visual | dua perubahan dalam satu baris tidak bisa diberi cue terpisah |

## Output

```json
{
  "wordsHash":"sha256:…",
  "lines":[{"sentenceId":"S05","startS":11.84,"endS":13.20,"lowConfidence":false}],
  "bindings":[{"shot":3,"sentenceId":"S05","word":"bar","nth":1,"offsetS":0.0,"lowConfidence":false}]
}
```

## Verifikasi

- Semua `bindings[].word` ada di baris yang sesuai (0 pelanggaran).
- 0 detik absolut di `motion_spec` / scene.
- Offset kata↔caption diukur setelah render: target p95 < 0,1 s.

## Referensi

- `references/word-timing-pitfalls.md`
