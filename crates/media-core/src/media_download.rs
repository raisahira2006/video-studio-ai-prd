//! Unduh media dari provider (menggantikan `E_MEDIA_URL_PENDING`).
//!
//! Aturan keamanan yang dijaga:
//!
//! 1. **Hanya https** (atau http ke localhost untuk server lokal). URL media
//!    tidak boleh menurunkan skema setelah provider menjawab — itu jalur
//!    downgrade yang khas.
//! 2. **Batas ukuran sebelum & selama unduh.** `Content-Length` diperiksa, dan
//!    byte dibaca dengan batas keras (`MAX_MEDIA_BYTES`), bukan
//!    "percaya ukuran lalu baca semuanya".
//! 3. **Content-Type tidak dipercaya buta**: harus salah satu media yang
//!    didukung, dan ekstensi diturunkan dari situ (bukan dari nama file di URL,
//!    yang dikendalikan pihak luar).
//! 4. **Checksum bila disediakan provider** (`sha256`) diverifikasi sebelum
//!    file masuk library; ketidakcocokan = gagal, file dihapus.
//! 5. **Tidak ada redirect otomatis** ke skema lain: redirect dilaporkan.

use crate::assets::{self, AssetError};
use rusqlite::Connection;
use std::io::Write;
use std::path::{Path, PathBuf};

