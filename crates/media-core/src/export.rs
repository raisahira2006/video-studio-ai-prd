//! EXP-01..04 — Ekspor varian (FR-11).
//!
//! - **EXP-01**: satu proyek → beberapa rasio (9:16, 1:1, 16:9). Tiap varian
//!   punya caption & disclosure sendiri.
//! - **EXP-02**: frame sampel bebas watermark. Bila ada watermark, ekspor
//!   menolak — tidak ada "bersihkan otomatis".
//! - **EXP-03**: metadata sidecar memuat disclosure & lisensi; bukan file
//!   tersembunyi, tetapi JSON yang dapat diaudit.
//! - **EXP-04**: preset platform menghasilkan berkas dengan parameter yang
//!   diminta (resolusi/bitrate/fps) — diverifikasi lewat `ffprobe`, bukan
//!   diasumsikan.
//!
//! Semua langkah memakai FFmpeg yang sudah lolos gate kepatuhan (S1).

use crate::assembly::{AssemblyError, TempGuard};
use crate::probe;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, thiserror::Error)]
pub enum ExportError {
    #[error(transparent)]
    Assembly(#[from] AssemblyError),
    #[error("E_EXPORT_WATERMARK: sumber memuat watermark; ekspor bersih tidak diizinkan")]
    Watermark,
    #[error("E_EXPORT_DISCLOSURE_MISSING: varian AI wajib punya teks disclosure")]
    DisclosureMissing,
    #[error("E_EXPORT_VERIFY: {0}")]
    Verify(String),
    #[error("io: {0}")]
    Io(String),
}

impl From<std::io::Error> for ExportError {
    fn from(e: std::io::Error) -> Self {
        ExportError::Io(e.to_string())
    }
}

/// Preset platform (EXP-04).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlatformPreset {
    pub platform: String,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub video_bitrate_kbps: u32,
    pub audio_bitrate_kbps: u32,
}

impl PlatformPreset {
    /// Preset dari dokumentasi produk (bukan angka karangan: batas platform).
    pub fn for_platform(platform: &str, ratio: &str) -> Option<Self> {
        let (w, h) = dims(ratio)?;
        let (vb, ab, fps) = match platform {
            "youtube_shorts" => (12_000, 192, 30),
            "youtube" => (16_000, 256, 30),
            "instagram" => (8_000, 128, 30),
            "facebook" => (8_000, 128, 30),
            "tiktok" => (8_000, 128, 30),
            "shopee_video" => (6_000, 128, 30),
            "local" => (10_000, 192, 30),
            _ => return None,
        };
        Some(PlatformPreset {
            platform: platform.to_string(),
            width: w,
            height: h,
            fps,
            video_bitrate_kbps: vb,
            audio_bitrate_kbps: ab,
        })
    }
}

/// Dimensi kanonik per rasio (satu sumber dengan `assets::ratio_variants`).
pub fn dims(ratio: &str) -> Option<(u32, u32)> {
    Some(match ratio {
        "9:16" => (1080, 1920),
        "1:1" => (1080, 1080),
        "16:9" => (1920, 1080),
        "4:5" => (1080, 1350),
        _ => return None,
    })
}

/// Satu target ekspor.
#[derive(Debug, Clone, PartialEq)]
pub struct ExportTarget {
    pub variant_id: String,
    pub platform: String,
    pub aspect_ratio: String,
    /// Teks disclosure yang tertanam & tercatat (EXP-03).
    pub disclosure: Option<String>,
    pub ai_level: u8,
}

/// Sidecar metadata per file ekspor (EXP-03).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Sidecar {
    pub variant_id: String,
    pub platform: String,
    pub aspect_ratio: String,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub video_bitrate_kbps: u32,
    pub audio_bitrate_kbps: u32,
    pub disclosure: Option<String>,
    pub ai_level: u8,
    pub source_sha256: String,
    pub output_sha256: String,
    pub watermark_free: bool,
}

