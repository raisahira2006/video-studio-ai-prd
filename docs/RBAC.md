# RBAC.md — Peran × Aksi × Data Scope
**Versi:** 1.1 · Turunan dari [PRD.md](PRD.md) §5 · [DECISIONS.md](DECISIONS.md) O4

v1.0 = instalasi **single-user** (Owner). SKEMA tabel peran disiapkan agar v1.1 bisa multi-user lokal tanpa migrasi besar. Prinsip: **setiap peran × aksi wajib punya jawaban data scope**, bukan hanya "boleh/tidak".

## 1. Peran

| Peran | Deskripsi | Ruang lingkup data |
|---|---|---|
| `owner` | pemilik instalasi | semua workspace, semua key, semua setting |
| `editor` (v1.1) | membuat & mengedit proyek | workspace yang di-assign; **tidak** bisa melihat key |
| `viewer` (v1.1) | melihat & komentar | proyek yang dibagikan saja |

## 2. Matriks aksi

| Aksi | owner | editor (v1.1) | viewer (v1.1) | Data scope |
|---|---|---|---|---|
| Tambah/uji/hapus provider | ✅ | ❌ | ❌ | seluruh instalasi (key = owner) |
| Ubah mapping model per task (workspace) | ✅ | ❌ | ❌ | workspace |
| Override model per proyek | ✅ | ✅ | ❌ | proyek yang di-assign |
| Buat workspace | ✅ | ❌ | ❌ | baru |
| Lihat daftar workspace | ✅ | ✅ (hanya yang di-assign) | ✅ (terkait proyek) | — |
| Buat proyek | ✅ | ✅ | ❌ | workspace yang di-assign |
| Edit script | ✅ | ✅ | ❌ | proyek di-assign |
| **Approve script** | ✅ | ✅ | ❌ | proyek di-assign |
| Approve **di atas batas biaya** | ✅ | ❌ | ❌ | workspace |
| Render | ✅ | ✅ (dalam batas) | ❌ | proyek di-assign |
| Regenerasi shot | ✅ | ✅ | ❌ | proyek di-assign |
| Lihat biaya proyek | ✅ | ✅ | ❌ | proyek di-assign |
| Lihat ledger seluruh instalasi | ✅ | ❌ | ❌ | instalasi |
| Ubah ruleset kepatuhan | ✅ | ❌ | ❌ | instalasi |
| Jalankan compliance check | ✅ | ✅ | ❌ | proyek di-assign |
| Centang checklist posting | ✅ | ✅ | ❌ | varian terkait |
| Ekspor video | ✅ | ✅ | ❌ | proyek di-assign |
| Ekspor `project.json` | ✅ | ✅ (tanpa key) | ❌ | proyek di-assign |
| Impor MCP server | ✅ | ❌ | ❌ | instalasi |
| Jalankan tool MCP destruktif | ✅ (konfirmasi) | ❌ | ❌ | instalasi |
| Lihat log | ✅ | ✅ (log proyek sendiri) | ❌ | terbatas |
| Ubah setting global | ✅ | ❌ | ❌ | instalasi |
| Hapus workspace | ✅ | ❌ | ❌ | — |

## 3. Aturan data scope tambahan

1. **Key tidak pernah terlihat oleh peran selain owner** — bahkan editor tidak bisa membaca `auth_ref` isi keychain; panggilan provider dilakukan oleh Rust dengan identitas instalasi.
2. **Batas biaya** (`workspace.monthly_budget`) menurunkan hak editor: editor boleh membuat proyek tapi render ditolak bila estimasi melewati batas.
3. **Viewer** tidak menerima frame beresolusi penuh tanpa peran editor; akses komentar hanya pada proyek yang dibagikan.
4. **Workspace terarsip** menjadi read-only untuk semua peran.

## 4. Implementasi v1.0

- Semua peran = `owner` di kode, tetapi akses tetap melalui fungsi otorisasi tunggal (`can(actor, action, resource)`) sehingga v1.1 hanya menambah tabel aktor dan pemetaan workspace.
- Peran disimpan di `app_settings['auth_model'] = 'single_user'`; migrasi v1.1 menambahkan `actor` dan `workspace_member`.

## 5. Uji wajib (QA)

| ID | Kasus |
|---|---|
| RBAC-01 | Editor tidak bisa membaca payload key |
| RBAC-02 | Editor render di atas batas → ditolak dengan pesan jelas |
| RBAC-03 | Viewer tidak bisa approve script |
| RBAC-04 | Ekspor tidak memuat key |
| RBAC-05 | Archive workspace → semua aksi tulis ditolak |
