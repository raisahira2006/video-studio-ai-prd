# Budget kata

| Bahasa | Laju | 60 s | 75 s |
|---|---|---|---|
| Indonesia | ±2,2 suku kata/kata, ±6,3 suku kata/detik setelah pemrosesan | ~165 kata | ~205 kata |
| Inggris | ±2,7 kata/detik | ~160 kata | ~200 kata |

Catatan: angka ini dari pengukuran produksi nyata pada model TTS tertentu. Untuk provider TTS lain, **ukur ulang** 3 sampel lalu simpan sebagai benchmark; jangan pakai angka ini sebagai janji.

Aturan: budget = durasi target × laju. Toleransi ±10%. Lebih dari itu → potong beat yang tidak mengubah rantai.
