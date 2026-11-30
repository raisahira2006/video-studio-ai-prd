//! Command IPC untuk BYOK: provider, kunci, model, dan generate konten AI.
//!
//! Ini menutup celah yang paling terasa di UI: sampai berkas ini ada, aplikasi
//! tidak punya cara memasang API key atau memilih model, sehingga tombol
//! "generate" tidak mungkin bekerja. Semua potongan mesinnya sudah ada —
//! `provider` (adapter + klasifikasi galat), `keychain` (logika kunci),
//! `provider_store` (DB), `pricing` — berkas ini hanya menyambungkannya ke
//! webview.
//!
//! Aturan yang dijaga:
//!
//! - **Kunci hanya masuk keychain.** `provider.auth_ref` di DB menunjuk
//!   keychain; kunci tidak pernah dikembalikan ke UI, tidak masuk log, dan
//!   tidak ditulis ke berkas.
//! - **Kunci tidak pernah dikirim bolak-balik.** `provider_list` hanya
//!   mengembalikan `secretConfigured: bool`.
//! - **Generate lewat `provider::call`**, bukan HTTP ad-hoc: klasifikasi galat
//!   (401/429/5xx) tetap satu sumber kebenaran.

use crate::keychain_os::OsStore;
use crate::state::AppState;
use media_core::keychain::SecretStore;
use media_core::{http::UreqPost, keychain, provider, provider_store};
use serde::Serialize;
use tauri::State;

/// Bungkus akses DB — sama seperti `feature.rs`. Tidak membuka DB sendiri.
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

// ------------------------------------------------------------------ payloads

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderView {
    pub id: String,
    pub kind: String,
    pub display_name: String,
    pub base_url: Option<String>,
    pub is_enabled: bool,
    /// `true` bila keychain menyimpan kunci untuk provider ini. Nilai kunci
    /// tidak pernah keluar dari proses.
    pub secret_configured: bool,
    pub last_test_ok: Option<bool>,
    pub last_test_ms: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelView {
    pub id: String,
    pub provider_id: String,
    pub provider_name: String,
    pub model_key: String,
    pub display_name: String,
    pub tasks: Vec<String>,
    pub is_enabled: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskBinding {
    pub task: String,
    pub model_id: Option<String>,
    pub model_display_name: Option<String>,
}

/// Bentuk `base_url` + path yang benar per jenis provider. Dikembalikan ke UI
/// supaya pengguna melihat default sebelum mengetik, dan dipakai sebagai nilai
/// bila `base_url` dikosongkan.
fn default_endpoint(kind: &str) -> (&'static str, &'static str) {
    match kind {
        "anthropic" => ("https://api.anthropic.com", "/v1/messages"),
        "google" => (
            "https://generativelanguage.googleapis.com",
            "/v1beta/models",
        ),
        "openai" => ("https://api.openai.com", "/v1/chat/completions"),
        "openrouter" => ("https://openrouter.ai/api", "/v1/chat/completions"),
        // 'local_openai' & 'openai_compatible' wajib diisi pengguna.
        _ => ("", "/v1/chat/completions"),
    }
}

fn header_for(kind: &str) -> (&'static str, &'static str) {
    match kind {
        "anthropic" => ("x-api-key", ""),
        "google" => ("x-goog-api-key", ""),
        _ => ("authorization", "Bearer "),
    }
}

// --------------------------------------------------------------- commands

/// Daftar provider beserta status kunci (tanpa kunci itu sendiri).
#[tauri::command]
pub fn provider_list(state: State<'_, AppState>) -> Result<Vec<ProviderView>, String> {
    let store = OsStore;
    with_db(&state, |conn| {
        let mut st = conn
            .prepare(
                "SELECT id, kind, display_name, base_url, auth_ref, is_enabled,
                        last_test_ok, last_test_ms
                 FROM provider ORDER BY is_enabled DESC, display_name",
            )
            .map_err(|e| format!("E_PROVIDER_LIST: {e}"))?;
        let rows = st
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, Option<String>>(3)?,
                    r.get::<_, Option<String>>(4)?,
                    r.get::<_, i64>(5)?,
                    r.get::<_, Option<i64>>(6)?,
                    r.get::<_, Option<i64>>(7)?,
                ))
            })
            .map_err(|e| format!("E_PROVIDER_LIST: {e}"))?;
        let mut out = Vec::new();
        for row in rows {
            let (id, kind, display_name, base_url, auth_ref, enabled, ok, ms) =
                row.map_err(|e| format!("E_PROVIDER_LIST: {e}"))?;
            let secret_configured = auth_ref
                .as_deref()
                .map(|r| keychain::status(&store, r).configured)
                .unwrap_or(false);
            out.push(ProviderView {
                id,
                kind,
                display_name,
                base_url,
                is_enabled: enabled == 1,
                secret_configured,
                last_test_ok: ok.map(|v| v == 1),
                last_test_ms: ms,
            });
        }
        Ok(out)
    })
}

