//! Command IPC fitur (S6–S12) — jembatan tipis antara webview dan `media-core`.
//!
//! Aturan yang dijaga (sama seperti S0):
//!
//! - **Satu pembaca `AppState`**: semua command mengambil koneksi lewat
//!   `with_db`, tidak membuka DB sendiri.
//! - **Tidak ada `unwrap` pada data pengguna**: kegagalan menjadi `Err(String)`
//!   yang ditampilkan UI.
//! - **Validasi di batas**: input yang berbentuk nama kolom/enum divalidasi di
//!   `media-core` (mis. `E_METRIC_UNKNOWN`), bukan hanya di UI.
//! - **Tidak ada path dari webview**: root library diambil dari AppDataDir, bukan
//!   dari argumen. Itu batas keamanan, bukan preferensi.
//!
//! Cakupan sengaja datar (satu payload JSON per command) agar kontrak TS bisa
//! dicerminkan sederhana dan uji end-to-end di proses nyata bisa memanggil ikut
//! urutan nyata.

use crate::state::AppState;
use media_core::{
    adaptive, assets, compliance, export, install, library, packs, queue, scene, script, stage,
};
use rusqlite::OptionalExtension;
use serde::Serialize;
use tauri::{Manager, State};

/// Bungkus akses DB: satu tempat untuk mengunci & melaporkan "DB belum siap".
/// Baris `fact_claim` untuk precheck scene.
type FactRowTuple = (
    String,
    String,
    String,
    Option<String>,
    Option<String>,
    String,
);

fn with_db<T, F>(state: &State<'_, AppState>, f: F) -> Result<T, String>
where
    F: FnOnce(&mut rusqlite::Connection) -> Result<T, String>,
{
    let mut guard = state
        .db
        .lock()
        .map_err(|_| "E_DB_LOCKED: state rusak".to_string())?;
    let conn = guard.as_mut().ok_or_else(|| {
        let msg = state
            .status
            .lock()
            .ok()
            .and_then(|s| s.as_ref().and_then(|r| r.as_ref().err().cloned()))
            .unwrap_or_else(|| "database belum dibuka".into());
        format!("E_DB_UNAVAILABLE: {msg}")
    })?;
    f(conn)
}

fn root_library<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
) -> Result<std::path::PathBuf, String> {
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let root = dir.join("library");
    std::fs::create_dir_all(&root).map_err(|e| e.to_string())?;
    Ok(root)
}

// ------------------------------------------------------------------ workspace

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceRow {
    pub id: String,
    pub name: String,
    pub slug: String,
}

#[tauri::command]
pub fn workspace_list(state: State<'_, AppState>) -> Result<Vec<WorkspaceRow>, String> {
    workspace_list_for_test(&state)
}

/// Logika murni `workspace_list` (dipakai uji tanpa runtime Tauri).
pub fn workspace_list_for_test(state: &State<'_, AppState>) -> Result<Vec<WorkspaceRow>, String> {
    with_db(state, |conn| {
        let mut st = conn
            .prepare("SELECT id, name, slug FROM workspace ORDER BY created_at, id")
            .map_err(|e| e.to_string())?;
        let rows = st
            .query_map([], |r| {
                Ok(WorkspaceRow {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    slug: r.get(2)?,
                })
            })
            .map_err(|e| e.to_string())?;
        Ok(rows.filter_map(|r| r.ok()).collect())
    })
}

// -------------------------------------------------------------------- project

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewProjectInput {
    pub id: String,
    pub workspace_id: String,
    pub title: String,
    pub category_id: String,
}

#[tauri::command]
pub fn project_create(state: State<'_, AppState>, input: NewProjectInput) -> Result<(), String> {
    with_db(&state, |conn| {
        if input.title.trim().is_empty() {
            return Err("E_TITLE_REQUIRED".into());
        }
        conn.execute(
            "INSERT INTO project (id, workspace_id, title, category_id) VALUES (?1,?2,?3,?4)",
            rusqlite::params![
                input.id,
                input.workspace_id,
                input.title.trim(),
                input.category_id
            ],
        )
        .map_err(|e| format!("E_PROJECT_CREATE: {e}"))?;
        Ok(())
    })
}

#[tauri::command]
pub fn project_board(
    state: State<'_, AppState>,
    workspace_id: String,
) -> Result<Vec<stage::KanbanCard>, String> {
    with_db(&state, |conn| {
        stage::board(conn, &workspace_id).map_err(|e| e.to_string())
    })
}

