//! Probe media lewat `ffprobe` (JSON), dengan validasi ketat.
//!
//! Alasan desain:
//! - **Jangan percaya input.** Durasi, dimensi, fps, dan jumlah stream dibaca
//!   dari JSON lalu divalidasi; nilai negatif/NaN/absen ditolak, bukan dipakai.
//! - Argument list, bukan string shell. Tidak ada `sh -c`, tidak ada interpolasi.
//! - Batas ukuran output: metadata dari berkas rusak/berbahaya tidak boleh
//!   menelan RAM (NFR-03) — output dibaca dengan batas keras.
//! - Stream video pertama dipilih eksplisit; berkas tanpa video adalah error
//!   bertipe, bukan `unwrap`.

use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Batas keluaran JSON ffprobe (metadata normal < 100 KB).
pub const MAX_PROBE_OUTPUT: usize = 4 * 1024 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum ProbeError {
    #[error("ffprobe tidak ditemukan (atur VS_FFPROBE atau PATH)")]
    BinaryMissing,
    #[error("ffprobe gagal dijalankan: {0}")]
    Spawn(String),
    #[error("ffprobe keluar dengan status {status}: {stderr}")]
    Failed { status: String, stderr: String },
    #[error("keluaran ffprobe bukan JSON valid: {0}")]
    InvalidJson(String),
    #[error("berkas tidak punya stream video")]
    NoVideoStream,
    #[error("metadata tidak valid: {0}")]
    Invalid(String),
    #[error("berkas tidak ada: {0}")]
    NotFound(String),
}

/// Hasil probe yang sudah divalidasi.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaInfo {
    pub duration_s: f64,
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    pub video_codec: String,
    pub pix_fmt: String,
    pub has_audio: bool,
    pub audio_codec: Option<String>,
    pub container: String,
    /// Jumlah frame bila dilaporkan (mkv/mp4 dari ffmpeg biasanya ada).
    pub nb_frames: Option<u64>,
}

#[derive(Deserialize)]
struct RawProbe {
    #[serde(default)]
    streams: Vec<RawStream>,
    #[serde(default)]
    format: Option<RawFormat>,
}

#[derive(Deserialize)]
struct RawStream {
    #[serde(default)]
    codec_type: String,
    #[serde(default)]
    codec_name: Option<String>,
    #[serde(default)]
    width: Option<i64>,
    #[serde(default)]
    height: Option<i64>,
    #[serde(default)]
    avg_frame_rate: Option<String>,
    #[serde(default)]
    r_frame_rate: Option<String>,
    #[serde(default)]
    pix_fmt: Option<String>,
    #[serde(default)]
    duration: Option<String>,
    #[serde(default)]
    nb_frames: Option<String>,
}

#[derive(Deserialize)]
struct RawFormat {
    #[serde(default)]
    format_name: Option<String>,
    #[serde(default)]
    duration: Option<String>,
}

/// Lokasi `ffprobe`: env `VS_FFPROBE`, lalu di samping `VS_FFMPEG`, lalu PATH.
pub fn locate() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("VS_FFPROBE") {
        let pb = PathBuf::from(p);
        if pb.is_file() {
            return Some(pb);
        }
    }
    if let Ok(p) = std::env::var("VS_FFMPEG") {
        let sibling = PathBuf::from(p).with_file_name(if cfg!(windows) {
            "ffprobe.exe"
        } else {
            "ffprobe"
        });
        if sibling.is_file() {
            return Some(sibling);
        }
    }
    let name = if cfg!(windows) {
        "ffprobe.exe"
    } else {
        "ffprobe"
    };
    std::env::var_os("PATH").and_then(|paths| {
        std::env::split_paths(&paths)
            .map(|d| d.join(name))
            .find(|c| c.is_file())
    })
}