/// Simpan API key sebuah provider ke keychain OS, lalu arahkan `auth_ref` ke
/// situ. Kunci tidak pernah disimpan di DB.
#[tauri::command]
pub fn provider_set_key(
    state: State<'_, AppState>,
    provider_id: String,
    api_key: String,
) -> Result<bool, String> {
    let mut store = OsStore;
    // Validasi bentuk dilakukan `store_secret` (min panjang, tanpa spasi/kontrol)
    // sebelum ada byte yang menyentuh keychain.
    let auth_ref = keychain::store_secret(&mut store, &provider_id, &api_key)
        .map_err(|e| format!("E_KEY_SAVE: {e}"))?;
    with_db(&state, |conn| {
        let n = conn
            .execute(
                "UPDATE provider SET auth_ref = ?2,
                        updated_at = strftime('%Y-%m-%dT%H:%M:%fZ','now')
                 WHERE id = ?1",
                rusqlite::params![provider_id, auth_ref],
            )
            .map_err(|e| format!("E_PROVIDER_SAVE: {e}"))?;
        if n == 0 {
            return Err(format!("E_PROVIDER_NOT_FOUND: {provider_id}"));
        }
        Ok(true)
    })
}

/// Hapus kunci provider dari keychain dan kosongkan `auth_ref`.
#[tauri::command]
pub fn provider_clear_key(state: State<'_, AppState>, provider_id: String) -> Result<(), String> {
    let mut store = OsStore;
    let auth_ref = keychain::auth_ref_for(&provider_id);
    keychain::load_secret(&store, &auth_ref)
        .ok()
        .map(|_| {
            if let Ok((svc, acc)) = keychain::parse_auth_ref(&auth_ref) {
                let _ = store.delete(&svc, &acc);
            }
        });
    with_db(&state, |conn| {
        conn.execute(
            "UPDATE provider SET auth_ref = NULL,
                    updated_at = strftime('%Y-%m-%dT%H:%M:%fZ','now')
             WHERE id = ?1",
            [&provider_id],
        )
        .map_err(|e| format!("E_PROVIDER_SAVE: {e}"))?;
        Ok(())
    })
}

/// Uji kunci dengan panggilan ringan. Hasil disimpan ke kolom `last_test_*`
/// sehingga UI bisa menampilkan status terakhir tanpa memanggil ulang.
#[tauri::command]
pub fn provider_test(state: State<'_, AppState>, provider_id: String) -> Result<provider::TestResult, String> {
    let store = OsStore;
    // Model ikut diambil: gateway OpenAI-compatible menolak permintaan tanpa
    // model, dan uji kunci yang gagal karena itu akan tampak seperti "kunci
    // salah" — diagnosis yang menyesatkan.
    let (kind, base_url, auth_ref, test_model) = with_db(&state, |conn| {
        let row = provider_store::get_provider(conn, &provider_id)
            .map_err(|e| format!("E_PROVIDER_NOT_FOUND: {e}"))?;
        let model: String = conn
            .query_row(
                "SELECT model_key FROM model
                 WHERE provider_id = ?1 AND is_enabled = 1
                 ORDER BY is_custom DESC, display_name LIMIT 1",
                [&provider_id],
                |r| r.get(0),
            )
            .map_err(|_| {
                format!(
                    "E_MODEL_MISSING: provider {provider_id} belum punya model aktif — \
                     tambahkan model dulu sebelum menguji kunci"
                )
            })?;
        Ok((row.kind, row.base_url, row.auth_ref, model))
    })?;

    let auth_ref = auth_ref.ok_or_else(|| "E_KEY_MISSING: simpan API key dulu".to_string())?;
    let secret = keychain::load_secret(&store, &auth_ref)
        .map_err(|e| format!("E_KEY_MISSING: {e}"))?;

    let (def_base, path) = default_endpoint(&kind);
    let base = base_url.filter(|s| !s.trim().is_empty()).unwrap_or_else(|| def_base.into());
    let (auth_header, auth_scheme) = header_for(&kind);
    let cfg = provider::ProviderConfig {
        id: provider_id.clone(),
        base_url: base,
        path: path.to_string(),
        auth_header,
        auth_scheme,
    };

    let result = provider::test_credentials(&UreqPost, &cfg, &secret, &test_model);

    with_db(&state, |conn| {
        conn.execute(
            "UPDATE provider SET last_test_at = strftime('%Y-%m-%dT%H:%M:%fZ','now'),
                    last_test_ok = ?2, last_test_ms = ?3
             WHERE id = ?1",
            rusqlite::params![provider_id, if result.ok { 1 } else { 0 }, result.latency_ms as i64],
        )
        .map_err(|e| format!("E_PROVIDER_SAVE: {e}"))?;
        Ok(())
    })?;
    Ok(result)
}

