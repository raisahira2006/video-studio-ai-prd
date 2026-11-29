---
name: ref-teardown
description: Membedah video referensi menjadi angka gaya terukur (laju kata, panjang kartu caption, jumlah cut, struktur beat) serta daftar tegas apa yang boleh diikuti dan apa yang tidak boleh disalin.
license: MIT
metadata:
  version: 1.0.0
  applies-to: [explainer3d, explainer2d, short, long]
  stage: research
---

# Reference Teardown

Dua tujuan: **angka gaya** untuk membuat video sendiri, dan **garis etika** antara format (boleh diikuti) dan karya orang lain (tidak boleh disalin).

## Ukur (dari file referensi)

| Metrik | Cara | Keluaran |
|---|---|---|
| Format | probe | resolusi, fps, durasi, ada audio |
| Pace | OCR caption + jumlah kata | kata/detik, panjang kartu |
| Struktur beat | contact sheet 1 frame/detik | fungsi tiap beat + rentang waktu |
| Gerak | deteksi cut | cut keras atau satu gerak kontinu |
| Audio | loudness, jeda | ada musik/efek di bawah narasi |

## Batas etika (keras)

| Boleh diikuti | Tidak boleh |
|---|---|
| Panjang, pace, gaya caption, pola kamera | Kalimat, analogi khas, karakter |
| Fungsi beat (hook, masalah, solusi, kejutan, penutup) | Footage, audio, tata letak set |
| Level teknis penyampaian | Nama/identitas yang diklaim sebagai milik sendiri |

Aturan tambahan: script referensi **tidak dituliskan** di dokumen keluaran; kutipan maksimal beberapa kata. Fakta dari referensi harus dicek ulang.

## Output

`<video>-reference-analysis.md` berisi: angka terukur, struktur beat, bahasa visual, **diambil/tidak diambil**, implikasi produksi (gaya caption, target durasi, budget kata), dan batas analisis (apa yang tidak bisa diukur).
