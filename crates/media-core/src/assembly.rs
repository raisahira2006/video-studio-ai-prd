//! S5-E1 — Assembly: mixing audio ke AAC dan penggabungan segmen (concat).
//!
//! Modul ini **hanya** memanggil FFmpeg yang sudah lolos gate kepatuhan
//! (`ffmpeg_gate`). Tidak ada jalur alternatif yang memakai biner sistem.
//!
//! Prinsip yang dijaga:
//!
//! - **Atomik.** Output ditulis ke `<nama>.part-<pid>` lalu di-`rename`. Render
//!   yang mati di tengah tidak meninggalkan MP4 setengah jadi yang terlihat sah.
//! - **Fail-closed pada kemampuan.** Sebelum bekerja, filter yang dibutuhkan
//!   diperiksa ada di biner (`-filters`). Build FFmpeg **membuang** filter yang
//!   dependensinya tidak ada tanpa galat, jadi "berhasil build" bukan bukti.
//! - **Durasi diverifikasi, bukan diasumsikan.** Hasil concat/mix di-probe:
//!   jumlah/durasi yang menyimpang dilaporkan, bukan diterima.
//! - **Pembersihan.** File sementara dihapus pada semua jalur keluar, termasuk
//!   kegagalan.
//!
//! Subtitle (burn ASS) ada di [`crate::subtitles`], karena ketergantungannya
//! berbeda (libass) dan kegagalannya harus terlihat terpisah.

use crate::probe;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[derive(Debug, thiserror::Error)]
pub enum AssemblyError {
    #[error("biner ffmpeg tidak ada: {0}")]
    BinaryMissing(String),
    #[error("filter wajib tidak tersedia di biner: {0}")]
    FilterUnavailable(String),
    #[error("input tidak boleh kosong")]
    NoInput,
    #[error("gagal menjalankan ffmpeg: {0}")]
    Spawn(String),
    #[error("ffmpeg gagal (kode {code}): {stderr}")]
    FfmpegFailed { code: i32, stderr: String },
    #[error("io: {0}")]
    Io(String),
    #[error("verifikasi hasil gagal: {0}")]
    Verify(String),
}

impl From<std::io::Error> for AssemblyError {
    fn from(e: std::io::Error) -> Self {
        AssemblyError::Io(e.to_string())
    }
}

/// Path sementara yang dibersihkan otomatis.
pub(crate) struct TempGuard {
    tmp: PathBuf,
    final_path: PathBuf,
}

impl TempGuard {
    pub(crate) fn new(final_path: &Path) -> Result<Self, AssemblyError> {
        let parent = final_path.parent().unwrap_or_else(|| Path::new("."));
        std::fs::create_dir_all(parent)?;
        let mut os = final_path.as_os_str().to_owned();
        os.push(format!(".part-{}", std::process::id()));
        Ok(Self {
            tmp: PathBuf::from(os),
            final_path: final_path.to_path_buf(),
        })
    }
    pub(crate) fn tmp(&self) -> &Path {
        &self.tmp
    }
    pub(crate) fn commit(self) -> Result<PathBuf, AssemblyError> {
        std::fs::rename(&self.tmp, &self.final_path)?;
        Ok(self.final_path.clone())
    }
}

impl Drop for TempGuard {
    fn drop(&mut self) {
        // Jalur gagal: jangan tinggalkan potongan file.
        let _ = std::fs::remove_file(&self.tmp);
    }
}

/// Jalankan FFmpeg dengan argumen eksplisit; stderr disimpan untuk diagnosis.
pub(crate) fn run_ffmpeg(ffmpeg: &Path, args: &[String]) -> Result<(), AssemblyError> {
    if !ffmpeg.is_file() {
        return Err(AssemblyError::BinaryMissing(ffmpeg.display().to_string()));
    }
    let out = Command::new(ffmpeg)
        .args(["-hide_banner", "-loglevel", "error", "-nostdin"])
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .output()
        .map_err(|e| AssemblyError::Spawn(e.to_string()))?;
    if !out.status.success() {
        return Err(AssemblyError::FfmpegFailed {
            code: out.status.code().unwrap_or(-1),
            stderr: String::from_utf8_lossy(&out.stderr)
                .chars()
                .take(800)
                .collect(),
        });
    }
    Ok(())
}

/// Daftar filter yang benar-benar ada pada biner.
pub fn available_filters(ffmpeg: &Path) -> Result<Vec<String>, AssemblyError> {
    if !ffmpeg.is_file() {
        return Err(AssemblyError::BinaryMissing(ffmpeg.display().to_string()));
    }
    let out = Command::new(ffmpeg)
        .args(["-hide_banner", "-filters"])
        .stdin(Stdio::null())
        .output()
        .map_err(|e| AssemblyError::Spawn(e.to_string()))?;
    // `-filters` menulis ke stdout; gabungkan agar tidak bergantung pada detail
    // versi (pelajaran dari parser `-buildconf` di S1).
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    Ok(text
        .lines()
        .filter_map(|l| l.split_whitespace().nth(1).map(|s| s.to_string()))
        .filter(|s| s.chars().all(|c| c.is_alphanumeric() || c == '_'))
        .collect())
}

