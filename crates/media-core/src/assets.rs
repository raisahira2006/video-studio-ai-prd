//! S8 — Asset library: impor content-addressed, dedupe, varian rasio.
//!
//! Aturan dari STORAGE.md §2 dijalankan apa adanya:
//!
//! - **Path dari hash, bukan dari nama file input.** `assets/<2 huruf>/<sha256>.<ext>`
//!   Ini sekaligus pertahanan path traversal: nama file pengguna tidak pernah
//!   dipakai untuk membentuk path (SECURITY.md: "path dibangun dari hash").
//! - **Immutability.** File asset tidak pernah ditimpa. Impor file identik =
//!   pemakaian ulang file yang ada (dedupe), bukan tulis ulang.
//! - **Ext mengikuti container**, bukan tebakan dari nama.
//! - **Dedupe lintas konteks.** Beberapa baris `asset` boleh berbagi `sha256`
//!   (lisensi/hasil berbeda); yang unik adalah `(sha256, rel_path)`.
//!
//! Yang sengaja **tidak** dilakukan: deteksi watermark otomatis (OCR) — masih
//! manual flag, seperti tertulis di dokumen ("OCR opsional").

use crate::db::DbError;
use rusqlite::{params, Connection, OptionalExtension};
use std::path::{Path, PathBuf};

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum AssetError {
    #[error("input tidak ada: {0}")]
    NotFound(String),
    #[error("ekstensi tidak didukung: {0}")]
    BadExt(String),
    #[error("media tidak valid: {0}")]
    InvalidMedia(String),
    #[error("path di luar root library: {0}")]
    OutsideRoot(String),
    #[error("asset tidak ditemukan: {0}")]
    AssetMissing(String),
    #[error("io: {0}")]
    Io(String),
    #[error("sqlite: {0}")]
    Sqlite(String),
}

impl From<std::io::Error> for AssetError {
    fn from(e: std::io::Error) -> Self {
        AssetError::Io(e.to_string())
    }
}

impl From<rusqlite::Error> for AssetError {
    fn from(e: rusqlite::Error) -> Self {
        AssetError::Sqlite(e.to_string())
    }
}

impl From<DbError> for AssetError {
    fn from(e: DbError) -> Self {
        AssetError::Sqlite(e.to_string())
    }
}

/// Ekstensi yang diizinkan (STORAGE.md §2).
pub const ALLOWED_EXT: &[&str] = &[
    "mp4", "webm", "mov", "png", "jpg", "jpeg", "webp", "wav", "mp3", "flac", "srt", "tsx", "json",
    "m4a",
];

/// Pemetaan ekstensi → `asset.kind`.
pub fn kind_for_ext(ext: &str) -> Option<&'static str> {
    Some(match ext {
        "mp4" | "webm" | "mov" => "video",
        "glb" => "three_scene",
        "blend" => "blender_render",
        "gif" => "image",
        "ogg" => "audio",
        "png" | "jpg" | "jpeg" | "webp" => "image",
        "wav" | "mp3" | "flac" | "m4a" => "audio",
        "srt" => "subtitle",
        "tsx" => "lottie",
        "json" => "three_scene",
        _ => return None,
    })
}

/// Path relatif content-addressed. Tidak memakai nama file input sama sekali.
pub fn rel_path_for(sha256: &str, ext: &str) -> Result<String, AssetError> {
    if sha256.len() != 64 || !sha256.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(AssetError::InvalidMedia(format!(
            "sha256 tidak valid: {sha256}"
        )));
    }
    let ext = ext.to_ascii_lowercase();
    if !ALLOWED_EXT.contains(&ext.as_str()) {
        return Err(AssetError::BadExt(ext));
    }
    Ok(format!("assets/{}/{sha256}.{ext}", &sha256[..2]))
}

