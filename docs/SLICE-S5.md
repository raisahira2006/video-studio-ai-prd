# SLICE-S5 — Render end-to-end (bertahap)

**Status:** IN PROGRESS · **Tanggal:** 2026-11-29 · **Slice:** S5 (IMPLEMENTATION.md §1)
**ADR:** ADR-005 (artefak per shot) · ADR-009 (snapshot harga per unit) · ADR-021 (migrasi)

Cakupan S5 (dari IMPLEMENTATION + keputusan 2026-11-29): queue di DB, resume,
retry/backoff, **assembly: mixing audio AAC, burn subtitle ASS, concat**.

Komponen dikerjakan & dicommit terpisah:

| Komponen | Status |
|---|---|
| (pra) NFC penuh untuk hash approval | **DONE** (`1b2f152`) |
| **S5-A** model antrean & mesin status persisten | **DONE** (commit terpisah) |
| **S5-B** eksekusi & penjadwalan | **DONE** |
| **S5-C** retry & backoff | **DONE** |
| **S5-D** resume & pemulihan setelah interupsi | **DONE** |
| S5-E assembly (mix AAC, ASS, concat) | belum |

## S5-E1 — Assembly: mixing audio, concat, mux

| Berkas | Isi |
|---|---|
| `crates/media-core/src/assembly.rs` | `mix_audio` (amix + aresample → AAC), `concat_segments` (filter concat, resolusi wajib sama), `mux_av`, `require_filters`/`available_filters`, `TempGuard` (atomik `.part` → rename, dibersihkan saat gagal) |

Bukti: `assembly_s5e1` **10/10** — filter `ass/subtitles/amix/concat/aresample`
terbukti ADA di biner; mix menghasilkan AAC 48kHz stereo sesuai spesifikasi;
segmen beda resolusi/segmen tanpa video **ditolak** (bukan diperkecil diam-diam);
concat 2×1s → ~2s; mux menambahkan audio AAC; ffmpeg gagal → tidak ada output
maupun file `.part` tertinggal.

## S5-E2 — Burn subtitle ASS

