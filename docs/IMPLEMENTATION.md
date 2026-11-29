# IMPLEMENTATION.md — Urutan Kerja, Mesin Status, dan Guard

**Versi:** 1.0 · **Tanggal:** 2026-11-29 · **Turunan dari:** [PRD.md](PRD.md) v1.2 · [TRD.md](TRD.md) · [QA.md](QA.md) · [DATABASE.md](DATABASE.md)
**Status:** dokumen terakhir yang dibutuhkan sebelum menulis kode. Dokumen lain menjelaskan **apa**; dokumen ini menjelaskan **urutan** dan **siapa menegakkan aturan**.

> Alasan dokumen ini ada: PRD/FSD mendefinisikan langkah dan layar, tetapi
> tidak mendefinisikan (a) urutan pengerjaan yang bisa dikerjakan satu
> developer/agent, (b) tabel transisi status, dan (c) di lapisan mana setiap
> guard dieksekusi. Tanpa tiga hal itu, dua implementor akan membuat dua
> aplikasi yang berbeda sambil sama-sama "mengikuti dokumen".

---

## 1. Urutan pengerjaan (slices yang selalu bisa dijalankan)

Setiap slice harus **berakhir dalam keadaan aplikasi jalan** — bukan "modul
siap dipasang nanti". Urutan disusun supaya risiko terbesar (lisensi encoder,
determinisme render, WebGL di WebView) terbukti paling awal, sebelum UI banyak.

| # | Slice | Isi | Bukti selesai | Risiko yang dijawab |
|---|---|---|---|---|
| **S0** | Fondasi | Monorepo, `cargo workspace`, Tauri 2 shell, SQLite + migrasi `001`, `schema.sql` dimuat apa adanya, CI 3 OS | `db/tests/conformance.py` lulus di CI semua OS; app membuka window kosong | Paritas SQLite desktop |
| **S1** | Media core | probe (ffprobe), validasi media, decode, pipe frame streaming, encode H.264, mux kontainer **dasar** (cukup untuk memvalidasi pipeline encode) — _audio mixing/assembly & subtitle burn dipindah ke S5_ | render 5 detik warna solid → MP4 valid, `ffprobe` cocok; gate kepatuhan FFmpeg (`-buildconf` + provenance, bukan string versi) | ADR-004 (lisensi), NFR-03 (memori) |
| **S2** | Renderer deterministik | sidecar Node + Playwright, kontrak `__seek(t)`, 1 template uji | frame ke-`i` dua kali → hash PNG identik di 3 WebView + SwiftShader (QA-RD-01) | ADR-005/015 |
| **S3** | Provider & biaya | adapter LLM/TTS/image, keychain, `render.estimate`, ledger, snapshot harga | uji adapter dengan rekaman HTTP; estimasi vs aktual pada 3 panggilan | D3, D9 |
| **S4** | Pipeline script | brief → hook → script → shot; approval gate + hash | INV-01 diuji: render ditolak tanpa hash sama | D8 |
| **S5** | Render end-to-end | queue di DB, resume, retry/backoff, **assembly: mixing audio AAC, burn subtitle ASS, concat** | kill -9 saat render → resume 0 unit hilang; regenerasi 1 shot = 1 panggilan | D5, NFR-04 |
| **S6** | Compliance | evaluator ruleset, 34 rule, preflight gate | CP-01..CP-09; dua skenario blokir wajib | D11, D12 |
| **S7** | UI inti | wizard (11 langkah), kanban, script editor, compliance panel, render queue | 5 pengguna pilot menyelesaikan 1 short (G-1.1) | D13 |
| **S8** | Asset & template | import, dedupe, stok, template berparameter, varian ratio | EXP-01..04 | D14 |
| **S9** | Animasi | Three.js scene, precheck, Blender MCP opsional | E3D-01..E3D-08 | D6, D7 |
| **S10** | Library & paket | resep, script library, paket berversi, rollback | LIB-01..10, PK-01..10 | D17, D18 |
| **S11** | Adaptif | impor metrik, eksperimen, α, revisi | AD-01..AD-10 | D19 |
| **S12** | Installer & rilis | preflight installer, first-run, notarisasi, updater | INS-01..INS-16 di 3 OS | D1, FR-16 |

