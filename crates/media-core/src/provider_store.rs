//! Akses DB untuk provider & biaya (S3): baca `provider`, `model`,
//! `task_model`, tulis `cost_ledger`. Modul ini **tidak** memegang kunci:
//! `provider.auth_ref` hanya menunjuk keychain (ADR-012).
//!
//! Semua SQL di sini parameterized; tidak ada `format!` yang menyisipkan input
//! pengguna ke SQL.

use crate::pricing::{LedgerEntry, LedgerStatus, ModelCandidate, PriceEntry};
use rusqlite::{params, Connection, OptionalExtension};

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("sqlite: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("provider tidak ditemukan: {0}")]
    ProviderNotFound(String),
    #[error("model tidak ditemukan: {0}")]
    ModelNotFound(String),
    #[error("model tidak aktif/dinonaktifkan: {0}")]
    ModelDisabled(String),
    #[error("provider dinonaktifkan: {0}")]
    ProviderDisabled(String),
    #[error("model tidak mendukung task '{task}': {model}")]
    TaskNotSupported { model: String, task: String },
    #[error("data tidak valid: {0}")]
    Invalid(String),
    #[error("harga tidak bisa dipakai: {0}")]
    Pricing(String),
}

impl From<crate::pricing::EstimateError> for StoreError {
    fn from(e: crate::pricing::EstimateError) -> Self {
        StoreError::Pricing(e.to_string())
    }
}

/// Baris provider + model yang siap dipakai adapter.
#[derive(Debug, Clone, PartialEq)]
pub struct ProviderRow {
    pub id: String,
    pub kind: String,
    pub base_url: Option<String>,
    pub auth_ref: Option<String>,
    pub is_enabled: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModelRow {
    pub id: String,
    pub provider_id: String,
    pub model_key: String,
    pub tasks: Vec<String>,
    pub pricing_unit: String,
    pub price_json: String,
    pub limits_json: String,
    pub is_enabled: bool,
}

pub fn get_provider(conn: &Connection, id: &str) -> Result<ProviderRow, StoreError> {
    conn.query_row(
        "SELECT id, kind, base_url, auth_ref, is_enabled FROM provider WHERE id = ?1",
        [id],
        |r| {
            Ok(ProviderRow {
                id: r.get(0)?,
                kind: r.get(1)?,
                base_url: r.get(2)?,
                auth_ref: r.get(3)?,
                is_enabled: r.get::<_, i64>(4)? == 1,
            })
        },
    )
    .optional()?
    .ok_or_else(|| StoreError::ProviderNotFound(id.to_string()))
}

pub fn get_model(conn: &Connection, id: &str) -> Result<ModelRow, StoreError> {
    let row = conn
        .query_row(
            "SELECT id, provider_id, model_key, tasks_json, pricing_unit, price_json, limits_json, is_enabled
             FROM model WHERE id = ?1",
            [id],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, Option<String>>(4)?,
                    r.get::<_, String>(5)?,
                    r.get::<_, String>(6)?,
                    r.get::<_, i64>(7)?,
                ))
            },
        )
        .optional()?
        .ok_or_else(|| StoreError::ModelNotFound(id.to_string()))?;
    let tasks: Vec<String> = serde_json::from_str(&row.3)
        .map_err(|e| StoreError::Invalid(format!("tasks_json rusak: {e}")))?;
    Ok(ModelRow {
        id: row.0,
        provider_id: row.1,
        model_key: row.2,
        tasks,
        pricing_unit: row.4.unwrap_or_default(),
        price_json: row.5,
        limits_json: row.6,
        is_enabled: row.7 == 1,
    })
}

/// Model yang siap dipanggil: aktif, provider aktif, dan **mendukung task**.
/// Inilah satu-satunya jalur untuk memilih model — mencegah "termurah" memilih
/// model yang tidak kapabel (FR-03.4).
pub fn model_for_task(
    conn: &Connection,
    model_id: &str,
    task: &str,
) -> Result<(ProviderRow, ModelRow), StoreError> {
    let model = get_model(conn, model_id)?;
    if !model.is_enabled {
        return Err(StoreError::ModelDisabled(model_id.into()));
    }
    if !model.tasks.iter().any(|t| t == task) {
        return Err(StoreError::TaskNotSupported {
            model: model_id.into(),
            task: task.into(),
        });
    }
    let provider = get_provider(conn, &model.provider_id)?;
    if !provider.is_enabled {
        return Err(StoreError::ProviderDisabled(provider.id));
    }
    if provider.auth_ref.is_none() {
        return Err(StoreError::Invalid(format!(
            "provider {} belum punya auth_ref",
            provider.id
        )));
    }
    Ok((provider, model))
}

/// Resolusi mapping `task_model`: scope proyek menang atas workspace.
pub fn resolve_task_model(
    conn: &Connection,
    workspace_id: &str,
    project_id: Option<&str>,
    task: &str,
) -> Result<Option<String>, StoreError> {
    if let Some(pid) = project_id {
        let found: Option<String> = conn
            .query_row(
                "SELECT model_id FROM task_model
                 WHERE scope_type='project' AND scope_id=?1 AND task=?2 AND is_active=1",
                params![pid, task],
                |r| r.get(0),
            )
            .optional()?;
        if found.is_some() {
            return Ok(found);
        }
    }
    Ok(conn
        .query_row(
            "SELECT model_id FROM task_model
             WHERE scope_type='workspace' AND scope_id=?1 AND task=?2 AND is_active=1",
            params![workspace_id, task],
            |r| r.get(0),
        )
        .optional()?)
}

