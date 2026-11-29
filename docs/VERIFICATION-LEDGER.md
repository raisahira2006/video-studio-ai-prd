# VERIFICATION-LEDGER — bukti per slice & verifikasi lintas platform tertunda

**Tujuan:** satu tempat yang mencatat **apa yang benar-benar terbukti** per slice,
di mana, dan apa yang **belum**. Tidak ada satu pun status di sini yang boleh
dinaikkan tanpa bukti yang bisa dijalankan ulang.

**Alasan dokumen ini ada:** CI GitHub belum dapat diaktifkan (token OAuth tidak
punya scope `workflow`; `.github/workflows/` ditolak saat push). Implementasi
lanjut dengan bukti **lokal Linux** saja sampai otorisasi tersedia. Dokumen ini
mencegah bukti lokal diperlakukan seolah-olah bukti tiga platform.

## 1. Definisi status

| Status | Arti |
|---|---|
| **VERIFIED (linux)** | Diuji & lulus di host Linux ini, dengan perintah yang tercatat di §3. |
| **VERIFIED (repo)** | Gerbang repo (`scripts/verify.sh`) lulus pada commit itu. |
| **NOT VERIFIED** | Tidak ada bukti di platform itu. Dilarang diklaim lulus. |
| **DEFERRED** | Sengaja dipindah ke slice lain (dicatat di IMPLEMENTATION.md). |
| **SIMULATED** | Diperiksa secara statis (parse/tipe/lint), bukan dijalankan di platform itu. |

## 2. Ledger per slice

### S0 — Fondasi

| Aspek | Bukti | Status |
|---|---|---|
| Implementasi + uji lokal | `cargo test --workspace` 22 lulus (dijalankan ulang pada commit `bf50736`, lalu pada commit S1) | VERIFIED (linux) |
| Gerbang repo | `scripts/verify.sh` LULUS (5 gerbang) | VERIFIED (repo) |
| Smoke proses nyata | Xvfb: T1 hidup / T2 persistensi (60 tabel, history v2) / **T3 IPC end-to-end** | VERIFIED (linux) |
| Windows | tidak pernah dijalankan | **NOT VERIFIED** |
| macOS | tidak pernah dijalankan | **NOT VERIFIED** |
| GitHub Actions | 0 workflow terdaftar di repo; push ditolak tanpa scope `workflow` | **NOT VERIFIED** |
| Risiko bila tidak diverifikasi | SQLite bundled (`rusqlite`) di Windows/macOS; WebView2/WKWebView belum terbukti memuat bundel frontend | Menahan klaim siap rilis |

### S1 — Media core

| Aspek | Bukti | Status |
|---|---|---|
| Gate FFmpeg | `cargo test -p media-core --test ffmpeg_gate` 8/8, memakai biner nyata + provenance | VERIFIED (linux) |
| Encode + probe | `cargo test -p media-core --test media_s1` 8/8; 5 detik solid → MP4, ffprobe: h264 192×336 30fps 5.0s 150 frame | VERIFIED (linux) |
| Gerbang repo | `scripts/verify.sh` LULUS | VERIFIED (repo) |
| Kepatuhan lisensi build | ffmpeg-7.1.1, sha256 sumber `733984395e…`, `--disable-gpl --disable-nonfree`, provenance mencatat sha biner | VERIFIED (linux, satu build) |
| Reproducible build | tidak diuji, `provenance.json` mencatat `false` | **NOT VERIFIED** |
| Encoder hardware (VT/MF/VAAPI/NVENC) | hanya jalur software `libopenh264` yang diuji | **NOT VERIFIED** |
| Mux audio / subtitle burn | dipindah resmi ke S5 (IMPLEMENTATION.md) | DEFERRED |
| Windows | FFmpeg belum dibangun/diuji; `h264_mf` belum diuji | **NOT VERIFIED** |
| macOS | FFmpeg belum dibangun/diuji; `h264_videotoolbox` belum diuji | **NOT VERIFIED** |
| GitHub Actions | belum berjalan | **NOT VERIFIED** |

### S2 — Renderer deterministik

