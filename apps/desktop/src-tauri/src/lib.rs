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
pub mod state;

/// Wiring aplikasi; `R` disimpulkan di `run()` (`tauri::Wry`).
pub fn builder<R: tauri::Runtime>() -> tauri::Builder<R> {
    let builder: tauri::Builder<R> = tauri::Builder::<R>::new()
        .manage(state::AppState::default())
        .setup(|app| {
            // DB dibuka di sini: window hanya tampil setelah skema siap.
            // Kegagalan open (skema lebih baru dari aplikasi, disk penuh, korup)
            // tampil sebagai banner lewat `app.db.status`, tidak disembunyikan.
            state::init(app.handle());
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
                }
            })
            .invoke_handler(tauri::generate_handler![
                commands::db_status,
                commands::app_info,
                commands::smoke::smoke_marker,
            ])
    } else {
        builder.invoke_handler(tauri::generate_handler![
            commands::db_status,
            commands::app_info,
        ])
    }
}

pub fn run() {
    builder::<tauri::Wry>()
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
