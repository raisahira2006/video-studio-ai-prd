//! Commands S0 — lapisan tunggal antara webview dan DB.
//!
//! Kesepakatan:
//! - Command **generik terhadap runtime** (`R: Runtime`). Tauri 2 mendukung
//!   command generik (dokumentasi "Accessing an AppHandle in Commands"), dan
//!   generic wajib untuk memanggil logika command dari `tauri::test`.
//!   `tauri::generate_handler!` **tidak** menerima turbofish
//!   (`f::<Runtime>` → "generic arguments in macro path"), jadi runtime
//!   disimpulkan dari `Builder<R>` saat registrasi — bukan dengan menghapus
//!   generic dari fungsi.
//! - Tidak ada `unwrap` pada data pengguna: kegagalan DB menjadi payload
//!   `{ok:false, error}` yang ditampilkan UI sebagai banner.
//! - `app.db.status` satu-satunya pembaca `AppState`; command lain (S1+) tidak
//!   boleh membuka DB sendiri.

use crate::state::AppState;
use media_core::db::DbStatus;
use tauri::{Runtime, State};

pub mod feature;
pub mod provider_cmd;
pub mod smoke;

/// Hasil payload IPC: sukses membawa status skema, gagal membawa pesan yang
/// bisa ditampilkan.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DbStatusPayload {
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<DbStatus>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

impl DbStatusPayload {
    /// Logika murni, terpisah dari makro IPC, supaya bisa diuji tanpa runtime.
    fn from_slot(slot: Option<&Result<DbStatus, String>>) -> Self {
        match slot {
            Some(Ok(s)) => DbStatusPayload {
                ok: true,
                status: Some(s.clone()),
                error: None,
            },
            Some(Err(e)) => DbStatusPayload {
                ok: false,
                status: None,
                error: Some(e.clone()),
            },
            None => DbStatusPayload {
                ok: false,
                status: None,
                error: Some("database not initialised yet".into()),
            },
        }
    }
}

/// `app.db.status` — status skema, versi, fingerprint, integritas.
#[tauri::command]
pub fn db_status(state: State<'_, AppState>) -> DbStatusPayload {
    let guard = state.status.lock().unwrap_or_else(|p| p.into_inner());
    DbStatusPayload::from_slot(guard.as_ref())
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub name: String,
    pub version: String,
    pub tauri_version: String,
    pub platform: String,
    pub arch: String,
}

/// `app.info` — dipakai footer Diagnostics dan uji smoke.
#[tauri::command]
pub fn app_info<R: Runtime>(app: tauri::AppHandle<R>) -> AppInfo {
    let pkg = app.package_info();
    AppInfo {
        name: pkg.name.clone(),
        version: pkg.version.to_string(),
        tauri_version: tauri::VERSION.to_string(),
        platform: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
    }
}

/// Akses uji untuk logika payload (dipakai `tests/boot.rs`); tidak dipakai
/// production path.
#[doc(hidden)]
pub fn payload_for_test(slot: Option<&Result<DbStatus, String>>) -> DbStatusPayload {
    DbStatusPayload::from_slot(slot)
}
