//! S5-C — Kebijakan retry & backoff (TRD §4.2, IMPLEMENTATION §2.3).
//!
//! Aturan dari dokumen, diterapkan apa adanya:
//!
//! ```text
//! backoff = min(60s, 1s * 2^attempts) + jitter(0..500ms); batas 5 percobaan
//! ```
//!
//! Pembagian tanggung jawab yang disengaja:
//!
//! - **Klasifikasi** kesalahan (`ProviderError` → `RetryPolicy`) menentukan
//!   *apakah* percobaan diulang. 429 **tidak** menambah `attempts` (bukan
//!   kesalahan unit, hanya penjadwalan ulang) — begitu pula rate limit lokal.
//! - **Penjadwalan** (`retry_after`) memutuskan *kapan* diulang, dihitung dari
//!   `attempts` yang tersimpan di DB, bukan dari penghitung di memori. Proses
//!   yang di-restart memakai angka yang sama, sehingga tidak bisa "lupa" sudah
//!   gagal 5 kali.
//! - **Jitter** selalu berasal dari sumber ber-seed yang dapat diinjeksi. Uji
//!   memakai generator deterministik; produksi memakai waktu.
//!
//! Yang **tidak** dilakukan: fallback otomatis ke model lain (FR-03.6: ditawarkan,
//! bukan otomatis) dan pengulangan permintaan non-idempoten tanpa `request_hash`.

use crate::provider::ProviderError;
use rusqlite::{params, Connection};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Batas percobaan per unit (TRD §4.2).
pub const MAX_ATTEMPTS: u32 = 5;
/// Backoff maksimum.
pub const MAX_BACKOFF_SECS: u64 = 60;
/// Jitter maksimum.
pub const MAX_JITTER_MS: u64 = 500;

/// Keputusan untuk satu kegagalan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RetryDecision {
    /// Coba lagi setelah `delay`; `counts_as_attempt` menentukan apakah
    /// `attempts` dinaikkan (429 & rate limit = false).
    Retry {
        delay: Duration,
        counts_as_attempt: bool,
    },
    /// Gagal permanen untuk unit ini; job harus menawarkan fallback/manual.
    GiveUp { reason: String },
}

/// Sumber jitter. Produksi: waktu nyata. Uji: nilai tetap/berurutan.
pub trait Jitter {
    /// Jitter dalam milidetik, 0..=MAX_JITTER_MS.
    fn jitter_ms(&self) -> u64;
}

/// Jitter dari jam sistem (tidak kriptografis — hanya untuk menyebar beban).
pub struct TimeJitter;

impl Jitter for TimeJitter {
    fn jitter_ms(&self) -> u64 {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.subsec_nanos() as u64)
            .unwrap_or(0);
        nanos % (MAX_JITTER_MS + 1)
    }
}

/// Jitter deterministik untuk uji.
pub struct FixedJitter(pub u64);
impl Jitter for FixedJitter {
    fn jitter_ms(&self) -> u64 {
        self.0.min(MAX_JITTER_MS)
    }
}

/// Backoff eksponensial tanpa jitter: `min(60, 2^attempts)` detik.
/// `attempts` = jumlah percobaan yang SUDAH gagal (0 untuk kegagalan pertama).
pub fn backoff_base(attempts: u32) -> u64 {
    let exp = 1u64.checked_shl(attempts.min(16)).unwrap_or(u64::MAX);
    exp.min(MAX_BACKOFF_SECS)
}

/// Backoff lengkap dengan jitter.
pub fn backoff(attempts: u32, jitter: &dyn Jitter) -> Duration {
    Duration::from_millis(backoff_base(attempts) * 1000 + jitter.jitter_ms())
}

/// Terjemahkan kesalahan provider menjadi keputusan retry.
///
/// `attempts` = percobaan yang sudah gagal untuk unit ini.
pub fn decide(err: &ProviderError, attempts: u32, jitter: &dyn Jitter) -> RetryDecision {
    match err {
        ProviderError::AuthFailed => RetryDecision::GiveUp {
            reason: "kredensial ditolak (401/403): perbaiki kunci, bukan diulang".into(),
        },
        ProviderError::InvalidRequest(m) => RetryDecision::GiveUp {
            reason: format!("permintaan ditolak provider: {m}"),
        },
        ProviderError::Fatal(m) => RetryDecision::GiveUp {
            reason: format!("galat fatal: {m}"),
        },
        ProviderError::RateLimited { retry_after_s } => {
            // 429: bukan kesalahan unit → attempts tidak bertambah, tetapi
            // tetap menunggu (hormati Retry-After dari provider bila ada).
            let wait = retry_after_s
                .map(|s| s.min(MAX_BACKOFF_SECS))
                .unwrap_or_else(|| backoff_base(attempts));
            RetryDecision::Retry {
                delay: Duration::from_millis(wait * 1000 + jitter.jitter_ms()),
                counts_as_attempt: false,
            }
        }
        ProviderError::Retryable => {
            if attempts >= MAX_ATTEMPTS {
                RetryDecision::GiveUp {
                    reason: format!("melewati {MAX_ATTEMPTS} percobaan"),
                }
            } else {
                RetryDecision::Retry {
                    delay: backoff(attempts, jitter),
                    counts_as_attempt: true,
                }
            }
        }
    }
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum RetryError {
    #[error("unit tidak ditemukan: {0}")]
    UnitNotFound(String),
    #[error("sqlite: {0}")]
    Sqlite(String),
}

impl From<rusqlite::Error> for RetryError {
    fn from(e: rusqlite::Error) -> Self {
        RetryError::Sqlite(e.to_string())
    }
}

/// Keadaan percobaan satu unit menurut DB.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnitAttempts {
    pub attempts: u32,
    pub state: String,
}

