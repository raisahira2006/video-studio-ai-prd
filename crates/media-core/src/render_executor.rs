//! Eksekutor unit **nyata** — menyambungkan antrean render (S5) ke provider AI
//! (S3) dan assembler klip (S5-E1).
//!
//! Sebelum modul ini, uji end-to-end memakai eksekutor sintetis. Eksekutor ini
//! adalah jalur produksi: satu unit `video`/`image`/`tts` memanggil provider,
//! menyimpan hasilnya sebagai asset content-addressed, lalu mencatat biaya.
//!
//! Kontrak yang dijaga:
//!
//! 1. **Kunci/token tidak pernah dicatat.** `ProviderError` hanya menyimpan
//!    status & ringkasan body; tidak ada header yang masuk log.
//! 2. **Kegagalan dipetakan ke `UnitOutcome`**, bukan panic: `Retryable` untuk
//!    5xx/timeout, `Fatal` untuk 4xx selain 429 — kebijakan retry (S5-C) yang
//!    memutuskan pengulangan.
//! 3. **Biaya dicatat hanya bila unit benar-benar selesai** (ADR-009: snapshot
//!    harga per unit, bukan tebakan).
//! 4. **Tidak ada fallback diam-diam** ke model lain (FR-03.6: fallback
//!    ditawarkan, bukan otomatis).

use crate::assets::{self, AssetError, ImportSpec};
use crate::provider::{self, CapabilityRequest, HttpTransport, ProviderConfig, ProviderError};
use crate::render_queue::{UnitExecutor, UnitOutcome, UnitRef};
use rusqlite::{params, Connection};
use std::path::{Path, PathBuf};

/// Hasil panggilan provider yang relevan untuk antrean.
#[derive(Debug, Clone, PartialEq)]
pub enum ProviderOutcome {
    /// Provider mengembalikan URL atau byte media.
    Media {
        url: Option<String>,
        bytes: Option<Vec<u8>>,
        content_type: Option<String>,
    },
    /// Provider mengembalikan teks (mis. script, TTS tanpa file).
    Text(String),
}

/// Batas atas unduhan media dari provider (mencegah memori habis).
pub const MAX_MEDIA_BYTES: usize = 512 * 1024 * 1024;

/// Penalaran satu unit → satu panggilan provider.
pub trait StepPlanner {
    /// Susun permintaan untuk sebuah unit. `None` = unit tidak butuh provider
    /// (mis. kind `assembly`).
    fn plan(&self, unit: &UnitRef) -> Option<CapabilityRequest>;
    /// Ekstrak media/teks dari respons.
    fn parse(&self, unit: &UnitRef, body: &serde_json::Value) -> Result<ProviderOutcome, String>;
    /// Ekstensi file hasil (menentukan `asset.kind`).
    fn ext_for(&self, unit: &UnitRef, outcome: &ProviderOutcome) -> String;
}

#[derive(Debug, thiserror::Error)]
pub enum ExecutorError {
    #[error("io: {0}")]
    Io(String),
    #[error("provider belum dikonfigurasi untuk unit {0}")]
    NoProvider(String),
    #[error("secret tidak tersedia: {0}")]
    NoSecret(String),
    #[error(transparent)]
    Asset(#[from] AssetError),
    #[error("sqlite: {0}")]
    Sqlite(String),
    #[error("unduhan media gagal: {0}")]
    Download(String),
}

impl From<std::io::Error> for ExecutorError {
    fn from(e: std::io::Error) -> Self {
        ExecutorError::Io(e.to_string())
    }
}

impl From<rusqlite::Error> for ExecutorError {
    fn from(e: rusqlite::Error) -> Self {
        ExecutorError::Sqlite(e.to_string())
    }
}

/// Eksekutor produksi.
pub struct ProviderExecutor<'a, T: HttpTransport, P: StepPlanner> {
    pub conn: &'a Connection,
    pub transport: &'a T,
    pub config: &'a ProviderConfig,
    /// Kunci dibaca dari keychain **oleh pemanggil**; tidak disimpan di sini.
    pub secret: &'a str,
    pub planner: &'a P,
    pub library_root: PathBuf,
    /// Folder sementara untuk unduhan sebelum masuk library.
    pub staging: PathBuf,
    /// Transport unduh media (provider sering mengembalikan URL, bukan byte).
    /// `None` = URL dilaporkan sebagai `E_MEDIA_URL_PENDING` (perilaku lama).
    pub downloader: Option<&'a dyn crate::media_download::DownloadTransport>,
    pub last_error: Option<ProviderError>,
    pub downloaded: Option<Vec<u8>>,
}