| Aspek | Bukti | Status |
|---|---|---|
| Sidecar + kontrak `__seek` | `cargo test -p media-core --test renderer_s2` 7/7 | VERIFIED (linux) |
| Determinisme QA-RD-01 | `npm test -w @videostudio/renderer` 6/6; 30/30 frame identik dua render | VERIFIED (chromium+swiftshader, linux) |
| Negative control | template `Date.now()` & `Math.random()` terdeteksi; traversal & outDir relatif ditolak | VERIFIED (linux) |
| Paritas WebView2 / WKWebView / WebKitGTK | tidak ada engine itu di host | **NOT VERIFIED** |
| WebGPU opt-in | belum diimplementasikan (di luar S2) | DEFERRED |
| GitHub Actions | belum berjalan | **NOT VERIFIED** |

### S3 — Provider & biaya

| Aspek | Bukti | Status |
|---|---|---|
| Adapter + klasifikasi error | `cargo test --test provider_s3` 19/19 (respons rekaman) | VERIFIED (linux) |
| Estimasi, snapshot, ledger | `cargo test --test provider_store_s3` 10/10 (DB+seed nyata) | VERIFIED (linux) |
| Keychain OS (libsecret/DPAPI/Keychain) | logika diuji dengan MemoryStore; `keyring` belum diintegrasikan | **NOT VERIFIED** |
| Panggilan provider sungguhan (BYOK) | tidak ada kunci & biaya milik pengguna → tidak diuji | **NOT VERIFIED** |
| Windows / macOS | n/a untuk modul murni, tetapi keychain OS berbeda per platform | **NOT VERIFIED** |
| GitHub Actions | belum berjalan | **NOT VERIFIED** |

### S4 — Pipeline script & approval gate

| Aspek | Bukti | Status |
|---|---|---|
| Approval gate, INV-01/05/08 | `cargo test --test script_s4` 17/17 | VERIFIED (linux) |
| Hash kanonik Rust↔TS | `canon_fixture_s4` 1/1 + `npm test` 19/19 | VERIFIED (linux) |
| Generasi script via LLM (FR-05.1) | butuh kunci BYOK pengguna | **NOT VERIFIED** |
| NFC penuh (Unicode) | hanya ~9 pasangan Latin | **PARTIAL** |
| Windows / macOS / CI | tidak dijalankan | **NOT VERIFIED** |

### S5 — render end-to-end (bertahap)

| Aspek | Bukti | Status |
|---|---|---|
| NFC penuh untuk hash approval | `nfc_s5` 7/7 | VERIFIED (linux) |
| S5-A model antrean & state machine | `queue_s5a` 15/15 | VERIFIED (linux) |
| S5-B eksekusi/penjadwalan | `render_queue_s5b` 14/14 | VERIFIED (linux) |
| S5-C retry/backoff | `retry_s5c` 18/18 | VERIFIED (linux) |
| S5-D resume setelah kill -9 | `resume_s5d` 3/3 (SIGKILL proses anak nyata) | VERIFIED (linux) |
| S5-E1 assembly (mix AAC, concat, mux) | `assembly_s5e1` 10/10 | VERIFIED (linux) |
| S5-E2 burn ASS (libass) | `subtitles_s5e2` 11/11 + inspeksi frame | VERIFIED (linux) |
| Provenance libass/FreeType/HarfBuzz/FriBidi/OpenH264 | paket sistem, belum dipin SHA-256 | **NOT VERIFIED** |
| Font bundling untuk subtitle | belum ada font yang dibundel | DEFERRED |
| Windows / macOS / CI | tidak dijalankan | **NOT VERIFIED** |

### S6 — compliance

| Aspek | Bukti | Status |
|---|---|---|
| Evaluator 34 rule / 4 ruleset dari seed asli | `compliance_s6` 21/21 | VERIFIED (linux) |
| CP-01: AI Level 2 + target Shopee → blokir | SH-02 error dengan sumber & fix | VERIFIED |
| CP-02: shot product/usage/benefit kurang → blokir | SH-03 menyebut ketiganya | VERIFIED |
| Severity dari DB, bukan kode | naik/turun severity mengubah status | VERIFIED |
| `check_kind` tanpa mesin tidak pernah "lulus" | `Unsupported` → `fail` bila error | VERIFIED |
| Preflight gate di lapisan UI/render | belum disambungkan | NOT VERIFIED |

### S7 — UI inti (bertahap)

