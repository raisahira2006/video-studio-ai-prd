//! Uji S0 untuk shell Tauri.
//!
//! **Batas verifikasi (disengaja, bukan kelalaian):**
//!
//! 1. *Logika command* diuji di sini dengan memanggil helper murni
//!    (`cmd_db_status` → `DbStatusPayload`), termasuk keadaan belum-init dan
//!    kegagalan DB. Ini **bukan** bukti IPC.
//! 2. *IPC end-to-end* (nama command, serialisasi lewat `invoke`, respons JSON)
//!    diverifikasi lewat proses aplikasi nyata di `scripts/smoke-desktop.sh`
//!    (xvfb + WebView sungguhan), **bukan** ditebak dari uji ini.
//!
//! Alasan teknis: `generate_handler!` menolak turbofish, sehingga handler yg
//! menghasilkan `CommandArg` hanya bisa dibangun dengan `Builder::<Wry>` +
//! `tauri::generate_context!()` (butuh display). Bukti dibatasi pada apa yang
//! benar-benar dijalankan.

use tauri::test::{mock_builder, mock_context, noop_assets, MockRuntime};
use tauri::{Manager, WebviewWindowBuilder};

fn app() -> tauri::App<MockRuntime> {
    mock_builder()
        .manage(video_studio_lib::state::AppState::default())
        .build(mock_context(noop_assets()))
        .expect("builder must build with mock context")
}

#[test]
fn app_boots_and_creates_main_window() {
    let app = app();
    let win = WebviewWindowBuilder::new(&app, "main", Default::default())
        .build()
        .expect("main window must be created");
    assert_eq!(win.label(), "main");
    assert!(app.webview_windows().contains_key("main"));
}

#[test]
fn db_status_before_init_is_a_banner_not_a_panic() {
    let p = video_studio_lib::commands::payload_for_test(None);
    assert!(!p.ok);
    assert!(p.status.is_none());
    assert!(p.error.as_deref().unwrap_or("").contains("not initialised"));
}

#[test]
fn db_status_reports_real_schema_after_init() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("app.db");
    let (_conn, status) = media_core::db::open(&path).unwrap();
    let p = video_studio_lib::commands::payload_for_test(Some(&Ok(status.clone())));
    assert!(p.ok, "error={:?}", p.error);
    let s = p.status.unwrap();
    // Versi mengikuti rencana migrasi di media-core (jangan dipatok ke angka),
    // supaya migrasi baru tidak memaksa uji ini diubah tanpa perlu.
    let latest = media_core::MIGRATIONS.last().unwrap().version;
    assert_eq!(s.schema_version, latest);
    assert_eq!(s.app_schema_version, latest);
    assert_eq!(s.views, 6);
    assert!(s.integrity_ok);
    assert!(s.foreign_keys);
    assert_eq!(s.journal_mode.to_lowercase(), "wal");
    // media-core membuat 60: 57 objek baseline + item_library_event +
    // item_library_state + schema_migrations (berkas baseline tidak menulis tabelnya).
    assert_eq!(s.tables, 60, "60 tabel setelah open penuh");
    assert_eq!(s.schema_fingerprint.as_deref().map(str::len), Some(64));
}

#[test]
fn db_status_surfaces_open_failure() {
    let err = "database version 999 is newer than this app (2); update the app".to_string();
    let p = video_studio_lib::commands::payload_for_test(Some(&Err(err)));
    assert!(!p.ok);
    assert!(p.status.is_none());
    assert!(p.error.unwrap().contains("newer"));
}

#[test]
fn payload_serializes_to_camel_case_contract() {
    let dir = tempfile::tempdir().unwrap();
    let (_c, status) = media_core::db::open(&dir.path().join("app.db")).unwrap();
    let json = serde_json::to_value(video_studio_lib::commands::payload_for_test(Some(&Ok(
        status,
    ))))
    .unwrap();
    assert!(json.get("ok").is_some());
    for k in [
        "schemaVersion",
        "appSchemaVersion",
        "integrityOk",
        "journalMode",
        "foreignKeys",
    ] {
        assert!(json["status"].get(k).is_some(), "missing status.{k}");
    }
    assert!(
        json.get("error").is_none(),
        "error must be omitted on success"
    );
}

#[test]
fn app_info_matches_package() {
    let app = app();
    let i = video_studio_lib::commands::app_info(app.handle().clone());
    assert_eq!(i.version, "0.1.0");
    assert!(i.tauri_version.starts_with("2."));
    assert_eq!(i.platform, std::env::consts::OS);
}