/// Daftar model (dikelompokkan di UI per provider).
#[tauri::command]
pub fn model_list(state: State<'_, AppState>, task: Option<String>) -> Result<Vec<ModelView>, String> {
    with_db(&state, |conn| {
        let mut st = conn
            .prepare(
                "SELECT m.id, m.provider_id, p.display_name, m.model_key, m.display_name,
                        m.tasks_json, m.is_enabled
                 FROM model m JOIN provider p ON p.id = m.provider_id
                 WHERE p.is_enabled = 1
                 ORDER BY p.display_name, m.display_name",
            )
            .map_err(|e| format!("E_MODEL_LIST: {e}"))?;
        let rows = st
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, String>(5)?,
                    r.get::<_, i64>(6)?,
                ))
            })
            .map_err(|e| format!("E_MODEL_LIST: {e}"))?;
        let mut out = Vec::new();
        for row in rows {
            let (id, provider_id, provider_name, model_key, display_name, tasks_json, enabled) =
                row.map_err(|e| format!("E_MODEL_LIST: {e}"))?;
            let tasks: Vec<String> = serde_json::from_str(&tasks_json).unwrap_or_default();
            if let Some(t) = &task {
                if !tasks.iter().any(|x| x == t) {
                    continue;
                }
            }
            out.push(ModelView {
                id,
                provider_id,
                provider_name: provider_name.clone(),
                model_key,
                display_name,
                tasks,
                is_enabled: enabled == 1,
            });
        }
        Ok(out)
    })
}

/// Tambah model kustom (mis. model baru dari provider OpenAI-compatible).
#[tauri::command]
pub fn model_add(
    state: State<'_, AppState>,
    provider_id: String,
    model_key: String,
    display_name: String,
    tasks: Vec<String>,
) -> Result<String, String> {
    if model_key.trim().is_empty() || display_name.trim().is_empty() {
        return Err("E_MODEL_INVALID: model_key dan display_name wajib".into());
    }
    if tasks.is_empty() {
        return Err("E_MODEL_INVALID: minimal satu task".into());
    }
    let id = format!("{}:{}", provider_id, model_key.trim());
    with_db(&state, |conn| {
        provider_store::get_provider(conn, &provider_id)
            .map_err(|e| format!("E_PROVIDER_NOT_FOUND: {e}"))?;
        conn.execute(
            "INSERT INTO model (id, provider_id, model_key, display_name, tasks_json, is_custom)
             VALUES (?1, ?2, ?3, ?4, ?5, 1)
             ON CONFLICT(provider_id, model_key)
             DO UPDATE SET display_name = excluded.display_name, tasks_json = excluded.tasks_json",
            rusqlite::params![
                id,
                provider_id,
                model_key.trim(),
                display_name.trim(),
                serde_json::to_string(&tasks).unwrap_or_else(|_| "[]".into())
            ],
        )
        .map_err(|e| format!("E_MODEL_SAVE: {e}"))?;
        Ok(id)
    })
}

