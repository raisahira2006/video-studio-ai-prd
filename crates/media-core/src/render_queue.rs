//! S5-B — Eksekusi & penjadwalan antrean render (TRD §4.2, IMPLEMENTATION §2.3).
//!
//! Scheduler ini sengaja **tidak** tahu cara memanggil provider atau FFmpeg.
//! Ia hanya mengurus: siapa jalan, berapa banyak paralel, dan bagaimana state
//! tertulis di DB. Pekerjaan nyata diberikan lewat `UnitExecutor` — itulah
//! batas yang membuat scheduler bisa diuji deterministik tanpa jaringan.
//!
//! Invarian:
//!
//! 1. **DB adalah sumber kebenaran.** Iterasi memilih unit berikutnya dengan
//!    `SELECT ... WHERE state='queued'` — bukan dari daftar di memori. Dengan
//!    begitu proses yang di-restart melanjutkan antrean yang sama (S5-D).
//! 2. **Tidak ada pekerjaan ganda.** Unit ditandai `running` sebelum eksekutor
//!    dipanggil; klaim menggunakan `UPDATE ... WHERE state='queued'` sehingga
//!    dua pemanggil tidak bisa mengklaim unit yang sama.
//! 3. **Batas paralel eksplisit.** `max_parallel` dari `model.limits_json.concurrency`
//!    dibatasi global `MAX_PARALLEL`. Tidak ada unbounded spawn.
//! 4. **Progres tertulis**, bukan dihitung di akhir (NFR-01: UI hanya membaca DB).
//! 5. **Pembatalan** diperiksa di antara unit; unit yang tidak sempat jalan
//!    menjadi `skipped`, bukan tertinggal `queued` selamanya.

use crate::queue::{self, JobState, QueueError, UnitState};
use rusqlite::{params, Connection, OptionalExtension};
use std::sync::atomic::{AtomicBool, Ordering};

/// Batas atas paralelisme global (perlindungan memori & provider).
pub const MAX_PARALLEL: usize = 8;
/// Batas bawaan bila model tidak menyatakan `concurrency`.
pub const DEFAULT_PARALLEL: usize = 1;

/// Hasil satu unit yang dikerjakan eksekutor.
#[derive(Debug, Clone, PartialEq)]
pub enum UnitOutcome {
    /// Selesai; `output_asset_id` boleh `None` untuk unit yang tidak menghasilkan asset.
    Done {
        output_asset_id: Option<String>,
        cost_usd: f64,
    },
    /// Gagal sementara — boleh dicoba lagi (kebijakan di S5-C).
    Retryable(String),
    /// Gagal permanen — tidak akan berhasil bila diulang.
    Fatal(String),
    /// Dilewati (mis. tidak dibutuhkan); bukan error.
    Skipped(String),
}

/// Batas yang bisa dipakai eksekutor (mis. sinyal batal dari UI).
#[derive(Debug, Default)]
pub struct RunControl {
    cancelled: AtomicBool,
}

impl RunControl {
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
    }
    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }
}

/// Pekerjaan nyata per unit. Implementasi produksi memanggil provider/FFmpeg;
/// uji memakai eksekutor palsu yang deterministik.
pub trait UnitExecutor {
    fn run(&mut self, unit: &UnitRef) -> UnitOutcome;
}