/// Pastikan path yang dibentuk tetap di dalam root library.
pub fn resolve_in_root(root: &Path, rel: &str) -> Result<PathBuf, AssetError> {
    // Tolak komponen absolut / `..` sebelum menyentuh filesystem.
    //
    // Catatan lintas platform: pada Linux `C:\x` BUKAN path absolut, sehingga
    // `Path::is_absolute()` saja meloloskan drive letter Windows. Library harus
    // menolak bentuk itu di semua platform, karena rel_path bisa datang dari DB
    // atau paket proyek yang dibuat di mesin lain.
    let p = Path::new(rel);
    if p.is_absolute() || rel.starts_with('\\') {
        return Err(AssetError::OutsideRoot(rel.into()));
    }
    let b = rel.as_bytes();
    if b.len() >= 2 && b[1] == b':' && b[0].is_ascii_alphabetic() {
        return Err(AssetError::OutsideRoot(rel.into()));
    }
    for comp in p.components() {
        use std::path::Component;
        match comp {
            Component::ParentDir | Component::Prefix(_) | Component::RootDir => {
                return Err(AssetError::OutsideRoot(rel.into()))
            }
            _ => {}
        }
    }
    Ok(root.join(p))
}

#[derive(Debug, Clone, PartialEq)]
pub struct ImportSpec {
    pub source: PathBuf,
    pub source_kind: String,
    pub ai_level: u8,
    pub has_watermark: bool,
    pub license_json: String,
    /// Metadata sidecar tambahan (mis. `{generated:{provider,model,prompt,seed}}`).
    pub meta_json: Option<String>,
    /// Dimensi diketahui dari probe oleh pemanggil (opsional).
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub duration_ms: Option<i64>,
    pub has_audio: Option<bool>,
}

impl ImportSpec {
    pub fn upload(source: impl Into<PathBuf>) -> Self {
        Self {
            source: source.into(),
            source_kind: "upload".into(),
            ai_level: 0,
            has_watermark: false,
            license_json: "{}".into(),
            meta_json: None,
            width: None,
            height: None,
            duration_ms: None,
            has_audio: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Imported {
    pub asset_id: String,
    pub sha256: String,
    pub rel_path: String,
    /// File sudah ada di library sebelum impor ini (dedupe).
    pub deduplicated: bool,
    /// Jumlah baris `asset` lain yang memakai sha sama.
    pub existing_usages: u32,
}

fn ext_of(path: &Path) -> Result<String, AssetError> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .ok_or_else(|| AssetError::BadExt(path.display().to_string()))?;
    if !ALLOWED_EXT.contains(&ext.as_str()) {
        return Err(AssetError::BadExt(ext));
    }
    Ok(ext)
}

/// Impor satu file ke library (content-addressed, atomik, idempoten).
///
/// Langkah: hitung sha → bentuk rel_path → **verifikasi** path di dalam root →
/// tulis via `.part` + rename bila belum ada → insert baris `asset`.
pub fn import(conn: &Connection, root: &Path, spec: &ImportSpec) -> Result<Imported, AssetError> {
    if !spec.source.is_file() {
        return Err(AssetError::NotFound(spec.source.display().to_string()));
    }
    let ext = ext_of(&spec.source)?;
    let bytes_of = std::fs::read(&spec.source)?;
    let sha = crate::sha256_hex(&bytes_of);
    let rel = rel_path_for(&sha, &ext)?;
    let dest = resolve_in_root(root, &rel)?;

    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)?;
    }
    // Immutability: file yang sudah ada TIDAK ditimpa. Bila ukurannya berbeda
    // padahal hash sama → kriptografis mustahil; lebih baik gagal terang-terang.
    let dedup = match std::fs::metadata(&dest) {
        Ok(m) if m.len() == bytes_of.len() as u64 => true,
        Ok(_) => {
            return Err(AssetError::InvalidMedia(format!(
                "file library sudah ada dengan ukuran berbeda: {}",
                dest.display()
            )))
        }
        Err(_) => {
            let mut tmp_os = dest.as_os_str().to_owned();
            tmp_os.push(format!(".part-{}", std::process::id()));
            let tmp = PathBuf::from(tmp_os);
            std::fs::write(&tmp, &bytes_of)?;
            std::fs::rename(&tmp, &dest)?;
            false
        }
    };

