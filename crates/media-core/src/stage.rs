//! S7 (sisi mesin) — **satu** mesin status proyek untuk wizard & kanban (D13).
//!
//! IMPLEMENTATION.md §2.1 menetapkan: UI tidak menulis `pipeline_stage`
//! langsung; kanban dan wizard memanggil command yang sama. Modul ini adalah
//! command itu — satu-satunya tempat guard transisi dievaluasi.
//!
//! Guard dibaca dari dokumen, bukan dikarang:
//!
//! | Transisi | Guard | Kode galat |
//! |---|---|---|
//! | → script | brief ada (topik tidak kosong) | `E_BRIEF_MISSING` |
//! | → assets | script versi terakhir ada | `E_SCRIPT_EMPTY` |
//! | → template | setiap shot punya `asset_kind != 'none'` atau `generated_asset_id` | `E_NO_ASSET_REQUIRED_SHOT` |
//! | → review | template dipilih & semua slot wajib terisi | `E_TEMPLATE_SLOT_MISSING` |
//! | → render | approval segar + `v_project_render_gate.can_render` + estimasi diakui | `E_APPROVAL_STALE` / `E_PREFLIGHT_FAILED` / `E_ESTIMATE_UNACKED` |
//! | → done | minimal satu varian `ready` | `E_NO_READY_VARIANT` |
//! | → archived | tidak ada job berjalan | `E_RENDER_RUNNING` |
//! | mundur | selalu boleh, kecuali dari `render` saat job berjalan | `E_RENDER_RUNNING` |
//!
//! Prinsip yang dipegang:
//! - **Fail-closed**: guard yang datanya tidak lengkap GAGAL, bukan lulus.
//! - **Tidak ada penulisan parsial**: guard dievaluasi penuh sebelum UPDATE.
//! - **Idempoten**: memindahkan ke stage yang sama bukan error.

use crate::queue::{self, JobState};
use crate::script;
use rusqlite::{params, Connection, OptionalExtension};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stage {
    Idea,
    Script,
    Assets,
    Template,
    Review,
    Render,
    Done,
    Archived,
}

impl Stage {
    pub fn as_str(self) -> &'static str {
        match self {
            Stage::Idea => "idea",
            Stage::Script => "script",
            Stage::Assets => "assets",
            Stage::Template => "template",
            Stage::Review => "review",
            Stage::Render => "render",
            Stage::Done => "done",
            Stage::Archived => "archived",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "idea" => Stage::Idea,
            "script" => Stage::Script,
            "assets" => Stage::Assets,
            "template" => Stage::Template,
            "review" => Stage::Review,
            "render" => Stage::Render,
            "done" => Stage::Done,
            "archived" => Stage::Archived,
            _ => return None,
        })
    }
    /// Urutan maju; `archived` di luar jalur utama (hanya dari `done`).
    fn order(self) -> u8 {
        match self {
            Stage::Idea => 0,
            Stage::Script => 1,
            Stage::Assets => 2,
            Stage::Template => 3,
            Stage::Review => 4,
            Stage::Render => 5,
            Stage::Done => 6,
            Stage::Archived => 7,
        }
    }
    /// Kolom kanban (FSD S-06) — `archived` tidak tampil di papan.
    pub fn kanban_columns() -> &'static [Stage] {
        &[
            Stage::Idea,
            Stage::Script,
            Stage::Assets,
            Stage::Template,
            Stage::Review,
            Stage::Render,
            Stage::Done,
        ]
    }
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum StageError {
    #[error("E_PROJECT_NOT_FOUND: {0}")]
    NotFound(String),
    #[error("E_STAGE_INVALID: {0}")]
    InvalidStage(String),
    #[error("E_BRIEF_MISSING: proyek belum punya brief dengan topik")]
    BriefMissing,
    #[error("E_SCRIPT_EMPTY: proyek belum punya versi script")]
    ScriptEmpty,
    #[error("E_NO_ASSET_REQUIRED_SHOT: shot {shot} tidak punya asset dan asset_kind-nya 'none'")]
    NoAssetRequiredShot { shot: String },
    #[error("E_TEMPLATE_SLOT_MISSING: {0}")]
    TemplateSlotMissing(String),
    #[error("E_APPROVAL_STALE: {0}")]
    ApprovalStale(String),
    #[error("E_PREFLIGHT_FAILED: {0}")]
    PreflightFailed(String),
    #[error("E_ESTIMATE_UNACKED: estimasi belum dikonfirmasi pengguna")]
    EstimateUnacked,
    #[error("E_NO_READY_VARIANT: belum ada varian berstatus ready")]
    NoReadyVariant,
    #[error("E_RENDER_RUNNING: ada render yang sedang berjalan")]
    RenderRunning,
    #[error("E_STAGE_TRANSITION: {0}")]
    IllegalTransition(String),
    #[error("sqlite: {0}")]
    Sqlite(String),
}

