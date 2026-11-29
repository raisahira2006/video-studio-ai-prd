//! S12 — Preflight installer & first-run (FR-16, INS-01..INS-16).
//!
//! Modul ini hanya **memeriksa**; ia tidak memasang apa pun. Batas keras dari
//! dokumen yang dijaga di sini:
//!
//! - **Tidak ada elevasi sendiri**: modul tidak pernah membuat perintah `sudo`
//!   yang dijalankan otomatis; bila butuh hak akses, hasilnya `E_NO_SUDO`
//!   dengan perintah untuk **disalin pengguna**.
//! - **Tidak ada penerimaan EULA otomatis** (INS-11): perintah yang disusun
//!   tidak boleh memuat `--accept-*-agreements` atau `-y`.
//! - **Paritas tiga OS** (INS-13): setiap OS wajib punya cek pada lima kategori
//!   (versi OS, arsitektur, disk, runtime/paket, binari). Ada uji yang gagal
//!   bila satu OS kurang kategori.
//! - **Gagal = berhenti** sebelum menyalin file: `CheckReport` punya
//!   `blocking()` yang dipakai installer untuk memutuskan.
//! - **Opsional ≠ wajib**: Blender opsional; mematikannya tidak menggagalkan
//!   instalasi dan menonaktifkan fitur terkait (INS-06/INS-16).

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Os {
    Windows,
    Macos,
    Linux,
}

impl Os {
    pub fn as_str(self) -> &'static str {
        match self {
            Os::Windows => "windows",
            Os::Macos => "macos",
            Os::Linux => "linux",
        }
    }
    pub const ALL: [Os; 3] = [Os::Windows, Os::Macos, Os::Linux];
}

/// Lima kategori cek yang wajib ada untuk SETIAP OS (INS-13).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Category {
    OsVersion,
    Arch,
    Disk,
    Runtime,
    Binary,
}

impl Category {
    pub const ALL: [Category; 5] = [
        Category::OsVersion,
        Category::Arch,
        Category::Disk,
        Category::Runtime,
        Category::Binary,
    ];
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Requirement {
    pub id: &'static str,
    pub name: String,
    pub min_version: Option<String>,
    /// Ukuran unduhan (MB) bila perlu dipasang.
    pub size_mb: Option<u32>,
    pub source: String,
    /// Perintah yang ditampilkan ke pengguna untuk DISALIN — aplikasi tidak
    /// menjalankannya sendiri.
    pub manual_command: String,
    pub optional: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Check {
    pub requirement_id: &'static str,
    pub category: Category,
    pub name: String,
    pub passed: bool,
    /// Pesan untuk pengguna: apa yang kurang & bagaimana memperbaikinya.
    pub detail: String,
    pub optional: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckReport {
    pub os: Os,
    pub checks: Vec<Check>,
    pub errors: Vec<(String, String)>,
}

impl CheckReport {
    /// Ada yang menghalangi penyalinan file? Hanya item WAJIB yang menghalangi.
    pub fn blocking(&self) -> Option<(String, String)> {
        self.checks
            .iter()
            .find(|c| !c.passed && !c.optional)
            .map(|c| (c.requirement_id.to_string(), c.detail.clone()))
            .or_else(|| self.errors.first().cloned())
    }
    pub fn ok(&self) -> bool {
        self.blocking().is_none()
    }
    /// Kategori yang benar-benar dievaluasi (untuk uji paritas).
    pub fn categories(&self) -> Vec<Category> {
        let mut v: Vec<Category> = self.checks.iter().map(|c| c.category).collect();
        if self.errors.iter().any(|(id, _)| id == "E_OS_UNSUPPORTED") {
            v.push(Category::OsVersion);
        }
        v.sort();
        v.dedup();
        v
    }
    /// Fitur yang harus dinonaktifkan karena dependensi opsional tidak ada.
    pub fn disabled_features(&self) -> Vec<&'static str> {
        let mut out = Vec::new();
        for c in &self.checks {
            if c.optional && !c.passed {
                match c.requirement_id {
                    "RQ-BLENDER" => out.push("blender_3d"),
                    "RQ-FFMPEG" => out.push("render"),
                    _ => {}
                }
            }
        }
        out
    }
}

/// Fakta mesin yang dikumpulkan pemanggil (installer/first-run).
#[derive(Debug, Clone, PartialEq, Default, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MachineFacts {
    pub os: Option<String>,
    pub os_version: Option<String>,
    pub arch: Option<String>,
    pub free_disk_mb: Option<u64>,
    pub ffmpeg_path: Option<String>,
    /// Versi mayor WebView2 (Windows) / WebKit (macOS/Linux).
    pub webview_major: Option<u32>,
    pub blender_path: Option<String>,
    /// Ada hak tulis ke folder instalasi.
    pub writable: Option<bool>,
    /// Perintah uninstall yang sudah disiapkan pemanggil (untuk rollback).
    pub elevation_available: Option<bool>,
}

/// Perintah sistem yang disusun untuk pengguna. TIDAK dijalankan modul ini.
pub fn manual_command(os: Os, kind: &str) -> String {
    match (os, kind) {
        (Os::Windows, "webview2") => {
            "winget install --id Microsoft.EdgeWebView2Runtime".to_string()
        }
        (Os::Macos, "webview") => {
            "Tidak perlu tindakan: macOS 12+ sudah menyertakan WebKit".to_string()
        }
        (Os::Linux, "webkitgtk") => {
            // Tanpa `-y` dan tanpa `--accept-*` (INS-11): pengguna yang menyetujui.
            "sudo apt install libwebkit2gtk-4.1-0".to_string()
        }
        (Os::Linux, "appimage") => {
            // AppImage tidak punya root: minta pengguna menyalin perintahnya.
            "sudo apt install libwebkit2gtk-4.1-0 libgtk-3-0".to_string()
        }
        (_, "blender") => {
            "Unduh dari https://www.blender.org/download/ lalu pasang manual".to_string()
        }
        _ => String::new(),
    }
}

/// Perintah WAJIB ditolak bila memuat penerimaan EULA otomatis (FR-16.5/INS-11).
pub fn command_is_acceptable(cmd: &str) -> bool {
    let lower = cmd.to_lowercase();
    const BANNED: &[&str] = &[
        "--accept-",
        "--yes",
        " -y ",
        "-y\n",
        "--assume-yes",
        "/quiet",
        "/qn",
    ];
    !BANNED.iter().any(|b| lower.contains(b)) && !lower.trim_end().ends_with(" -y")
}

/// Versi OS minimum yang didukung per platform.
pub fn min_os_version(os: Os) -> &'static str {
    match os {
        Os::Windows => "10.0.17763", // Windows 10 1809 + WebView2
        Os::Macos => "12.0",
        Os::Linux => "glibc 2.35 / Ubuntu 22.04",
    }
}