| Aspek | Bukti | Status |
|---|---|---|
| Mesin status proyek (satu command untuk wizard & kanban, §2.1) | `stage_s7` 21/21 | VERIFIED (linux) |
| Guard: brief, script, asset per shot, template slot, approval, preflight, estimate, ready variant, render running | semua punya jalur boleh/ditolak | VERIFIED |
| Kanban board & kolom sesuai FSD S-06 | `kanban_board_excludes_archived_and_other_workspaces` | VERIFIED |
| Panel antrean render (data) | `queue_rows_report_progress_and_errors` | VERIFIED |
| UI React wizard/kanban/editor | belum dibangun (butuh keputusan lingkup) | NOT VERIFIED |
| Uji pilot 5 pengguna (G-1.1) | tidak dapat dijalankan tanpa manusia | NOT VERIFIED |

### S8 — asset & template

| Aspek | Bukti | Status |
|---|---|---|
| Impor content-addressed (`assets/<2>/<sha>.<ext>`), nama file input tidak memengaruhi tujuan | `assets_s8` 15/15 | VERIFIED (linux) |
| Dedupe idempoten lintas nama file; konten beda nama sama → dua asset | idem | VERIFIED |
| Penolakan path absolut / `..` / drive letter Windows / UNC | idem | VERIFIED |
| Verifikasi file terhadap hash (tamper terdeteksi) | idem | VERIFIED |
| Filter library (kind, source, watermark, ai_level, search, limit) | idem | VERIFIED |
| Slot template + `E_CATEGORY_BLOCKED` | idem | VERIFIED |
| Variasi rasio EXP-01 (dimensi 9:16/1:1/16:9/4:5) | idem | VERIFIED |
| EXP-02/03/04 (render 3 rasio nyata, sidecar disclosure, preset bitrate) | belum — butuh pipeline ekspor | NOT VERIFIED |
| Deteksi watermark otomatis (OCR) | tidak diimplementasikan (dokumen menyebut opsional) | DEFERRED |

### S9 — animasi 3D

| Aspek | Bukti | Status |
|---|---|---|
| E3D-01 rantai keputusan (`E_CHAIN_BROKEN`) | `scene_s9` 23/23 | VERIFIED (linux) |
| E3D-02 angka wajib `fact_claim` checked + bersumber | idem | VERIFIED |
| E3D-03 larangan waktu absolut (cue berbasis kata) | idem | VERIFIED |
| E3D-04 token angka/akronim `lowConfidence` | idem | VERIFIED |
| E3D-05 gate `scene.check` memblokir render saat pending/fail | idem | VERIFIED |
| E3D-06 precheck: lompatan kamera, objek kembali, kilatan 1 frame | idem | VERIFIED |
| E3D-08 `E_BLENDER_MISSING` + opsi Three.js | idem | VERIFIED |
| E3D-07 motion strip 5–7 frame (preview UI) | belum dibangun | NOT VERIFIED |
| E3D-09 teardown & daftar referensi | di luar cakupan (paket terpisah) | DEFERRED |
| Render Three.js/Blender nyata (GPU/WebGL) | belum dipanggil | NOT VERIFIED |

### S10 — library & paket

| Aspek | Bukti | Status |
|---|---|---|
| Semver numerik (1.10.0 > 1.9.0), validasi bentuk (tolak `01.2.3`, `v1.2.3`) | `packs_s10` 15/15 | VERIFIED (linux) |
| MINOR/PATCH sekali klik; MAJOR wajib konfirmasi + diff kontrak (PK-02) | idem | VERIFIED |
| ZIP tanpa manifest / traversal / drive letter / NUL ditolak sebelum menyentuh disk (PK-05) | idem | VERIFIED |
| Rollback semver-aware, bukan urutan leksikal | idem | VERIFIED |
| Kunci proyek (`project_pack_lock`) tidak ikut berubah saat paket di-update (PK-03) | idem | VERIFIED |
| Offline 30 hari (PK-03 waktu dimajukan) | perilaku modul: tidak ada fetch mandiri | VERIFIED (by design, bukan uji jam) |
| Fork paket (PK-04), library resep/script (LIB-01..09) | belum diimplementasikan | NOT VERIFIED |

### S11 — adaptif