#[tauri::command]
pub fn project_stage(state: State<'_, AppState>, project_id: String) -> Result<String, String> {
    with_db(&state, |conn| {
        stage::current_stage(conn, &project_id)
            .map(|s| s.as_str().to_string())
            .map_err(|e| e.to_string())
    })
}

#[tauri::command]
pub fn project_next_step(
    state: State<'_, AppState>,
    project_id: String,
) -> Result<serde_json::Value, String> {
    with_db(&state, |conn| {
        let next = stage::next_step(conn, &project_id).map_err(|e| e.to_string())?;
        Ok(match next {
            None => serde_json::json!({ "done": true }),
            Some((to, guard)) => serde_json::json!({
                "done": false,
                "to": to.as_str(),
                "blockedBy": guard.map(|g| g.to_string()),
            }),
        })
    })
}

#[tauri::command]
pub fn project_set_stage(
    state: State<'_, AppState>,
    project_id: String,
    to: String,
) -> Result<String, String> {
    with_db(&state, |conn| {
        let s = stage::Stage::parse(&to).ok_or_else(|| format!("E_STAGE_INVALID: {to}"))?;
        stage::set_stage(conn, &project_id, s)
            .map(|s| s.as_str().to_string())
            .map_err(|e| e.to_string())
    })
}

// --------------------------------------------------------------------- brief

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BriefInput {
    pub id: String,
    pub project_id: String,
    pub topic: String,
    pub audience: Option<String>,
    pub tone: Option<String>,
    pub language: Option<String>,
}

#[tauri::command]
pub fn brief_save(state: State<'_, AppState>, input: BriefInput) -> Result<(), String> {
    with_db(&state, |conn| {
        if input.topic.trim().is_empty() {
            return Err("E_BRIEF_TOPIC_REQUIRED".into());
        }
        conn.execute(
            // Upsert, bukan INSERT: brief hasil AI hampir selalu disimpan dua
            // kali (draf lalu revisi). Dengan INSERT biasa, simpan kedua gagal
            // di primary key dan pengguna melihat E_BRIEF_SAVE yang tidak
            // menjelaskan apa pun.
            "INSERT INTO brief (id, project_id, topic, audience, tone, language)
             VALUES (?1,?2,?3,?4,?5,COALESCE(?6,'id-ID'))
             ON CONFLICT(id) DO UPDATE SET
               topic = excluded.topic,
               audience = excluded.audience,
               tone = excluded.tone,
               language = excluded.language",
            rusqlite::params![
                input.id,
                input.project_id,
                input.topic.trim(),
                input.audience,
                input.tone,
                input.language
            ],
        )
        .map_err(|e| format!("E_BRIEF_SAVE: {e}"))?;
        Ok(())
    })
}

/// Brief terakhir sebuah proyek, atau `None` bila belum ada.
///
/// Tanpa ini, wizard tidak bisa memuat kembali brief yang sudah disimpan
/// setelah aplikasi dibuka ulang — pengguna melihat brief "hilang" padahal
/// barisnya ada di DB.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BriefView {
    pub id: String,
    pub project_id: String,
    pub topic: String,
    pub audience: Option<String>,
    pub tone: Option<String>,
    pub language: String,
    pub key_points_json: String,
}

#[tauri::command]
pub fn brief_get(state: State<'_, AppState>, project_id: String) -> Result<Option<BriefView>, String> {
    with_db(&state, |conn| {
        conn.query_row(
            "SELECT id, project_id, topic, audience, tone, language, key_points_json
             FROM brief WHERE project_id = ?1
             ORDER BY created_at DESC, id LIMIT 1",
            [project_id],
            |r| {
                Ok(BriefView {
                    id: r.get(0)?,
                    project_id: r.get(1)?,
                    topic: r.get(2)?,
                    audience: r.get(3)?,
                    tone: r.get(4)?,
                    language: r.get(5)?,
                    key_points_json: r.get(6)?,
                })
            },
        )
        .optional()
        .map_err(|e| format!("E_BRIEF_GET: {e}"))
    })
}

// -------------------------------------------------------------------- script

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScriptView {
    pub id: String,
    pub version: i64,
    pub status: String,
    pub content_json: String,
    pub approved_hash: Option<String>,
}

#[tauri::command]
pub fn script_latest(
    state: State<'_, AppState>,
    project_id: String,
) -> Result<Option<ScriptView>, String> {
    with_db(&state, |conn| {
        let v = script::latest(conn, &project_id).map_err(|e| e.to_string())?;
        Ok(v.map(|s| ScriptView {
            id: s.id,
            version: s.version,
            status: s.status,
            content_json: s.content_json,
            approved_hash: s.approved_hash,
        }))
    })
}