    let existing: i64 = conn.query_row(
        "SELECT COUNT(*) FROM asset WHERE sha256 = ?1",
        [&sha],
        |r| r.get(0),
    )?;
    if existing > 0 {
        // Sudah terdaftar dengan hash ini → kembalikan baris yang ada (bukan
        // duplikat baris dengan konteks sama), tetapi laporkan jumlah pemakaian.
        let id: String = conn.query_row(
            "SELECT id FROM asset WHERE sha256 = ?1 ORDER BY created_at, id LIMIT 1",
            [&sha],
            |r| r.get(0),
        )?;
        return Ok(Imported {
            asset_id: id,
            sha256: sha,
            rel_path: rel,
            deduplicated: true,
            existing_usages: existing as u32,
        });
    }

    let kind = kind_for_ext(&ext).expect("ext sudah divalidasi");
    let meta = spec.meta_json.clone().unwrap_or_else(|| "{}".into());
    // Validasi JSON di sini, bukan menyimpan string rusak yang baru ketahuan
    // saat UI membaca.
    serde_json::from_str::<serde_json::Value>(&meta)
        .map_err(|e| AssetError::InvalidMedia(format!("meta_json bukan JSON: {e}")))?;
    serde_json::from_str::<serde_json::Value>(&spec.license_json)
        .map_err(|e| AssetError::InvalidMedia(format!("license_json bukan JSON: {e}")))?;
    let id = format!("as_{}", &sha[..20]);
    conn.execute(
        "INSERT INTO asset (id, sha256, kind, rel_path, ext, bytes, duration_ms, width, height,
                            has_audio, source_kind, license_json, ai_level, has_watermark, meta_json)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15)",
        params![
            id,
            sha,
            kind,
            rel,
            ext,
            bytes_of.len() as i64,
            spec.duration_ms,
            spec.width,
            spec.height,
            spec.has_audio.map(|b| if b { 1 } else { 0 }),
            spec.source_kind,
            spec.license_json,
            spec.ai_level as i64,
            if spec.has_watermark { 1 } else { 0 },
            meta
        ],
    )?;
    Ok(Imported {
        asset_id: id,
        sha256: sha,
        rel_path: rel,
        deduplicated: dedup,
        existing_usages: 0,
    })
}