**Aturan slice:** slice berikutnya tidak dimulai sebelum bukti slice sebelumnya
ada di CI. Daftar ini juga urutan *spike* di `RESEARCH.md §9`: spike S1/S2 boleh
dikerjakan lebih dulu secara terpisah, tetapi hasilnya harus masuk sebagai bukti.

## 2. Mesin status

### 2.1 `project.pipeline_stage`

```
idea ─► script ─► assets ─► template ─► review ─► render ─► done
  ▲       │          │          │          │         │        │
  └───────┴──────────┴──────────┴──────────┴─────────┘        │
       (mundur selalu boleh; maju harus lolos guard)          ▼
                              done ◄────────────────────── archived
```

| Transisi | Guard (semua harus benar) | Pesan bila gagal |
|---|---|---|
| → `script` | brief ada | `E_BRIEF_MISSING` |
| → `assets` | script versi terakhir ada | `E_SCRIPT_EMPTY` |
| → `template` | setiap shot punya `asset_kind` ≠ `none` **atau** punya `generated_asset_id` | `E_NO_ASSET_REQUIRED_SHOT` |
| → `review` | template dipilih & semua slot wajib terisi | `E_TEMPLATE_SLOT_MISSING` |
| → `render` | script `approved` & `approved_hash` = hash konten; `v_project_render_gate.can_render = 1`; estimasi dikonfirmasi (`estimateAck`) | `E_APPROVAL_STALE` / `E_PREFLIGHT_FAILED` / `E_ESTIMATE_UNACKED` |
| → `done` | minimal satu varian `status='ready'` | `E_NO_READY_VARIANT` |
| → `archived` | tidak ada job `running` | `E_RENDER_RUNNING` |
| ← (mundur) | selalu boleh, kecuali dari `render` dengan job running → pause dulu | `E_RENDER_RUNNING` |

**Yang mengubah status:** hanya command `project.stage`. UI tidak menulis
`pipeline_stage` langsung; kanban dan wizard memanggil command yang sama —
inilah yang membuat dua UI tidak bisa berbeda pendapat (D13).

### 2.2 `script.status`

```
draft ─► generated ─► edited ─► approved
  │          │           │         │
  └──────────┴───────────┴────────► rejected
              approved ──(konten berubah / hash beda)──► edited
```

| Aturan | Penegak |
|---|---|
| Hanya `approved` yang boleh jadi dasar render, dan hanya bila `sha256(canonical(content_json)) = approved_hash` | command `render.start` (INV-01) + view `v_project_script_gate` |
| Setiap `script.update` yang mengubah `content_json` menulis versi baru (`version+1`), bukan menimpa | command `script.update` |
| Approval tidak pernah diwariskan: copy dari library, duplikat proyek, atau revert → `edited` | INV-05, INV-08 |

**Canonicalisasi hash** (wajib, kalau tidak hash tidak reprodusibel):
JSON dengan kunci terurut, tanpa spasi, nomor sebagai `int` bila bulat, `null`
dibuang, unicode NFC. Diterapkan sebelum `sha256` — sama di Rust dan TS lewat
fixture bersama di `packages/contracts`.

### 2.3 `render_job.state` / `render_unit.state`

```
job:   queued ─► running ─► completed
          │  ▲       │  ▲
          │  └───────┘  └── paused ──► running (resume)
          └──► cancelled      └──► failed
unit:  queued ─► running ─► done | failed | skipped
```