| Aspek | Bukti | Status |
|---|---|---|
| AD-02 CSV: baris rusak dicatat (`rows_skipped`), tidak crash | `adaptive_s11` 17/17 | VERIFIED (linux) |
| AD-03 metrik kosong → NULL + `unavailable_json`, tidak pernah estimasi | idem | VERIFIED |
| AD-04 dua variabel ditolak; hipotesis wajib sebelum arm | idem | VERIFIED |
| AD-05 n=9 tidak mengubah bobot; n=10 boleh | idem | VERIFIED |
| AD-06 α = n/(n+k); effective = prior×(1−α)+observed×α (angka dokumen: 0.6 / 0.5 / 0.7) | idem | VERIFIED |
| AD-07 revisi selalu `proposed`; bobot belum berubah sebelum approve | idem | VERIFIED |
| AD-08 approve mengaktifkan bobot; reject tidak mengubah perilaku | idem | VERIFIED |
| AD-10 perbandingan jendela waktu sama (7v7) | idem | VERIFIED |
| AD-01 daftar akun kanal per workspace (UI) | skema ada, UI belum | NOT VERIFIED |
| AD-09 rollback kerangka (bobot kembali ke versi sebelumnya) | belum diimplementasikan | NOT VERIFIED |
| Impor metrik via API platform | di luar cakupan (CSV manual) | DEFERRED |

### S12 — installer & rilis

| Aspek | Bukti | Status |
|---|---|---|
| INS-13 paritas 3 OS × 5 kategori (versi OS, arch, disk, runtime, binari) | `install_s12` 15/15 + `scripts/check-installer-parity.py` di gate | VERIFIED (linux) |
| INS-11 tanpa penerimaan EULA/`-y` otomatis; tidak menjalankan sudo/elevasi | idem + kontrol negatif | VERIFIED |
| INS-15 Linux tanpa hak tulis → `E_NO_SUDO` + perintah untuk disalin | idem | VERIFIED |
| INS-06/INS-16 Blender opsional tidak memblokir, hanya menonaktifkan 3D | idem | VERIFIED |
| INS-01/02/09/10/12 gerbang A: blokir sebelum salin file, `E_DISK_LOW`, `E_OS_UNSUPPORTED` | idem | VERIFIED |
| FR-16.8/INS-14 first-run banner & `E_NOTARIZATION` (tanpa menonaktifkan Gatekeeper) | idem | VERIFIED |
| Installer NSIS Windows / paket macOS / AppImage Linux nyata | belum dibangun | **NOT VERIFIED** |
| Notarisasi & tanda tangan kode macOS/Windows | belum ada sertifikat | **NOT VERIFIED** |
| Updater (INS-*) otomatis | belum diimplementasikan | DEFERRED |
| Uji di mesin Windows/macOS asli | tidak tersedia | **NOT VERIFIED** |

### Integrasi aplikasi (IPC + UI + end-to-end)

| Aspek | Bukti | Status |
|---|---|---|
| 29 command IPC fitur terdaftar (debug & release) | `boot` 8/8 (`every_feature_command_is_registered_in_build`) | VERIFIED (linux) |
| Command menolak dengan `E_DB_UNAVAILABLE` saat DB belum siap | `feature_commands_fail_closed_without_db` | VERIFIED |
| Command fitur hidup di **proses aplikasi nyata** | `smoke-desktop.sh` 13/13, marker `featureWorkspaceList":"ok:1"` | VERIFIED (linux/Xvfb) |
| Alur penuh wizard→render→artefak MP4 ber-audio | `e2e_pipeline` 3/3 (MP4 nyata, AAC, 192×336, durasi benar) | VERIFIED (linux) |
| Kegagalan unit menghentikan pipeline | `failing_unit_stops_the_pipeline_without_completing` | VERIFIED |
| Pemulihan crash lalu selesai dengan artefak | `recover_then_finish_yields_same_artifact` | VERIFIED |
| UI DOM di webview WebKitGTK (render, CSS, tanpa exception, fail-closed non-Tauri) | `ui-webview.sh` 10/10, masuk gate | VERIFIED (linux) |
| UI **interaktif** di aplikasi nyata (ketik/klik → DB berubah) | `ui-app-ui.sh` 11/11, bukti silang dari DB | VERIFIED (linux) |
| UI di WebView2 (Windows) / WKWebView (macOS) | tidak dijalankan | **NOT VERIFIED** |
| Eksekutor produksi (provider → asset) | `executor_s13` 8/8 (HttpTransport diinjeksi) | VERIFIED (linux) |
| Provider AI sungguhan (kunci nyata, jaringan) | tidak dipanggil — butuh kunci pengguna & biaya | **NOT VERIFIED** |
| Unduh media via URL provider | `media_download_s` 11/11 + `executor_s13` 10/10 | VERIFIED (linux) |
| Transport HTTP nyata (ureq) ke jaringan sungguhan | dibangun; tidak dipanggil ke host nyata di uji | **NOT VERIFIED** |