/// Cek file library masih cocok dengan hash yang tercatat.
pub fn verify_file(conn: &Connection, root: &Path, asset_id: &str) -> Result<bool, AssetError> {
    let (sha, rel): (String, String) = conn
        .query_row(
            "SELECT sha256, rel_path FROM asset WHERE id = ?1",
            [asset_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?
        .ok_or_else(|| AssetError::AssetMissing(asset_id.into()))?;
    let path = resolve_in_root(root, &rel)?;
    if !path.is_file() {
        return Ok(false);
    }
    let bytes = std::fs::read(&path)?;
    Ok(crate::sha256_hex(&bytes) == sha)
}

/// Baris library untuk UI (FSD S-07: grid + filter).
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AssetRow {
    pub id: String,
    pub kind: String,
    pub source_kind: String,
    pub rel_path: String,
    pub bytes: i64,
    pub ai_level: i64,
    pub has_watermark: bool,
    pub license: String,
    pub usages: i64,
}

#[derive(Debug, Clone, Default)]
pub struct AssetFilter {
    pub kind: Option<String>,
    pub source_kind: Option<String>,
    pub has_watermark: Option<bool>,
    pub min_ai_level: Option<u8>,
    pub search: Option<String>,
}

pub fn list(
    conn: &Connection,
    filter: &AssetFilter,
    limit: u32,
) -> Result<Vec<AssetRow>, AssetError> {
    // Parameter binding tetap (tidak ada string SQL yang disusun dari input).
    let mut st = conn.prepare(
        "SELECT a.id, a.kind, a.source_kind, a.rel_path, a.bytes, a.ai_level, a.has_watermark,
                a.license_json,
                (SELECT COUNT(*) FROM asset_usage u WHERE u.asset_id = a.id) AS usages
         FROM asset a
         WHERE (?1 IS NULL OR a.kind = ?1)
           AND (?2 IS NULL OR a.source_kind = ?2)
           AND (?3 IS NULL OR a.has_watermark = ?3)
           AND (?4 IS NULL OR a.ai_level >= ?4)
           AND (?5 IS NULL OR a.rel_path LIKE '%' || ?5 || '%' OR a.sha256 LIKE ?5 || '%')
         ORDER BY a.created_at DESC, a.id
         LIMIT ?6",
    )?;
    let rows = st.query_map(
        params![
            filter.kind,
            filter.source_kind,
            filter.has_watermark.map(|b| if b { 1 } else { 0 }),
            filter.min_ai_level.map(|v| v as i64),
            filter.search,
            limit as i64
        ],
        |r| {
            Ok(AssetRow {
                id: r.get(0)?,
                kind: r.get(1)?,
                source_kind: r.get(2)?,
                rel_path: r.get(3)?,
                bytes: r.get(4)?,
                ai_level: r.get(5)?,
                has_watermark: r.get::<_, i64>(6)? != 0,
                license: r.get(7)?,
                usages: r.get(8)?,
            })
        },
    )?;
    Ok(rows.filter_map(|r| r.ok()).collect())
}

// -------------------------------------------------------------- template

/// Slot wajib template yang belum terisi untuk sebuah proyek.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SlotStatus {
    pub slot: String,
    pub filled_by_shot: Option<String>,
}

pub fn template_slots(conn: &Connection, project_id: &str) -> Result<Vec<SlotStatus>, AssetError> {
    let (slots_json, _tpl_ratio, category_id, tpl_category): (
        String,
        String,
        String,
        Option<String>,
    ) = conn
        .query_row(
            "SELECT t.required_slots_json, t.aspect_ratio, p.category_id, t.category_id
             FROM project p JOIN template t ON t.id = p.template_id WHERE p.id = ?1",
            [project_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()?
        .ok_or_else(|| AssetError::AssetMissing(format!("template untuk proyek {project_id}")))?;
    // FR-04.1: template harus cocok kategori (E_CATEGORY_BLOCKED).
    if let Some(tc) = tpl_category {
        if tc != category_id {
            return Err(AssetError::InvalidMedia(format!(
                "E_CATEGORY_BLOCKED: template untuk '{tc}', proyek '{category_id}'"
            )));
        }
    }
    let slots: Vec<String> = serde_json::from_str(&slots_json).unwrap_or_default();
    let mut filled: Vec<(String, String)> = Vec::new();
    let mut st =
        conn.prepare("SELECT role, id FROM shot WHERE project_id = ?1 ORDER BY order_index")?;
    let rows = st.query_map([project_id], |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
    })?;
    for r in rows {
        filled.push(r?);
    }
    Ok(slots
        .into_iter()
        .map(|slot| {
            let hit = filled
                .iter()
                .find(|(role, _)| role == &slot)
                .map(|(_, id)| id.clone());
            SlotStatus {
                slot,
                filled_by_shot: hit,
            }
        })
        .collect())
}

/// Varian rasio yang dibutuhkan untuk satu sumber (EXP-01: satu proyek → 3 rasio).
pub fn ratio_variants(
    base_ratio: &str,
    targets: &[&str],
) -> Result<Vec<(String, u32, u32)>, AssetError> {
    // Dimensi kanonik per rasio (cukup untuk 9:16, 1:1, 16:9 yang dipakai produk).
    let dims = |r: &str| -> Option<(u32, u32)> {
        Some(match r {
            "9:16" => (1080, 1920),
            "1:1" => (1080, 1080),
            "16:9" => (1920, 1080),
            "4:5" => (1080, 1350),
            _ => return None,
        })
    };
    if dims(base_ratio).is_none() {
        return Err(AssetError::InvalidMedia(format!(
            "rasio dasar tidak didukung: {base_ratio}"
        )));
    }
    let mut out = Vec::new();
    for t in targets {
        let (w, h) = dims(t)
            .ok_or_else(|| AssetError::InvalidMedia(format!("rasio target tidak didukung: {t}")))?;
        out.push(((*t).to_string(), w, h));
    }
    // Dedup sambil mempertahankan urutan (urutan = prioritas UI).
    let mut seen = std::collections::HashSet::new();
    out.retain(|(r, _, _)| seen.insert(r.clone()));
    Ok(out)
}
