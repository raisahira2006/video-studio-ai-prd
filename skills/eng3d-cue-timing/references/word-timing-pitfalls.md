# Pitfall timing kata

1. **Token akronim** ("CR-V") dianggap satu suku kata → durasi terlalu pendek; koreksi manual.
2. **Rangkaian angka** diinterpolasi merata → jangan taruh cue kritis di dalamnya.
3. **Transkripsi diulang** setelah scene ditulis → hasil bergeser sampai ~0,2 s; kunci hash.
4. **Kata dengan awalan/akhiran** ("air" tidak menemukan "airnya") → pakai kata persis.
5. **Jeda panjang** membuat cue "melompat" ke kata berikutnya; kalau ada jeda, periksa daftar kata yang melewati jeda harus kosong.
6. **Baris script terlalu panjang** → dipecah di koma; satu baris satu perubahan.