pub fn attempts_of(conn: &Connection, unit_id: &str) -> Result<UnitAttempts, RetryError> {
    conn.query_row(
        "SELECT attempts, state FROM render_unit WHERE id = ?1",
        [unit_id],
        |r| {
            Ok(UnitAttempts {
                attempts: r.get::<_, i64>(0)? as u32,
                state: r.get(1)?,
            })
        },
    )
    .map_err(|e| match e {
        rusqlite::Error::QueryReturnedNoRows => RetryError::UnitNotFound(unit_id.into()),
        other => RetryError::Sqlite(other.to_string()),
    })
}

/// Terapkan keputusan ke DB dan kembalikan delay yang harus ditunggu.
///
/// - `Retry{counts_as_attempt: true}` → `attempts += 1`, unit `queued`.
/// - `Retry{counts_as_attempt: false}` → `attempts` tetap, unit `queued`.
/// - `GiveUp` → unit tetap `failed` + job `failed` (tidak ada retry diam-diam).
pub fn apply(
    conn: &Connection,
    unit_id: &str,
    decision: &RetryDecision,
    reason: &str,
) -> Result<Option<Duration>, RetryError> {
    match decision {
        RetryDecision::Retry {
            delay,
            counts_as_attempt,
        } => {
            let before = attempts_of(conn, unit_id)?;
            if before.state != "failed" {
                return Err(RetryError::Sqlite(format!(
                    "unit {unit_id} tidak bisa dijadwalkan ulang (state={})",
                    before.state
                )));
            }
            if *counts_as_attempt {
                conn.execute(
                    "UPDATE render_unit SET state='queued', attempts = attempts + 1,
                            started_at = NULL, finished_at = NULL
                     WHERE id = ?1 AND state = 'failed'",
                    [unit_id],
                )?;
            } else {
                conn.execute(
                    "UPDATE render_unit SET state='queued', started_at = NULL, finished_at = NULL
                     WHERE id = ?1 AND state = 'failed'",
                    [unit_id],
                )?;
            }
            // Bila UPDATE tidak mengenai baris (unit tidak dalam state failed),
            // keadaan di DB tidak berubah; pemanggil harus memperlakukannya
            // sebagai kegagalan logika, bukan sukses diam-diam.
            let a = attempts_of(conn, unit_id)?;
            if a.state != "queued" {
                return Err(RetryError::Sqlite(format!(
                    "unit {unit_id} tidak bisa dijadwalkan ulang (state={})",
                    a.state
                )));
            }
            Ok(Some(*delay))
        }
        RetryDecision::GiveUp { .. } => {
            // Alasan disimpan dari keputusan (bukan dari pemanggil yang bisa
            // mengirim teks kosong/keliru); `reason` hanya dipakai bila
            // keputusan tidak membawa alasannya sendiri.
            conn.execute(
                "UPDATE render_unit SET state='failed',
                        finished_at = strftime('%Y-%m-%dT%H:%M:%fZ','now')
                 WHERE id = ?1",
                [unit_id],
            )?;
            let job: String = conn.query_row(
                "SELECT job_id FROM render_unit WHERE id=?1",
                [unit_id],
                |r| r.get(0),
            )?;
            conn.execute(
                "UPDATE render_job SET state='failed', error_message = ?2,
                        finished_at = strftime('%Y-%m-%dT%H:%M:%fZ','now')
                 WHERE id = ?1 AND state IN ('running','paused')",
                params![
                    job,
                    truncate(reason_of(decision).as_deref().unwrap_or(reason), 300)
                ],
            )?;
            Ok(None)
        }
    }
}

fn reason_of(d: &RetryDecision) -> Option<String> {
    match d {
        RetryDecision::GiveUp { reason } => Some(reason.clone()),
        RetryDecision::Retry { .. } => None,
    }
}

fn truncate(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

/// Jumlah unit yang menunggu retry (state `queued` dengan attempts > 0) untuk
/// sebuah job — dipakai scheduler untuk memutuskan kapan boleh menghitung ulang.
pub fn pending_retries(conn: &Connection, job_id: &str) -> Result<u32, RetryError> {
    let n: i64 = conn.query_row(
        "SELECT COUNT(*) FROM render_unit WHERE job_id = ?1 AND state='queued' AND attempts > 0",
        [job_id],
        |r| r.get(0),
    )?;
    Ok(n as u32)
}