### Library, ekspor, dan rollback kerangka

| Aspek | Bukti | Status |
|---|---|---|
| LIB-01 resep tanpa kredensial (ditolak bila ada pola kunci) | `library_s_lib` 15/15 | VERIFIED (linux) |
| LIB-02 word_count & est_duration dari narasi nyata | idem | VERIFIED |
| LIB-03 apply resep → proyek `idea` + model/template | idem | VERIFIED |
| LIB-04 apply script → `edited` tanpa approval; edit proyek tidak mengubah library | idem | VERIFIED |
| LIB-05 version+1 & riwayat | idem | VERIFIED |
| LIB-06 hapus → riwayat CASCADE, proyek tetap | idem | VERIFIED |
| LIB-07 arsip menyembunyikan, hapus resep → `recipe_id` NULL | idem | VERIFIED |
| LIB-08 filter kategori/bahasa/tag + isi; LIB-09 use_count; LIB-10 `E_LIB_NAME_DUP` + saran | idem | VERIFIED |
| EXP-01 satu master → 3 rasio; EXP-02 watermark ditolak; EXP-03 sidecar; EXP-04 preset terverifikasi ffprobe | `export_s_exp` 6/6 | VERIFIED (linux) |
| AD-09 rollback kerangka + metrik lama utuh | `adaptive_s11` 20/20 | VERIFIED (linux) |
| UI library & panel ekspor | panel terpasang; `ui-app-ui.sh` memverifikasi panel muncul | VERIFIED (linux) |

### Pemaketan Linux (.deb)

| Aspek | Bukti | Status |
|---|---|---|
| `.deb` terbentuk dengan metadata benar | `verify-package.sh` 15/15 | VERIFIED (linux/amd64) |
| `Depends` memuat webkit2gtk + libgtk-3; tidak menarik libx264/x265 | idem | VERIFIED |
| Binary paket **menjalankan** aplikasi & membuat DB | idem (hidup 30 s, `app.db` dibuat) | VERIFIED |
| Notis lisensi ikut terdistribusi (`bundle.resources`) | idem | VERIFIED |
| Command `legal_notice_path` untuk memeriksa notis saat runtime | command terdaftar; belum dipanggil dari UI | **PARTIAL** |
| Startup rilis di Xvfb tanpa GPU | terukur **25–30 s** sebelum `setup` (lihat `docs/STARTUP.md`) | **RISIKO TERBUKA** |
| Windows MSI/NSIS, macOS .app/.dmg, AppImage | tidak dibangun di mesin ini | **NOT VERIFIED** |
| Notarisasi / tanda tangan kode / updater | belum ada sertifikat | **NOT VERIFIED** |

## 3. Perintah bukti (dapat diulang)

```bash
export PATH=$HOME/.cargo/bin:$PATH
export VS_FFMPEG=$PWD/build/ffmpeg-7.1.1-linux-x86_64/ffmpeg
export VS_FFPROBE=$PWD/build/ffmpeg-7.1.1-linux-x86_64/ffprobe
FFMPEG_VERSION=7.1.1 \
FFMPEG_SHA256=733984395e0dbbe5c046abda2dc49a5544e7e0e1e2366bba849222ae9e3a03b1 \
  bash scripts/build-ffmpeg-lgpl.sh      # hanya bila build/ belum ada
cargo test --workspace --all-targets
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
bash scripts/verify.sh
npm test && npm run build
npm test -w @videostudio/renderer      # QA-RD-01 (butuh chromium playwright)
bash scripts/smoke-desktop.sh            # Linux + Xvfb
```

## 4. Rencana revalidasi (setelah otorisasi `workflow` tersedia)

1. `gh auth refresh -h github.com -s workflow` (pemilik akun) atau tambah
   `.github/workflows/verify.yml` lewat UI GitHub dari `docs/ci/verify.yml`.
2. Push commit yang berisi workflow; tunggu matriks Ubuntu/Windows/macOS.
3. Catat kegagalan nyata, perbaiki, ulangi. Jangan menurunkan gerbang.
4. Perbarui tabel §2: setiap **NOT VERIFIED** harus berubah status dengan bukti
   atau tetap NOT VERIFIED.
5. Slice yang CI-nya menyingkap cacat dibuka kembali dan diperbaiki sebelum audit rilis.

## 5. Status rilis

**Belum READY FOR RELEASE.** Bukti lintas platform dan CI belum ada; ledger ini
adalah dasar penilaian akhir.
