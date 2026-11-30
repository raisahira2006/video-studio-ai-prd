//! Root library Tauri. `run()` memanggil `builder()`, dan uji memakai `builder()`
//! yang sama — jadi setup di uji tidak bisa berbeda dari binary.
//!
//! **Kenapa command generik `<R: Runtime>` dipertahankan:**
//! `commands::app_info` butuh `AppHandle<R>`; Tauri 2 mendukung command generik
//! (docs "Accessing an AppHandle in Commands"), dan tanpa generic command
//! terikat ke `AppHandle<Wry>` sehingga helper payload-nya tidak bisa dipakai
//! uji. Pembatasan toolkit: `tauri::generate_handler!` menolak turbofish, jadi
//! runtime disimpulkan lewat `let builder: tauri::Builder<Wry> = ...` sebelum
//! `.invoke_handler(...)` — bukan lewat anotasi di dalam makro.

pub mod commands;
pub mod keychain_os;
pub mod state;
pub mod ui_test;

/// Wiring aplikasi; `R` disimpulkan di `run()` (`tauri::Wry`).
pub fn builder<R: tauri::Runtime>() -> tauri::Builder<R> {
    let builder: tauri::Builder<R> = tauri::Builder::<R>::new()
        .manage(state::AppState::default())
        .setup(|app| {
            // DB dibuka di sini: window hanya tampil setelah skema siap.
            // Kegagalan open (skema lebih baru dari aplikasi, disk penuh, korup)
            // tampil sebagai banner lewat `app.db.status`, tidak disembunyikan.
            state::init(app.handle());
            // Window dibuat `visible: false` di config: tampilkan HANYA setelah
            // DB siap. Tanpa ini pengguna melihat window kosong ~25 s (terukur
            // saat verifikasi paket) dan mengira aplikasi hang. Bila DB gagal
            // dibuka, window tetap ditampilkan — banner error-nya justru harus
            // terlihat.
            use tauri::Manager;
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.show();
            }
            Ok(())
        });
    // `smoke_marker` hanya di build debug: bukti IPC proses nyata tanpa
    // menambah command di rilis.
    if cfg!(debug_assertions) {
        builder
            .on_page_load(|w, payload| {
                // Bukti dari dalam webview: hanya di build debug, tulis penanda
                // tahap. Tidak ada command tambahan yang diekspos ke rilis.
                if cfg!(debug_assertions)
                    && payload.event() == tauri::webview::PageLoadEvent::Finished
                {
                    let _ = w.eval("console.log('[vs] page loaded')");
                    // Uji UI opsional (debug + env dari induk). Tidak aktif normal.
                    if let Some(r) = ui_test::maybe_run(w) {
                        eprintln!("[vs] ui-test: {r}");
                    }
                }
            })
            .invoke_handler(tauri::generate_handler![
                commands::db_status,
                commands::app_info,
                commands::smoke::smoke_marker,
                ui_test::ui_test_result,
                commands::feature::workspace_list,
                commands::feature::project_create,
                commands::feature::project_board,
                commands::feature::project_stage,
                commands::feature::project_next_step,
                commands::feature::project_set_stage,
                commands::feature::brief_save,
                commands::feature::brief_get,
                commands::provider_cmd::provider_list,
                commands::provider_cmd::provider_set_key,
                commands::provider_cmd::provider_clear_key,
                commands::provider_cmd::provider_test,
                commands::provider_cmd::model_list,
                commands::provider_cmd::model_add,
                commands::provider_cmd::task_model_list,
                commands::provider_cmd::task_model_set,
                commands::provider_cmd::brief_generate,
                commands::provider_cmd::script_generate,
                commands::feature::script_latest,
                commands::feature::script_insert,
                commands::feature::script_update,
                commands::feature::script_approve,
                commands::feature::script_render_gate,
                commands::feature::asset_import,
                commands::feature::asset_list,
                commands::feature::compliance_evaluate,
                commands::feature::compliance_rulesets,
                commands::feature::render_create,
                commands::feature::render_queue_rows,
                commands::feature::render_cancel,
                commands::feature::render_recover,
                commands::feature::scene_check,
                commands::feature::scene_render_gate,
                commands::feature::pack_installed,
                commands::feature::pack_apply_update,
                commands::feature::pack_rollback,
                commands::feature::metrics_import_csv,
                commands::feature::metric_compare,
                commands::feature::install_preflight,
                commands::feature::first_run,
                commands::feature::library_recipes,
                commands::feature::library_script_save,
                commands::feature::library_scripts_search,
                commands::feature::library_apply_script,
                commands::feature::library_apply_recipe,
                commands::feature::export_variants,
                commands::feature::legal_notice_path,
            ])
    } else {
        builder.invoke_handler(tauri::generate_handler![
            commands::db_status,
            commands::app_info,
            commands::feature::workspace_list,
            commands::feature::project_create,
            commands::feature::project_board,
            commands::feature::project_stage,
            commands::feature::project_next_step,
            commands::feature::project_set_stage,
            commands::feature::brief_save,
            commands::feature::script_latest,
            commands::feature::script_insert,
            commands::feature::script_update,
            commands::feature::script_approve,
            commands::feature::script_render_gate,
            commands::feature::asset_import,
            commands::feature::asset_list,
            commands::feature::compliance_evaluate,
            commands::feature::compliance_rulesets,
            commands::feature::render_create,
            commands::feature::render_queue_rows,
            commands::feature::render_cancel,
            commands::feature::render_recover,
            commands::feature::scene_check,
            commands::feature::scene_render_gate,
            commands::feature::pack_installed,
            commands::feature::pack_apply_update,
            commands::feature::pack_rollback,
            commands::feature::metrics_import_csv,
            commands::feature::metric_compare,
            commands::feature::install_preflight,
            commands::feature::first_run,
            commands::feature::library_recipes,
            commands::feature::library_script_save,
            commands::feature::library_scripts_search,
            commands::feature::library_apply_script,
            commands::feature::library_apply_recipe,
            commands::feature::export_variants,
            commands::feature::legal_notice_path,
        ])
    }
}

pub fn run() {
    builder::<tauri::Wry>()
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