/// Simpan override mapping untuk satu scope. Tidak menyentuh scope lain
/// (FR-03.2: override proyek tidak mengubah workspace).
pub fn set_task_model(
    conn: &Connection,
    scope_type: &str,
    scope_id: &str,
    task: &str,
    model_id: &str,
    fallback: Option<&str>,
) -> Result<(), StoreError> {
    if !matches!(scope_type, "workspace" | "project") {
        return Err(StoreError::Invalid(format!("scope_type: {scope_type}")));
    }
    // Model harus ada & mendukung task; mapping yang menunjuk model buta
    // adalah bug yang lebih baik ditolak di sini.
    let m = get_model(conn, model_id)?;
    if !m.tasks.iter().any(|t| t == task) {
        return Err(StoreError::TaskNotSupported {
            model: model_id.into(),
            task: task.into(),
        });
    }
    if let Some(fb) = fallback {
        let f = get_model(conn, fb)?;
        if !f.tasks.iter().any(|t| t == task) {
            return Err(StoreError::TaskNotSupported {
                model: fb.into(),
                task: task.into(),
            });
        }
    }
    conn.execute(
        "INSERT INTO task_model (scope_type, scope_id, task, model_id, fallback_model_id, is_active)
         VALUES (?1, ?2, ?3, ?4, ?5, 1)
         ON CONFLICT(scope_type, scope_id, task)
         DO UPDATE SET model_id=excluded.model_id, fallback_model_id=excluded.fallback_model_id,
                       is_active=1, updated_at=strftime('%Y-%m-%dT%H:%M:%fZ','now')",
        params![scope_type, scope_id, task, model_id, fallback],
    )?;
    Ok(())
}

/// Semua model aktif beserta task-nya (untuk pemilihan termurah).
pub fn active_candidates(conn: &Connection) -> Result<Vec<(ModelCandidate, String)>, StoreError> {
    let mut st = conn.prepare(
        "SELECT m.id, m.tasks_json, m.pricing_unit, m.price_json
         FROM model m JOIN provider p ON p.id = m.provider_id
         WHERE m.is_enabled = 1 AND p.is_enabled = 1 AND m.pricing_unit IS NOT NULL",
    )?;
    let rows = st.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, Option<String>>(2)?,
            r.get::<_, String>(3)?,
        ))
    })?;
    let mut out = Vec::new();
    for row in rows {
        let (id, tasks_json, unit, price_json) = row?;
        let tasks: Vec<String> = serde_json::from_str(&tasks_json).unwrap_or_default();
        let entry = PriceEntry::from_row(&id, unit.as_deref().unwrap_or_default(), &price_json)?;
        out.push((
            ModelCandidate {
                entry,
                tasks: tasks.clone(),
            },
            id,
        ));
    }
    Ok(out)
}

/// Tulis satu baris ledger. Append-only: tidak ada UPDATE di modul ini.
pub fn insert_ledger(
    conn: &Connection,
    workspace_id: Option<&str>,
    project_id: Option<&str>,
    job_id: Option<&str>,
    provider_id: Option<&str>,
    entry: &LedgerEntry,
) -> Result<String, StoreError> {
    if entry.qty <= 0.0 || !entry.qty.is_finite() || entry.amount_usd < 0.0 {
        return Err(StoreError::Invalid(format!(
            "ledger qty/amount tidak valid: {} / {}",
            entry.qty, entry.amount_usd
        )));
    }
    let status = match entry.status {
        LedgerStatus::Ok => "ok",
        LedgerStatus::Error => "error",
        LedgerStatus::Cancelled => "cancelled",
    };
    // Id unik & deterministik terhadap isi + waktu: hash, bukan uuid acak,
    // supaya duplikat (retry) menghasilkan id berbeda tetapi bisa diaudit.
    let seed = format!(
        "{}|{}|{}|{}|{}|{}|{}",
        workspace_id.unwrap_or(""),
        project_id.unwrap_or(""),
        entry.task,
        entry.model_id,
        entry.qty,
        entry.amount_usd,
        now_fragment()
    );
    let id = format!("cl_{}", &crate::sha256_hex(seed.as_bytes())[..26]);
    conn.execute(
        "INSERT INTO cost_ledger
           (id, workspace_id, project_id, job_id, provider_id, model_id, task, unit, qty, price_snapshot, amount_usd, status)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12)",
        params![
            id, workspace_id, project_id, job_id, provider_id, entry.model_id, entry.task,
            entry.unit, entry.qty, entry.price_snapshot, entry.amount_usd, status
        ],
    )?;
    Ok(id)
}

/// Total biaya per proyek dari ledger (CST-03: dashboard = jumlah ledger).
pub fn total_for_project(conn: &Connection, project_id: &str) -> Result<f64, StoreError> {
    let v: Option<f64> = conn.query_row(
        "SELECT SUM(amount_usd) FROM cost_ledger WHERE project_id = ?1 AND status = 'ok'",
        [project_id],
        |r| r.get(0),
    )?;
    Ok(v.unwrap_or(0.0))
}

fn now_fragment() -> String {
    // Waktu nyata hanya dipakai untuk id unik, bukan perhitungan biaya.
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos().to_string())
        .unwrap_or_default()
}
