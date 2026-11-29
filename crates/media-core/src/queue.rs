//! S5-A — Model antrean & mesin status persisten (IMPLEMENTATION §2.3).
//!
//! Tabel `render_job` / `render_unit` adalah **sumber kebenaran** antrean
//! (TRD §4.2) — bukan memori proses. Modul ini hanya mengurus transisi status
//! yang sah plus invariant yang menjaga antrean tetap konsisten setelah crash:
//!
//! Kunci anti-duplikat (INV-04): `request_hash` unik per (job, shot, kind).
//! Ditegakkan indeks unik parsial di migrasi 003, karena `UNIQUE` biasa pada
//! kolom `request_hash` akan bentrok antar-job untuk shot yang sama.
//!
//! Aturan transisi (dari §2.3, ditegakkan di sini dan diuji):
//!
//! ```text
//! job:  queued → running → completed | failed | cancelled
//!                 ↑ ↓ paused
//! unit: queued → running → done | failed | skipped
//!               running → queued (retry / crash recovery)
//! ```

use rusqlite::{params, Connection, OptionalExtension};

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum QueueError {
    #[error("E_JOB_NOT_FOUND: {0}")]
    JobNotFound(String),
    #[error("E_UNIT_NOT_FOUND: {0}")]
    UnitNotFound(String),
    #[error("transisi job tidak sah: {from} → {to}")]
    IllegalJobTransition { from: String, to: String },
    #[error("transisi unit tidak sah: {from} → {to}")]
    IllegalUnitTransition { from: String, to: String },
    #[error("unit duplikat untuk (job={job}, shot={shot}, kind={kind})")]
    DuplicateUnit {
        job: String,
        shot: String,
        kind: String,
    },
    #[error("data tidak valid: {0}")]
    Invalid(String),
    #[error("sqlite: {0}")]
    Sqlite(String),
}

