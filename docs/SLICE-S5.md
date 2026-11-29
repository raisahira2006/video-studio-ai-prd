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
| S5-C retry & backoff | belum |
| S5-D resume & pemulihan setelah interupsi | sebagian (pemulihan DB di S5-A) |
| S5-E assembly (mix AAC, ASS, concat) | belum |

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