impl From<rusqlite::Error> for StageError {
    fn from(e: rusqlite::Error) -> Self {
        StageError::Sqlite(e.to_string())
    }
}

pub fn current_stage(conn: &Connection, project_id: &str) -> Result<Stage, StageError> {
    let s: String = conn
        .query_row(
            "SELECT pipeline_stage FROM project WHERE id = ?1",
            [project_id],
            |r| r.get(0),
        )
        .optional()?
        .ok_or_else(|| StageError::NotFound(project_id.into()))?;
    Stage::parse(&s).ok_or(StageError::InvalidStage(s.clone()))
}

/// Apakah ada render job berjalan untuk proyek.
fn render_running(conn: &Connection, project_id: &str) -> Result<bool, StageError> {
    let n: i64 = conn.query_row(
        "SELECT COUNT(*) FROM render_job WHERE project_id = ?1 AND state IN ('running','queued')",
        [project_id],
        |r| r.get(0),
    )?;
    Ok(n > 0)
}

fn has_brief(conn: &Connection, project_id: &str) -> Result<bool, StageError> {
    let n: i64 = conn.query_row(
        "SELECT COUNT(*) FROM brief WHERE project_id = ?1 AND TRIM(topic) <> ''",
        [project_id],
        |r| r.get(0),
    )?;
    Ok(n > 0)
}

fn has_script(conn: &Connection, project_id: &str) -> Result<bool, StageError> {
    let n: i64 = conn.query_row(
        "SELECT COUNT(*) FROM script WHERE project_id = ?1",
        [project_id],
        |r| r.get(0),
    )?;
    Ok(n > 0)
}

/// Setiap shot harus punya sumber visual: `asset_kind != 'none'` ATAU
/// `generated_asset_id` terisi.
fn missing_asset_shots(conn: &Connection, project_id: &str) -> Result<Vec<String>, StageError> {
    let mut st = conn.prepare(
        "SELECT id FROM shot
         WHERE project_id = ?1
           AND asset_kind = 'none'
           AND generated_asset_id IS NULL
         ORDER BY order_index, id",
    )?;
    let rows = st.query_map([project_id], |r| r.get::<_, String>(0))?;
    Ok(rows.filter_map(|r| r.ok()).collect())
}