impl From<rusqlite::Error> for QueueError {
    fn from(e: rusqlite::Error) -> Self {
        // Unique constraint pada request_hash = duplikat yang harus ditolak.
        let s = e.to_string();
        if s.contains("UNIQUE constraint failed: render_unit.job_id") {
            QueueError::DuplicateUnit {
                job: "?".into(),
                shot: "?".into(),
                kind: "?".into(),
            }
        } else {
            QueueError::Sqlite(s)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobState {
    Queued,
    Running,
    Paused,
    Completed,
    Failed,
    Cancelled,
}

impl JobState {
    pub fn as_str(self) -> &'static str {
        match self {
            JobState::Queued => "queued",
            JobState::Running => "running",
            JobState::Paused => "paused",
            JobState::Completed => "completed",
            JobState::Failed => "failed",
            JobState::Cancelled => "cancelled",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "queued" => JobState::Queued,
            "running" => JobState::Running,
            "paused" => JobState::Paused,
            "completed" => JobState::Completed,
            "failed" => JobState::Failed,
            "cancelled" => JobState::Cancelled,
            _ => return None,
        })
    }
    /// Tabel §2.3: transisi yang boleh. `paused → running` = resume.
    pub fn can_go(self, to: JobState) -> bool {
        use JobState::*;
        matches!(
            (self, to),
            (Queued, Running)
                | (Queued, Cancelled)
                | (Running, Completed)
                | (Running, Failed)
                | (Running, Cancelled)
                | (Running, Paused)
                | (Paused, Running)
                | (Paused, Cancelled)
                | (Failed, Queued) // restart manual setelah pengguna memperbaiki penyebab
        )
    }
    pub fn is_terminal(self) -> bool {
        matches!(
            self,
            JobState::Completed | JobState::Failed | JobState::Cancelled
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnitState {
    Queued,
    Running,
    Done,
    Failed,
    Skipped,
}

impl UnitState {
    pub fn as_str(self) -> &'static str {
        match self {
            UnitState::Queued => "queued",
            UnitState::Running => "running",
            UnitState::Done => "done",
            UnitState::Failed => "failed",
            UnitState::Skipped => "skipped",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "queued" => UnitState::Queued,
            "running" => UnitState::Running,
            "done" => UnitState::Done,
            "failed" => UnitState::Failed,
            "skipped" => UnitState::Skipped,
            _ => return None,
        })
    }
    /// `running → queued` = retry (failed) atau pemulihan setelah crash.
    pub fn can_go(self, to: UnitState) -> bool {
        use UnitState::*;
        matches!(
            (self, to),
            (Queued, Running)
                | (Queued, Skipped)
                | (Running, Done)
                | (Running, Failed)
                | (Running, Queued)
                | (Running, Skipped)
                | (Failed, Queued)
                | (Failed, Skipped)
        )
    }
    pub fn is_terminal(self) -> bool {
        matches!(self, UnitState::Done | UnitState::Skipped)
    }
}

// ------------------------------------------------------------------ reads

pub fn job_state(conn: &Connection, job_id: &str) -> Result<JobState, QueueError> {
    let s: String = conn
        .query_row(
            "SELECT state FROM render_job WHERE id = ?1",
            [job_id],
            |r| r.get(0),
        )
        .optional()?
        .ok_or_else(|| QueueError::JobNotFound(job_id.into()))?;
    JobState::parse(&s).ok_or_else(|| QueueError::Invalid(format!("state job tak dikenal: {s}")))
}

pub fn unit_state(conn: &Connection, unit_id: &str) -> Result<UnitState, QueueError> {
    let s: String = conn
        .query_row(
            "SELECT state FROM render_unit WHERE id = ?1",
            [unit_id],
            |r| r.get(0),
        )
        .optional()?
        .ok_or_else(|| QueueError::UnitNotFound(unit_id.into()))?;
    UnitState::parse(&s).ok_or_else(|| QueueError::Invalid(format!("state unit tak dikenal: {s}")))
}

/// Ringkasan unit per state (dasar progress_pct).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UnitCounts {
    pub queued: u32,
    pub running: u32,
    pub done: u32,
    pub failed: u32,
    pub skipped: u32,
}

impl UnitCounts {
    pub fn total(&self) -> u32 {
        self.queued + self.running + self.done + self.failed + self.skipped
    }
    /// Persentase selesai: `done + skipped` / total. 0 bila belum ada unit.
    pub fn progress_pct(&self) -> f64 {
        let t = self.total();
        if t == 0 {
            0.0
        } else {
            let finished = self.done + self.skipped;
            ((finished as f64) * 100.0 / (t as f64) * 100.0).round() / 100.0
        }
    }
}

pub fn unit_counts(conn: &Connection, job_id: &str) -> Result<UnitCounts, QueueError> {
    let mut c = UnitCounts::default();
    let mut st =
        conn.prepare("SELECT state, COUNT(*) FROM render_unit WHERE job_id = ?1 GROUP BY state")?;
    let rows = st.query_map([job_id], |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))
    })?;
    for row in rows {
        let (state, n) = row?;
        let n = n as u32;
        match state.as_str() {
            "queued" => c.queued = n,
            "running" => c.running = n,
            "done" => c.done = n,
            "failed" => c.failed = n,
            "skipped" => c.skipped = n,
            _ => {}
        }
    }
    Ok(c)
}

// ------------------------------------------------------------- transitions

fn set_job_state(conn: &Connection, job_id: &str, to: JobState) -> Result<(), QueueError> {
    let (started, finished) = match to {
        JobState::Running => (
            "COALESCE(started_at, strftime('%Y-%m-%dT%H:%M:%fZ','now'))".to_string(),
            "NULL".to_string(),
        ),
        JobState::Completed | JobState::Failed | JobState::Cancelled => (
            "started_at".to_string(),
            "strftime('%Y-%m-%dT%H:%M:%fZ','now')".to_string(),
        ),
        _ => ("started_at".to_string(), "finished_at".to_string()),
    };
    conn.execute(
        &format!(
            "UPDATE render_job SET state = ?1, started_at = {started}, finished_at = {finished} WHERE id = ?2"
        ),
        params![to.as_str(), job_id],
    )?;
    Ok(())
}