#[tauri::command]
pub fn script_insert(
    state: State<'_, AppState>,
    project_id: String,
    content: serde_json::Value,
    language: Option<String>,
) -> Result<ScriptView, String> {
    with_db(&state, |conn| {
        let v = script::insert_generated(
            conn,
            &project_id,
            &content,
            language.as_deref().unwrap_or("id-ID"),
            None,
            None,
        )
        .map_err(|e| e.to_string())?;
        Ok(ScriptView {
            id: v.id,
            version: v.version,
            status: v.status,
            content_json: v.content_json,
            approved_hash: v.approved_hash,
        })
    })
}

#[tauri::command]
pub fn script_update(
    state: State<'_, AppState>,
    project_id: String,
    content: serde_json::Value,
) -> Result<ScriptView, String> {
    with_db(&state, |conn| {
        let v = script::update_content(conn, &project_id, &content).map_err(|e| e.to_string())?;
        Ok(ScriptView {
            id: v.id,
            version: v.version,
            status: v.status,
            content_json: v.content_json,
            approved_hash: v.approved_hash,
        })
    })
}

#[tauri::command]
pub fn script_approve(
    state: State<'_, AppState>,
    project_id: String,
) -> Result<Option<String>, String> {
    with_db(&state, |conn| {
        script::approve(conn, &project_id)
            .map(|v| v.approved_hash)
            .map_err(|e| e.to_string())
    })
}

#[tauri::command]
pub fn script_render_gate(
    state: State<'_, AppState>,
    project_id: String,
) -> Result<String, String> {
    with_db(&state, |conn| {
        script::render_gate(conn, &project_id).map_err(|e| e.to_string())
    })
}

// ---------------------------------------------------------------- assets

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportInput {
    pub path: String,
    pub source_kind: Option<String>,
    pub ai_level: Option<u8>,
    pub has_watermark: Option<bool>,
}

#[tauri::command]
pub fn asset_import<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    state: State<'_, AppState>,
    input: ImportInput,
) -> Result<assets::Imported, String> {
    let root = root_library(&app)?;
    with_db(&state, |conn| {
        let mut spec = assets::ImportSpec::upload(&input.path);
        if let Some(k) = input.source_kind {
            spec.source_kind = k;
        }
        if let Some(a) = input.ai_level {
            spec.ai_level = a;
        }
        if let Some(w) = input.has_watermark {
            spec.has_watermark = w;
        }
        assets::import(conn, &root, &spec).map_err(|e| e.to_string())
    })
}

#[tauri::command]
pub fn asset_list(
    state: State<'_, AppState>,
    kind: Option<String>,
    source_kind: Option<String>,
    search: Option<String>,
    limit: Option<u32>,
) -> Result<Vec<assets::AssetRow>, String> {
    with_db(&state, |conn| {
        let f = assets::AssetFilter {
            kind,
            source_kind,
            search,
            ..Default::default()
        };
        assets::list(conn, &f, limit.unwrap_or(100)).map_err(|e| e.to_string())
    })
}

// ---------------------------------------------------------------- compliance

/// Fakta compliance dikirim UI; bentuknya `media_core::compliance::Facts`.
#[tauri::command]
pub fn compliance_evaluate(
    state: State<'_, AppState>,
    ruleset_id: String,
    facts: compliance::Facts,
) -> Result<serde_json::Value, String> {
    with_db(&state, |conn| {
        let rep = compliance::evaluate(conn, &ruleset_id, &facts).map_err(|e| e.to_string())?;
        serde_json::to_value(&rep).map_err(|e| e.to_string())
    })
}

#[tauri::command]
pub fn compliance_rulesets(state: State<'_, AppState>) -> Result<Vec<serde_json::Value>, String> {
    with_db(&state, |conn| {
        let mut st = conn
            .prepare("SELECT id, profile_id, version_label, effective_date, checked_date FROM compliance_ruleset ORDER BY id")
            .map_err(|e| e.to_string())?;
        let rows = st
            .query_map([], |r| {
                Ok(serde_json::json!({
                    "id": r.get::<_, String>(0)?,
                    "profileId": r.get::<_, String>(1)?,
                    "versionLabel": r.get::<_, String>(2)?,
                    "effectiveDate": r.get::<_, String>(3)?,
                    "checkedDate": r.get::<_, String>(4)?,
                }))
            })
            .map_err(|e| e.to_string())?;
        Ok(rows.filter_map(|r| r.ok()).collect())
    })
}

