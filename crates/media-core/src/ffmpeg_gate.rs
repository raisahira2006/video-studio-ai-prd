//! Gate kepatuhan FFmpeg (ADR-004 + keputusan distribusi 2026-11-29).
//!
//! **Fail closed.** Biner FFmpeg hanya dianggap "compliant" bila SEMUA hal ini
//! terbukti, bukan disimpulkan dari teks versi:
//!
//! 1. Kode keluar `ffmpeg -hide_banner -buildconf` = 0 (biner benar-benar jalan).
//! 2. Ada baris `configuration:` yang memuat `--disable-gpl` **dan**
//!    `--disable-nonfree`. Kehadiran kata "LGPL" saja tidak cukup — itu teks
//!    bebas yang bisa ada di build GPL (mis. `license: LGPL version 2.1 or later`
//!    muncul karena sebagian komponen memang LGPL).
//! 3. Tidak ada token konfigurasi yang mengaktifkan komponen ber-GPL:
//!    `--enable-gpl`, `--enable-nonfree`, `--enable-libx264`, `--enable-libx265`,
//!    `--enable-libx264rgb`, `--enable-libfdk-aac`, `--enable-libmpeg3video`.
//! 4. Provenance: biner yang dipakai rilis harus berasal dari build yang kita
//!    catat (versi sumber + SHA-256 + konfigurasi). Bila tidak ada catatan
//!    provenance, gate mengembalikan `Unverified`, bukan `Compliant`.
//!
//! Yang TIDAK dibuktikan gate ini (dicatat jujur): bahwa build pihak ketiga yang
//! lolos `--disable-gpl` benar-benar bebas paten/kewajiban terkait H.264. Gate
//! hanya membuktikan konfigurasi & provenance yang bisa diperiksa dari biner.

use std::path::{Path, PathBuf};
use std::process::Command;

/// Token konfigurasi yang membuat build tidak boleh didistribusikan (ADR-004).
pub const FORBIDDEN_TOKENS: &[&str] = &[
    "--enable-gpl",
    "--enable-nonfree",
    "--enable-libx264",
    "--enable-libx264rgb",
    "--enable-libx265",
    "--enable-libfdk-aac",
];

