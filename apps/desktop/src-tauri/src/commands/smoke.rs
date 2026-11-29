//! Command `smoke_marker` — **hanya ada di build debug**.
//!
//! Tujuan tunggal: memberi bukti IPC end-to-end pada proses aplikasi nyata
//! (`scripts/smoke-desktop.sh`). Webview memanggil command ini setelah
//! `app_db_status` dan `app_info` menjawab; command menulis satu berkas JSON
//! kecil di AppDataDir. Isinya tidak sensitif (versi, status ok, versi skema).
//!
//! Kenapa bukan fitur produk: di build rilis command ini tidak didaftarkan sama
//! sekali (`cfg!(debug_assertions)`), sehingga tidak menambah permukaan serang.

use tauri::Manager;

/// `smoke_marker` — tulis `smoke-marker.json` di AppDataDir (debug only).
#[tauri::command]
pub fn smoke_marker<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    db_ok: bool,
    schema_version: Option<i64>,
    app_version: String,
) -> Result<bool, String> {
    if !cfg!(debug_assertions) {
        return Err("smoke_marker is disabled in release builds".into());
    }
    // Bukti IPC **fitur**: panggil satu command nyata (workspace_list) dari
    // dalam proses. Bila command tidak terdaftar, invoke akan gagal dan marker
    // memuat alasannya — bukan diam-diam sukses.
    let feature = {
        let state: tauri::State<crate::state::AppState> = tauri::Manager::state(&app);
        match crate::commands::feature::workspace_list_for_test(&state) {
            Ok(rows) => format!("ok:{}", rows.len()),
            Err(e) => format!("err:{e}"),
        }
    };
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let body = serde_json::json!({
        "dbOk": db_ok,
        "schemaVersion": schema_version,
        "appVersion": app_version,
        "featureWorkspaceList": feature,
        "pid": std::process::id(),
        // time di sini hanya untuk urutan log, bukan data bisnis
        "at": "runtime",
    });
    std::fs::write(dir.join("smoke-marker.json"), body.to_string()).map_err(|e| e.to_string())?;
    Ok(true)
}
