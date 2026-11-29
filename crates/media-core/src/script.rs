//! Pipeline script & approval gate (ADR-008, INV-01/INV-05, DATABASE.md §2.2).
//!
//! Mesin status `script.status`:
//!
//! ```text
//! draft ─► generated ─► edited ─► approved
//!   │          │           │         │
//!   └──────────┴───────────┴────────► rejected
//!               approved ──(konten berubah / hash beda)──► edited
//! ```
//!
//! Aturan yang ditegakkan di sini (bukan di UI):
//! - `script.update` yang mengubah `content_json` menulis **versi baru**
//!   (`version+1`), tidak menimpa (FR-05.3).
//! - `approve` mencatat `approved_hash = sha256(canonical(content_json))` +
//!   waktu; hanya boleh dari `generated`/`edited`.
//! - Setiap perubahan konten setelah approval menurunkan versi yang sedang
//!   di-approve menjadi `edited` dan membuang `approved_hash` (INV-05).
//! - Template approval **tidak pernah diwariskan**: impor dari library selalu
//!   masuk sebagai `edited` (INV-08).
//! - `render_allowed` menuntut status `approved` DAN hash konten terbaru sama
//!   dengan `approved_hash` (INV-01). Beda → `E_APPROVAL_STALE`.

use crate::canon;
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::Value;

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ScriptError {
    #[error("E_APPROVAL_STALE: konten script berubah setelah disetujui")]
    ApprovalStale,
    #[error("E_SCRIPT_NOT_APPROVED: script belum disetujui")]
    NotApproved,
    #[error("transisi status tidak sah: {from} → {to}")]
    InvalidTransition { from: String, to: String },
    #[error("konten tidak valid: {0}")]
    InvalidContent(String),
    #[error("script tidak ditemukan: {0}")]
    NotFound(String),
    #[error("proyek tidak ditemukan: {0}")]
    ProjectNotFound(String),
}

impl From<rusqlite::Error> for ScriptError {
    fn from(e: rusqlite::Error) -> Self {
        ScriptError::InvalidContent(format!("db: {e}"))
    }
}

impl From<canon::CanonError> for ScriptError {
    fn from(e: canon::CanonError) -> Self {
        ScriptError::InvalidContent(e.to_string())
    }
}

/// Validasi bentuk `content_json` sebelum disimpan.
///
/// Bentuk minimum yang diterima (bukan skema penuh — itu di S7):
/// `{"hook": str, "body": [..], "cta": str, "shots": [{"vo": str, "visual_path"?..}]}`.
/// Yang penting di sini: `shots` ada & tiap shot punya `vo` non-kosong, karena
/// render membutuhkan teks per shot (SCR-03).
pub fn validate_content(content: &Value) -> Result<usize, ScriptError> {
    let obj = content
        .as_object()
        .ok_or_else(|| ScriptError::InvalidContent("content_json harus objek".into()))?;
    for key in ["hook", "cta"] {
        match obj.get(key).and_then(|v| v.as_str()) {
            Some(s) if !s.trim().is_empty() => {}
            _ => {
                return Err(ScriptError::InvalidContent(format!(
                    "'{key}' wajib berupa teks"
                )))
            }
        }
    }
    let shots = obj
        .get("shots")
        .and_then(|v| v.as_array())
        .ok_or_else(|| ScriptError::InvalidContent("'shots' wajib array".into()))?;
    if shots.is_empty() {
        return Err(ScriptError::InvalidContent("'shots' kosong".into()));
    }
    if shots.len() > 120 {
        return Err(ScriptError::InvalidContent(format!(
            "{} shot melebihi batas 120",
            shots.len()
        )));
    }
    for (i, s) in shots.iter().enumerate() {
        let vo = s.get("vo").and_then(|v| v.as_str()).unwrap_or("");
        if vo.trim().is_empty() {
            return Err(ScriptError::InvalidContent(format!(
                "shot {i}: 'vo' kosong"
            )));
        }
    }
    Ok(shots.len())
}

/// Versi script terbaru untuk proyek.
#[derive(Debug, Clone, PartialEq)]
pub struct ScriptVersion {
    pub id: String,
    pub version: i64,
    pub status: String,
    pub content_json: String,
    pub approved_hash: Option<String>,
}