// ------------------------------------------------------------------- render

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RenderStartInput {
    pub job_id: String,
    pub project_id: String,
    pub script_hash: String,
    pub units: Vec<queue::NewUnit>,
}

/// Buat job render (belum mengerjakan). Gate approval dicek sebelum insert.
#[tauri::command]
pub fn render_create(
    state: State<'_, AppState>,
    input: RenderStartInput,
) -> Result<Vec<String>, String> {
    with_db(&state, |conn| {
        queue::assert_script_hash_current_for(conn, &input.project_id, &input.script_hash)
            .map_err(|e| e.to_string())?;
        queue::create_job(
            conn,
            &input.job_id,
            &input.project_id,
            None,
            &input.script_hash,
            None,
            &input.units,
        )
        .map_err(|e| e.to_string())
    })
}

#[tauri::command]
pub fn render_queue_rows(
    state: State<'_, AppState>,
    project_id: String,
) -> Result<Vec<stage::QueueRow>, String> {
    with_db(&state, |conn| {
        stage::queue_rows(conn, &project_id).map_err(|e| e.to_string())
    })
}

#[tauri::command]
pub fn render_cancel(state: State<'_, AppState>, job_id: String) -> Result<(), String> {
    with_db(&state, |conn| {
        queue::transition_job(conn, &job_id, queue::JobState::Cancelled).map_err(|e| e.to_string())
    })
}

/// Pemulihan setelah crash (dipanggil saat aplikasi mulai).
#[tauri::command]
pub fn render_recover(state: State<'_, AppState>) -> Result<(u32, u32), String> {
    with_db(&state, |conn| {
        queue::recover_after_crash(conn).map_err(|e| e.to_string())
    })
}

// --------------------------------------------------------------------- scene

#[tauri::command]
pub fn scene_check(
    state: State<'_, AppState>,
    scene_id: String,
    samples: Vec<(String, Vec<scene::ObjectSample>)>,
    numbers: Vec<String>,
    fact_ids: Vec<String>,
) -> Result<scene::PrecheckReport, String> {
    with_db(&state, |conn| {
        let mut facts = Vec::new();
        for id in fact_ids {
            let row: Option<FactRowTuple> = conn
                .query_row(
                    "SELECT id, claim, value, unit, source_url, status FROM fact_claim WHERE id = ?1",
                    [&id],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
                )
                .ok();
            if let Some((id, claim, value, unit, source_url, status)) = row {
                facts.push(scene::FactRow {
                    id,
                    claim,
                    value,
                    unit,
                    source_url,
                    status,
                });
            }
        }
        let report = scene::precheck(&samples, &numbers, &facts, 1.0, 0.4);
        scene::persist_check(conn, &scene_id, &report).map_err(|e| e.to_string())?;
        Ok(report)
    })
}

#[tauri::command]
pub fn scene_render_gate(state: State<'_, AppState>, project_id: String) -> Result<(), String> {
    with_db(&state, |conn| {
        scene::render_gate(conn, &project_id).map_err(|e| e.to_string())
    })
}

// --------------------------------------------------------------------- packs

#[tauri::command]
pub fn pack_installed(state: State<'_, AppState>) -> Result<Vec<serde_json::Value>, String> {
    with_db(&state, |conn| {
        let mut st = conn
            .prepare(
                "SELECT p.id, p.kind, p.display_name, i.version, i.channel
                 FROM pack_install i JOIN pack p ON p.id = i.pack_id ORDER BY p.id",
            )
            .map_err(|e| e.to_string())?;
        let rows = st
            .query_map([], |r| {
                Ok(serde_json::json!({
                    "id": r.get::<_, String>(0)?,
                    "kind": r.get::<_, String>(1)?,
                    "displayName": r.get::<_, String>(2)?,
                    "version": r.get::<_, String>(3)?,
                    "channel": r.get::<_, String>(4)?,
                }))
            })
            .map_err(|e| e.to_string())?;
        Ok(rows.filter_map(|r| r.ok()).collect())
    })
}

#[tauri::command]
pub fn pack_apply_update(
    state: State<'_, AppState>,
    pack_id: String,
    version: String,
    confirmed: bool,
) -> Result<serde_json::Value, String> {
    with_db(&state, |conn| {
        let c =
            packs::apply_update(conn, &pack_id, &version, confirmed).map_err(|e| e.to_string())?;
        serde_json::to_value(&c).map_err(|e| e.to_string())
    })
}

