//! Pemasangan uji UI di build debug **hanya bila diminta lewat environment**.
//!
//! Kenapa tidak selalu aktif: uji UI harus memeriksa DOM sungguhan, dan satu-
//! satunya cara mengklik tombol di webview aplikasi adalah menjalankan skrip di
//! dalamnya. Skrip apa pun yang bisa dijalankan dari luar adalah permukaan
//! serang, jadi:
//!
//! - hanya di `debug_assertions` (rilis tidak pernah memuat ini),
//! - hanya bila `VS_UI_TEST_SCRIPT` di-set **oleh proses induk** (uji), bukan
//!   oleh webview,
//! - skrip dibaca dari berkas yang ditunjuk environment dan dijalankan sekali
//!   setelah halaman selesai dimuat.
//!
//! Hasil dikirim lewat command `ui_test_result` (juga debug-only) dan menulis
//! `ui-test-result.json` di AppDataDir. `console.log` tidak dipakai karena stdout
//! webview WebKitGTK tidak tersambung ke log proses — sudah dicoba dan gagal.

use tauri::Manager;

/// Jalankan skrip uji (bila diminta). Mengembalikan status eval untuk log.
pub fn maybe_run<R: tauri::Runtime>(webview: &tauri::Webview<R>) -> Option<String> {
    if !cfg!(debug_assertions) {
        return None;
    }
    let path = std::env::var("VS_UI_TEST_SCRIPT").ok()?;
    let script = std::fs::read_to_string(&path).ok()?;
    let wrapped = format!(
        r#"(function() {{
  function report(payload) {{
    __TAURI_INTERNALS__.invoke('ui_test_result', {{ body: JSON.stringify(payload) }})
      .catch(function (e) {{ console.error('ui_test_result gagal: ' + String(e)); }});
  }}
  try {{
    Promise.resolve((function() {{ {script} }})())
      .then(function (r) {{ report({{ ok: true, result: r }}); }})
      .catch(function (e) {{ report({{ ok: false, error: String((e && e.stack) || e) }}); }});
  }} catch (e) {{
    report({{ ok: false, error: String((e && e.stack) || e) }});
  }}
}})();"#
    );
    match webview.eval(&wrapped) {
        Ok(()) => Some(format!("eval:ok:{path}")),
        Err(e) => Some(format!("eval:err:{e}")),
    }
}

/// Command debug-only pengumpul hasil uji UI.
///
/// Menolak bila uji tidak diminta (`VS_UI_TEST_SCRIPT` tidak ada), sehingga
/// aplikasi normal tidak dapat memicu penulisan berkas ini.
#[tauri::command]
pub fn ui_test_result<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    body: String,
) -> Result<(), String> {
    if !cfg!(debug_assertions) {
        return Err("ui_test_result hanya ada di build debug".into());
    }
    if std::env::var("VS_UI_TEST_SCRIPT").is_err() {
        return Err("E_UI_TEST_DISABLED: uji UI tidak diminta".into());
    }
    if body.len() > 64 * 1024 {
        return Err("E_UI_TEST_TOO_LARGE".into());
    }
    let dir: std::path::PathBuf = app.path().app_data_dir().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("ui-test-result.json"), body).map_err(|e| e.to_string())
}
