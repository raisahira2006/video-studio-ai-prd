# SECURITY.md — Aset, Ancaman, Kontrol
**Versi:** 1.1 · Turunan dari [TRD.md](TRD.md) §7 · [STORAGE.md](STORAGE.md) §8

## 1. Aset yang dilindungi

| Aset | Sensitivitas | Lokasi |
|---|---|---|
| API key provider | **Kritis** | OS keychain saja |
| Footage/aset pengguna | Tinggi | disk lokal |
| Script & proyek | Sedang | SQLite + disk |
| Log (prompt, URL) | Sedang | `logs/` (diredaksi) |
| Metadata biaya | Sedang | `cost_ledger` |

## 2. Model ancaman (ringkas)

| # | Ancaman | Vektor | Dampak | Kontrol |
|---|---|---|---|---|
| T-01 | Key bocor lewat log | exception/HTTP dump | Kritis | filter redaksi header+query; uji grep sebelum rilis |
| T-02 | Key tersimpan di DB/ekspor | bug fitur ekspor | Kritis | desain: DB hanya `auth_ref`; uji ekspor memindai pola key |
| T-03 | Template/scene berbahaya | kode TS/HTML dari template | RCE lokal | sandbox tanpa fs/network; template built-in ditandatangani |
| T-04 | MCP server jahat | `command` sewenang-wenang | RCE | daftar perintah yang diizinkan; konfirmasi; batas path |
| T-05 | Path traversal | input nama file/proyek | Tulis file di luar | path dibangun dari hash/ULID, bukan nama bebas |
| T-06 | Prompt injection dari halaman produk | teks listing menyusup ke prompt | konten menyesatkan | fakta produk disimpan JSON terstruktur & disanitasi; instruksi sistem tidak dapat ditimpa |
| T-07 | Supply chain | dependency berbahaya | RCE | lockfile, `cargo audit`, `npm audit`, penandatanganan rilis |
| T-08 | Integritas aset | file dimodifikasi | render salah | verifikasi SHA-256 saat baca (opsi selalu) |
| T-09 | CLI sidecar palsu | PATH berisi ffmpeg berbahaya | RCE | sidecar bawaan diprioritaskan; verifikasi hash biner |
| T-10 | Kebocoran telemetri | opt-in | privasi | telemetri tanpa isi, hanya hitungan; default mati |

## 3. Kontrol wajib (v1.0)

1. **Keychain** untuk semua kredensial; tidak ada fallback file di produksi (dev boleh file dengan peringatan).
2. **CSP ketat** di WebView: `default-src 'self'; connect-src` hanya domain provider yang didaftarkan.
3. **Redaksi log**: pola `sk-[A-Za-z0-9]`, `AIza[0-9A-Za-z_-]{35}`, header `Authorization`, `xi-api-key`, query `?key=`.
4. **Sandbox renderer** (§2 pada sisi Node/Chromium) — tidak memakai `--no-sandbox` di rilis.
5. **Batas path** untuk semua operasi MCP dan import asset.
6. **Penandatanganan**: Windows Authenticode + macOS notarization; checksum SHA-256 di halaman rilis.
7. **Tidak ada upload otomatis** ke platform.
8. **Audit log** untuk aksi berisiko (approve, hapus, ubah ruleset, MCP destruktif).

## 4. Uji keamanan di CI

| ID | Uji |
|---|---|
| SEC-01 | Grep artefak log & ekspor untuk pola key → 0 temuan |
| SEC-02 | Payload `provider.create` tidak muncul di log |
| SEC-03 | Template berisi `require('fs')` ditolak sandbox |
| SEC-04 | `asset.import` dengan path `../../etc/passwd` ditolak |
| SEC-05 | MCP server dengan `command: rm -rf` ditolak allowlist |
| SEC-06 | `cargo audit` & `npm audit` tanpa CVE kritis |
| SEC-07 | CSP memblokir request ke domain tak terdaftar |

## 5. Kepatuhan & hukum (bukan nasihat hukum)

- **Lisensi perangkat lunak**: FFmpeg LGPL-only (ADR-004), notis pihak ketiga disertakan.
- **Data pengguna**: seluruhnya lokal; tidak ada pemrosesan pihak kami. Konsekuensi UU PDP: pengguna adalah pengendali data; aplikasi tidak melakukan transfer.
- **Konten**: aturan platform ada di [COMPLIANCE.md](COMPLIANCE.md) — aplikasi membantu memeriksa, **bukan** menanggung kepatuhan pengguna.
- **Konten AI**: pengguna bertanggung jawab atas hak atas konten yang dihasilkan; consent untuk wajah/voice disimpan (`asset.consent_json`).

## 6. Respons insiden

| Skenario | Langkah |
|---|---|
| Key bocor | Rotasi key di provider; hapus log terkait; rilis patch filter |
| Rilis berbahaya | Tarik rilis, tanda tangan ulang, umumkan; checksum baru |
| Bug menulis di luar library | Patch, tawarkan alat pembersihan, dokumentasikan |

## 7. Batasan yang diakui

- Tidak ada perlindungan terhadap pengguna yang memasang versi tidak resmi.
- Deteksi watermark/AI bersifat heuristik; tidak menjamin platform menyetujui.
- Enkripsi at-rest tambahan tidak disediakan (data lokal, kunci di OS keychain); pengguna yang butuh enkripsi disk harus memakai BitLocker/FileVault/LUKS.