/// Pastikan filter yang dibutuhkan ada; gagal sebelum pekerjaan dimulai.
pub fn require_filters(ffmpeg: &Path, needed: &[&str]) -> Result<(), AssemblyError> {
    let have = available_filters(ffmpeg)?;
    for f in needed {
        if !have.iter().any(|h| h == f) {
            return Err(AssemblyError::FilterUnavailable((*f).to_string()));
        }
    }
    Ok(())
}

/// Spesifikasi mixing audio.
#[derive(Debug, Clone, PartialEq)]
pub struct MixSpec {
    pub sample_rate: u32,
    pub channels: u16,
    pub bitrate_kbps: u32,
}

impl Default for MixSpec {
    fn default() -> Self {
        // AAC-LC 48kHz stereo 192kbps: standar untuk deliverable video sosial.
        Self {
            sample_rate: 48_000,
            channels: 2,
            bitrate_kbps: 192,
        }
    }
}

impl MixSpec {
    fn validate(&self) -> Result<(), AssemblyError> {
        if self.sample_rate < 8_000 || self.sample_rate > 192_000 {
            return Err(AssemblyError::Verify(format!(
                "sample_rate tidak wajar: {}",
                self.sample_rate
            )));
        }
        if self.channels == 0 || self.channels > 2 {
            return Err(AssemblyError::Verify(format!(
                "channels tidak didukung: {}",
                self.channels
            )));
        }
        if self.bitrate_kbps < 32 || self.bitrate_kbps > 512 {
            return Err(AssemblyError::Verify(format!(
                "bitrate AAC di luar rentang wajar: {} kbps",
                self.bitrate_kbps
            )));
        }
        Ok(())
    }
}

/// Campur beberapa input audio menjadi satu file AAC (`.m4a`).
///
/// Skala per input (`gains`) sejajar dengan `inputs`; `None` = volume 1.0.
/// `normalize=false` karena normalisasi otomatis amix mengubah kenyaringan
/// secara tak terduga pada VO + musik.
pub fn mix_audio(
    ffmpeg: &Path,
    inputs: &[PathBuf],
    gains: &[Option<f32>],
    spec: &MixSpec,
    out_path: &Path,
) -> Result<PathBuf, AssemblyError> {
    if inputs.is_empty() {
        return Err(AssemblyError::NoInput);
    }
    spec.validate()?;
    require_filters(ffmpeg, &["amix", "aresample"])?;
    if gains.len() != inputs.len() {
        return Err(AssemblyError::Verify("gains harus sepanjang inputs".into()));
    }
    for i in inputs {
        if !i.is_file() {
            return Err(AssemblyError::Verify(format!(
                "input tidak ada: {}",
                i.display()
            )));
        }
    }

    let tmp = TempGuard::new(out_path)?;
    let mut args: Vec<String> = Vec::new();
    for i in inputs {
        args.push("-i".into());
        args.push(i.display().to_string());
    }
    let mut chain = String::new();
    for (idx, g) in gains.iter().enumerate() {
        // Skala per input lalu aresample agar semua input sama format sebelum amix.
        let filter = match g {
            Some(v) => format!("volume={v},"),
            None => String::new(),
        };
        chain.push_str(&format!(
            "[{idx}:a]{filter}aresample={sr},aformat=sample_fmts=fltp:channel_layouts=stereo[a{idx}];",
            sr = spec.sample_rate
        ));
    }
    chain.push_str(&format!(
        "{}amix=inputs={}:duration=longest:dropout_transition=0:normalize=0[mix]",
        (0..inputs.len())
            .map(|i| format!("[a{i}]"))
            .collect::<String>(),
        inputs.len()
    ));
    args.push("-filter_complex".into());
    args.push(chain);
    args.push("-map".into());
    args.push("[mix]".into());
    args.push("-c:a".into());
    args.push("aac".into());
    args.push("-b:a".into());
    args.push(format!("{}k", spec.bitrate_kbps));
    args.push("-ar".into());
    args.push(spec.sample_rate.to_string());
    args.push("-ac".into());
    args.push(spec.channels.to_string());
    args.push("-f".into());
    args.push("ipod".into()); // .m4a
    args.push(tmp.tmp.display().to_string());

    run_ffmpeg(ffmpeg, &args)?;
    verify_audio(&tmp.tmp, spec)?;
    tmp.commit()
}