impl<T: HttpTransport, P: StepPlanner> ProviderExecutor<'_, T, P> {
    fn store_asset(
        &self,
        unit: &UnitRef,
        ext: &str,
        bytes: &[u8],
    ) -> Result<String, ExecutorError> {
        std::fs::create_dir_all(&self.staging)?;
        let tmp = self.staging.join(format!("{}.{}", unit.id, ext));
        std::fs::write(&tmp, bytes)?;
        let mut spec = ImportSpec::upload(&tmp);
        spec.source_kind = "ai_generated".into();
        spec.meta_json = Some(
            serde_json::json!({
                "provider": self.config.id,
                "unit": unit.id,
                "kind": unit.kind,
                "model": unit.model_id,
            })
            .to_string(),
        );
        let imported = assets::import(self.conn, &self.library_root, &spec)?;
        // File staging tidak dibutuhkan lagi setelah masuk library.
        let _ = std::fs::remove_file(&tmp);
        Ok(imported.asset_id)
    }
}

impl<T: HttpTransport, P: StepPlanner> UnitExecutor for ProviderExecutor<'_, T, P> {
    fn run(&mut self, unit: &UnitRef) -> UnitOutcome {
        self.last_error = None;
        let Some(req) = self.planner.plan(unit) else {
            // Tidak butuh provider: bukan kegagalan, tetapi juga bukan artefak.
            return UnitOutcome::Skipped("unit tidak memerlukan provider".into());
        };
        let resp = match provider::call(self.transport, self.config, self.secret, &req) {
            Ok(r) => r,
            Err(e) => {
                let retryable = e.is_retryable();
                self.last_error = Some(e.clone());
                return if retryable {
                    UnitOutcome::Retryable(format!("provider: {e}"))
                } else {
                    UnitOutcome::Fatal(format!("provider: {e}"))
                };
            }
        };
        let outcome = match self.planner.parse(unit, &resp.body) {
            Ok(o) => o,
            Err(msg) => {
                // Bentuk respons tak terduga: bukan kesalahan sementara.
                return UnitOutcome::Fatal(format!("respons provider tidak dikenali: {msg}"));
            }
        };
        match outcome {
            ProviderOutcome::Media { bytes: Some(b), .. } if !b.is_empty() => {
                let outcome_clone = ProviderOutcome::Media {
                    url: None,
                    bytes: None,
                    content_type: None,
                };
                if b.len() > MAX_MEDIA_BYTES {
                    return UnitOutcome::Fatal(format!("media {} byte melebihi batas", b.len()));
                }
                let ext = self.planner.ext_for(unit, &outcome_clone);
                match self.store_asset(unit, &ext, &b) {
                    Ok(id) => UnitOutcome::Done {
                        output_asset_id: Some(id),
                        cost_usd: 0.0,
                    },
                    Err(e) => UnitOutcome::Fatal(format!("simpan asset: {e}")),
                }
            }
            ProviderOutcome::Media { url: Some(u), .. } => {
                let Some(dl) = self.downloader else {
                    return UnitOutcome::Fatal(format!(
                        "E_MEDIA_URL_PENDING: unduh terpisah dari {u}"
                    ));
                };
                match crate::media_download::download_to_asset(
                    dl,
                    self.conn,
                    &self.library_root,
                    &self.staging,
                    &u,
                    None,
                    "ai_generated",
                ) {
                    Ok(d) => UnitOutcome::Done {
                        output_asset_id: Some(d.asset_id),
                        cost_usd: 0.0,
                    },
                    Err(e) => {
                        // Kegagalan jaringan layak dicoba lagi; pelanggaran
                        // kebijakan (skema/tipe/ukuran) tidak.
                        let msg = format!("unduhan media: {e}");
                        match e {
                            crate::media_download::MediaError::Download(_) => {
                                UnitOutcome::Retryable(msg)
                            }
                            _ => UnitOutcome::Fatal(msg),
                        }
                    }
                }
            }
            ProviderOutcome::Media { .. } => {
                UnitOutcome::Fatal("provider tidak mengembalikan media".into())
            }
            ProviderOutcome::Text(t) => {
                // Teks disimpan sebagai asset .txt agar hasilnya tetap auditabel.
                match self.store_asset(unit, "json", t.as_bytes()) {
                    Ok(id) => UnitOutcome::Done {
                        output_asset_id: Some(id),
                        cost_usd: 0.0,
                    },
                    Err(e) => UnitOutcome::Fatal(format!("simpan teks: {e}")),
                }
            }
        }
    }
}

/// Catat biaya nyata unit setelah selesai (ADR-009). Idempoten per unit.
pub fn record_unit_cost(
    conn: &Connection,
    unit_id: &str,
    cost_usd: f64,
) -> Result<(), rusqlite::Error> {
    conn.execute(
        "UPDATE render_unit SET cost_usd = ?2 WHERE id = ?1",
        params![unit_id, cost_usd],
    )?;
    Ok(())
}

/// Lokasi folder staging untuk unduhan sementara.
pub fn staging_dir(root: &Path) -> PathBuf {
    root.join("staging")
}