/// Transisi job; menolak yang tidak sah dan memperbarui `progress_pct`.
pub fn transition_job(conn: &Connection, job_id: &str, to: JobState) -> Result<(), QueueError> {
    let from = job_state(conn, job_id)?;
    if from == to {
        // Idempoten: menerapkan state yang sama bukan error (resume memanggil ini).
        return Ok(());
    }
    if !from.can_go(to) {
        return Err(QueueError::IllegalJobTransition {
            from: from.as_str().into(),
            to: to.as_str().into(),
        });
    }
    set_job_state(conn, job_id, to)?;
    if to == JobState::Completed {
        conn.execute(
            "UPDATE render_job SET progress_pct = 100.0 WHERE id = ?1",
            [job_id],
        )?;
    } else if to != JobState::Failed {
        let pct = unit_counts(conn, job_id)?.progress_pct();
        conn.execute(
            "UPDATE render_job SET progress_pct = ?1 WHERE id = ?2",
            params![pct, job_id],
        )?;
    }
    Ok(())
}

pub fn transition_unit(conn: &Connection, unit_id: &str, to: UnitState) -> Result<(), QueueError> {
    let from = unit_state(conn, unit_id)?;
    if from == to {
        return Ok(());
    }
    if !from.can_go(to) {
        return Err(QueueError::IllegalUnitTransition {
            from: from.as_str().into(),
            to: to.as_str().into(),
        });
    }
    let extra_sql = match to {
        UnitState::Running => {
            ", started_at = COALESCE(started_at, strftime('%Y-%m-%dT%H:%M:%fZ','now'))"
        }
        UnitState::Done | UnitState::Failed | UnitState::Skipped => {
            ", finished_at = strftime('%Y-%m-%dT%H:%M:%fZ','now')"
        }
        UnitState::Queued => ", started_at = NULL",
    };
    conn.execute(
        &format!("UPDATE render_unit SET state = ?1{extra_sql} WHERE id = ?2"),
        params![to.as_str(), unit_id],
    )?;
    // Progress job ikut dihitung ulang dari DB (bukan dari memori).
    if let Some(job_id) = unit_job(conn, unit_id)? {
        let pct = unit_counts(conn, &job_id)?.progress_pct();
        conn.execute(
            "UPDATE render_job SET progress_pct = ?1 WHERE id = ?2 AND state != 'completed'",
            params![pct, job_id],
        )?;
    }
    Ok(())
}

fn unit_job(conn: &Connection, unit_id: &str) -> Result<Option<String>, QueueError> {
    Ok(conn
        .query_row(
            "SELECT job_id FROM render_unit WHERE id = ?1",
            [unit_id],
            |r| r.get(0),
        )
        .optional()?)
}

// ------------------------------------------------------------ construction

/// Hash permintaan unit (INV-04): isi yang menentukan hasil, bukan urutan kerja.
/// `sha256(job|shot|kind|prompt|model|price_snapshot)` (IMPLEMENTATION §4).
pub fn request_hash(
    job: &str,
    shot: &str,
    kind: &str,
    prompt: &str,
    model: &str,
    price_snapshot: &str,
) -> String {
    crate::sha256_hex(format!("{job}|{shot}|{kind}|{prompt}|{model}|{price_snapshot}").as_bytes())
}

#[derive(Debug, Clone, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NewUnit {
    pub shot_id: String,
    pub kind: String,
    pub provider_id: Option<String>,
    pub model_id: Option<String>,
    pub prompt: String,
}