#[tauri::command]
pub fn pack_rollback(state: State<'_, AppState>, pack_id: String) -> Result<String, String> {
    with_db(&state, |conn| {
        packs::rollback(conn, &pack_id).map_err(|e| e.to_string())
    })
}

// ------------------------------------------------------------------ adaptive

#[tauri::command]
pub fn metrics_import_csv(
    state: State<'_, AppState>,
    account_id: String,
    platform: String,
    csv: String,
) -> Result<adaptive::ImportReport, String> {
    with_db(&state, |conn| {
        let (rows, report) = adaptive::parse_metrics_csv(&csv);
        if !rows.is_empty() {
            adaptive::import_rows(conn, &account_id, &rows, &report, &platform)
                .map_err(|e| e.to_string())?;
        }
        Ok(report)
    })
}

#[tauri::command]
pub fn metric_compare(
    state: State<'_, AppState>,
    arm_id: String,
    metric: String,
    current: (String, String),
    baseline: (String, String),
) -> Result<adaptive::WindowComparison, String> {
    with_db(&state, |conn| {
        adaptive::compare_windows(
            conn,
            &arm_id,
            &metric,
            &current.0,
            &current.1,
            &baseline.0,
            &baseline.1,
        )
        .map_err(|e| e.to_string())
    })
}

// ----------------------------------------------------------------- installer

#[tauri::command]
pub fn install_preflight(
    os: String,
    facts: install::MachineFacts,
) -> Result<install::CheckReport, String> {
    let os = match os.as_str() {
        "windows" => install::Os::Windows,
        "macos" => install::Os::Macos,
        "linux" => install::Os::Linux,
        other => return Err(format!("E_OS_UNKNOWN: {other}")),
    };
    Ok(install::preflight(os, &facts))
}

#[tauri::command]
pub fn first_run(
    facts: install::MachineFacts,
    api_key_present: bool,
    library_writable: bool,
) -> install::FirstRunReport {
    install::first_run(&facts, api_key_present, library_writable)
}

// ------------------------------------------------------------------ legal

/// Path dokumen lisensi pihak ketiga yang ikut terdistribusi (ADR-004).
///
/// Kewajiban ADR-004: notis harus DIDISTRIBUSIKAN, bukan hanya ada di repo.
/// Command ini membuat keberadaan itu bisa diperiksa (UI & uji paket), termasuk
/// saat aplikasi dijalankan dari paket terpasang.
#[tauri::command]
pub fn legal_notice_path<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
) -> Result<serde_json::Value, String> {
    let dir = app.path().resource_dir().map_err(|e| e.to_string())?;
    let notice = dir.join("THIRD_PARTY_NOTICES.md");
    let adr = dir.join("licenses").join("ADR-004-ffmpeg-lgpl-only.md");
    Ok(serde_json::json!({
        "resourceDir": dir.display().to_string(),
        "notice": notice.display().to_string(),
        "noticeExists": notice.is_file(),
        "adr": adr.display().to_string(),
        "adrExists": adr.is_file(),
    }))
}

// ------------------------------------------------------------------ library

#[tauri::command]
pub fn library_recipes(
    state: State<'_, AppState>,
    workspace_id: String,
) -> Result<Vec<library::RecipeRow>, String> {
    with_db(&state, |conn| {
        library::list_recipes(conn, &workspace_id).map_err(|e| e.to_string())
    })
}

