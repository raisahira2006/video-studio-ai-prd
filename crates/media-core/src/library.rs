//! LIB-01..10 — Library resep & script (FR-12).
//!
//! Aturan yang dijaga, semuanya berasal dari QA.md FR-12:
//!
//! - **Resep menyimpan konfigurasi, bukan rahasia** (LIB-01): plan model &
//!   template, tanpa API key dan tanpa media. Ada uji yang memindai isi
//!   `config_json` untuk pola kunci.
//! - **Script masuk library dengan metadata turunan** (LIB-02): `word_count`
//!   dihitung dari teks nyata, `est_duration_s` dari panjang bicara — bukan
//!   angka karangan.
//! - **Apply resep** (LIB-03): proyek baru selalu mulai `idea`; model & template
//!   terisi dari resep.
//! - **Apply script** (LIB-04): masuk sebagai `edited` dengan
//!   `approvalRequired = true` — approval proyek sumber TIDAK ikut. Edit di
//!   proyek tidak memengaruhi library (salinan, bukan rujukan).
//! - **Update script** (LIB-05): `version+1` dan entri riwayat bertambah.
//! - **Hapus script** (LIB-06): riwayat terhapus lewat CASCADE, proyek tetap.
//! - **Arsip resep** (LIB-07): tersembunyi dari pemilih, data tetap; menghapus
//!   resep memutus `project.recipe_id` (FK `ON DELETE SET NULL`).
//! - **Pencarian** (LIB-08): kategori/bahasa/tag + isi script.
//! - **Pemakaian** (LIB-09): `use_count` & `last_used_at` naik tiap apply.
//! - **Nama duplikat** (LIB-10): `E_LIB_NAME_DUP` + saran, tidak menimpa.

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum LibraryError {
    #[error("E_LIB_NAME_DUP: nama '{name}' sudah dipakai (saran: '{suggestion}')")]
    NameDup { name: String, suggestion: String },
    #[error("E_LIB_NOT_FOUND: {0}")]
    NotFound(String),
    #[error("E_LIB_SCRIPT_INVALID: {0}")]
    ScriptInvalid(String),
    #[error("sqlite: {0}")]
    Sqlite(String),
}

impl From<rusqlite::Error> for LibraryError {
    fn from(e: rusqlite::Error) -> Self {
        LibraryError::Sqlite(e.to_string())
    }
}

/// Karakter per detik untuk memperkirakan durasi bicara bahasa Indonesia
/// (≈ 2,5–3 kata/detik di kecepatan narasi). Dinyatakan sebagai konstanta agar
/// bukan angka ajaib, dan dipakai konsisten.
pub const CHARS_PER_SECOND: f64 = 15.0;

/// LIB-02: hitung kata & perkiraan durasi dari teks narasi.
pub fn script_stats(text: &str) -> (i64, i64) {
    let words = text
        .split_whitespace()
        .filter(|w| w.chars().any(|c| c.is_alphanumeric()))
        .count() as i64;
    let chars = text.chars().filter(|c| !c.is_whitespace()).count() as f64;
    // Minimum 1 detik agar script pendek tidak menghasilkan 0 (durasi 0 tidak bisa
    // dipakai timeline).
    let est = ((chars / CHARS_PER_SECOND).ceil() as i64).max(1);
    (words, est)
}

/// Teks narasi dari `content_json` script (`hook` + `shots[].vo` + `cta`).
pub fn narration_text(content: &serde_json::Value) -> String {
    let mut parts: Vec<String> = Vec::new();
    if let Some(h) = content.get("hook").and_then(|v| v.as_str()) {
        parts.push(h.to_string());
    }
    if let Some(shots) = content.get("shots").and_then(|v| v.as_array()) {
        for s in shots {
            if let Some(vo) = s.get("vo").and_then(|v| v.as_str()) {
                parts.push(vo.to_string());
            }
        }
    }
    if let Some(c) = content.get("cta").and_then(|v| v.as_str()) {
        parts.push(c.to_string());
    }
    parts.join(" ")
}

