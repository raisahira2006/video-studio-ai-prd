# FLOWS.md — User Flow & Activity Diagram
**Versi:** 1.1 · Turunan dari [PRD.md](PRD.md) §7 · [RESEARCH.md](RESEARCH.md) §7

Dokumen ini memuat setiap alur sebagai diagram, termasuk cabang kegagalan. Aturan: **tidak ada diagram yang hanya menggambarkan happy path**.

---

## F1. Onboarding pertama kali

```mermaid
flowchart TD
    A[Start aplikasi] --> B{Ada workspace?}
    B -- tidak --> C[Wizard: buat workspace + brand kit]
    B -- ya --> Z[Dashboard]
    C --> D[Tambah provider LLM]
    D --> E{Uji koneksi}
    E -- gagal --> E1[Pesan error + link panduan key] --> D
    E -- ok --> F[Tambah provider TTS]
    F --> G[Tambah provider video/gambar opsional]
    G --> H[Pilih model per task]
    H --> I[Simpan: status Siap]
    I --> Z
```

## F2. Wizard produksi video (Short/Long)

```mermaid
flowchart TD
    S[Proyek baru] --> K[Pilih kategori]
    K --> T[Pilih target platform: multi-select]
    T --> B[Isi brief: topik, audiens, tone, bahasa]
    B --> M[Pilih model per task + lihat estimasi biaya]
    M --> A[Pilih asset / biarkan AI generate]
    A --> TPL[Pilih template sesuai kategori]
    TPL --> G[Generate script]
    G --> R{Review script}
    R -- edit --> R
    R -- reject --> G
    R -- approve --> PF[Preflight kepatuhan]
    PF --> Q{Ada error?}
    Q -- ya --> FIX[Perbaiki: turunkan AI level / ganti asset / ubah musik] --> PF
    Q -- tidak --> EST[Estimasi biaya final + konfirmasi]
    EST --> RJ[Render job]
    RJ --> EXP[Ekspor varian + checklist posting]
```

## F3. Alur Shopee Affiliate (khusus)

```mermaid
flowchart TD
    A[Pilih kategori Shopee Affiliate] --> B[Import produk manual: nama, harga, fakta listing]
    B --> C[Upload footage produk asli: hero, usage, benefit]
    C --> D{Adegan dinamis >= 3 s?}
    D -- tidak --> C
    D -- ya --> E[Pilih template shopee-demo]
    E --> F[Generate hook/body/CTA dari facts_json]
    F --> G{Fakta klaim vs listing}
    G -- ada klaim di luar fakta --> H[Linter menandai klaim berlebih] --> F
    G -- sesuai --> I[Approve script]
    I --> J[Preflight Shopee]
    J --> K{AI Level <= 1 dan ada shot produk/usage/benefit dan tanpa watermark?}
    K -- tidak --> L[Blokir: komisi Shopee berisiko dimatikan] --> C
    K -- ya --> M[Render 9:16 dan/atau 1:1]
    M --> N[Checklist posting: toggle AI, tautan produk, bukti]
```

## F4. Kanban (volume)

```mermaid
flowchart LR
    I[Ide] --> SC[Script] --> AS[Asset] --> TP[Template] --> RV[Review] --> RD[Render] --> DN[Selesai]
    RV -. drag ke Render ditolak bila script belum approved .-> RV
    RD -. gagal permanen .-> RV
```

## F5. Activity diagram — Render job & resume (PRD FR-06)

```mermaid
flowchart TD
    A([Mulai render]) --> B{script.status = approved?}
    B -- tidak --> B1([Tolak: kunci render])
    B -- ya --> C{preflight error = 0?}
    C -- tidak --> C1([Tolak: tampilkan temuan])
    C -- ya --> D{Terima estimasi biaya?}
    D -- tidak --> D1([Batal, tidak ada biaya])
    D -- ya --> E[Buat render_job: script_hash + price_snapshot]
    E --> F[Antri unit: tts, image/video, scene, assembly, subtitle]
    F --> G{Unit selesai?}
    G -- ok --> H[Simpan artefak + cost_ledger]
    H --> I{Semua unit selesai?}
    I -- belum --> F
    I -- ya --> J[Assembly: concat + mix + subtitle]
    J --> K{Kualitas lolos cek?}
    K -- tidak --> K1[Regenerasi unit terkait saja] --> F
    K -- ya --> L([render_job completed + output asset])
    G -- gagal --> M{attempts < 5?}
    M -- ya --> N[Backoff eksponensial + jitter] --> F
    M -- tidak --> O{Tersedia fallback model?}
    O -- ya --> P[Tawarkan fallback ke pengguna] --> F
    O -- tidak --> Q([render_job failed + log])
```

## F6. Regenerasi satu shot (FR-06.6)

