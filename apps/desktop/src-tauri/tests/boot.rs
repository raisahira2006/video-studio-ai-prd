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

/// Review S12: daftar command fitur harus sinkron dengan yang didaftarkan.
///
/// Pendaftaran sungguhan hanya bisa dibuktikan di proses nyata
/// (`scripts/smoke-desktop.sh`). Yang bisa dijaga di sini: tidak ada command
/// yang dijanjikan di `FEATURE_COMMANDS` tetapi lupa didaftarkan, dan sebaliknya.
#[test]
fn every_feature_command_is_registered_in_build() {
    let src = include_str!("../src/lib.rs");
    for cmd in video_studio_lib::commands::feature::FEATURE_COMMANDS {
        let needle = format!("commands::feature::{cmd}");
        assert!(
            src.contains(&needle),
            "command '{cmd}' tidak terdaftar di lib.rs"
        );
    }
    // Jumlah kemunculan = 2 (debug & release handler) per command.
    for cmd in video_studio_lib::commands::feature::FEATURE_COMMANDS {
        let needle = format!("commands::feature::{cmd},");
        let n = src.matches(&needle).count();
        assert_eq!(n, 2, "command '{cmd}' muncul {n}× (harus 2: debug+release)");
    }
}

/// Setiap command fitur yang butuh DB harus menolak dengan jelas saat DB
/// belum siap, bukan panic.
#[test]
fn feature_commands_fail_closed_without_db() {
    use tauri::Manager;
    let app = app();
    let state = app.state::<video_studio_lib::state::AppState>();
    let e = video_studio_lib::commands::feature::workspace_list_for_test(&state).unwrap_err();
    assert!(e.contains("E_DB_UNAVAILABLE"), "{e}");
}