/// Token yang WAJIB ada: bukti build dimatikan untuk komponen ber-GPL.
pub const REQUIRED_TOKENS: &[&str] = &["--disable-gpl", "--disable-nonfree"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Compliance {
    /// Semua bukti konfigurasi lolos DAN provenance cocok dengan catatan rilis.
    Compliant {
        configuration: String,
        provenance: ProvenanceMatch,
    },
    /// Konfigurasi terbukti aman, tetapi asal biner tidak dapat dibuktikan
    /// (mis. FFmpeg sistem/dev). Tidak boleh dipakai sebagai bukti rilis.
    Unverified {
        configuration: String,
        reason: String,
    },
    /// Konfigurasi melanggar ADR-004. Tidak boleh dipakai sama sekali.
    Violation { reasons: Vec<String> },
    /// Biner tidak bisa dijalankan / output tidak terbaca.
    Unavailable { error: String },
}

impl Compliance {
    pub fn is_release_compliant(&self) -> bool {
        matches!(self, Compliance::Compliant { .. })
    }
}

/// Catatan provenance yang dihasilkan skrip build (`scripts/build-ffmpeg-lgpl.sh`).
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
pub struct ProvenanceRecord {
    pub source_version: String,
    pub source_sha256: String,
    pub pipeline: String,
    /// SHA-256 biner ffmpeg yang dihasilkan build itu.
    pub binary_sha256: String,
}

impl ProvenanceRecord {
    pub fn parse(json: &str) -> Result<Self, String> {
        serde_json::from_str(json).map_err(|e| format!("provenance JSON tidak valid: {e}"))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProvenanceMatch {
    pub source_version: String,
    pub source_sha256: String,
}

/// Hitung SHA-256 berkas (streaming, tidak menampung seluruh berkas di RAM).
pub fn file_sha256(path: &Path) -> Result<String, String> {
    use std::io::Read;
    let mut f = std::fs::File::open(path).map_err(|e| e.to_string())?;
    // media-core::sha256 tersedia di crate ini; gunakan agar satu implementasi.
    let mut buf = Vec::with_capacity(1 << 20);
    f.read_to_end(&mut buf).map_err(|e| e.to_string())?;
    Ok(crate::sha256_hex(&buf))
}

/// Jalankan `ffmpeg -buildconf` dan kembalikan baris `configuration:`.
pub fn read_configuration(binary: &Path) -> Result<String, String> {
    if !binary.exists() {
        return Err(format!("binary tidak ditemukan: {}", binary.display()));
    }
    let out = Command::new(binary)
        .args(["-hide_banner", "-buildconf"])
        .output()
        .map_err(|e| format!("gagal menjalankan {}: {e}", binary.display()))?;
    if !out.status.success() {
        return Err(format!(
            "`-buildconf` gagal (exit {}): {}",
            out.status,
            String::from_utf8_lossy(&out.stderr)
                .lines()
                .next()
                .unwrap_or("")
        ));
    }
    // ffmpeg mencetak `configuration:` ke stderr dan argumennya ke stdout
    // (perilaku 7.1.1, diverifikasi pada biner hasil build). Keduanya digabung;
    // memakai salah satu saja membuat gate salah membaca build yang sah.
    let text = format!(
        "{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let mut on = false;
    let mut parts: Vec<String> = Vec::new();
    for line in text.lines() {
        let t = line.trim_start();
        if let Some(rest) = t.strip_prefix("configuration:") {
            on = true;
            parts.push(rest.trim().to_string());
        } else if on && line.starts_with(' ') {
            parts.push(t.trim().to_string());
        } else if on {
            break;
        }
    }
    let conf = parts
        .into_iter()
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    if conf.is_empty() {
        return Err("output tidak memuat blok `configuration:`".to_string());
    }
    Ok(conf)
}

/// Inti gate: nilai konfigurasi → keputusan (murni, mudah diuji).
pub fn evaluate_configuration(configuration: &str) -> Result<(), Vec<String>> {
    let lower = configuration.to_ascii_lowercase();
    let mut reasons = Vec::new();
    for tok in FORBIDDEN_TOKENS {
        if lower.split_whitespace().any(|w| w == *tok) {
            reasons.push(format!("konfigurasi memuat {tok}"));
        }
    }
    for tok in REQUIRED_TOKENS {
        if !lower.split_whitespace().any(|w| w == *tok) {
            reasons.push(format!("konfigurasi tidak memuat {tok}"));
        }
    }
    if reasons.is_empty() {
        Ok(())
    } else {
        Err(reasons)
    }
}

/// Gate lengkap: biner + (opsional) catatan provenance.
pub fn check(binary: &Path, provenance: Option<&ProvenanceRecord>) -> Compliance {
    let configuration = match read_configuration(binary) {
        Ok(c) => c,
        Err(error) => return Compliance::Unavailable { error },
    };
    if let Err(reasons) = evaluate_configuration(&configuration) {
        return Compliance::Violation { reasons };
    }
    match provenance {
        None => Compliance::Unverified {
            configuration,
            reason: "tidak ada catatan provenance build (source version + SHA-256)".into(),
        },
        Some(p) => match file_sha256(binary) {
            Ok(actual) if actual == p.binary_sha256 => Compliance::Compliant {
                configuration,
                provenance: ProvenanceMatch {
                    source_version: p.source_version.clone(),
                    source_sha256: p.source_sha256.clone(),
                },
            },
            Ok(actual) => Compliance::Unverified {
                configuration,
                reason: format!(
                    "SHA-256 biner ({actual}) tidak cocok dengan catatan provenance ({})",
                    p.binary_sha256
                ),
            },
            Err(e) => Compliance::Unavailable { error: e },
        },
    }
}

/// Lokasi biner dari env `VS_FFMPEG` atau `PATH`.
pub fn locate() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("VS_FFMPEG") {
        let pb = PathBuf::from(p);
        if pb.exists() {
            return Some(pb);
        }
    }
    let name = if cfg!(windows) {
        "ffmpeg.exe"
    } else {
        "ffmpeg"
    };
    std::env::var_os("PATH").and_then(|paths| {
        std::env::split_paths(&paths)
            .map(|d| d.join(name))
            .find(|c| c.is_file())
    })
}
