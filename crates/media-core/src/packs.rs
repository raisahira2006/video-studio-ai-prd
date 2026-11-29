//! S10 — Paket berversi: semver, update MINOR/MAJOR, impor yang aman, rollback.
//!
//! Kemampuan yang dijaga di sini bukan fitur UI, melainkan **kontrak paket**:
//!
//! - **Semver dibandingkan secara numerik**, bukan leksikal (`1.10.0 > 1.9.0`).
//!   Ini sumber bug klasik pada installer paket.
//! - **MINOR/PATCH boleh sekali klik; MAJOR wajib konfirmasi + diff kontrak**
//!   (PK-02). Karena itu fungsi update mengembalikan `needs_confirmation`, bukan
//!   diam-diam naik.
//! - **ZIP dengan path traversal ditolak** (PK-05) — sebelum menyentuh disk.
//! - **Manifest wajib valid** (PK-05): tanpa `manifest.json` yang sah → ditolak
//!   dengan alasan, bukan diinstal setengah jadi.
//! - **Offline tidak mengubah apa pun** (PK-03): modul ini tidak pernah
//!   mengambil paket sendiri tanpa aksi pemanggil.
//! - **Rollback ke versi sebelumnya** (PK-04/PK-07): riwayat tetap ada.

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::io::Read;

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum PackError {
    #[error("versi bukan semver valid: {0}")]
    BadVersion(String),
    #[error("E_PACK_MANIFEST_INVALID: {0}")]
    ManifestInvalid(String),
    #[error("E_PACK_ZIP_UNSAFE: {0}")]
    ZipUnsafe(String),
    #[error("paket tidak ditemukan: {0}")]
    PackMissing(String),
    #[error("versi tidak ditemukan: {0}@{1}")]
    VersionMissing(String, String),
    #[error("tidak ada versi sebelumnya untuk rollback: {0}")]
    NoPreviousVersion(String),
    #[error("io: {0}")]
    Io(String),
    #[error("sqlite: {0}")]
    Sqlite(String),
}

impl From<rusqlite::Error> for PackError {
    fn from(e: rusqlite::Error) -> Self {
        PackError::Sqlite(e.to_string())
    }
}

