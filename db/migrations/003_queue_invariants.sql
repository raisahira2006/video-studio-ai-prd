-- =====================================================================
-- 003_queue_invariants.sql — invariant antrean render (S5-A)
-- Tanggal: 2026-11-29
--
-- Sifat: ADDITIVE murni (indeks baru saja).
--
-- INV-04 (DATABASE.md §5): `render_unit.request_hash` unik per
-- (job, shot, kind) → idempotensi: unit yang sama tidak boleh tercatat dua kali
-- dalam satu job. UNIQUE parsial dipakai supaya:
--   1. baris lama dengan request_hash NULL tetap sah (data historis),
--   2. dua job BERBEDA boleh punya request_hash sama untuk shot yang sama
--      (hash memuat job id, tetapi indeks tetap per-job agar galatnya jelas).
--
-- Indeks tambahan: pemindaian unit queued per job (scheduler S5-B).
-- =====================================================================
CREATE UNIQUE INDEX IF NOT EXISTS ux_unit_request
  ON render_unit(job_id, request_hash)
  WHERE request_hash IS NOT NULL;

CREATE INDEX IF NOT EXISTS ix_unit_state
  ON render_unit(job_id, state);

CREATE INDEX IF NOT EXISTS ix_job_state
  ON render_job(state, created_at);