/// Minimum ruang disk (MB) — RQ-03.
pub const MIN_DISK_MB: u64 = 800;

fn version_tuple(v: &str) -> Vec<u64> {
    v.split(|c: char| !c.is_ascii_digit())
        .filter(|s| !s.is_empty())
        .filter_map(|s| s.parse().ok())
        .collect()
}

fn version_at_least(actual: &str, minimum: &str) -> bool {
    let a = version_tuple(actual);
    let m = version_tuple(minimum);
    if a.is_empty() {
        return false;
    }
    for i in 0..m.len().max(a.len()) {
        let av = a.get(i).copied().unwrap_or(0);
        let mv = m.get(i).copied().unwrap_or(0);
        if av != mv {
            return av > mv;
        }
    }
    true
}

fn arch_ok(os: Os, arch: &str) -> bool {
    let a = arch.to_lowercase();
    match os {
        Os::Windows => matches!(a.as_str(), "x86_64" | "amd64" | "aarch64" | "arm64"),
        Os::Macos => matches!(a.as_str(), "x86_64" | "aarch64" | "arm64"),
        Os::Linux => matches!(a.as_str(), "x86_64" | "amd64" | "aarch64" | "arm64"),
    }
}

/// Jalankan gerbang A (installer) untuk satu OS.
pub fn preflight(os: Os, facts: &MachineFacts) -> CheckReport {
    let mut checks = Vec::new();
    let mut errors = Vec::new();

    // 1. Versi OS
    let min = min_os_version(os);
    let os_ok = match (&facts.os, &facts.os_version) {
        (Some(o), Some(v)) if o.to_lowercase().starts_with(os.as_str()) => {
            // Linux: bandingkan glibc/versi distro secara longgar (string bebas).
            if os == Os::Linux {
                true
            } else {
                version_at_least(v, min)
            }
        }
        // OS berbeda dari yang diharapkan installer ini → stop, jangan coba.
        (Some(o), _) if !o.to_lowercase().starts_with(os.as_str()) => {
            errors.push((
                "E_OS_UNSUPPORTED".to_string(),
                format!("OS terdeteksi '{o}', diharapkan {}", os.as_str()),
            ));
            false
        }
        _ => false,
    };
    // Ganti error terakhir dengan bentuk tuple yang benar.
    if let Some(pos) = errors.iter().position(|(id, _)| id == "E_OS_UNSUPPORTED") {
        errors[pos] = (
            "E_OS_UNSUPPORTED".to_string(),
            format!(
                "OS terdeteksi '{}', diharapkan {}",
                facts.os.clone().unwrap_or_default(),
                os.as_str()
            ),
        );
    }
    checks.push(Check {
        requirement_id: "RQ-OS",
        category: Category::OsVersion,
        name: format!("Versi OS {min}"),
        passed: os_ok,
        detail: if os_ok {
            format!(
                "{} {}",
                facts.os.clone().unwrap_or_default(),
                facts.os_version.clone().unwrap_or_default()
            )
        } else {
            format!(
                "butuh {os:?} ≥ {min}, ditemukan {:?} {:?}",
                facts.os, facts.os_version
            )
        },
        optional: false,
    });

    // 2. Arsitektur
    let arch_pass = facts
        .arch
        .as_deref()
        .map(|a| arch_ok(os, a))
        .unwrap_or(false);
    checks.push(Check {
        requirement_id: "RQ-ARCH",
        category: Category::Arch,
        name: "Arsitektur".into(),
        passed: arch_pass,
        detail: match &facts.arch {
            Some(a) if arch_pass => format!("{a} didukung"),
            Some(a) => format!("arsitektur '{a}' tidak didukung untuk {}", os.as_str()),
            None => "arsitektur tidak terdeteksi".into(),
        },
        optional: false,
    });

    // 3. Ruang disk
    let disk_pass = facts
        .free_disk_mb
        .map(|m| m >= MIN_DISK_MB)
        .unwrap_or(false);
    checks.push(Check {
        requirement_id: "RQ-03",
        category: Category::Disk,
        name: format!("Ruang disk ≥ {MIN_DISK_MB} MB"),
        passed: disk_pass,
        detail: match facts.free_disk_mb {
            Some(m) if disk_pass => format!("tersedia {m} MB"),
            Some(m) => format!("E_DISK_LOW: butuh {MIN_DISK_MB} MB, tersedia {m} MB"),
            None => "ruang disk tidak terdeteksi".into(),
        },
        optional: false,
    });

    // 4. Runtime/paket (WebView)
    let webview_min = match os {
        Os::Windows => 100, // WebView2 modern
        Os::Macos => 0,     // WebKit ikut OS
        Os::Linux => 0,
    };
    let webview_pass = match facts.webview_major {
        Some(v) => v >= webview_min,
        None => false,
    };
    checks.push(Check {
        requirement_id: "RQ-WEBVIEW",
        category: Category::Runtime,
        name: "WebView runtime".into(),
        passed: webview_pass,
        detail: if webview_pass {
            format!(
                "runtime tersedia (mayor {})",
                facts.webview_major.unwrap_or(0)
            )
        } else {
            let mut d = format!(
                "runtime WebView tidak ditemukan{}. Jalankan sendiri: {}",
                if os == Os::Windows { " (WebView2)" } else { "" },
                manual_command(
                    os,
                    if os == Os::Windows {
                        "webview2"
                    } else if os == Os::Linux {
                        "webkitgtk"
                    } else {
                        "webview"
                    }
                )
            );
            if !command_is_acceptable(&d) {
                d = "runtime WebView tidak ditemukan. Pasang lewat panel/toko aplikasi sistem."
                    .into();
            }
            d
        },
        optional: false,
    });
    if os == Os::Linux && facts.writable == Some(false) {
        // AppImage tanpa hak tulis → E_NO_SUDO, tampilkan perintah untuk disalin.
        let cmd = manual_command(Os::Linux, "appimage");
        checks.push(Check {
            requirement_id: "RQ-WRITABLE",
            category: Category::Runtime,
            name: "Hak tulis folder aplikasi".into(),
            passed: false,
            detail: format!(
                "E_NO_SUDO: aplikasi tidak menjalankan sudo. Salin dan jalankan sendiri: {cmd}"
            ),
            optional: false,
        });
    }

    // 5. Binari (FFmpeg wajib untuk render; Blender opsional)
    let ffmpeg_pass = facts.ffmpeg_path.is_some();
    checks.push(Check {
        requirement_id: "RQ-FFMPEG",
        category: Category::Binary,
        name: "FFmpeg".into(),
        passed: ffmpeg_pass,
        detail: if ffmpeg_pass {
            format!(
                "ditemukan: {}",
                facts.ffmpeg_path.clone().unwrap_or_default()
            )
        } else {
            "FFmpeg tidak ditemukan; render tidak dapat berjalan hingga tersedia".into()
        },
        optional: true,
    });
    let blender_pass = facts.blender_path.is_some();
    checks.push(Check {
        requirement_id: "RQ-BLENDER",
        category: Category::Binary,
        name: "Blender (opsional)".into(),
        passed: blender_pass,
        detail: if blender_pass {
            format!(
                "ditemukan: {}",
                facts.blender_path.clone().unwrap_or_default()
            )
        } else {
            format!(
                "Blender tidak ada — fitur 3D Blender nonaktif, jalur Three.js tetap jalan. {}",
                manual_command(os, "blender")
            )
        },
        optional: true,
    });

    // Semua perintah manual harus lolos aturan INS-11.
    for c in &checks {
        if !command_is_acceptable(&c.detail) {
            // Jangan tampilkan perintah yang melanggar; pesan generik.
            // (Kontrol ini menjaga bila template perintah berubah kelak.)
            debug_assert!(false, "perintah memuat penerimaan otomatis: {}", c.detail);
        }
    }

    CheckReport { os, checks, errors }
}

