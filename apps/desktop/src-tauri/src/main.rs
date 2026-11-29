//! Binary entry point. `windows_subsystem` mencegah jendela konsol di Windows
//! pada build rilis (pola Tauri 2).

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    video_studio_lib::run()
}