```mermaid
flowchart LR
    A[Pilih shot N] --> B[Ubah prompt/asset/durasi]
    B --> C[Render hanya shot N]
    C --> D[Cost ledger: 1 call]
    D --> E[Assembly ulang dari cache shot lain]
    E --> F[Video baru]
```

## F7. Compliance preflight multi-platform (FR-08)

```mermaid
flowchart TD
    A[Pilih varian: TikTok, IG, Shopee Video, YouTube] --> B[Untuk setiap varian: muat ruleset aktif]
    B --> C{Ruleset umur > 180 hari?}
    C -- ya --> C1[Warning: minta update ruleset]
    C -- tidak --> D[Evaluasi rule per check_kind]
    D --> E[ai_level, asset_watermark, required_shot, duration, aspect, music_license, title_card, disclosure, claim_lint, dynamic_content, account_type]
    E --> F{Temuan}
    F -- error --> G[Blokir render final varian]
    F -- warning --> H[Tampilkan + izinkan lanjut dengan konfirmasi]
    F -- info --> I[Tampilkan sebagai catatan]
    G --> J[Perbaiki] --> D
    H --> K[Render]
    I --> K
```

## F8. Animasi Three.js (FR-10.3)

```mermaid
flowchart TD
    A[Pilih template scene] --> B[Edit parameter / kode]
    B --> C[Pratinjau seek-t]
    C --> D{Render headless}
    D --> E[Frame 0..N via WebGL2 atau SwiftShader fallback]
    E --> F[FFmpeg mux ke mp4]
    F --> G[Asset source_kind=threejs]
    G --> H[Sisipkan sebagai shot]
    D -. WebGPU gagal .-> E
```

## F9. Animasi Blender via MCP (FR-10.1–10.2)

```mermaid
flowchart TD
    A[Buka panel 3D] --> B{Blender + addon MCP terdeteksi?}
    B -- tidak --> C[Tampilkan panduan instalasi + tombol cek ulang]
    B -- ya --> D[Health-check MCP]
    D -- gagal --> C
    D -- ok --> E[Pilih tool: scene.create/modify/render]
    E --> F{Operasi destruktif?}
    F -- ya --> G[Konfirmasi eksplisit + snapshot scene]
    G --> H[Jalankan]
    F -- tidak --> H
    H --> I[Impor render sebagai asset blender_render]
    I --> J{AI level?}
    J --> K[Set otomatis: render 3D non-fotorealistis = L1]
```

## F11. Library: simpan, pakai ulang, edit, hapus (FR-12)

```mermaid
flowchart TD
    A[Proyek selesai / script approved] --> B{Simpan ke library}
    B -- resep flow --> C[Ambil langkah + model per task + template + param skill]
    B -- script --> D[Ambil content_json + metadata durasi/kata/tag]
    C --> E{Nama unik?}
    D --> E
    E -- tidak --> E1[E_LIB_NAME_DUP + saran nama] --> E
    E -- ya --> F[Simpan: use_count=0, version=1]
    F --> G[Library: Pakai / Edit / Arsip / Hapus]

    G -- Pakai resep --> H[Proyek baru: langkah + model + template terisi, stage=idea]
    G -- Pakai script --> I[Salin ke proyek sebagai versi baru status=edited]
    I --> J[Approval wajib diulang]

    G -- Edit --> K[Simpan: version+1 + riwayat di script_library_version]
    G -- Arsip --> L[Tersembunyi dari pemilih, data tetap]
    G -- Hapus --> M{Ada proyek aktif merujuk?}
    M -- ya --> N[E_LIB_IN_USE: tawarkan arsipkan]
    M -- tidak --> O[Soft delete → purge permanen]
    O --> P[Script: versi ikut terhapus · Resep: project.recipe_id NULL]
```

## F10. Gagal & pemulihan

| Skenario | Perilaku | Bukti/uji |
|---|---|---|
| Provider 429 | Retry terjadwal, unit kembali ke queue, UI menunjukkan "rate limited" | QA-RL-01 |
| Provider 5xx berulang | Setelah 5 upaya tawarkan fallback; tidak pernah ganti diam-diam | QA-RL-02 |
| App ditutup saat render | State bertahan; resume melanjutkan unit terakhir | QA-RS-01 |
| Disk penuh | Unit gagal dengan pesan jelas, tidak menulis file parsial | QA-IO-01 |
| DB terkunci (crash) | WAL recovery; proyek tidak hilang | QA-DB-01 |
| Ruleset usang | Banner, temuan ditandai `ruleset_stale` | QA-CP-01 |
| Shopee menempel label AI otomatis | Panduan banding + simpan metadata produksi sebagai bukti | QA-CP-02 |
| Item library dihapus saat dipakai proyek | Proyek tidak terhapus; tautan resep jadi NULL, script di proyek tetap utuh | QA-LIB-03 |
| Nama library bentrok | Saran nama otomatis, tidak menimpa | QA-LIB-01 |