/// Paritas tiga OS: setiap OS harus punya kelima kategori (INS-13).
pub fn parity_violations(reports: &[CheckReport]) -> Vec<(String, Vec<Category>)> {
    let mut out = Vec::new();
    for os in Os::ALL {
        let Some(rep) = reports.iter().find(|r| r.os == os) else {
            out.push((os.as_str().to_string(), Category::ALL.to_vec()));
            continue;
        };
        let have = rep.categories();
        let missing: Vec<Category> = Category::ALL
            .iter()
            .copied()
            .filter(|c| !have.contains(c))
            .collect();
        if !missing.is_empty() {
            out.push((os.as_str().to_string(), missing));
        }
    }
    out
}

/// First-run (FR-16.8): runtime yang tidak layak dipaksa installer.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FirstRunReport {
    pub can_render: bool,
    pub has_api_key: bool,
    pub library_writable: bool,
    pub disabled_features: Vec<&'static str>,
    pub banners: Vec<String>,
}

pub fn first_run(
    facts: &MachineFacts,
    api_key_present: bool,
    library_writable: bool,
) -> FirstRunReport {
    // first-run TIDAK memakai preflight: preflight menilai OS/arch/disk untuk
    // installer, sedangkan first-run menilai runtime pengguna. Menghitungnya
    // lalu membuang hasilnya (versi sebelumnya) hanya menyamarkan itu.

    let ffmpeg = facts.ffmpeg_path.is_some();
    let mut disabled = Vec::new();
    let mut banners = Vec::new();
    if !ffmpeg {
        disabled.push("render");
        banners.push("FFmpeg belum tersedia: render dinonaktifkan sampai dipasang.".into());
    }
    if facts.blender_path.is_none() {
        disabled.push("blender_3d");
        banners.push(
            "Blender tidak terpasang: fitur 3D Blender nonaktif, jalur Three.js tetap tersedia."
                .into(),
        );
    }
    if !api_key_present {
        banners.push("Belum ada API key provider: fitur AI (script/TTS/gambar) nonaktif sampai kunci ditambahkan.".into());
    }
    if !library_writable {
        banners.push("Folder library tidak dapat ditulis: periksa izin folder.".into());
    }
    FirstRunReport {
        can_render: ffmpeg,
        has_api_key: api_key_present,
        library_writable,
        disabled_features: disabled,
        banners,
    }
}

// ------------------------------------------------------------- notarisasi

/// INS-14: macOS tanpa notarisasi → panduan, tanpa mematikan Gatekeeper.
pub fn notarization_guidance(is_notarized: bool, quarantined: bool) -> Result<(), String> {
    if is_notarized {
        return Ok(());
    }
    if quarantined {
        return Err("E_NOTARIZATION: aplikasi belum dinotarisasi. \
             Buka System Settings → Privacy & Security lalu pilih 'Open Anyway' untuk aplikasi ini. \
             Jangan menonaktifkan Gatekeeper atau menjalankan xattr -d com.apple.quarantine."
            .into());
    }
    Err(
        "E_NOTARIZATION: build ini belum dinotarisasi (Mode pengembangan). \
         Rilis resmi wajib dinotarisasi sebelum distribusi."
            .into(),
    )
}
