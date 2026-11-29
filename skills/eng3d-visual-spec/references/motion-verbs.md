# Kosakata kata kerja gerak (untuk scene)

| Kebutuhan | Verb | Cara visual |
|---|---|---|
| Menampakkan | `tumbuh`, `muncul` | skala 0→1 dengan easing, sembunyikan sebelum cue |
| Menghilangkan | `memudar`, `hilang` | opacity 1→0, hapus setelah selesai |
| Mengalir | `mengalir` | partikel/garis maju di sepanjang jalur |
| Menaikkan level | `naik` | geometri permukaan bertambah tinggi |
| Menembus (dilarang) | `menembus` | **hanya untuk menjelaskan masalah**, beri warna peringatan |
| Berputar | `berputar` | batasi rad/detik agar tidak tampak mundur |
| Menekan | `menekan` | translasi kecil + kontak |
| Mengukur | `mengukur` | garis ukur + angka bersumber |

Aturan: satu objek satu verb utama per scene; verb kedua hanya jika merupakan reaksi langsung.