/// Mapping task → model untuk satu workspace, supaya UI bisa menampilkan
/// "task script memakai model X".
#[tauri::command]
pub fn task_model_list(
    state: State<'_, AppState>,
    workspace_id: String,
) -> Result<Vec<TaskBinding>, String> {
    const TASKS: [&str; 6] = ["research", "script", "image", "video", "tts", "subtitle"];
    with_db(&state, |conn| {
        let mut out = Vec::new();
        for task in TASKS {
            let row: Option<(String, String)> = conn
                .query_row(
                    "SELECT tm.model_id, m.display_name FROM task_model tm
                     JOIN model m ON m.id = tm.model_id
                     WHERE tm.scope_type='workspace' AND tm.scope_id=?1
                       AND tm.task=?2 AND tm.is_active=1",
                    rusqlite::params![workspace_id, task],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .ok();
            out.push(TaskBinding {
                task: task.into(),
                model_id: row.as_ref().map(|x| x.0.clone()),
                model_display_name: row.map(|x| x.1),
            });
        }
        Ok(out)
    })
}

/// Tetapkan model untuk satu task di satu workspace.
#[tauri::command]
pub fn task_model_set(
    state: State<'_, AppState>,
    workspace_id: String,
    task: String,
    model_id: String,
) -> Result<(), String> {
    with_db(&state, |conn| {
        provider_store::set_task_model(conn, "workspace", &workspace_id, &task, &model_id, None)
            .map_err(|e| format!("E_TASK_MODEL: {e}"))
    })
}

// ---------------------------------------------------------------- generate

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GenerateResult {
    pub text: String,
    pub model_id: String,
    pub model_display_name: String,
    pub latency_ms: u64,
    pub usage: serde_json::Value,
}

/// Teks dari bentuk respons yang berbeda-beda antar provider.
fn extract_text(kind: &str, body: &serde_json::Value) -> Option<String> {
    match kind {
        // Anthropic: content[] berisi blok {type:"text", text}
        "anthropic" => body
            .get("content")
            .and_then(|c| c.as_array())
            .map(|blocks| {
                blocks
                    .iter()
                    .filter_map(|b| b.get("text").and_then(|t| t.as_str()))
                    .collect::<Vec<_>>()
                    .join("")
            })
            .filter(|s| !s.is_empty()),
        // Google: candidates[0].content.parts[].text
        "google" => body
            .pointer("/candidates/0/content/parts")
            .and_then(|p| p.as_array())
            .map(|parts| {
                parts
                    .iter()
                    .filter_map(|p| p.get("text").and_then(|t| t.as_str()))
                    .collect::<Vec<_>>()
                    .join("")
            })
            .filter(|s| !s.is_empty()),
        // OpenAI-compatible: choices[0].message.content
        _ => body
            .pointer("/choices/0/message/content")
            .and_then(|c| c.as_str())
            .map(|s| s.to_string())
            .filter(|s| !s.is_empty()),
    }
}

/// Badan permintaan per jenis provider. Satu tempat, supaya bentuk request
/// tidak tersebar di beberapa command.
fn build_payload(kind: &str, model_key: &str, system: &str, user: &str, max_tokens: u32) -> serde_json::Value {
    match kind {
        "anthropic" => serde_json::json!({
            "model": model_key,
            "max_tokens": max_tokens,
            "system": system,
            "messages": [{"role": "user", "content": user}]
        }),
        "google" => serde_json::json!({
            "contents": [{"parts": [{"text": format!("{system}\n\n{user}")}]}],
            "generationConfig": {"maxOutputTokens": max_tokens}
        }),
        _ => serde_json::json!({
            "model": model_key,
            "max_tokens": max_tokens,
            "messages": [
                {"role": "system", "content": system},
                {"role": "user", "content": user}
            ]
        }),
    }
}

/// Inti generate: resolve model task → ambil kunci → panggil provider.
///
/// Dipakai `brief_generate`, `script_generate`, dan nanti task lain; sengaja
/// satu fungsi agar pemetaan galat dan ekstraksi teks tidak bercabang.
fn generate_once(
    state: &State<'_, AppState>,
    workspace_id: &str,
    task: &str,
    model_id_override: Option<&str>,
    system: &str,
    user: &str,
    max_tokens: u32,
) -> Result<GenerateResult, String> {
    let store = OsStore;
    let (model_id, provider_row, model_row) = with_db(state, |conn| {
        let model_id = match model_id_override {
            Some(m) => m.to_string(),
            None => provider_store::resolve_task_model(conn, workspace_id, None, task)
                .map_err(|e| format!("E_MODEL_RESOLVE: {e}"))?
                .ok_or_else(|| {
                    format!("E_MODEL_NOT_SET: belum ada model untuk task '{task}' — atur di Pengaturan → Model")
                })?,
        };
        let (p, m) = provider_store::model_for_task(conn, &model_id, task)
            .map_err(|e| format!("E_MODEL_UNAVAILABLE: {e}"))?;
        Ok((model_id, p, m))
    })?;

    let auth_ref = provider_row
        .auth_ref
        .ok_or_else(|| "E_KEY_MISSING: API key provider belum disimpan".to_string())?;
    let secret = keychain::load_secret(&store, &auth_ref)
        .map_err(|e| format!("E_KEY_MISSING: {e}"))?;

    let (def_base, path) = default_endpoint(&provider_row.kind);
    let base = provider_row
        .base_url
        .clone()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| def_base.into());
    let (auth_header, auth_scheme) = header_for(&provider_row.kind);
    let cfg = provider::ProviderConfig {
        id: provider_row.id.clone(),
        base_url: base,
        path: path.to_string(),
        auth_header,
        auth_scheme,
    };

    let payload = build_payload(&provider_row.kind, &model_row.model_key, system, user, max_tokens);
    let req = provider::CapabilityRequest {
        model_key: model_row.model_key.clone(),
        task: task.into(),
        payload,
    };
    let started = std::time::Instant::now();
    let resp = provider::call(&UreqPost, &cfg, &secret, &req)
        .map_err(|e| format!("E_PROVIDER_CALL: {e}"))?;

    let text = extract_text(&provider_row.kind, &resp.body)
        .ok_or_else(|| "E_PROVIDER_SHAPE: respons provider tidak memuat teks".to_string())?;

    Ok(GenerateResult {
        text,
        model_id,
        model_display_name: model_row.id.clone(),
        latency_ms: started.elapsed().as_millis() as u64,
        usage: resp.body.get("usage").cloned().unwrap_or(serde_json::Value::Null),
    })
}