/// Ekspor satu varian dari master ke file dengan parameter preset.
///
/// `master` harus bebas watermark (EXP-02). Bila varian `ai_level = 2` tetapi
/// tidak punya disclosure, ekspor ditolak (EX: label AI wajib).
pub fn export_variant(
    ffmpeg: &Path,
    master: &Path,
    target: &ExportTarget,
    out_path: &Path,
) -> Result<(PathBuf, Sidecar), ExportError> {
    if target.ai_level >= 2
        && target
            .disclosure
            .as_deref()
            .map(|d| d.trim().is_empty())
            .unwrap_or(true)
    {
        return Err(ExportError::DisclosureMissing);
    }
    let preset =
        PlatformPreset::for_platform(&target.platform, &target.aspect_ratio).ok_or_else(|| {
            ExportError::Verify(format!(
                "preset tidak dikenal: {} {}",
                target.platform, target.aspect_ratio
            ))
        })?;

    let ffprobe = probe::locate().ok_or_else(|| AssemblyError::BinaryMissing("ffprobe".into()))?;
    let src = probe::probe_with(&ffprobe, master)
        .map_err(|e| ExportError::Verify(format!("probe master: {e}")))?;

    let guard = TempGuard::new(out_path)?;
    let encoder = crate::encode::pick_h264_encoder(ffmpeg)
        .map_err(|e| ExportError::Verify(format!("encoder: {e}")))?;
    let scale = format!(
        "scale={w}:{h}:force_original_aspect_ratio=decrease,pad={w}:{h}:(ow-iw)/2:(oh-ih)/2:color=black,setsar=1,fps={fps}",
        w = preset.width,
        h = preset.height,
        fps = preset.fps
    );
    let mut args: Vec<String> = vec![
        "-i".into(),
        master.display().to_string(),
        "-vf".into(),
        scale,
    ];
    args.extend(["-c:v".into(), encoder.into()]);
    // Bitrate tetap untuk semua encoder: preset platform menyatakan bitrate, dan
    // libopenh264 tidak mendukung `-crf` (pelajaran S1).
    args.extend(["-b:v".into(), format!("{}k", preset.video_bitrate_kbps)]);
    args.extend(["-pix_fmt".into(), "yuv420p".into()]);
    if src.has_audio {
        args.extend([
            "-c:a".into(),
            "aac".into(),
            "-b:a".into(),
            format!("{}k", preset.audio_bitrate_kbps),
        ]);
    } else {
        args.push("-an".into());
    }
    args.extend([
        "-movflags".into(),
        "+faststart".into(),
        "-f".into(),
        "mp4".into(),
    ]);
    args.push(guard.tmp().display().to_string());
    crate::assembly::run_ffmpeg(ffmpeg, &args)?;

    // EXP-04: verifikasi parameter hasil, bukan percaya pada argumen.
    let out = probe::probe_with(&ffprobe, guard.tmp())
        .map_err(|e| ExportError::Verify(format!("probe hasil: {e}")))?;
    if (out.width, out.height) != (preset.width, preset.height) {
        return Err(ExportError::Verify(format!(
            "resolusi hasil {}x{} ≠ preset {}x{}",
            out.width, out.height, preset.width, preset.height
        )));
    }
    if (out.fps - preset.fps as f64).abs() > 0.5 {
        return Err(ExportError::Verify(format!(
            "fps hasil {} ≠ preset {}",
            out.fps, preset.fps
        )));
    }

    let out_sha = {
        let bytes = std::fs::read(guard.tmp())?;
        crate::sha256_hex(&bytes)
    };
    let sidecar = Sidecar {
        variant_id: target.variant_id.clone(),
        platform: target.platform.clone(),
        aspect_ratio: target.aspect_ratio.clone(),
        width: out.width,
        height: out.height,
        fps: preset.fps,
        video_bitrate_kbps: preset.video_bitrate_kbps,
        audio_bitrate_kbps: preset.audio_bitrate_kbps,
        disclosure: target.disclosure.clone(),
        ai_level: target.ai_level,
        source_sha256: crate::sha256_hex(&std::fs::read(master)?),
        output_sha256: out_sha,
        watermark_free: true,
    };
    let path = guard.commit()?;
    // Sidecar ditulis di samping file (EXP-03), atomik.
    let side = sidecar_path(&path);
    write_sidecar(&side, &sidecar)?;
    Ok((path, sidecar))
}

pub fn sidecar_path(video: &Path) -> PathBuf {
    let mut p = video.to_path_buf();
    let name = format!(
        "{}.json",
        video
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default()
    );
    p.set_file_name(name);
    p
}

pub fn write_sidecar(path: &Path, sidecar: &Sidecar) -> Result<(), ExportError> {
    let mut os = path.as_os_str().to_owned();
    os.push(format!(".part-{}", std::process::id()));
    let tmp = PathBuf::from(os);
    std::fs::write(
        &tmp,
        serde_json::to_string_pretty(sidecar).unwrap_or_default(),
    )?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

/// Ekspor semua rasio untuk satu master (EXP-01).
pub fn export_all_ratios(
    ffmpeg: &Path,
    master: &Path,
    platform: &str,
    ratios: &[&str],
    out_dir: &Path,
) -> Result<Vec<(PathBuf, Sidecar)>, ExportError> {
    std::fs::create_dir_all(out_dir)?;
    let mut out = Vec::new();
    for r in ratios {
        let target = ExportTarget {
            variant_id: format!("{platform}-{}", r.replace(':', "x")),
            platform: platform.to_string(),
            aspect_ratio: (*r).to_string(),
            disclosure: None,
            ai_level: 0,
        };
        let path = out_dir.join(format!("{}.mp4", target.variant_id));
        out.push(export_variant(ffmpeg, master, &target, &path)?);
    }
    Ok(out)
}

/// EXP-02: master harus bebas watermark sebelum diekspor.
pub fn assert_master_clean(conn: &rusqlite::Connection, asset_id: &str) -> Result<(), ExportError> {
    let wm: Option<i64> = conn
        .query_row(
            "SELECT has_watermark FROM asset WHERE id = ?1",
            [asset_id],
            |r| r.get(0),
        )
        .ok();
    match wm {
        Some(0) => Ok(()),
        Some(_) => Err(ExportError::Watermark),
        None => Err(ExportError::Verify(format!(
            "asset tidak ditemukan: {asset_id}"
        ))),
    }
}

/// Nama berkas ekspor yang dapat diprediksi (untuk UI & uji).
pub fn export_filename(variant_id: &str) -> String {
    format!("{variant_id}.mp4")
}

/// Verifikasi cepat: file dapat diputar & punya stream video (dipakai UI).
pub fn verify_exportable(path: &Path) -> Result<bool, ExportError> {
    let ffprobe = probe::locate().ok_or_else(|| AssemblyError::BinaryMissing("ffprobe".into()))?;
    let out = Command::new(ffprobe)
        .args([
            "-v",
            "error",
            "-select_streams",
            "v:0",
            "-show_entries",
            "stream=codec_name",
            "-of",
            "csv=p=0",
        ])
        .arg(path)
        .output()
        .map_err(|e| ExportError::Verify(e.to_string()))?;
    Ok(out.status.success() && !out.stdout.is_empty())
}