/// Verifikasi hasil mix: ada stream audio dengan sample rate & channel sesuai.
///
/// `probe::probe_with` menolak berkas tanpa stream video (itu benar untuk gate
/// media S1), jadi di sini dipakai `probe_audio_params` untuk membaca stream
/// audio langsung. Memakai probe video di sini akan menolak hasil mix yang sah.
fn verify_audio(path: &Path, spec: &MixSpec) -> Result<(), AssemblyError> {
    // `MediaInfo` tidak membawa sample rate/channels (probe fokus video), jadi
    // nilai itu diperiksa langsung dengan ffprobe di sini — bukan diasumsikan.
    let raw = probe_audio_params(path)?;
    if raw.0 != spec.sample_rate {
        return Err(AssemblyError::Verify(format!(
            "sample rate hasil {} ≠ diminta {}",
            raw.0, spec.sample_rate
        )));
    }
    if raw.1 as u16 != spec.channels {
        return Err(AssemblyError::Verify(format!(
            "channel hasil {} ≠ diminta {}",
            raw.1, spec.channels
        )));
    }
    let codec = probe_audio_codec(path)?;
    if codec != "aac" {
        return Err(AssemblyError::Verify(format!(
            "codec hasil '{codec}' bukan aac"
        )));
    }
    Ok(())
}

/// Nama codec stream audio pertama.
fn probe_audio_codec(path: &Path) -> Result<String, AssemblyError> {
    let ffprobe = probe::locate().ok_or_else(|| AssemblyError::BinaryMissing("ffprobe".into()))?;
    let out = Command::new(ffprobe)
        .args([
            "-v",
            "error",
            "-select_streams",
            "a:0",
            "-show_entries",
            "stream=codec_name",
            "-of",
            "default=nw=1:nk=1",
        ])
        .arg(path)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| AssemblyError::Spawn(e.to_string()))?;
    let name = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if name.is_empty() {
        return Err(AssemblyError::Verify(
            "file hasil tidak punya stream audio".into(),
        ));
    }
    Ok(name)
}

/// (sample_rate, channels) dari stream audio pertama.
fn probe_audio_params(path: &Path) -> Result<(u32, u32), AssemblyError> {
    let ffprobe = probe::locate().ok_or_else(|| AssemblyError::BinaryMissing("ffprobe".into()))?;
    let out = Command::new(ffprobe)
        .args([
            "-v",
            "error",
            "-select_streams",
            "a:0",
            "-show_entries",
            "stream=sample_rate,channels",
            "-of",
            "default=nw=1",
        ])
        .arg(path)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| AssemblyError::Spawn(e.to_string()))?;
    let text = String::from_utf8_lossy(&out.stdout);
    let mut sr = 0u32;
    let mut ch = 0u32;
    for line in text.lines() {
        if let Some(v) = line.strip_prefix("sample_rate=") {
            sr = v.trim().parse().unwrap_or(0);
        }
        if let Some(v) = line.strip_prefix("channels=") {
            ch = v.trim().parse().unwrap_or(0);
        }
    }
    if sr == 0 || ch == 0 {
        return Err(AssemblyError::Verify(format!(
            "tidak dapat membaca parameter audio: {text}"
        )));
    }
    Ok((sr, ch))
}

