//! State aplikasi: lokasi DB dan hasil open terakhir.
//!
//! Kesepakatan:
//! - Path DB berasal dari AppDataDir Tauri yang diselesaikan platform (STORAGE §1),
//!   bukan dari input UI. Tidak ada cara dari webview untuk menunjuk DB lain —
//!   ini batas keamanan, bukan preferensi.
//! - Hasil open disimpan sekali (`OnceLock`): command hanya membaca, tidak
//!   membuka ulang. DB yang ditulis proses lain tidak boleh tampak sebagai
//!   "tersambung" di satu request dan tidak di request lain.

use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

use media_core::db::DbStatus;
use rusqlite::Connection;
use tauri::Manager;

/// Nama berkas DB (STORAGE §1).
pub const DB_FILE: &str = "app.db";

#[derive(Default)]
pub struct AppState {
    pub db_path: OnceLock<PathBuf>,
    pub db: Mutex<Option<Connection>>,
    pub status: Mutex<Option<Result<DbStatus, String>>>,
}

/// Payload error yang dibaca UI. Pesan DB tidak memuat path rahasia/DSN;
/// hanya pesan db yang sudah diformat (tanpa key — tidak ada key di sini).
pub fn init<R: tauri::Runtime>(app: &tauri::AppHandle<R>) {
    // Jejak diagnosis: build rilis tidak punya konsol, jadi tanpa baris ini
    // kegagalan setup tampak seperti "aplikasi jalan tapi tidak ada DB".
    if std::env::var("VS_DEBUG_INIT").is_ok() {
        eprintln!("[vs] init: kumpulkan state");
    }
    let state: tauri::State<AppState> = tauri::Manager::state(app);
    let resolved = app.path().app_data_dir().map(|dir| dir.join(DB_FILE));
    match resolved {
        Ok(path) => {
            if std::env::var("VS_DEBUG_INIT").is_ok() {
                eprintln!("[vs] init: membuka DB di {}", path.display());
            }
            let _ = state.db_path.set(path.clone());
            match media_core::db::open(&path) {
                Ok((conn, status)) => {
                    *state.db.lock().unwrap() = Some(conn);
                    *state.status.lock().unwrap() = Some(Ok(status));
                }
                Err(e) => {
                    if std::env::var("VS_DEBUG_INIT").is_ok() {
                        eprintln!("[vs] init: buka DB GAGAL: {e}");
                    }
                    *state.status.lock().unwrap() = Some(Err(e.to_string()));
                }
            }
        }
        Err(e) => {
            *state.status.lock().unwrap() = Some(Err(format!("app data dir unavailable: {e}")));
        }
    }
}