/// Buat job + unit dalam SATU transaksi. Gagal di tengah = tidak ada job setengah jadi.
pub fn create_job(
    conn: &mut Connection,
    job_id: &str,
    project_id: &str,
    variant_id: Option<&str>,
    script_hash: &str,
    estimate_usd: Option<f64>,
    units: &[NewUnit],
) -> Result<Vec<String>, QueueError> {
    if job_id.trim().is_empty() || script_hash.trim().is_empty() {
        return Err(QueueError::Invalid("job_id/script_hash kosong".into()));
    }
    let tx = conn.transaction()?;
    tx.execute(
        "INSERT INTO render_job (id, project_id, variant_id, script_hash, state, estimate_usd)
         VALUES (?1, ?2, ?3, ?4, 'queued', ?5)",
        params![job_id, project_id, variant_id, script_hash, estimate_usd],
    )?;
    let mut ids = Vec::with_capacity(units.len());
    for (i, u) in units.iter().enumerate() {
        let id = format!(
            "u_{}",
            &crate::sha256_hex(format!("{job_id}|{}|{}|{i}", u.shot_id, u.kind).as_bytes())[..20]
        );
        let price = u
            .model_id
            .as_deref()
            .map(|m| format!("{{\"model\":\"{m}\"}}"))
            .unwrap_or_else(|| "{}".into());
        let rh = request_hash(
            job_id,
            &u.shot_id,
            &u.kind,
            &u.prompt,
            u.model_id.as_deref().unwrap_or(""),
            &price,
        );
        tx.execute(
            "INSERT INTO render_unit (id, job_id, shot_id, kind, state, provider_id, model_id,
                                      price_snapshot_json, request_hash)
             VALUES (?1, ?2, ?3, ?4, 'queued', ?5, ?6, ?7, ?8)",
            params![
                id,
                job_id,
                u.shot_id,
                u.kind,
                u.provider_id,
                u.model_id,
                price,
                rh
            ],
        )?;
        ids.push(id);
    }
    tx.commit()?;
    Ok(ids)
}

/// Boleh render? (INV-01 di lapisan job) — `script_hash` job harus sama dengan
/// hash approved terbaru proyek.
pub fn assert_script_hash_current(conn: &Connection, job_id: &str) -> Result<(), QueueError> {
    let (project_id, job_hash): (String, String) = conn
        .query_row(
            "SELECT project_id, script_hash FROM render_job WHERE id = ?1",
            [job_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?
        .ok_or_else(|| QueueError::JobNotFound(job_id.into()))?;
    let approved = crate::script::render_gate(conn, &project_id)
        .map_err(|e| QueueError::Invalid(format!("E_APPROVAL_STALE: {e}")))?;
    if approved != job_hash {
        return Err(QueueError::Invalid(
            "E_APPROVAL_STALE: script_hash job tidak sama dengan approval".into(),
        ));
    }
    Ok(())
}

/// Gate approval di lapisan proyek sebelum job dibuat (dipakai IPC
/// `render_create`): `script_hash` yang dikirim harus sama dengan approval
/// terbaru. Versi job-level (`assert_script_hash_current`) tetap dipakai untuk
/// job yang sudah ada.
pub fn assert_script_hash_current_for(
    conn: &Connection,
    project_id: &str,
    script_hash: &str,
) -> Result<(), QueueError> {
    let approved = crate::script::render_gate(conn, project_id)
        .map_err(|e| QueueError::Invalid(format!("E_APPROVAL_STALE: {e}")))?;
    if approved != script_hash {
        return Err(QueueError::Invalid(
            "E_APPROVAL_STALE: script berubah setelah approval; setujui ulang sebelum render"
                .into(),
        ));
    }
    Ok(())
}

/// Pemulihan setelah crash: job `running` → `paused`, unit `running` tanpa
/// output → `queued`. **Tidak menyentuh** unit `done` (integritas hasil).
/// Mengembalikan (jumlah job paused, jumlah unit dikembalikan).
pub fn recover_after_crash(conn: &Connection) -> Result<(u32, u32), QueueError> {
    let jobs = conn.execute(
        "UPDATE render_job SET state='paused' WHERE state='running'",
        [],
    )? as u32;
    let units = conn.execute(
        "UPDATE render_unit SET state='queued', started_at=NULL
         WHERE state='running' AND output_asset_id IS NULL",
        [],
    )? as u32;
    Ok((jobs, units))
}