/// Gabungkan segmen video (dan audio opsional) menjadi satu MP4.
///
/// Memakai filter `concat` (bukan demuxer concat) karena itu memaksa semua
/// segmen dinormalisasi ke satu dimensi/fps — syarat agar hasil dapat diputar
/// konsisten. Segmen yang berbeda resolusi ditolak lebih awal, bukan diperkecil
/// diam-diam.
pub fn concat_segments(
    ffmpeg: &Path,
    segments: &[PathBuf],
    out_path: &Path,
    fps: u32,
    width: u32,
    height: u32,
) -> Result<PathBuf, AssemblyError> {
    if segments.is_empty() {
        return Err(AssemblyError::NoInput);
    }
    require_filters(ffmpeg, &["concat", "scale"])?;
    for s in segments {
        if !s.is_file() {
            return Err(AssemblyError::Verify(format!(
                "segmen tidak ada: {}",
                s.display()
            )));
        }
    }
    let ffprobe = probe::locate().ok_or_else(|| AssemblyError::BinaryMissing("ffprobe".into()))?;
    for s in segments {
        let info = match probe::probe_with(&ffprobe, s) {
            Ok(i) => i,
            Err(probe::ProbeError::NoVideoStream) => {
                return Err(AssemblyError::Verify(format!(
                    "segmen tanpa video: {}",
                    s.display()
                )))
            }
            Err(e) => return Err(AssemblyError::Verify(format!("probe {}: {e}", s.display()))),
        };
        if info.width != width || info.height != height {
            return Err(AssemblyError::Verify(format!(
                "resolusi segmen {} = {}x{} ≠ {}x{}",
                s.display(),
                info.width,
                info.height,
                width,
                height
            )));
        }
        if info.video_codec.trim().is_empty() || info.video_codec == "none" {
            return Err(AssemblyError::Verify(format!(
                "segmen tanpa video: {}",
                s.display()
            )));
        }
    }

    let tmp = TempGuard::new(out_path)?;
    let mut args: Vec<String> = Vec::new();
    for s in segments {
        args.push("-i".into());
        args.push(s.display().to_string());
    }
    let mut chain = String::new();
    for i in 0..segments.len() {
        chain.push_str(&format!(
            "[{i}:v]scale={width}:{height},setsar=1,fps={fps},format=yuv420p[v{i}];"
        ));
    }
    chain.push_str(&format!(
        "{}concat=n={}:v=1:a=0[vout]",
        (0..segments.len())
            .map(|i| format!("[v{i}]"))
            .collect::<String>(),
        segments.len()
    ));
    args.push("-filter_complex".into());
    args.push(chain);
    args.push("-map".into());
    args.push("[vout]".into());
    args.push("-an".into());
    let encoder = crate::encode::pick_h264_encoder(ffmpeg)
        .map_err(|e| AssemblyError::Verify(format!("encoder H.264: {e}")))?;
    args.push("-c:v".into());
    args.push(encoder.into());
    if encoder == "libopenh264" {
        args.push("-b:v".into());
        args.push("8M".into());
    }
    args.push("-pix_fmt".into());
    args.push("yuv420p".into());
    args.push("-movflags".into());
    args.push("+faststart".into());
    args.push("-f".into());
    args.push("mp4".into());
    args.push(tmp.tmp.display().to_string());

    run_ffmpeg(ffmpeg, &args)?;

    // Verifikasi: durasi hasil ≈ jumlah durasi segmen (±1 frame per sambungan).
    let info = probe::probe_with(&ffprobe, &tmp.tmp)
        .map_err(|e| AssemblyError::Verify(format!("probe hasil: {e}")))?;
    let mut expected_ms = 0i64;
    for s in segments {
        let si = probe::probe_with(&ffprobe, s)
            .map_err(|e| AssemblyError::Verify(format!("probe segmen: {e}")))?;
        expected_ms += (si.duration_s * 1000.0).round() as i64;
    }
    let got = (info.duration_s * 1000.0).round() as i64;
    let tolerance = 1000 / fps.max(1) as i64 * segments.len() as i64 + 100;
    if (got - expected_ms).abs() > tolerance {
        return Err(AssemblyError::Verify(format!(
            "durasi hasil {got}ms menyimpang dari harapan {expected_ms}ms (toleransi {tolerance}ms)"
        )));
    }
    tmp.commit()
}

/// Mux video hasil concat dengan audio hasil mix menjadi MP4 final.
pub fn mux_av(
    ffmpeg: &Path,
    video: &Path,
    audio: Option<&Path>,
    out_path: &Path,
) -> Result<PathBuf, AssemblyError> {
    if !video.is_file() {
        return Err(AssemblyError::Verify(format!(
            "video tidak ada: {}",
            video.display()
        )));
    }
    let tmp = TempGuard::new(out_path)?;
    let mut args: Vec<String> = vec!["-i".into(), video.display().to_string()];
    if let Some(a) = audio {
        if !a.is_file() {
            return Err(AssemblyError::Verify(format!(
                "audio tidak ada: {}",
                a.display()
            )));
        }
        args.push("-i".into());
        args.push(a.display().to_string());
        args.push("-map".into());
        args.push("0:v:0".into());
        args.push("-map".into());
        args.push("1:a:0".into());
        args.push("-c:a".into());
        args.push("copy".into());
    } else {
        args.push("-map".into());
        args.push("0:v:0".into());
        args.push("-an".into());
    }
    args.push("-c:v".into());
    args.push("copy".into());
    args.push("-movflags".into());
    args.push("+faststart".into());
    args.push("-f".into());
    args.push("mp4".into());
    args.push(tmp.tmp.display().to_string());
    run_ffmpeg(ffmpeg, &args)?;

    let ffprobe = probe::locate().ok_or_else(|| AssemblyError::BinaryMissing("ffprobe".into()))?;
    let info = probe::probe_with(&ffprobe, &tmp.tmp)
        .map_err(|e| AssemblyError::Verify(format!("probe hasil mux: {e}")))?;
    if info.video_codec.trim().is_empty() || info.video_codec == "none" {
        return Err(AssemblyError::Verify("hasil mux tidak punya video".into()));
    }
    if audio.is_some() && info.audio_codec.is_none() {
        return Err(AssemblyError::Verify("hasil mux kehilangan audio".into()));
    }
    tmp.commit()
}