| Berkas | Isi |
|---|---|
| `crates/media-core/src/subtitles.rs` | `build_ass` (header+style+events, sanitasi teks), `escape_filter_path` (`:`/`\`/`'` untuk path filter), `write_ass` (atomik), `burn` (verifikasi frame berubah) |
| `scripts/build-ffmpeg-lgpl.sh` | libass + HarfBuzz + FriBidi; verifikasi **kemampuan biner** (bukan hanya `-buildconf`) |

Bukti: `subtitles_s5e2` **11/11** — ASS valid (centisecond, jam, play-res);
dialog kosong/waktu mundur ditolak; teks pengguna **tidak bisa** menyuntik
override `{\pos}`; escaping path Windows (`C:\...`) & apostrof; burn mengubah
piksel tapi durasi/resolusi tetap; ASS hilang/kosong ditolak; dialog di luar
durasi video **terdeteksi** sebagai "tidak tergambar" (bukan sukses palsu);
biner tanpa filter `ass` ditolak lebih awal.

Bukti visual (inspeksi frame hasil burn) juga dilakukan: teks putih ber-outline
tampil di bagian bawah video 1080×1920.

## S5-D — Resume & pemulihan setelah interupsi

| Berkas | Isi |
|---|---|
| `crates/media-core/tests/resume_s5d.rs` | Uji pemulihan dengan **proses anak nyata** yang di-`SIGKILL` di tengah unit (uji menjalankan dirinya sendiri dalam mode anak lewat `VS_S5D_CHILD_DB`), plus skenario lanjutan & interupsi berulang |

### Bukti (dijalankan)

`cargo test --test resume_s5d -- --test-threads=1` → **3/3 lulus**:

1. `kill_9_mid_unit_then_recover_preserves_completed_units` — anak dibunuh
   `SIGKILL` tepat saat unit `running`; setelah itu DB masih lolos
   `integrity_check`, tepat 1 unit tertinggal `running`, total unit tetap 3,
   `recover_after_crash` memberi (1 job paused, 1 unit requeued, 0 running),
   unit `done` tidak berubah, dan pelanjutan menyelesaikan sisa unit sesuai
   `order_index` sampai `completed` dengan 3 baris (tanpa duplikasi).
2. `completed_units_survive_crash_and_are_not_rerun` — unit `done` + `output_asset_id`
   utuh setelah crash; hanya `s1`,`s2` yang dijalankan ulang.
3. `repeated_interruptions_converge_without_duplication` — tiga putaran
   kill → recovery → lanjut; jumlah unit tetap 3, `done` monoton tidak pernah
   berkurang, hasil akhir identik dengan eksekusi tanpa interupsi.

### Catatan

- State saat `SIGKILL` bergantung pada titik sinyal tiba (unit sebelumnya bisa
  sudah commit `done`). Uji karena itu menegaskan invariant, bukan angka tetap:
  tepat satu unit `running` tertinggal, total unit utuh, `done` monoton.
- Artefak lama tidak dihapus saat pemulihan; pembersihan file parsial milik
  pipeline assembly (S5-E).

## S5-C — Retry & backoff

| Berkas | Isi |
|---|---|
| `crates/media-core/src/retry.rs` | `backoff_base`/`backoff` (`min(60, 2^attempts)+jitter(0..500ms)`), `decide(ProviderError) → RetryDecision`, `apply` ke DB, `attempts_of`, `pending_retries`, `Jitter` (TimeJitter/FixedJitter) |
| `crates/media-core/src/render_queue.rs` | `RetryExecutor`/`FallibleExecutor`, `run_job_with_retry` — retry disambungkan ke scheduler; `sleep` dan jitter diinjeksi agar uji deterministik |

### Aturan yang diterapkan

| Kesalahan | Keputusan | attempts |
|---|---|---|
| 5xx/timeout (`Retryable`) | retry, delay `min(60s, 2^attempts)+jitter` | +1 |
| 429 (`RateLimited`) | retry setelah `Retry-After` (dipotong 60s) | **tetap** |
| 401/403 (`AuthFailed`) | berhenti, job `failed`, pesan "perbaiki kunci" | tetap |
| 400/invalid, fatal | berhenti tanpa retry | tetap |
| attempts ≥ 5 | `GiveUp` → job `failed` + `error_message` | — |

### Bukti (dijalankan)

`cargo test --test retry_s5c` → **18/18 lulus**: kurva backoff 1/2/4/8/16/32/60
detik tanpa overflow pada attempts besar, jitter ≤500ms dan dipotong bila
berlebih, klasifikasi 4 jenis kesalahan, 5xx selama-lamanya → berhenti di
percobaan ke-6 dengan total 5 retry (delay 1/2/4/8/16 detik), 429 tidak
menambah `attempts` dan menghormati `Retry-After`, urutan retry reproducible
dua kali eksekusi, dan integrasi scheduler: gangguan sementara → job `completed`
setelah retry; 401 tidak diulang; 429 pada unit kedua → `completed` dengan
`SUM(attempts)=0`; kegagalan persisten → `failed` setelah 6 eksekusi.

### Catatan desain

- `attempts` disimpan di DB, bukan di memori: proses yang restart tidak bisa
  "lupa" sudah gagal 5 kali.
- `Retryable` dari satu unit tidak menggagalkan unit lain: sisa unit yang
  belum jalan tetap dieksekusi pada putaran berikutnya (`failed → queued`).
- Fallback model tidak otomatis (FR-03.6): di luar `RetryPolicy` di atas.

## S5-B — Eksekusi & penjadwalan

| Berkas | Isi |
|---|---|
| `crates/media-core/src/render_queue.rs` | `UnitExecutor` (batas eksekusi nyata), `run_job`, klaim atomik `queued→running`, `apply_outcome`, `parallel_limit` (dari `model.limits_json.concurrency`, dibatasi `MAX_PARALLEL=8`), `RunControl` (batal), `assert_single_running_per_project` (E_RENDER_RUNNING) |

### Bukti (dijalankan)

`cargo test --test render_queue_s5b` → **14/14 lulus**: semua unit jalan & job
`completed`; progress 50% dari DB; `Retryable` → unit `failed` & job `failed`;
`Skipped` dihitung selesai; pembatalan → unit sisa `skipped`, tidak ada yang
tertinggal `queued/running`; job selesai tidak dijalankan ulang; job `queued`
otomatis `running`; job `paused` melanjutkan hanya unit tersisa; batas paralel
dibatasi; dua job `running` pada proyek sama ditolak.

### Cacat nyata yang ditemukan & diperbaiki

| Tingkat | Cacat | Perbaikan |
|---|---|---|
| **High** | Urutan klaim memakai `ORDER BY started_at IS NULL, started_at, id` — semua NULL, sehingga unit terpilih acak (terbukti: `s2` diklaim sebelum `s0`) | Klaim diurutkan `JOIN shot ... ORDER BY shot.order_index` |
| **High** | Scheduler bisa mengklaim unit berikutnya sementara unit lain masih `running` → tahapan shot tumpang tindih | Klaim ditahan bila ada unit `running` pada job itu; paralelisme berada di dalam unit (provider), bukan antar-tahapan |

## S5-A — Model antrean & mesin status

| Berkas | Isi |
|---|---|
| `crates/media-core/src/queue.rs` | `JobState`/`UnitState` + tabel transisi §2.3, `create_job` (job+unit atomik), `transition_job`/`transition_unit`, `unit_counts`/`progress_pct` dari DB, `request_hash` (INV-04), `assert_script_hash_current` (INV-01 di lapisan job), `recover_after_crash` |
| `db/migrations/003_queue_invariants.sql` | indeks unik parsial `ux_unit_request (job_id, request_hash)`, `ix_unit_state`, `ix_job_state` — **aditif** |

### Bukti (dijalankan)

`cargo test -p media-core --test queue_s5a` → **15/15 lulus**:
transisi sah/ilegal job & unit, idempotensi state sama, progress dihitung dari
DB (50% → 100%), duplikat `request_hash` dalam satu job ditolak indeks unik
sementara lintas-job diizinkan, `create_job` atomik (FK gagal → 0 job/unit
tertinggal), pemulihan crash (1 job paused, 1 unit requeued, unit `done`
**tidak** disentuh), pemulihan idempoten, `E_APPROVAL_STALE` saat script
berubah, dan migrasi 003 additive dengan upgrade dari DB versi 2 tanpa
kehilangan data.

### Catatan desain

- `request_hash` boleh sama antar dua job berbeda; indeks unik dibatasi per
  `job_id` supaya pelanggaran selalu berarti "unit yang sama dicatat dua kali
  dalam satu job", bukan galat yang membingungkan.
- `attempts` **tidak** diubah oleh mesin status — itu milik kebijakan retry (S5-C).