pub fn latest(conn: &Connection, project_id: &str) -> Result<Option<ScriptVersion>, ScriptError> {
    Ok(conn
        .query_row(
            "SELECT id, version, status, content_json, approved_hash FROM script
             WHERE project_id = ?1 ORDER BY version DESC LIMIT 1",
            [project_id],
            |r| {
                Ok(ScriptVersion {
                    id: r.get(0)?,
                    version: r.get(1)?,
                    status: r.get(2)?,
                    content_json: r.get(3)?,
                    approved_hash: r.get(4)?,
                })
            },
        )
        .optional()?)
}

/// Simpan script baru (status `generated`). Hanya satu jalur insert.
pub fn insert_generated(
    conn: &Connection,
    project_id: &str,
    content: &Value,
    language: &str,
    model_id: Option<&str>,
    prompt_version: Option<&str>,
) -> Result<ScriptVersion, ScriptError> {
    validate_content(content)?;
    let exists: i64 = conn.query_row(
        "SELECT COUNT(*) FROM project WHERE id = ?1",
        [project_id],
        |r| r.get(0),
    )?;
    if exists == 0 {
        return Err(ScriptError::ProjectNotFound(project_id.into()));
    }
    let next: i64 = conn.query_row(
        "SELECT COALESCE(MAX(version),0)+1 FROM script WHERE project_id = ?1",
        [project_id],
        |r| r.get(0),
    )?;
    let hash = canon::approved_content_hash(content)?;
    // ID harus unik per baris, bukan per konten: dua proyek boleh punya script
    // dengan isi identik (mis. template yang sama), dan hash konten saja akan
    // menabrak PRIMARY KEY. Proyek + versi + hash menjamin unik tanpa membuang
    // informasi bahwa isinya sama.
    let id = format!(
        "scr_{}",
        &crate::sha256_hex(format!("{project_id}|{next}|{hash}").as_bytes())[..20]
    );
    let canonical = canon::canonicalize(&canon::normalize_value(content))?;
    conn.execute(
        "INSERT INTO script (id, project_id, version, status, language, content_md, content_json,
                             generated_by_model_id, prompt_version)
         VALUES (?1,?2,?3,'generated',?4,?5,?6,?7,?8)",
        params![
            id,
            project_id,
            next,
            language,
            markdown_of(content),
            canonical,
            model_id,
            prompt_version
        ],
    )?;
    Ok(ScriptVersion {
        id,
        version: next,
        status: "generated".into(),
        content_json: canonical,
        approved_hash: None,
    })
}

/// Edit konten → **versi baru** (FR-05.3). Versi lama tidak diubah.
///
/// Bila versi lama berstatus `approved`, versi baru masuk `edited` dan approval
/// lama **tidak** ikut (INV-05/INV-08).
pub fn update_content(
    conn: &Connection,
    project_id: &str,
    content: &Value,
) -> Result<ScriptVersion, ScriptError> {
    validate_content(content)?;
    let prev = latest(conn, project_id)?.ok_or_else(|| ScriptError::NotFound(project_id.into()))?;
    let hash = canon::approved_content_hash(content)?;
    let canonical = canon::canonicalize(&canon::normalize_value(content))?;
    // Bila isi identik, tidak ada yang perlu ditulis (dan approval tetap sah).
    if prev.content_json == canonical {
        return Ok(prev);
    }
    let next = prev.version + 1;
    // Sama seperti `insert_generated`: unik per proyek+versi+hash, bukan per hash.
    let id = format!(
        "scr_{}",
        &crate::sha256_hex(format!("{project_id}|{next}|{hash}").as_bytes())[..20]
    );
    conn.execute(
        "INSERT INTO script (id, project_id, version, status, language, content_md, content_json)
         SELECT ?1, ?2, ?3, 'edited', language, ?4, ?5 FROM script WHERE id = ?6",
        params![
            id,
            project_id,
            next,
            markdown_of(content),
            canonical,
            prev.id
        ],
    )?;
    Ok(ScriptVersion {
        id,
        version: next,
        status: "edited".into(),
        content_json: canonical,
        approved_hash: None,
    })
}