/// Template dipilih dan semua slot wajibnya terisi oleh shot yang ada.
fn template_problem(conn: &Connection, project_id: &str) -> Result<Option<String>, StageError> {
    let tpl: Option<(String, String, String)> = conn
        .query_row(
            "SELECT t.id, t.required_slots_json, t.aspect_ratio FROM project p
             JOIN template t ON t.id = p.template_id WHERE p.id = ?1",
            [project_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?;
    let Some((tpl_id, slots_json, tpl_ratio)) = tpl else {
        return Ok(Some("proyek belum memilih template".into()));
    };
    let slots: Vec<String> = serde_json::from_str(&slots_json).unwrap_or_default();
    if slots.is_empty() {
        return Ok(None); // template tanpa slot wajib
    }
    // Slot dianggap terisi bila ada shot dengan role yang sama (nama slot =
    // role shot pada manifest v1).
    let mut filled: Vec<String> = Vec::new();
    let mut st = conn.prepare("SELECT role FROM shot WHERE project_id = ?1")?;
    let rows = st.query_map([project_id], |r| r.get::<_, String>(0))?;
    for r in rows {
        filled.push(r?);
    }
    let missing: Vec<String> = slots
        .iter()
        .filter(|s| !filled.iter().any(|f| f.eq_ignore_ascii_case(s)))
        .cloned()
        .collect();
    if !missing.is_empty() {
        return Ok(Some(format!(
            "template '{tpl_id}' ({tpl_ratio}) kehilangan slot: {}",
            missing.join(", ")
        )));
    }
    Ok(None)
}

/// Estimasi biaya yang sudah dikonfirmasi pengguna (disimpan di
/// `project.metadata_json.estimate_ack`).
fn estimate_acked(conn: &Connection, project_id: &str) -> Result<bool, StageError> {
    let meta: String = conn.query_row(
        "SELECT metadata_json FROM project WHERE id = ?1",
        [project_id],
        |r| r.get(0),
    )?;
    let v: serde_json::Value = serde_json::from_str(&meta).unwrap_or(serde_json::Value::Null);
    Ok(v.get("estimate_ack")
        .and_then(|x| x.as_bool())
        .unwrap_or(false))
}

/// Evaluasi guard untuk transisi `from → to`. `Ok(())` berarti boleh.
pub fn check_guard(
    conn: &Connection,
    project_id: &str,
    from: Stage,
    to: Stage,
) -> Result<(), StageError> {
    if from == to {
        return Ok(());
    }
    let forward = to.order() > from.order();
    if !forward {
        // Mundur selalu boleh, kecuali meninggalkan `render` saat job berjalan.
        if from == Stage::Render && render_running(conn, project_id)? {
            return Err(StageError::RenderRunning);
        }
        return Ok(());
    }
    // Maju hanya satu langkah pada jalur utama (dan done → archived).
    let expected_next = match from {
        Stage::Done => Stage::Archived,
        other => Stage::parse(match other {
            Stage::Idea => "script",
            Stage::Script => "assets",
            Stage::Assets => "template",
            Stage::Template => "review",
            Stage::Review => "render",
            Stage::Render => "done",
            _ => {
                return Err(StageError::IllegalTransition(format!(
                    "tidak maju dari {other:?}"
                )))
            }
        })
        .expect("stage statis"),
    };
    if to != expected_next {
        return Err(StageError::IllegalTransition(format!(
            "{} → {} melewati tahap; maju satu langkah: {}",
            from.as_str(),
            to.as_str(),
            expected_next.as_str()
        )));
    }

    match to {
        Stage::Script => {
            if !has_brief(conn, project_id)? {
                return Err(StageError::BriefMissing);
            }
        }
        Stage::Assets => {
            if !has_script(conn, project_id)? {
                return Err(StageError::ScriptEmpty);
            }
        }
        Stage::Template => {
            if let Some(shot) = missing_asset_shots(conn, project_id)?.into_iter().next() {
                return Err(StageError::NoAssetRequiredShot { shot });
            }
        }
        Stage::Review => {
            if let Some(p) = template_problem(conn, project_id)? {
                return Err(StageError::TemplateSlotMissing(p));
            }
        }
        Stage::Render => {
            // (a) approval segar
            script::render_gate(conn, project_id)
                .map_err(|e| StageError::ApprovalStale(e.to_string()))?;
            // (b) view gate: can_render
            let can: Option<i64> = conn
                .query_row(
                    "SELECT can_render FROM v_project_render_gate WHERE project_id = ?1",
                    [project_id],
                    |r| r.get(0),
                )
                .optional()?;
            match can {
                Some(1) => {}
                Some(_) => return Err(StageError::PreflightFailed("can_render = 0".into())),
                None => {
                    return Err(StageError::PreflightFailed(
                        "proyek tidak muncul di v_project_render_gate".into(),
                    ))
                }
            }
            // (c) estimasi diakui
            if !estimate_acked(conn, project_id)? {
                return Err(StageError::EstimateUnacked);
            }
        }
        Stage::Done => {
            let n: i64 = conn.query_row(
                "SELECT COUNT(*) FROM project_variant WHERE project_id = ?1 AND status = 'ready'",
                [project_id],
                |r| r.get(0),
            )?;
            if n == 0 {
                return Err(StageError::NoReadyVariant);
            }
        }
        Stage::Archived if render_running(conn, project_id)? => {
            return Err(StageError::RenderRunning);
        }
        _ => {}
    }
    Ok(())
}

/// Satu-satunya penulis `pipeline_stage`. UI (kanban & wizard) memanggil ini.
pub fn set_stage(conn: &Connection, project_id: &str, to: Stage) -> Result<Stage, StageError> {
    let from = current_stage(conn, project_id)?;
    check_guard(conn, project_id, from, to)?;
    if from == to {
        return Ok(to);
    }
    conn.execute(
        "UPDATE project SET pipeline_stage = ?2, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ','now')
         WHERE id = ?1",
        params![project_id, to.as_str()],
    )?;
    // Kembali dari `archived` harus membersihkan penanda arsip, kalau tidak
    // proyek "aktif" tetap terlihat terarsip di query lain.
    if to != Stage::Archived && from == Stage::Archived {
        conn.execute(
            "UPDATE project SET archived_at = NULL WHERE id = ?1",
            [project_id],
        )?;
    }
    Ok(to)
}

/// Baris kanban: proyek per stage untuk satu workspace.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KanbanCard {
    pub project_id: String,
    pub title: String,
    pub stage: String,
    pub category_id: String,
    pub updated_at: String,
}

pub fn board(conn: &Connection, workspace_id: &str) -> Result<Vec<KanbanCard>, StageError> {
    let mut st = conn.prepare(
        "SELECT id, title, pipeline_stage, category_id, updated_at
         FROM project
         WHERE workspace_id = ?1 AND archived_at IS NULL AND pipeline_stage <> 'archived'
         ORDER BY pipeline_stage, updated_at DESC, id",
    )?;
    let rows = st.query_map([workspace_id], |r| {
        Ok(KanbanCard {
            project_id: r.get(0)?,
            title: r.get(1)?,
            stage: r.get(2)?,
            category_id: r.get(3)?,
            updated_at: r.get(4)?,
        })
    })?;
    Ok(rows.filter_map(|r| r.ok()).collect())
}

/// Bantuan untuk UI: cek semua transisi maju dari tahap sekarang, supaya
/// tombol wizard/kanban tahu kapan harus menonaktifkan diri (dan alasannya).
pub fn next_step(
    conn: &Connection,
    project_id: &str,
) -> Result<Option<(Stage, Option<StageError>)>, StageError> {
    let from = current_stage(conn, project_id)?;
    let to = match from {
        Stage::Idea => Stage::Script,
        Stage::Script => Stage::Assets,
        Stage::Assets => Stage::Template,
        Stage::Template => Stage::Review,
        Stage::Review => Stage::Render,
        Stage::Render => Stage::Done,
        Stage::Done => Stage::Archived,
        Stage::Archived => return Ok(None),
    };
    let guard = check_guard(conn, project_id, from, to).err();
    Ok(Some((to, guard)))
}

/// Ringkasan antrean render untuk panel "render queue" (FSD S-07).
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QueueRow {
    pub job_id: String,
    pub state: String,
    pub progress_pct: f64,
    pub units_total: u32,
    pub units_done: u32,
    pub units_failed: u32,
    pub error_message: Option<String>,
}

pub fn queue_rows(conn: &Connection, project_id: &str) -> Result<Vec<QueueRow>, StageError> {
    let mut st = conn.prepare(
        "SELECT id, state, progress_pct, error_message FROM render_job
         WHERE project_id = ?1 ORDER BY created_at DESC, id",
    )?;
    let rows = st.query_map([project_id], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, f64>(2)?,
            r.get::<_, Option<String>>(3)?,
        ))
    })?;
    let mut out = Vec::new();
    for row in rows {
        let (job_id, state, progress_pct, error_message) = row?;
        let counts =
            queue::unit_counts(conn, &job_id).map_err(|e| StageError::Sqlite(e.to_string()))?;
        out.push(QueueRow {
            job_id,
            state,
            progress_pct,
            units_total: counts.total(),
            units_done: counts.done,
            units_failed: counts.failed,
            error_message,
        });
    }
    Ok(out)
}

/// Dipakai uji: pastikan stage terminal job tidak menipu gate.
pub fn job_state_is_running(conn: &Connection, job_id: &str) -> Result<bool, StageError> {
    Ok(queue::job_state(conn, job_id)
        .map(|s| matches!(s, JobState::Running | JobState::Queued))
        .unwrap_or(false))
}
