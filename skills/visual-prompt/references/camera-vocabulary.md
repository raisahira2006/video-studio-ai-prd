# Kosakata Kamera yang Dikenali Model Video/Gambar

Daftar tertutup. Memakai istilah di luar daftar ini membuat model menafsirkan sendiri dan hasilnya tidak reprodusibel antar provider.

## Ukuran frame (`camera.size`)

| Nilai | Yang terlihat | Cocok untuk |
|---|---|---|
| `extreme close-up` | satu detail (tekstur, label, sambungan) | bukti kualitas, bahan |
| `close-up` | produk memenuhi frame, konteks sedikit | produk kecil |
| `medium close-up` | produk + tangan/konteks | demo pemakaian |
| `medium` | orang dari pinggang, produk jelas | testimoni |
| `wide` | ruangan, produk bagian dari adegan | konteks rumah |
| `extreme wide` | lingkungan besar, produk kecil | pembuka lokasi (jarang dipakai) |

## Gerak (`camera.move`)

| Nilai | Efek | Risiko |
|---|---|---|
| `static` | aman, lazim untuk demo | terasa kaku bila > 4 s |
| `slow push-in` | menambah fokus | terlalu cepat = mual |
| `pull-back` | mengungkap konteks | produk mengecil di awal |
| `pan` | mengikuti meja/rak | tepi frame bergeser |
| `tracking` | mengikuti subjek bergerak | suturing artefak |
| `orbit` | memutar subjek (360°) | wajah/produk berubah antar frame |
| `crane` | naik/turun | tidak cocok untuk 9:16 |

Maksimum satu gerak per shot. Untuk shot 2–3 detik, `static` atau `slow push-in` saja.

## Sudut (`camera.angle`)

- `eye-level` — netral, bawaan.
- `low` — produk terasa lebih besar/berwibawa.
- `high` — konteks meja, kategori dapur.
- `overhead` — flat-lay; hindari untuk demo tangan karena tangan menutupi produk.
- `dutch` — hanya untuk gaya sengaja; sering terbaca "salah kamera".

## Lensa (`lens.focal`, `lens.depth`)

- `24mm` wide, ruang sempit, distorsi kuat di tepi.
- `35mm` konteks ringan, paling aman untuk 9:16.
- `50mm` mendekati mata manusia; aman untuk hampir semua produk.
- `85mm` kompresi, produk terisolasi dari latar.
- `shallow` latar blur → fokus pada produk.
- `deep` semua tajam → untuk bukti tekstur dan ruang.

## Kombinasi yang sering gagal

- `orbit` + `shallow` + produk bermerek: label berubah bentuk.
- `overhead` + `close-up` + tangan: tangan menutupi 60% produk.
- `tracking` + aksi cepat + 2 detik: gerakan tidak terbaca penonton.