/// Approve versi terbaru. Menolak bila status belum bisa di-approve.
pub fn approve(conn: &Connection, project_id: &str) -> Result<ScriptVersion, ScriptError> {
    let cur = latest(conn, project_id)?.ok_or_else(|| ScriptError::NotFound(project_id.into()))?;
    if !matches!(cur.status.as_str(), "generated" | "edited") {
        return Err(ScriptError::InvalidTransition {
            from: cur.status,
            to: "approved".into(),
        });
    }
    let v: Value = serde_json::from_str(&cur.content_json)
        .map_err(|e| ScriptError::InvalidContent(e.to_string()))?;
    let hash = canon::approved_content_hash(&v)?;
    conn.execute(
        "UPDATE script SET status='approved', approved_hash=?1,
                approved_at=strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id=?2",
        params![hash, cur.id],
    )?;
    Ok(ScriptVersion {
        status: "approved".into(),
        approved_hash: Some(hash),
        ..cur
    })
}

/// Tolak versi terbaru (dari status apa pun kecuali approved yang sudah final).
pub fn reject(conn: &Connection, project_id: &str) -> Result<ScriptVersion, ScriptError> {
    let cur = latest(conn, project_id)?.ok_or_else(|| ScriptError::NotFound(project_id.into()))?;
    if cur.status == "approved" {
        // Penolakan terhadap versi approved harus lewat edit (konten berubah),
        // supaya jejak approval lama tetap bisa diaudit sebagai stale.
        return Err(ScriptError::InvalidTransition {
            from: cur.status,
            to: "rejected".into(),
        });
    }
    conn.execute("UPDATE script SET status='rejected' WHERE id=?1", [&cur.id])?;
    Ok(ScriptVersion {
        status: "rejected".into(),
        ..cur
    })
}

/// Boleh render? (INV-01) — status `approved` DAN hash konten == approved_hash.
pub fn render_gate(conn: &Connection, project_id: &str) -> Result<String, ScriptError> {
    let cur = latest(conn, project_id)?.ok_or(ScriptError::NotApproved)?;
    if cur.status != "approved" {
        return Err(ScriptError::NotApproved);
    }
    let approved = cur.approved_hash.clone().ok_or(ScriptError::NotApproved)?;
    let v: Value = serde_json::from_str(&cur.content_json)
        .map_err(|e| ScriptError::InvalidContent(e.to_string()))?;
    let now = canon::approved_content_hash(&v)?;
    if now != approved {
        // Pertahanan berlapis: DB seharusnya sudah menurunkan status saat
        // konten berubah, tetapi hash tetap diperiksa di sini (belt and braces).
        return Err(ScriptError::ApprovalStale);
    }
    Ok(approved)
}

/// Impor dari library: selalu `edited`, approval tidak diwarisi (INV-08).
pub fn import_from_library(
    conn: &Connection,
    project_id: &str,
    library_content: &Value,
) -> Result<ScriptVersion, ScriptError> {
    let v = update_or_seed(conn, project_id, library_content)?;
    conn.execute(
        "UPDATE script SET status='edited', approved_hash=NULL, approved_at=NULL WHERE id=?1",
        [&v.id],
    )?;
    Ok(ScriptVersion {
        status: "edited".into(),
        approved_hash: None,
        ..v
    })
}

/// Nama eksplisit untuk impor library (dipakai uji & jalur sadar).
pub fn script_import_probe(
    conn: &Connection,
    project_id: &str,
    content: &Value,
) -> Result<ScriptVersion, ScriptError> {
    import_from_library(conn, project_id, content)
}

fn update_or_seed(
    conn: &Connection,
    project_id: &str,
    content: &Value,
) -> Result<ScriptVersion, ScriptError> {
    match latest(conn, project_id)? {
        Some(_) => update_content(conn, project_id, content),
        None => insert_generated(conn, project_id, content, "id-ID", None, None),
    }
}

fn markdown_of(content: &Value) -> String {
    let h = content.get("hook").and_then(|v| v.as_str()).unwrap_or("");
    let c = content.get("cta").and_then(|v| v.as_str()).unwrap_or("");
    let mut md = format!("## Hook\n{h}\n\n## Body\n");
    if let Some(shots) = content.get("shots").and_then(|v| v.as_array()) {
        for (i, s) in shots.iter().enumerate() {
            md.push_str(&format!(
                "{}. {}\n",
                i + 1,
                s.get("vo").and_then(|v| v.as_str()).unwrap_or("")
            ));
        }
    }
    md.push_str(&format!("\n## CTA\n{c}\n"));
    md
}