| Kejadian | Job | Unit yang sedang jalan |
|---|---|---|
| App ditutup / crash | `paused` (dibaca dari DB saat start) | dikembalikan ke `queued` bila `request_hash` belum punya output |
| Provider 5xx / timeout | tetap `running` | `failed` → retry (≤5, backoff+jitter); setelah 5 → job `failed` **atau** tawarkan fallback |
| 429 | tetap `running` | `queued` lagi dengan `attempts` tidak bertambah (bukan kesalahan unit) |
| Batal pengguna | `cancelled` | `running` → sinyal batal → `skipped`; file parsial dihapus |
| Estimasi melewati batas biaya | tidak dibuat | — (`E_BUDGET_EXCEEDED` sebelum job) |

### 2.4 `project_variant.status`

`draft → ready` hanya bila ada `compliance_check` terbaru `status != 'fail'`
(INV-07) dan `final_asset_id` ada. `ready → published` hanya lewat penandaan
manual (v1.0 tanpa upload otomatis).

## 3. Di lapisan mana guard dieksekusi

Satu aturan bisa ditegakkan di tiga tempat. Ini pembagiannya, supaya tidak ada
guard yang hanya ada di UI.

| Lapisan | Menegakkan | Tidak menegakkan |
|---|---|---|
| **DB (DDL/trigger/view)** | enum, FK, UNIQUE, `updated_at`, agregasi (`v_project_render_gate`, `v_ruleset_freshness`) | aturan lintas baris yang butuh perhitungan (INV-01, α) |
| **Command (Rust) — otoritatif** | semua guard transisi status, hash approval, batas biaya, kepatuhan `error`, scene `fail`, idempotensi unit | estetika / pilihan pengguna |
| **UI (React)** | menonaktifkan tombol + menampilkan alasan **lebih awal** | apa pun yang mengubah data tanpa lewat command |

**Aturan:** bila guard di UI dan command berbeda, command yang menang dan
perbedaan itu adalah bug. Setiap guard di UI punya ID command + view DB yang
sama, dicatat di tabel di bawah.

| Guard | UI membaca | Command yang memaksa |
|---|---|---|
| Script disetujui | `v_project_script_gate.script_ok` | `render.start` |
| Scene 3D lulus | `v_scene_blockers` | `render.start` |
| Kepatuhan | `compliance.check` (terakhir) | `render.start` |
| Batas biaya | `v_project_cost` + estimasi | `render.estimate`, `render.start` |
| Ruleset kedaluwarsa | `v_ruleset_freshness.stale` | `compliance.check` |
| Approval library | `script.status` | `script.approve` |

## 4. Kontrak antar-layanan yang rawan berbeda

| Kontrak | Aturan tunggal |
|---|---|
| `request_hash` | `sha256(job, shot, kind, canonical(prompt), model_id, price_snapshot)`; satu fungsi di `media-core`, TS hanya membaca |
| `estimateHash` | `sha256(canonical(estimate_json))`; `render.start` menolak bila estimasi berubah antara tampil dan konfirmasi (harga bergerak) |
| Zona waktu | semua waktu UTC ISO-8601 (`strftime('%Y-%m-%dT%H:%M:%fZ')`); UI mengonversi, DB tidak pernah menyimpan lokal |
| Bahasa script | `language` = BCP-47 (`id-ID`, `en-US`); TTS memilih voice dari peta `voice_locale` |
| Rasio → template | template menyatakan `aspect_ratio`/`supportedRatios`; varian yang tidak didukung template ditolak sebelum render |
| Angka di layar | hanya dari `fact_claim` dengan `status='checked'` dan `source_url` non-kosong (FR-15.2) |

## 5. Definition of Ready (sebelum sebuah slice boleh dikodekan)

1. Semua FR yang disentuh slice itu punya baris di `QA.md` §2.
2. Tabel DB yang dibutuhkan sudah ada di `schema.sql` (aditif, tidak mengubah kolom lama).
3. Guard yang relevan sudah ada di §3 dan punya ID command.
4. Satu fixture nyata ada di `packages/contracts/fixtures/` (JSON contoh), dipakai uji TS dan Rust.

Bila satu dari empat hal itu tidak ada, slice itu belum siap — bukan karena
dokumen kurang, tetapi karena ambigu akan dibayar sebagai bug di kemudian hari.
