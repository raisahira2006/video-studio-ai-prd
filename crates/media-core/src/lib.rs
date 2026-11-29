//! media-core — lapisan native Video Studio (TRD §6).
//!
//! Slice S0: bootstrap database (`db`). Slice S1: gate kepatuhan FFmpeg
//! (`ffmpeg_gate`), probe (`probe`), encode frame → H.264 (`encode`, dan renderer sidecar (`renderer`).
//!
//! Aturan penting: **`db/schema.sql` dimuat apa adanya** (fingerprint SHA-256
//! dihitung dari berkas itu sendiri). Tidak ada salinan DDL di dalam crate ini —
//! salinan kedua akan melenceng dan itulah yang ingin dicegah (IMPLEMENTATION §5).

pub mod adaptive;
pub mod assembly;
pub mod assets;
pub mod canon;
pub mod compliance;
pub mod db;
pub mod encode;
pub mod export;
pub mod ffmpeg_gate;
pub mod http;
pub mod install;
pub mod keychain;
pub mod library;
pub mod media_download;
pub mod packs;
pub mod pricing;
pub mod probe;
pub mod provider;
pub mod provider_store;
pub mod queue;
pub mod render_executor;
pub mod render_queue;
pub mod renderer;
pub mod retry;
pub mod scene;
pub mod script;
pub mod stage;
pub mod subtitles;

pub use db::{DbError, DbStatus, MIGRATIONS, SCHEMA_BASELINE_VERSION};

/// SHA-256 hex dari potongan bytes (satu implementasi untuk seluruh crate).
pub fn sha256_hex(bytes: &[u8]) -> String {
    db::schema_fingerprint(bytes)
}
