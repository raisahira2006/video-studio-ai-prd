# Katalog cacat scene (dari pola produksi nyata)

| Cacat | Gejala | Penyebab umum | Perbaikan |
|---|---|---|---|
| Lubang kosong saat pergantian bagian | 2–3 frame kosong | objek lama hilang sebelum objek baru muncul | tumbuhkan objek baru **dulu**, baru hilangkan yang lama |
| Objek balik lagi | objek muncul setelah hilang | durasi pop lebih panjang dari waktu tampil | pendekkan durasi pop & hide bersamaan |
| Lompatan kamera | frame melonjak | dua keyframe bersebelahan tanpa easing | beri easing atau jarak key |
| Kilatan melewati dinding kontainer | 1 frame meluber | ukuran puncak melebihi ruang | kecilkan puncak < ruang kontainer |
| Objek terlihat sebelum waktunya | tipis transparan | "tumbuh dari 0" tidak menyembunyikan objek | sembunyikan sampai cue |
| Dua permukaan koplanar hitam | area hitam | z-fighting | geser 4 mm |
| Gerakan berulang tampak mundur | roda/kipas terlihat balik | sudut per frame mendekati jarak gigi | batasi putaran/detik atau kurangi gigi |
| Teks menutupi subjek | subjek tertutup | tag ditempatkan tanpa proyeksi | hitung posisi layar sebelum render |
| Angka mengarang | spesifikasi salah | AI menambah angka | wajib dari `fact_claim` |