#[tauri::command]
pub fn library_script_save(
    state: State<'_, AppState>,
    input: ScriptSaveInput,
) -> Result<String, String> {
    with_db(&state, |conn| {
        library::save_script(
            conn,
            &library::NewLibraryScript {
                id: &input.id,
                workspace_id: input.workspace_id.as_deref(),
                name: &input.name,
                content: &input.content,
                category_id: input.category_id.as_deref(),
                language: input.language.as_deref().unwrap_or("id-ID"),
                tags: &input.tags,
                source: input.source.as_ref().map(|(p, s)| (p.as_str(), s.as_str())),
            },
        )
        .map_err(|e| e.to_string())
    })
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScriptSaveInput {
    pub id: String,
    pub name: String,
    pub content: serde_json::Value,
    pub workspace_id: Option<String>,
    pub category_id: Option<String>,
    pub language: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    pub source: Option<(String, String)>,
}

#[tauri::command]
pub fn library_scripts_search(
    state: State<'_, AppState>,
    category_id: Option<String>,
    language: Option<String>,
    tag: Option<String>,
    query: Option<String>,
    limit: Option<u32>,
) -> Result<Vec<library::LibraryScript>, String> {
    with_db(&state, |conn| {
        let f = library::ScriptFilter {
            category_id,
            language,
            tag,
            query,
        };
        library::search_scripts(conn, &f, limit.unwrap_or(100)).map_err(|e| e.to_string())
    })
}

#[tauri::command]
pub fn library_apply_script(
    state: State<'_, AppState>,
    library_id: String,
    project_id: String,
) -> Result<String, String> {
    with_db(&state, |conn| {
        library::apply_script(conn, &library_id, &project_id).map_err(|e| e.to_string())
    })
}

#[tauri::command]
pub fn library_apply_recipe(
    state: State<'_, AppState>,
    recipe_id: String,
    project_id: String,
    workspace_id: String,
    title: String,
) -> Result<(), String> {
    with_db(&state, |conn| {
        library::apply_recipe(conn, &recipe_id, &project_id, &workspace_id, &title)
            .map_err(|e| e.to_string())
    })
}

// ------------------------------------------------------------------ export

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportInput {
    pub project_id: String,
    pub platform: String,
    pub ratios: Vec<String>,
    pub disclosure: Option<String>,
    pub ai_level: u8,
}

/// Ekspor varian ke folder `exports/<project>` di AppDataDir.
#[tauri::command]
pub fn export_variants<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    state: State<'_, AppState>,
    input: ExportInput,
) -> Result<Vec<String>, String> {
    let ffmpeg = media_core::ffmpeg_gate::locate().ok_or_else(|| "E_FFMPEG_MISSING".to_string())?;
    let root = root_library(&app)?;
    with_db(&state, |conn| {
        // Master = asset final proyek (varian ready), bila ada.
        let master: Option<String> = conn
            .query_row(
                "SELECT a.rel_path FROM project_variant v JOIN asset a ON a.id = v.final_asset_id
                 WHERE v.project_id = ?1 AND v.status = 'ready' LIMIT 1",
                [&input.project_id],
                |r| r.get(0),
            )
            .ok();
        let master = master
            .ok_or_else(|| "E_NO_MASTER: belum ada varian ready dengan asset final".to_string())?;
        let master_path = root.join(master);
        let mut out = Vec::new();
        for ratio in &input.ratios {
            let target = export::ExportTarget {
                variant_id: format!("{}-{}", input.platform, ratio.replace(':', "x")),
                platform: input.platform.clone(),
                aspect_ratio: ratio.clone(),
                disclosure: input.disclosure.clone(),
                ai_level: input.ai_level,
            };
            let dir = app
                .path()
                .app_data_dir()
                .map_err(|e| e.to_string())?
                .join("exports")
                .join(&input.project_id);
            let path = dir.join(export::export_filename(&target.variant_id));
            let (p, _side) = export::export_variant(&ffmpeg, &master_path, &target, &path)
                .map_err(|e| e.to_string())?;
            out.push(p.display().to_string());
        }
        Ok(out)
    })
}

/// Daftar nama command fitur yang didaftarkan aplikasi.
///
/// Kenapa diekspor: `generate_handler!` hanya bisa dibangun dengan runtime
/// nyata + konteks aplikasi (butuh display), jadi uji Tauri biasa tidak bisa
/// memverifikasi pendaftaran. Dengan daftar ini, uji memastikan setiap command
/// yang kita klaim tersedia memang ada di satu tempat, dan `scripts/smoke-desktop.sh`
/// (proses nyata) memanggil beberapa di antaranya lewat `invoke`.
pub const FEATURE_COMMANDS: &[&str] = &[
    "workspace_list",
    "project_create",
    "project_board",
    "project_stage",
    "project_next_step",
    "project_set_stage",
    "brief_save",
    "script_latest",
    "script_insert",
    "script_update",
    "script_approve",
    "script_render_gate",
    "asset_import",
    "asset_list",
    "compliance_evaluate",
    "compliance_rulesets",
    "render_create",
    "render_queue_rows",
    "render_cancel",
    "render_recover",
    "scene_check",
    "scene_render_gate",
    "pack_installed",
    "pack_apply_update",
    "pack_rollback",
    "metrics_import_csv",
    "metric_compare",
    "install_preflight",
    "first_run",
    "library_recipes",
    "library_script_save",
    "library_scripts_search",
    "library_apply_script",
    "library_apply_recipe",
    "export_variants",
    "legal_notice_path",
];