/// Batas ukuran media (sama dengan eksekutor).
pub const MAX_MEDIA_BYTES: usize = 512 * 1024 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum MediaError {
    #[error("E_MEDIA_URL_UNSAFE: {0}")]
    UnsafeUrl(String),
    #[error("E_MEDIA_TYPE: content-type tidak didukung: {0}")]
    BadType(String),
    #[error("E_MEDIA_TOO_LARGE: {0} byte melebihi batas")]
    TooLarge(u64),
    #[error("E_MEDIA_EMPTY: unduhan kosong")]
    Empty,
    #[error("E_MEDIA_CHECKSUM: sha256 tidak cocok (harap {expected})")]
    Checksum { expected: String },
    #[error("E_MEDIA_DOWNLOAD: {0}")]
    Download(String),
    #[error("io: {0}")]
    Io(String),
    #[error(transparent)]
    Asset(#[from] AssetError),
}

impl From<std::io::Error> for MediaError {
    fn from(e: std::io::Error) -> Self {
        MediaError::Io(e.to_string())
    }
}

/// Transport unduh. Diinjeksi agar uji tidak menyentuh jaringan.
pub trait DownloadTransport {
    /// Mulai unduhan; mengembalikan stream + metadata.
    fn get(&self, url: &str) -> Result<Box<dyn DownloadStream>, String>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamMeta {
    pub status: u16,
    pub content_type: Option<String>,
    pub content_length: Option<u64>,
    /// Lokasi redirect (3xx) bila ada — tidak diikuti otomatis.
    pub location: Option<String>,
}

pub trait DownloadStream {
    fn meta(&self) -> &StreamMeta;
    fn read(&mut self, buf: &mut [u8]) -> Result<usize, String>;
}

/// Validasi URL media sebelum menyentuh jaringan.
pub fn validate_url(url: &str) -> Result<(), MediaError> {
    let lower = url.to_ascii_lowercase();
    let is_local = lower.starts_with("http://127.0.0.1") || lower.starts_with("http://localhost");
    if !lower.starts_with("https://") && !is_local {
        return Err(MediaError::UnsafeUrl(format!(
            "butuh https (atau localhost): {url}"
        )));
    }
    if lower.contains(char::is_whitespace) {
        return Err(MediaError::UnsafeUrl("URL memuat spasi".into()));
    }
    if url.len() > 2048 {
        return Err(MediaError::UnsafeUrl("URL terlalu panjang".into()));
    }
    Ok(())
}

/// Pemetaan content-type → ekstensi (whitelist). Parameter setelah `;` dibuang.
pub fn ext_for_content_type(ct: &str) -> Option<&'static str> {
    let base = ct
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    Some(match base.as_str() {
        "video/mp4" => "mp4",
        "video/webm" => "webm",
        "video/quicktime" => "mov",
        "image/png" => "png",
        "image/jpeg" => "jpg",
        "image/webp" => "webp",
        "audio/mpeg" => "mp3",
        "audio/wav" | "audio/x-wav" => "wav",
        "audio/mp4" => "m4a",
        "audio/ogg" => "ogg",
        "application/json" => "json",
        "image/gif" => "gif",
        _ => return None,
    })
}

/// Hasil unduhan yang sudah tersimpan sebagai asset.
#[derive(Debug, Clone, PartialEq)]
pub struct Downloaded {
    pub asset_id: String,
    pub sha256: String,
    pub bytes: usize,
    pub ext: String,
}

/// Unduh media ke staging, verifikasi, lalu impor ke library.
///
/// `expected_sha256` opsional (bila provider menyediakan checksum).
pub fn download_to_asset<T: DownloadTransport + ?Sized>(
    transport: &T,
    conn: &Connection,
    library_root: &Path,
    staging: &Path,
    url: &str,
    expected_sha256: Option<&str>,
    source_kind: &str,
) -> Result<Downloaded, MediaError> {
    validate_url(url)?;
    let mut stream = transport.get(url).map_err(MediaError::Download)?;
    let meta = stream.meta().clone();

    if (300..400).contains(&meta.status) {
        // Redirect tidak diikuti: skema tujuan tidak dapat diverifikasi di sini.
        return Err(MediaError::Download(format!(
            "redirect tidak diikuti (status {}, lokasi {:?})",
            meta.status, meta.location
        )));
    }
    if !(200..300).contains(&meta.status) {
        return Err(MediaError::Download(format!("status {}", meta.status)));
    }
    let ct = meta
        .content_type
        .clone()
        .ok_or_else(|| MediaError::BadType("(tidak ada)".into()))?;
    let ext = ext_for_content_type(&ct)
        .ok_or_else(|| MediaError::BadType(ct.clone()))?
        .to_string();

    if let Some(len) = meta.content_length {
        if len > MAX_MEDIA_BYTES as u64 {
            return Err(MediaError::TooLarge(len));
        }
    }

    std::fs::create_dir_all(staging)?;
    let tmp: PathBuf = staging.join(format!(
        "dl-{}-{}.{}",
        std::process::id(),
        &crate::sha256_hex(url.as_bytes())[..12],
        ext
    ));
    let result = (|| -> Result<Vec<u8>, MediaError> {
        let mut file = std::fs::File::create(&tmp)?;
        let mut buf = vec![0u8; 64 * 1024];
        let mut total: usize = 0;
        loop {
            let n = stream.read(&mut buf).map_err(MediaError::Download)?;
            if n == 0 {
                break;
            }
            total += n;
            // Batas keras: jangan percaya Content-Length (bisa bohong/absen).
            if total > MAX_MEDIA_BYTES {
                return Err(MediaError::TooLarge(total as u64));
            }
            file.write_all(&buf[..n])?;
        }
        file.flush()?;
        if total == 0 {
            return Err(MediaError::Empty);
        }
        let mut bytes = Vec::with_capacity(total);
        std::io::copy(&mut std::fs::File::open(&tmp)?, &mut bytes)?;
        Ok(bytes)
    })();

    let bytes = match result {
        Ok(b) => b,
        Err(e) => {
            let _ = std::fs::remove_file(&tmp);
            return Err(e);
        }
    };

    let sha = crate::sha256_hex(&bytes);
    if let Some(expected) = expected_sha256 {
        if !expected.eq_ignore_ascii_case(&sha) {
            let _ = std::fs::remove_file(&tmp);
            return Err(MediaError::Checksum {
                expected: expected.to_string(),
            });
        }
    }

    let mut spec = assets::ImportSpec::upload(&tmp);
    spec.source_kind = source_kind.to_string();
    spec.meta_json = Some(serde_json::json!({ "downloadedFrom": host_only(url) }).to_string());
    // Impor menyalin isi ke path content-addressed; file staging dihapus setelahnya.
    let imported = assets::import(conn, library_root, &spec);
    let _ = std::fs::remove_file(&tmp);
    let imported = imported?;
    Ok(Downloaded {
        asset_id: imported.asset_id,
        sha256: sha,
        bytes: bytes.len(),
        ext,
    })
}

/// Hanya skema+host (tanpa query/path) — untuk metadata; tidak membocorkan token
/// yang kadang ditempel di query string URL.
pub fn host_only(url: &str) -> String {
    let without_scheme = url.split("://").nth(1).unwrap_or(url);
    let host = without_scheme.split('/').next().unwrap_or("");
    let scheme = url.split("://").next().unwrap_or("https");
    format!("{scheme}://{host}")
}
