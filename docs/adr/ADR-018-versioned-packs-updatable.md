# ADR-018 — Paket berversi: skill, resep, playbook dapat diperbarui & ditambah
**Status:** diterima · **Tanggal:** 2026-11-29 · **Terkait:** FR-13, D18 · **Menggantikan sebagian ADR-017**

## Konteks
Aturan `is_builtin = 1` (tanpa edit/hapus) pada ADR-017 mengunci resep bawaan. Padahal praktik SEO/algoritma berubah cepat: TikTok Shop mengubah kebijakan kreator, siklus panduan, dan sinyal distribusi sepanjang 2026; YouTube mengubah cara menghitung view dan label konten AI. Skill/prompt yang dibekukan di dalam biner akan usang dalam hitungan minggu.

Riset distribusi skill juga menunjukkan pola mapan: semver wajib per perubahan perilaku, registry, pin versi, dan **tanpa auto-update di latar** (Google Agent Skills; JFrog/TrueFoundry/ToolHive registry).

## Keputusan
1. Semua skill, resep, dan playbook algoritma menjadi **paket** `vendor/name@semver` dengan kanal `bundled | stable | beta | local`.
2. Paket bawaan **dapat diperbarui** (bukan dikunci), dapat **difork** menjadi `local`, dan **dapat ditambah** paket baru oleh pengguna.
3. **Tidak ada auto-update di latar.** Aplikasi hanya memberi tahu; pembaruan diterapkan atas aksi pengguna.
4. Setiap proyek menyimpan `project_pack_lock` (versi + hash) → render reprodusibel.
5. Rollback dan revokasi didukung; revokasi tidak menghapus data proyek.
6. Playbook algoritma wajib mencantumkan `source_url`, `source_date`, `confidence`, dan `community_claim` bila tidak ada sumber primer.
7. **Batas keras:** playbook tidak boleh mengubah aturan kepatuhan platform, `max_ai_level` kategori, atau melewati approval script.

## Alternatif yang ditolak
- **Auto-update di latar**: user kehilangan reprodusibilitas dan bisa kaget hasil berubah; juga rawan paket jahat.
- **Membekukan paket bawaan (status quo ADR-017)**: cepat usang, memaksa rilis aplikasi untuk setiap perubahan algoritma.
- **Satu nomor versi global untuk semua paket**: sulit menambal satu skill tanpa menaikkan semuanya.

## Konsekuensi
- (+) Perbaikan algoritma/aturan bisa dikirim sebagai data, bukan rilis biner; pengguna bisa menambah playbook sendiri.
- (−) Butuh UI diff, pemilih versi, dan pesan "versi dipakai" di setiap hasil.
- (−) Ada risiko paket lokal berisi takhayul → wajib `confidence` + label klaim komunitas, dan skor hanya saran.