/// Generate **brief** dari ide + jenis video. Hasilnya draf yang bisa diedit
/// pengguna sebelum disimpan — ini alur yang dimaksud aplikasi, bukan mengetik
/// brief manual.
#[tauri::command]
pub fn brief_generate(
    state: State<'_, AppState>,
    workspace_id: String,
    idea: String,
    category: String,
    language: Option<String>,
    model_id: Option<String>,
) -> Result<GenerateResult, String> {
    if idea.trim().len() < 8 {
        return Err("E_IDEA_TOO_SHORT: tulis ide minimal 8 karakter".into());
    }
    let lang = language.unwrap_or_else(|| "id-ID".into());
    let system = "Kamu perencana konten video. Balas HANYA JSON valid tanpa penjelasan, tanpa pagar kode. \
Skema: {\"topic\": string, \"audience\": string, \"tone\": string, \"keyPoints\": [string], \
\"constraints\": {\"durationSec\": number, \"aspectRatio\": string, \"mustAvoid\": [string]}}. \
Isi bahasa sesuai permintaan pengguna.";
    let user = format!(
        "Ide: {idea}\nJenis video: {category}\nBahasa keluaran: {lang}\n\
Buat 3-5 keyPoints yang konkret dan bisa dieksekusi."
    );
    generate_once(&state, &workspace_id, "research", model_id.as_deref(), system, &user, 900)
}

/// Generate **script** dari brief yang sudah disetujui pengguna.
#[tauri::command]
pub fn script_generate(
    state: State<'_, AppState>,
    workspace_id: String,
    topic: String,
    audience: Option<String>,
    tone: Option<String>,
    key_points: Vec<String>,
    language: Option<String>,
    model_id: Option<String>,
) -> Result<GenerateResult, String> {
    if topic.trim().is_empty() {
        return Err("E_BRIEF_MISSING: topik brief kosong".into());
    }
    let lang = language.unwrap_or_else(|| "id-ID".into());
    let system = "Kamu penulis naskah video pendek. Balas HANYA JSON valid tanpa pagar kode. \
Skema: {\"hook\": string, \"shots\": [{\"vo\": string, \"visual\": string, \"durationSec\": number}], \"cta\": string}. \
Hook harus menarik dalam 3 detik pertama.";
    let user = format!(
        "Topik: {topic}\nAudiens: {}\nNada: {}\nPoin kunci: {}\nBahasa: {lang}\n\
Tulis 4-8 shot.",
        audience.unwrap_or_else(|| "-".into()),
        tone.unwrap_or_else(|| "-".into()),
        if key_points.is_empty() {
            "-".into()
        } else {
            key_points.join("; ")
        }
    );
    generate_once(&state, &workspace_id, "script", model_id.as_deref(), system, &user, 1600)
}

// --------------------------------------------------------------------------
// Akses uji: logika murni di atas dipanggil `tests/provider_commands.rs`
// tanpa runtime Tauri dan tanpa jaringan. Tidak dipakai jalur produksi.
// --------------------------------------------------------------------------

#[doc(hidden)]
pub fn default_endpoint_for_test(kind: &str) -> (&'static str, &'static str) {
    default_endpoint(kind)
}

#[doc(hidden)]
pub fn header_for_test(kind: &str) -> (&'static str, &'static str) {
    header_for(kind)
}

#[doc(hidden)]
pub fn build_payload_for_test(
    kind: &str,
    model_key: &str,
    system: &str,
    user: &str,
    max_tokens: u32,
) -> serde_json::Value {
    build_payload(kind, model_key, system, user, max_tokens)
}

#[doc(hidden)]
pub fn extract_text_for_test(kind: &str, body: &serde_json::Value) -> Option<String> {
    extract_text(kind, body)
}