/// Data unit yang diberikan ke eksekutor (tanpa menyentuh DB).
#[derive(Debug, Clone, PartialEq)]
pub struct UnitRef {
    pub id: String,
    pub job_id: String,
    pub shot_id: String,
    pub kind: String,
    pub attempts: u32,
    /// Model yang dipakai unit (bila ada) — dipakai eksekutor untuk mencatat
    /// provenance asset, bukan untuk memilih model.
    pub model_id: Option<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum RunError {
    #[error("job tidak ditemukan: {0}")]
    JobNotFound(String),
    #[error("job bukan dalam state running: {0}")]
    NotRunning(String),
    #[error(transparent)]
    Queue(#[from] QueueError),
    #[error("sqlite: {0}")]
    Sqlite(String),
}

impl From<rusqlite::Error> for RunError {
    fn from(e: rusqlite::Error) -> Self {
        RunError::Sqlite(e.to_string())
    }
}

/// Klaim satu unit `queued` → `running` secara atomik. `None` bila habis.
fn claim_next(conn: &Connection, job_id: &str) -> Result<Option<UnitRef>, RunError> {
    // Unit adalah tahapan berurutan (shot 0..n). Mengklaim unit berikutnya
    // selama masih ada unit `running` berarti mengerjakan shot 1 sebelum shot 0
    // selesai — urutan pada video jadi tidak deterministik. Jadi: satu unit
    // pada satu waktu per job; paralelisme ada di dalam unit (provider), bukan
    // antar-unit.
    let running: i64 = conn.query_row(
        "SELECT COUNT(*) FROM render_unit WHERE job_id = ?1 AND state = 'running'",
        [job_id],
        |r| r.get(0),
    )?;
    if running > 0 {
        return Ok(None);
    }
    let cand: Option<(String, String, String, u32, Option<String>)> = conn
        .query_row(
            // Urutan eksekusi = urutan shot (`shot.order_index`), bukan id acak
            // atau `started_at` yang semua NULL. Mengandalkan urutan baris
            // membuat shot 2 bisa dikerjakan sebelum shot 0.
            "SELECT u.id, u.shot_id, u.kind, u.attempts, u.model_id
             FROM render_unit u JOIN shot s ON s.id = u.shot_id
             WHERE u.job_id = ?1 AND u.state = 'queued'
             ORDER BY s.order_index, u.kind, u.id
             LIMIT 1",
            [job_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .optional()?;
    let Some((id, shot_id, kind, attempts, model_id)) = cand else {
        return Ok(None);
    };
    // Klaim hanya berhasil bila state masih 'queued' — mencegah dua klaim.
    let n = conn.execute(
        "UPDATE render_unit SET state='running',
                started_at = strftime('%Y-%m-%dT%H:%M:%fZ','now')
         WHERE id = ?1 AND state = 'queued'",
        [&id],
    )?;
    if n == 0 {
        return Ok(None);
    }
    Ok(Some(UnitRef {
        id,
        job_id: job_id.to_string(),
        shot_id,
        kind,
        attempts,
        model_id,
    }))
}

/// Tulis hasil eksekutor ke DB.
fn apply_outcome(conn: &Connection, id: &str, outcome: &UnitOutcome) -> Result<(), RunError> {
    match outcome {
        UnitOutcome::Done {
            output_asset_id,
            cost_usd,
        } => {
            conn.execute(
                "UPDATE render_unit SET state='done', output_asset_id=COALESCE(?2, output_asset_id),
                        cost_usd=?3, finished_at=strftime('%Y-%m-%dT%H:%M:%fZ','now')
                 WHERE id=?1",
                params![id, output_asset_id, cost_usd],
            )?;
        }
        UnitOutcome::Skipped(_) => {
            conn.execute(
                "UPDATE render_unit SET state='skipped', finished_at=strftime('%Y-%m-%dT%H:%M:%fZ','now')
                 WHERE id=?1",
                [id],
            )?;
        }
        UnitOutcome::Retryable(_) | UnitOutcome::Fatal(_) => {
            // `failed` sekarang; kebijakan retry (S5-C) yang memutuskan
            // mengembalikannya ke `queued` dengan attempts+1.
            conn.execute(
                "UPDATE render_unit SET state='failed', finished_at=strftime('%Y-%m-%dT%H:%M:%fZ','now')
                 WHERE id=?1",
                [id],
            )?;
        }
    }
    // Progres job diperbarui dari hitungan DB (bukan akumulasi memori).
    let job: String = conn.query_row("SELECT job_id FROM render_unit WHERE id=?1", [id], |r| {
        r.get(0)
    })?;
    let pct = queue::unit_counts(conn, &job)?.progress_pct();
    conn.execute(
        "UPDATE render_job SET progress_pct=?1 WHERE id=?2 AND state != 'completed'",
        params![pct, job],
    )?;
    Ok(())
}

/// Batas paralel dari `model.limits_json.concurrency` untuk unit-unit job,
/// dibatasi `MAX_PARALLEL`. Bila tidak ada model yang menyatakan → `DEFAULT_PARALLEL`.
pub fn parallel_limit(conn: &Connection, job_id: &str) -> Result<usize, RunError> {
    let mut st = conn.prepare(
        "SELECT m.limits_json FROM render_unit u JOIN model m ON m.id = u.model_id
         WHERE u.job_id = ?1 AND u.model_id IS NOT NULL",
    )?;
    let rows = st.query_map([job_id], |r| r.get::<_, String>(0))?;
    let mut limit = DEFAULT_PARALLEL;
    for row in rows {
        let json: serde_json::Value = serde_json::from_str(&row?).unwrap_or_default();
        if let Some(c) = json.get("concurrency").and_then(|v| v.as_u64()) {
            limit = limit.max(c as usize);
        }
    }
    Ok(limit.clamp(1, MAX_PARALLEL))
}

/// Jalankan job sampai selesai/gagal/dibatalkan.
///
/// Urutan: pastikan job `running` → loop klaim+eksekusi → bila tidak ada unit
/// `queued` & tidak ada `failed`, job `completed`; bila ada `failed`, job
/// `failed` (S5-C akan memberi kesempatan retry sebelum tahap ini).
pub fn run_job<E: UnitExecutor>(
    conn: &mut Connection,
    job_id: &str,
    exec: &mut E,
    control: &RunControl,
) -> Result<JobState, RunError> {
    let state = queue::job_state(conn, job_id).map_err(|e| match e {
        QueueError::JobNotFound(id) => RunError::JobNotFound(id),
        other => RunError::Queue(other),
    })?;
    if state != JobState::Running {
        if state == JobState::Queued || state == JobState::Paused {
            queue::transition_job(conn, job_id, JobState::Running)?;
        } else if state == JobState::Failed {
            // Restart manual: failed → queued → running (tabel §2.3).
            queue::transition_job(conn, job_id, JobState::Queued)?;
            queue::transition_job(conn, job_id, JobState::Running)?;
        } else {
            return Err(RunError::NotRunning(job_id.to_string()));
        }
    }

    loop {
        if control.is_cancelled() {
            cancel_remaining(conn, job_id)?;
            queue::transition_job(conn, job_id, JobState::Cancelled)?;
            return Ok(JobState::Cancelled);
        }
        let Some(unit) = claim_next(conn, job_id)? else {
            break;
        };
        let outcome = exec.run(&unit);
        apply_outcome(conn, &unit.id, &outcome)?;
    }

    let counts = queue::unit_counts(conn, job_id)?;
    // "Selesai" diukur dari artefak yang benar-benar jadi (`done`). Bila semua
    // unit ter-skip pada job yang tidak dibatalkan, tidak ada yang bisa dirakit —
    // melaporkan `completed` akan menipu gate berikutnya.
    if counts.done == 0 && counts.total() > 0 {
        conn.execute(
            "UPDATE render_job SET error_message = ?2 WHERE id = ?1",
            params![
                job_id,
                "E_NO_OUTPUT: tidak ada satu pun unit selesai (semua di-skip)"
            ],
        )?;
        queue::transition_job(conn, job_id, JobState::Failed)?;
        return Ok(JobState::Failed);
    }
    let next = if counts.failed > 0 {
        JobState::Failed
    } else if counts.queued > 0 || counts.running > 0 {
        // Tidak mungkin terjadi setelah loop (klaim habis), tetapi jangan
        // melaporkan selesai bila masih ada pekerjaan.
        return Ok(queue::job_state(conn, job_id)?);
    } else {
        JobState::Completed
    };
    queue::transition_job(conn, job_id, next)?;
    Ok(next)
}

/// Unit yang belum dikerjakan menjadi `skipped` saat batal (bukan menggantung).
fn cancel_remaining(conn: &Connection, job_id: &str) -> Result<(), RunError> {
    conn.execute(
        "UPDATE render_unit SET state='skipped', finished_at=strftime('%Y-%m-%dT%H:%M:%fZ','now')
         WHERE job_id=?1 AND state='queued'",
        [job_id],
    )?;
    // Unit yang sedang jalan tidak boleh dibiarkan `running` (tidak ada proses).
    conn.execute(
        "UPDATE render_unit SET state='skipped', finished_at=strftime('%Y-%m-%dT%H:%M:%fZ','now')
         WHERE job_id=?1 AND state='running'",
        [job_id],
    )?;
    Ok(())
}

/// Pastikan hanya satu job `running` yang dieksekusi untuk satu proyek.
/// (Dua job paralel pada proyek yang sama akan menulis artefak yang sama.)
pub fn assert_single_running_per_project(conn: &Connection, job_id: &str) -> Result<(), RunError> {
    let n: i64 = conn.query_row(
        "SELECT COUNT(*) FROM render_job j
         WHERE j.state='running' AND j.id != ?1
           AND j.project_id = (SELECT project_id FROM render_job WHERE id = ?1)",
        [job_id],
        |r| r.get(0),
    )?;
    if n > 0 {
        return Err(RunError::NotRunning(format!(
            "E_RENDER_RUNNING: sudah ada {n} job lain berjalan untuk proyek ini"
        )));
    }
    Ok(())
}

#[allow(dead_code)]
fn _unit_state_probe(conn: &Connection, id: &str) -> Result<UnitState, RunError> {
    Ok(queue::unit_state(conn, id)?)
}

// ---------------------------------------------------------------- retry glue

use crate::provider::ProviderError;
use crate::retry::{self, RetryDecision, RetryError};
use std::time::Duration;

#[derive(Debug, thiserror::Error)]
pub enum RetryingError<E> {
    #[error(transparent)]
    Run(E),
    #[error(transparent)]
    Retry(#[from] RetryError),
}

impl<E> From<QueueError> for RetryingError<E> {
    fn from(e: QueueError) -> Self {
        RetryingError::Retry(RetryError::Sqlite(e.to_string()))
    }
}

impl From<RunError> for RetryingError<RunError> {
    fn from(e: RunError) -> Self {
        RetryingError::Run(e)
    }
}

/// Membungkus `UnitExecutor` dengan kebijakan retry (S5-C).
///
/// `run_job` mengubah `Retryable`/`Fatal` menjadi unit `failed`; pembungkus ini
/// memeriksa hasilnya lewat `last_error()` dan menjadwalkan ulang bila sesuai
/// kebijakan. Ini menjaga pembagian tugas: scheduler tahu *state*, retry tahu
/// *waktu*.
pub struct RetryExecutor<'a, E: UnitExecutor> {
    pub inner: &'a mut E,
    pub decisions: Vec<RetryDecision>,
}

pub trait FallibleExecutor: UnitExecutor {
    /// Kesalahan provider dari unit terakhir (bila ada). `None` = sukses.
    fn last_error(&self) -> Option<ProviderError>;
}

/// Jalankan job dengan retry yang dinormalkan ke `UnitOutcome`. `sleep` dapat
/// diinjeksi sehingga uji tidak benar-benar menunggu.
pub fn run_job_with_retry<E: FallibleExecutor>(
    conn: &mut Connection,
    job_id: &str,
    exec: &mut E,
    control: &RunControl,
    jitter: &dyn retry::Jitter,
    sleeper: &mut dyn FnMut(Duration),
) -> Result<JobState, RetryingError<RunError>> {
    // Batasi iterasi agar kesalahan logika tidak menjadi loop tak terbatas:
    // tiap putaran menyelesaikan minimal satu unit atau menandai gagal.
    for _ in 0..10_000 {
        let state = run_job(conn, job_id, exec, control)?;
        // Cari unit failed yang masih boleh diulang.
        let mut requeued = false;
        let failed: Vec<String> = {
            let mut st = conn
                .prepare("SELECT id FROM render_unit WHERE job_id=?1 AND state='failed'")
                .map_err(|e| RetryingError::Retry(RetryError::Sqlite(e.to_string())))?;
            let rows = st
                .query_map([job_id], |r| r.get::<_, String>(0))
                .map_err(|e| RetryingError::Retry(RetryError::Sqlite(e.to_string())))?;
            rows.filter_map(|r| r.ok()).collect()
        };
        for unit_id in failed {
            let attempts = retry::attempts_of(conn, &unit_id)?.attempts;
            let err = exec.last_error().unwrap_or(ProviderError::Retryable);
            let d = retry::decide(&err, attempts, jitter);
            if let Some(delay) = retry::apply(conn, &unit_id, &d, "retry")? {
                sleeper(delay);
                requeued = true;
            }
        }
        if !requeued {
            return Ok(state);
        }
        // Job kembali `running` untuk putaran berikutnya (tabel §2.3:
        // failed → queued → running adalah restart manual; di sini retry
        // diizinkan karena unit sudah dijadwalkan ulang secara eksplisit).
        let cur = queue::job_state(conn, job_id)?;
        if cur == JobState::Failed {
            queue::transition_job(conn, job_id, JobState::Queued)?;
        }
    }
    Ok(queue::job_state(conn, job_id)?)
}