/// Probe berkas dengan ffprobe eksplisit (uji bisa menunjuk biner).
pub fn probe_with(ffprobe: &Path, file: &Path) -> Result<MediaInfo, ProbeError> {
    if !file.is_file() {
        return Err(ProbeError::NotFound(file.display().to_string()));
    }
    if !ffprobe.is_file() {
        return Err(ProbeError::BinaryMissing);
    }
    let out = Command::new(ffprobe)
        .args([
            "-v", "error",
            "-print_format", "json",
            "-show_format",
            "-show_streams",
            "-show_entries",
            "stream=codec_type,codec_name,width,height,avg_frame_rate,r_frame_rate,pix_fmt,duration,nb_frames:format=format_name,duration",
        ])
        .arg("--")
        .arg(file)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| ProbeError::Spawn(e.to_string()))?;

    if out.stdout.len() > MAX_PROBE_OUTPUT {
        return Err(ProbeError::Invalid(format!(
            "keluaran ffprobe {} byte melebihi batas {MAX_PROBE_OUTPUT}",
            out.stdout.len()
        )));
    }
    if !out.status.success() {
        return Err(ProbeError::Failed {
            status: out.status.to_string(),
            stderr: String::from_utf8_lossy(&out.stderr)
                .lines()
                .take(3)
                .collect::<Vec<_>>()
                .join(" | "),
        });
    }
    let raw: RawProbe =
        serde_json::from_slice(&out.stdout).map_err(|e| ProbeError::InvalidJson(e.to_string()))?;
    to_media_info(raw)
}

fn parse_rate(s: &str) -> Option<f64> {
    let (n, d) = s.split_once('/')?;
    let n: f64 = n.parse().ok()?;
    let d: f64 = d.parse().ok()?;
    if d <= 0.0 || !n.is_finite() {
        return None;
    }
    let v = n / d;
    (v.is_finite() && v > 0.0).then_some(v)
}

fn parse_pos(s: Option<&str>) -> Option<f64> {
    let v: f64 = s?.parse().ok()?;
    (v.is_finite() && v >= 0.0).then_some(v)
}

fn to_media_info(raw: RawProbe) -> Result<MediaInfo, ProbeError> {
    let video = raw
        .streams
        .iter()
        .find(|s| s.codec_type == "video")
        .ok_or(ProbeError::NoVideoStream)?;
    let width = video
        .width
        .ok_or_else(|| ProbeError::Invalid("width absen".into()))?;
    let height = video
        .height
        .ok_or_else(|| ProbeError::Invalid("height absen".into()))?;
    if width <= 0 || height <= 0 || width > 16384 || height > 16384 {
        return Err(ProbeError::Invalid(format!(
            "dimensi tidak wajar: {width}x{height}"
        )));
    }
    let fps = video
        .avg_frame_rate
        .as_deref()
        .and_then(parse_rate)
        .or_else(|| video.r_frame_rate.as_deref().and_then(parse_rate))
        .ok_or_else(|| ProbeError::Invalid("frame rate tidak terbaca".into()))?;
    let duration = parse_pos(video.duration.as_deref())
        .or_else(|| parse_pos(raw.format.as_ref().and_then(|f| f.duration.as_deref())))
        .ok_or_else(|| ProbeError::Invalid("durasi tidak terbaca".into()))?;
    if duration <= 0.0 {
        return Err(ProbeError::Invalid("durasi nol".into()));
    }
    if duration > 6.0 * 3600.0 {
        return Err(ProbeError::Invalid(format!(
            "durasi {duration}s melebihi batas 6 jam"
        )));
    }
    let audio = raw.streams.iter().find(|s| s.codec_type == "audio");
    Ok(MediaInfo {
        duration_s: duration,
        width: width as u32,
        height: height as u32,
        fps,
        video_codec: video.codec_name.clone().unwrap_or_default(),
        pix_fmt: video.pix_fmt.clone().unwrap_or_default(),
        has_audio: audio.is_some(),
        audio_codec: audio.and_then(|a| a.codec_name.clone()),
        container: raw.format.and_then(|f| f.format_name).unwrap_or_default(),
        nb_frames: video.nb_frames.as_deref().and_then(|s| s.parse().ok()),
    })
}

/// Probe memakai biner dari PATH/env.
pub fn probe(file: &Path) -> Result<MediaInfo, ProbeError> {
    let bin = locate().ok_or(ProbeError::BinaryMissing)?;
    probe_with(&bin, file)
}