// ----------------------------------------------------------------- resep

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecipeRow {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub category_id: Option<String>,
    pub config_json: String,
    pub use_count: i64,
    pub last_used_at: Option<String>,
    pub archived: bool,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RecipeConfig {
    /// Model per task (script/tts/video/...) — id saja, tanpa kredensial.
    #[serde(default)]
    pub model_ids: std::collections::BTreeMap<String, String>,
    #[serde(default)]
    pub template_id: Option<String>,
    #[serde(default)]
    pub notes: Vec<String>,
}

/// Pola yang menandakan kunci API ikut tersimpan — harus ditolak.
const SECRET_MARKERS: &[&str] = &[
    "sk-",
    "api_key",
    "apikey",
    "authorization",
    "bearer ",
    "x-api-key",
];

fn contains_secret(s: &str) -> bool {
    let l = s.to_lowercase();
    SECRET_MARKERS.iter().any(|m| l.contains(m))
}

fn suggestion_for(
    conn: &Connection,
    table: &str,
    workspace_id: &str,
    name: &str,
) -> Result<String, LibraryError> {
    for n in 2..100 {
        let cand = format!("{name} ({n})");
        let exists: i64 = conn.query_row(
            &format!(
                "SELECT COUNT(*) FROM {table} WHERE COALESCE(workspace_id,'') = ?1 AND name = ?2"
            ),
            params![workspace_id, cand],
            |r| r.get(0),
        )?;
        if exists == 0 {
            return Ok(cand);
        }
    }
    Ok(format!("{name} (baru)"))
}

/// LIB-01: simpan resep dari konfigurasi proyek.
pub fn save_recipe(
    conn: &Connection,
    id: &str,
    workspace_id: Option<&str>,
    name: &str,
    description: Option<&str>,
    category_id: Option<&str>,
    config: &RecipeConfig,
) -> Result<String, LibraryError> {
    if name.trim().is_empty() {
        return Err(LibraryError::ScriptInvalid("nama resep kosong".into()));
    }
    let config_json =
        serde_json::to_string(config).map_err(|e| LibraryError::ScriptInvalid(e.to_string()))?;
    // LIB-01: konfigurasi tidak boleh memuat kredensial.
    if contains_secret(&config_json) {
        return Err(LibraryError::ScriptInvalid(
            "resep memuat nilai mirip kredensial; resep hanya menyimpan id model, bukan kunci"
                .into(),
        ));
    }
    let dup: i64 = conn.query_row(
        "SELECT COUNT(*) FROM pipeline_recipe WHERE COALESCE(workspace_id,'') = COALESCE(?1,'') AND name = ?2",
        params![workspace_id, name],
        |r| r.get(0),
    )?;
    if dup > 0 {
        let ws = workspace_id.unwrap_or("");
        return Err(LibraryError::NameDup {
            name: name.to_string(),
            suggestion: suggestion_for(conn, "pipeline_recipe", ws, name)?,
        });
    }
    conn.execute(
        "INSERT INTO pipeline_recipe (id, workspace_id, name, description, category_id, config_json)
         VALUES (?1,?2,?3,?4,?5,?6)",
        params![id, workspace_id, name.trim(), description, category_id, config_json],
    )?;
    Ok(id.to_string())
}

/// LIB-03: terapkan resep → proyek baru pada stage `idea`.
pub fn apply_recipe(
    conn: &Connection,
    recipe_id: &str,
    project_id: &str,
    workspace_id: &str,
    title: &str,
) -> Result<(), LibraryError> {
    let (config_json, category_id): (String, Option<String>) = conn
        .query_row(
            "SELECT config_json, category_id FROM pipeline_recipe WHERE id = ?1 AND archived_at IS NULL",
            [recipe_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?
        .ok_or_else(|| LibraryError::NotFound(recipe_id.into()))?;
    let cfg: RecipeConfig = serde_json::from_str(&config_json)
        .map_err(|e| LibraryError::ScriptInvalid(e.to_string()))?;

    conn.execute(
        "INSERT INTO project (id, workspace_id, title, category_id, template_id, recipe_id)
         VALUES (?1, ?2, ?3, COALESCE(?4,'short'), ?5, ?6)",
        params![
            project_id,
            workspace_id,
            title,
            category_id,
            cfg.template_id,
            recipe_id
        ],
    )?;
    // Task model proyek disalin dari resep (model per task).
    for (task, model_id) in &cfg.model_ids {
        conn.execute(
            "INSERT INTO task_model (scope_type, scope_id, task, model_id) VALUES ('project', ?1, ?2, ?3)
             ON CONFLICT(scope_type, scope_id, task) DO UPDATE SET model_id = excluded.model_id",
            params![project_id, task, model_id],
        )?;
    }
    conn.execute(
        "UPDATE pipeline_recipe SET use_count = use_count + 1,
                last_used_at = strftime('%Y-%m-%dT%H:%M:%fZ','now')
         WHERE id = ?1",
        [recipe_id],
    )?;
    conn.execute(
        "INSERT INTO library_usage (id, item_type, item_id, project_id) VALUES (?1,'recipe',?2,?3)",
        params![
            format!("lu_{project_id}_{recipe_id}"),
            recipe_id,
            project_id
        ],
    )?;
    Ok(())
}

/// LIB-07: hapus resep (arsip = sembunyikan, hapus = putus referensi proyek).
pub fn archive_recipe(
    conn: &Connection,
    recipe_id: &str,
    archived: bool,
) -> Result<(), LibraryError> {
    let n = conn.execute(
        "UPDATE pipeline_recipe SET archived_at = CASE WHEN ?2 = 1 THEN strftime('%Y-%m-%dT%H:%M:%fZ','now') ELSE NULL END
         WHERE id = ?1",
        params![recipe_id, archived as i64],
    )?;
    if n == 0 {
        return Err(LibraryError::NotFound(recipe_id.into()));
    }
    Ok(())
}

/// `project.recipe_id` harus menjadi NULL setelah resep dihapus (FK SET NULL).
pub fn delete_recipe(conn: &Connection, recipe_id: &str) -> Result<(), LibraryError> {
    let n = conn.execute("DELETE FROM pipeline_recipe WHERE id = ?1", [recipe_id])?;
    if n == 0 {
        return Err(LibraryError::NotFound(recipe_id.into()));
    }
    Ok(())
}

/// Pilihan resep untuk UI: arsip tidak muncul (LIB-07).
pub fn list_recipes(conn: &Connection, workspace_id: &str) -> Result<Vec<RecipeRow>, LibraryError> {
    let mut st = conn.prepare(
        "SELECT id, name, description, category_id, config_json, use_count, last_used_at, archived_at
         FROM pipeline_recipe
         WHERE COALESCE(workspace_id,'') = ?1 AND archived_at IS NULL
         ORDER BY use_count DESC, name",
    )?;
    let rows = st.query_map([workspace_id], |r| {
        Ok(RecipeRow {
            id: r.get(0)?,
            name: r.get(1)?,
            description: r.get(2)?,
            category_id: r.get(3)?,
            config_json: r.get(4)?,
            use_count: r.get(5)?,
            last_used_at: r.get(6)?,
            archived: r.get::<_, Option<String>>(7)?.is_some(),
        })
    })?;
    Ok(rows.filter_map(|r| r.ok()).collect())
}

// ----------------------------------------------------------------- script

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryScript {
    pub id: String,
    pub name: String,
    pub category_id: Option<String>,
    pub language: String,
    pub version: i64,
    pub word_count: i64,
    pub est_duration_s: i64,
    pub tags: Vec<String>,
    pub use_count: i64,
    pub content_json: String,
}

/// Argumen `save_script` (dikumpulkan agar tidak 9 parameter posisional).
pub struct NewLibraryScript<'a> {
    pub id: &'a str,
    pub workspace_id: Option<&'a str>,
    pub name: &'a str,
    pub content: &'a serde_json::Value,
    pub category_id: Option<&'a str>,
    pub language: &'a str,
    pub tags: &'a [String],
    /// (project_id, script_id) asal, bila disalin dari proyek.
    pub source: Option<(&'a str, &'a str)>,
}

/// LIB-02: simpan script (dari proyek atau baru) ke library.
pub fn save_script(conn: &Connection, input: &NewLibraryScript) -> Result<String, LibraryError> {
    let NewLibraryScript {
        id,
        workspace_id,
        name,
        content,
        category_id,
        language,
        tags,
        source,
    } = *input;
    // Validasi memakai aturan script yang sama dengan render (satu kebenaran).
    crate::script::validate_content(content)
        .map_err(|e| LibraryError::ScriptInvalid(e.to_string()))?;
    let dup: i64 = conn.query_row(
        "SELECT COUNT(*) FROM script_library WHERE COALESCE(workspace_id,'') = COALESCE(?1,'') AND name = ?2",
        params![workspace_id, name],
        |r| r.get(0),
    )?;
    if dup > 0 {
        let ws = workspace_id.unwrap_or("");
        return Err(LibraryError::NameDup {
            name: name.to_string(),
            suggestion: suggestion_for(conn, "script_library", ws, name)?,
        });
    }
    let text = narration_text(content);
    let (words, est) = script_stats(&text);
    let canonical = crate::canon::canonicalize(&crate::canon::normalize_value(content))
        .map_err(|e| LibraryError::ScriptInvalid(e.to_string()))?;
    let hash = crate::sha256_hex(canonical.as_bytes());
    conn.execute(
        "INSERT INTO script_library
           (id, workspace_id, name, category_id, language, content_md, content_json,
            est_duration_s, word_count, tags_json, source_project_id, source_script_id)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12)",
        params![
            id,
            workspace_id,
            name.trim(),
            category_id,
            language,
            text,
            canonical,
            est,
            words,
            serde_json::to_string(tags).unwrap_or_else(|_| "[]".into()),
            source.map(|s| s.0),
            source.map(|s| s.1)
        ],
    )?;
    conn.execute(
        "INSERT INTO script_library_version (id, library_id, version, content_json, content_hash, note)
         VALUES (?1, ?2, 1, ?3, ?4, 'awal')",
        params![format!("{id}_v1"), id, canonical, hash],
    )?;
    Ok(id.to_string())
}

/// LIB-05: perbarui script di library → versi+1 + entri riwayat.
pub fn update_script(
    conn: &Connection,
    library_id: &str,
    content: &serde_json::Value,
    note: &str,
) -> Result<i64, LibraryError> {
    crate::script::validate_content(content)
        .map_err(|e| LibraryError::ScriptInvalid(e.to_string()))?;
    let current: i64 = conn
        .query_row(
            "SELECT version FROM script_library WHERE id = ?1 AND deleted_at IS NULL",
            [library_id],
            |r| r.get(0),
        )
        .optional()?
        .ok_or_else(|| LibraryError::NotFound(library_id.into()))?;
    let next = current + 1;
    let text = narration_text(content);
    let (words, est) = script_stats(&text);
    let canonical = crate::canon::canonicalize(&crate::canon::normalize_value(content))
        .map_err(|e| LibraryError::ScriptInvalid(e.to_string()))?;
    let hash = crate::sha256_hex(canonical.as_bytes());
    conn.execute(
        "UPDATE script_library SET version = ?2, content_json = ?3, content_md = ?4,
                word_count = ?5, est_duration_s = ?6,
                updated_at = strftime('%Y-%m-%dT%H:%M:%fZ','now')
         WHERE id = ?1",
        params![library_id, next, canonical, text, words, est],
    )?;
    conn.execute(
        "INSERT INTO script_library_version (id, library_id, version, content_json, content_hash, note)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![format!("{library_id}_v{next}"), library_id, next, canonical, hash, note],
    )?;
    Ok(next)
}

/// LIB-04: terapkan script library ke proyek sebagai versi baru `edited`.
///
/// Mengembalikan id versi script proyek. Approval tidak ikut (approvalRequired).
pub fn apply_script(
    conn: &Connection,
    library_id: &str,
    project_id: &str,
) -> Result<String, LibraryError> {
    let content_json: String = conn
        .query_row(
            "SELECT content_json FROM script_library WHERE id = ?1 AND deleted_at IS NULL",
            [library_id],
            |r| r.get(0),
        )
        .optional()?
        .ok_or_else(|| LibraryError::NotFound(library_id.into()))?;
    let content: serde_json::Value = serde_json::from_str(&content_json)
        .map_err(|e| LibraryError::ScriptInvalid(e.to_string()))?;

    let version =
        crate::script::insert_generated(conn, project_id, &content, "id-ID", None, Some("library"))
            .map_err(|e| LibraryError::ScriptInvalid(e.to_string()))?;
    // Status versi baru = edited + tanpa approved_hash → approvalRequired.
    conn.execute(
        "UPDATE script SET status = 'edited', approved_hash = NULL, approved_at = NULL WHERE id = ?1",
        [&version.id],
    )?;
    conn.execute(
        "UPDATE script_library SET use_count = use_count + 1,
                last_used_at = strftime('%Y-%m-%dT%H:%M:%fZ','now')
         WHERE id = ?1",
        [library_id],
    )?;
    conn.execute(
        "INSERT INTO library_usage (id, item_type, item_id, project_id) VALUES (?1,'script',?2,?3)",
        params![
            format!("lu_{project_id}_{library_id}"),
            library_id,
            project_id
        ],
    )?;
    Ok(version.id)
}

/// LIB-06: hapus script library; riwayat ikut terhapus (CASCADE), proyek tetap.
pub fn delete_script(conn: &Connection, library_id: &str) -> Result<(), LibraryError> {
    let n = conn.execute("DELETE FROM script_library WHERE id = ?1", [library_id])?;
    if n == 0 {
        return Err(LibraryError::NotFound(library_id.into()));
    }
    Ok(())
}

#[derive(Debug, Clone, Default)]
pub struct ScriptFilter {
    pub category_id: Option<String>,
    pub language: Option<String>,
    pub tag: Option<String>,
    pub query: Option<String>,
}

/// LIB-08: filter & pencarian isi script.
pub fn search_scripts(
    conn: &Connection,
    filter: &ScriptFilter,
    limit: u32,
) -> Result<Vec<LibraryScript>, LibraryError> {
    let mut st = conn.prepare(
        "SELECT id, name, category_id, language, version, word_count, est_duration_s, tags_json, use_count, content_json
         FROM script_library
         WHERE deleted_at IS NULL AND status = 'active'
           AND (?1 IS NULL OR category_id = ?1)
           AND (?2 IS NULL OR language = ?2)
           AND (?3 IS NULL OR tags_json LIKE '%\"' || ?3 || '\"%')
           AND (?4 IS NULL OR name LIKE '%' || ?4 || '%' OR content_md LIKE '%' || ?4 || '%' OR content_json LIKE '%' || ?4 || '%')
         ORDER BY use_count DESC, name
         LIMIT ?5",
    )?;
    let rows = st.query_map(
        params![
            filter.category_id,
            filter.language,
            filter.tag,
            filter.query,
            limit as i64
        ],
        |r| {
            Ok(LibraryScript {
                id: r.get(0)?,
                name: r.get(1)?,
                category_id: r.get(2)?,
                language: r.get(3)?,
                version: r.get(4)?,
                word_count: r.get(5)?,
                est_duration_s: r.get(6)?,
                tags: serde_json::from_str(&r.get::<_, String>(7)?).unwrap_or_default(),
                use_count: r.get(8)?,
                content_json: r.get(9)?,
            })
        },
    )?;
    Ok(rows.filter_map(|r| r.ok()).collect())
}

/// Jumlah versi riwayat (untuk uji LIB-05/06).
pub fn version_count(conn: &Connection, library_id: &str) -> Result<i64, LibraryError> {
    Ok(conn.query_row(
        "SELECT COUNT(*) FROM script_library_version WHERE library_id = ?1",
        [library_id],
        |r| r.get(0),
    )?)
}