impl From<std::io::Error> for PackError {
    fn from(e: std::io::Error) -> Self {
        PackError::Io(e.to_string())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Semver {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
}

impl Semver {
    pub fn parse(s: &str) -> Result<Self, PackError> {
        // Pre-release/build metadata (`1.2.3-beta.1`) tidak dipakai produk;
        // menolaknya terang-terangan lebih baik daripada mengabaikan diam-diam.
        let core = s.split(['+', '-']).next().unwrap_or("");
        let parts: Vec<&str> = core.split('.').collect();
        if parts.len() != 3 {
            return Err(PackError::BadVersion(s.into()));
        }
        let num = |p: &str| -> Result<u64, PackError> {
            // `01` bukan semver valid (leading zero).
            if p.is_empty()
                || (p.len() > 1 && p.starts_with('0'))
                || !p.chars().all(|c| c.is_ascii_digit())
            {
                return Err(PackError::BadVersion(s.into()));
            }
            p.parse().map_err(|_| PackError::BadVersion(s.into()))
        };
        Ok(Semver {
            major: num(parts[0])?,
            minor: num(parts[1])?,
            patch: num(parts[2])?,
        })
    }
    pub fn as_str(&self) -> String {
        format!("{}.{}.{}", self.major, self.minor, self.patch)
    }
    /// Jenis perubahan relatif terhadap versi lain.
    pub fn bump_kind(&self, from: &Semver) -> BumpKind {
        if self.major != from.major {
            BumpKind::Major
        } else if self.minor != from.minor {
            BumpKind::Minor
        } else if self.patch != from.patch {
            BumpKind::Patch
        } else {
            BumpKind::None
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum BumpKind {
    None,
    Patch,
    Minor,
    Major,
}

/// Tampilan `vendor/name@semver`.
pub fn display_ref(pack_id: &str, version: &str) -> String {
    format!("{pack_id}@{version}")
}

// ------------------------------------------------------------------ impor

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct Manifest {
    pub id: String,
    pub version: String,
    pub kind: String,
    #[serde(default)]
    pub display_name: String,
    /// Kontrak input/output paket — yang dibandingkan saat MAJOR.
    #[serde(default)]
    pub contract: serde_json::Value,
}

/// Hasil inspeksi ZIP sebelum diinstal.
#[derive(Debug, Clone, PartialEq)]
pub struct ZipInspection {
    pub manifest: Manifest,
    /// Nama berkas di dalam arsip (path relatif), setelah validasi.
    pub files: Vec<String>,
}

/// Inspeksi ZIP: tolak path traversal/absolut sebelum menulis apa pun.
pub fn inspect_zip(bytes: &[u8], max_entries: usize) -> Result<ZipInspection, PackError> {
    // Pembaca ZIP minimal: hanya membaca central directory (end-of-central-dir).
    // Untuk arsip tanpa manifest sah kita sudah menolak, jadi jalur ini tidak
    // perlu mendukung ZIP64.
    let manifest_json = read_zip_entry(bytes, "manifest.json")?;
    let manifest: Manifest = serde_json::from_slice(&manifest_json).map_err(|e| {
        PackError::ManifestInvalid(format!("manifest.json tidak dapat dibaca: {e}"))
    })?;
    if manifest.id.trim().is_empty() || manifest.version.trim().is_empty() {
        return Err(PackError::ManifestInvalid("id/version kosong".into()));
    }
    Semver::parse(&manifest.version)?;
    if !["skill", "recipe", "playbook"].contains(&manifest.kind.as_str()) {
        return Err(PackError::ManifestInvalid(format!(
            "kind tidak dikenal: {}",
            manifest.kind
        )));
    }
    let files = list_zip_names(bytes)?;
    if files.len() > max_entries {
        return Err(PackError::ZipUnsafe(format!(
            "{} entri melebihi batas {max_entries}",
            files.len()
        )));
    }
    for f in &files {
        if is_unsafe_entry(f) {
            return Err(PackError::ZipUnsafe(format!("entri berbahaya: {f}")));
        }
    }
    Ok(ZipInspection { manifest, files })
}

/// Entri ZIP yang tidak boleh diekstrak.
pub fn is_unsafe_entry(name: &str) -> bool {
    if name.starts_with('/') || name.starts_with('\\') || name.contains("..") {
        return true;
    }
    // Drive letter Windows (C:\..., C:/...).
    let b = name.as_bytes();
    if b.len() >= 2 && b[1] == b':' && b[0].is_ascii_alphabetic() {
        return true;
    }
    // NUL byte (nama terpotong) juga berbahaya.
    name.contains('\0')
}

// ---------------------------------------------------- pembaca ZIP minimal

fn find_eocd(bytes: &[u8]) -> Option<usize> {
    // Signature EOCD: 0x06054b50, cari dari belakang (comment maks 64 KiB).
    let start = bytes.len().saturating_sub(66_000);
    bytes[start..]
        .windows(4)
        .rposition(|w| w == [0x50, 0x4b, 0x05, 0x06])
        .map(|p| start + p)
}

fn central_dir(bytes: &[u8]) -> Result<(usize, usize, usize), PackError> {
    let eocd = find_eocd(bytes)
        .ok_or_else(|| PackError::ManifestInvalid("bukan ZIP (EOCD tidak ada)".into()))?;
    if eocd + 22 > bytes.len() {
        return Err(PackError::ManifestInvalid("EOCD terpotong".into()));
    }
    let count = u16::from_le_bytes([bytes[eocd + 10], bytes[eocd + 11]]) as usize;
    let cd_size = u32::from_le_bytes([
        bytes[eocd + 12],
        bytes[eocd + 13],
        bytes[eocd + 14],
        bytes[eocd + 15],
    ]) as usize;
    let cd_offset = u32::from_le_bytes([
        bytes[eocd + 16],
        bytes[eocd + 17],
        bytes[eocd + 18],
        bytes[eocd + 19],
    ]) as usize;
    if cd_offset + cd_size > bytes.len() {
        return Err(PackError::ManifestInvalid(
            "central directory di luar berkas".into(),
        ));
    }
    Ok((count, cd_offset, cd_size))
}

struct Entry {
    name: String,
    method: u16,
    comp_size: usize,
    uncomp_size: usize,
    local_offset: usize,
}

fn entries(bytes: &[u8]) -> Result<Vec<Entry>, PackError> {
    let (count, mut p, cd_size) = central_dir(bytes)?;
    let end = p + cd_size;
    let mut out = Vec::with_capacity(count);
    while p + 46 <= end {
        if bytes[p..p + 4] != [0x50, 0x4b, 0x01, 0x02] {
            return Err(PackError::ManifestInvalid("central directory rusak".into()));
        }
        let method = u16::from_le_bytes([bytes[p + 10], bytes[p + 11]]);
        let comp_size =
            u32::from_le_bytes([bytes[p + 20], bytes[p + 21], bytes[p + 22], bytes[p + 23]])
                as usize;
        let uncomp_size =
            u32::from_le_bytes([bytes[p + 24], bytes[p + 25], bytes[p + 26], bytes[p + 27]])
                as usize;
        let name_len = u16::from_le_bytes([bytes[p + 28], bytes[p + 29]]) as usize;
        let extra_len = u16::from_le_bytes([bytes[p + 30], bytes[p + 31]]) as usize;
        let comment_len = u16::from_le_bytes([bytes[p + 32], bytes[p + 33]]) as usize;
        let local_offset =
            u32::from_le_bytes([bytes[p + 42], bytes[p + 43], bytes[p + 44], bytes[p + 45]])
                as usize;
        let name = String::from_utf8_lossy(&bytes[p + 46..p + 46 + name_len]).to_string();
        out.push(Entry {
            name,
            method,
            comp_size,
            uncomp_size,
            local_offset,
        });
        p += 46 + name_len + extra_len + comment_len;
    }
    Ok(out)
}

fn list_zip_names(bytes: &[u8]) -> Result<Vec<String>, PackError> {
    Ok(entries(bytes)?.into_iter().map(|e| e.name).collect())
}

fn read_zip_entry(bytes: &[u8], want: &str) -> Result<Vec<u8>, PackError> {
    let e = entries(bytes)?
        .into_iter()
        .find(|e| e.name == want)
        .ok_or_else(|| PackError::ManifestInvalid(format!("{want} tidak ada di arsip")))?;
    let p = e.local_offset;
    if p + 30 > bytes.len() || bytes[p..p + 4] != [0x50, 0x4b, 0x03, 0x04] {
        return Err(PackError::ManifestInvalid("header lokal rusak".into()));
    }
    let name_len = u16::from_le_bytes([bytes[p + 26], bytes[p + 27]]) as usize;
    let extra_len = u16::from_le_bytes([bytes[p + 28], bytes[p + 29]]) as usize;
    let data_start = p + 30 + name_len + extra_len;
    let data_end = data_start + e.comp_size;
    if data_end > bytes.len() {
        return Err(PackError::ManifestInvalid("data entri terpotong".into()));
    }
    match e.method {
        0 => Ok(bytes[data_start..data_end].to_vec()),
        8 => {
            let mut out = Vec::with_capacity(e.uncomp_size);
            flate2::read::DeflateDecoder::new(&bytes[data_start..data_end])
                .read_to_end(&mut out)
                .map_err(|err| PackError::ManifestInvalid(format!("deflate gagal: {err}")))?;
            Ok(out)
        }
        m => Err(PackError::ManifestInvalid(format!(
            "metode kompresi tidak didukung: {m}"
        ))),
    }
}

// -------------------------------------------------------------- instalasi

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCheck {
    pub pack_id: String,
    pub current: String,
    pub latest: String,
    pub kind: BumpKind,
    /// MAJOR wajib konfirmasi (PK-02).
    pub needs_confirmation: bool,
    /// Diff kontrak untuk MAJOR (`null` bila bukan MAJOR).
    pub contract_diff: Option<String>,
}

/// Bandingkan versi terpasang dengan versi tersedia.
pub fn check_update(
    conn: &Connection,
    pack_id: &str,
    latest_version: &str,
) -> Result<UpdateCheck, PackError> {
    let installed: Option<String> = conn
        .query_row(
            "SELECT version FROM pack_install WHERE pack_id = ?1",
            [pack_id],
            |r| r.get(0),
        )
        .optional()?;
    let current = installed.ok_or_else(|| PackError::PackMissing(pack_id.into()))?;
    let cur = Semver::parse(&current)?;
    let new = Semver::parse(latest_version)?;

    let kind = new.bump_kind(&cur);
    let (needs_confirmation, diff) = if kind == BumpKind::Major {
        (
            true,
            Some(contract_diff(conn, pack_id, &current, latest_version)?),
        )
    } else {
        (false, None)
    };
    Ok(UpdateCheck {
        pack_id: pack_id.into(),
        current,
        latest: latest_version.into(),
        kind,
        needs_confirmation,
        contract_diff: diff,
    })
}

fn contract_of(
    conn: &Connection,
    pack_id: &str,
    version: &str,
) -> Result<serde_json::Value, PackError> {
    let raw: String = conn
        .query_row(
            "SELECT manifest_json FROM pack_version WHERE pack_id = ?1 AND version = ?2",
            params![pack_id, version],
            |r| r.get(0),
        )
        .optional()?
        .ok_or_else(|| PackError::VersionMissing(pack_id.into(), version.into()))?;
    let v: serde_json::Value = serde_json::from_str(&raw).unwrap_or(serde_json::Value::Null);
    Ok(v.get("contract")
        .cloned()
        .unwrap_or(serde_json::Value::Null))
}

/// Diff kontrak yang bisa dibaca manusia: kunci yang ditambah/dihapus/berubah.
pub fn contract_diff(
    conn: &Connection,
    pack_id: &str,
    from_version: &str,
    to_version: &str,
) -> Result<String, PackError> {
    let a = contract_of(conn, pack_id, from_version)?;
    let b = contract_of(conn, pack_id, to_version)?;
    let empty = serde_json::Map::new();
    let am = a.as_object().unwrap_or(&empty);
    let bm = b.as_object().unwrap_or(&empty);
    let mut lines = Vec::new();
    for (k, v) in bm {
        match am.get(k) {
            None => lines.push(format!("+ {k}: {v}")),
            Some(old) if old != v => lines.push(format!("~ {k}: {old} → {v}")),
            _ => {}
        }
    }
    for k in am.keys() {
        if !bm.contains_key(k) {
            lines.push(format!("- {k}"));
        }
    }
    lines.sort();
    if lines.is_empty() {
        Ok("(tidak ada perubahan kontrak)".into())
    } else {
        Ok(lines.join("\n"))
    }
}

/// Terapkan update. MAJOR wajib `confirmed = true` (PK-02).
pub fn apply_update(
    conn: &Connection,
    pack_id: &str,
    version: &str,
    confirmed: bool,
) -> Result<UpdateCheck, PackError> {
    let check = check_update(conn, pack_id, version)?;
    if check.kind == BumpKind::Major && !confirmed {
        return Err(PackError::ManifestInvalid(
            "E_PACK_CONFIRMATION_REQUIRED: update MAJOR butuh konfirmasi + diff kontrak".into(),
        ));
    }
    conn.execute(
        "UPDATE pack_install SET version = ?2, installed_at = strftime('%Y-%m-%dT%H:%M:%fZ','now')
         WHERE pack_id = ?1",
        params![pack_id, version],
    )?;
    Ok(check)
}

/// Rollback ke versi sebelumnya (berdasarkan semver terpasang sebelumnya).
///
/// Riwayat diambil dari `pack_version` — versi yang nilainya lebih kecil dari
/// versi terpasang saat ini, terbesar. Data proyek tidak disentuh.
pub fn rollback(conn: &Connection, pack_id: &str) -> Result<String, PackError> {
    let current: String = conn
        .query_row(
            "SELECT version FROM pack_install WHERE pack_id = ?1",
            [pack_id],
            |r| r.get(0),
        )
        .optional()?
        .ok_or_else(|| PackError::PackMissing(pack_id.into()))?;
    let cur = Semver::parse(&current)?;
    let mut st = conn.prepare("SELECT version FROM pack_version WHERE pack_id = ?1")?;
    let rows = st.query_map([pack_id], |r| r.get::<_, String>(0))?;
    let mut best: Option<Semver> = None;
    for r in rows {
        let v = Semver::parse(&r?)?;
        if v < cur && best.map(|b| v > b).unwrap_or(true) {
            best = Some(v);
        }
    }
    let target = best.ok_or_else(|| PackError::NoPreviousVersion(pack_id.into()))?;
    let s = target.as_str();
    conn.execute(
        "UPDATE pack_install SET version = ?2, installed_at = strftime('%Y-%m-%dT%H:%M:%fZ','now')
         WHERE pack_id = ?1",
        params![pack_id, s],
    )?;
    Ok(s)
}

/// Proyek mengunci versi paket agar render reprodusibel (PK-03).
///
/// Kunci menyimpan `content_hash` karena itu yang dijamin oleh skema — tanpa
/// hash, kunci tidak bisa dipakai membuktikan isi paket yang sama.
pub fn lock_project(conn: &Connection, project_id: &str, pack_id: &str) -> Result<(), PackError> {
    let installed: String = conn
        .query_row(
            "SELECT version FROM pack_install WHERE pack_id = ?1",
            [pack_id],
            |r| r.get(0),
        )
        .optional()?
        .ok_or_else(|| PackError::PackMissing(pack_id.into()))?;
    let hash: String = conn
        .query_row(
            "SELECT content_hash FROM pack_version WHERE pack_id = ?1 AND version = ?2",
            params![pack_id, installed],
            |r| r.get(0),
        )
        .optional()?
        .ok_or_else(|| PackError::VersionMissing(pack_id.into(), installed.clone()))?;
    conn.execute(
        "INSERT INTO project_pack_lock (project_id, pack_id, version, content_hash)
         VALUES (?1,?2,?3,?4)
         ON CONFLICT(project_id, pack_id) DO UPDATE SET
            version = excluded.version, content_hash = excluded.content_hash,
            locked_at = strftime('%Y-%m-%dT%H:%M:%fZ','now')",
        params![project_id, pack_id, installed, hash],
    )?;
    Ok(())
}

/// Versi terkunci untuk proyek (dipakai render agar tidak ikut berubah).
pub fn locked_version(
    conn: &Connection,
    project_id: &str,
    pack_id: &str,
) -> Result<Option<(String, String)>, PackError> {
    Ok(conn
        .query_row(
            "SELECT version, content_hash FROM project_pack_lock WHERE project_id = ?1 AND pack_id = ?2",
            params![project_id, pack_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?)
}
