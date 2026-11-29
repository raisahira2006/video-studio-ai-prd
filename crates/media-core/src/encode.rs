//! Encode frames → H.264 MP4 lewat pipe FFmpeg (ADR-004, ADR-005, NFR-03).
//!
//! **Encoder-agnostic.** Modul ini tidak menautkan OpenH264 atau biner pihak
//! ketiga; ia memanggil `ffmpeg` yang sudah lolos `ffmpeg_gate` dan memakai
//! encoder H.264 yang TERSEDIA di build itu (software `libopenh264` bila build
//! menyertakannya, atau hardware). Bila tidak ada encoder H.264, kesalahan
//! dikembalikan sebagai `Encoder`/`Unavailable` — tidak ada fallback diam-diam
//! ke codec lain, karena itu akan memalsukan hasil.
//!
//! **Streaming.** Frame ditulis ke stdin `-f rawvideo` satu per satu; tidak ada
//! pemuatan video utuh ke RAM. Kegagalan ffmpeg di tengah jalur terdeteksi saat
//! `finish()` (exit status + stderr), bukan diasumsikan sukses karena stdin
//! tertutup.
//!
//! **Atomik.** Output ditulis ke berkas sementara di direktori tujuan lalu
//! di-rename. Berkas separuh jadi tidak pernah meninggalkan nama final.

use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

/// Kandidat encoder H.264, urutan preferensi.
pub const H264_ENCODERS: &[&str] = &[
    "libopenh264",
    "h264_videotoolbox",
    "h264_mf",
    "h264_nvenc",
    "h264_vaapi",
    "h264_qsv",
];

#[derive(Debug, thiserror::Error)]
pub enum EncodeError {
    #[error("ffmpeg tidak ditemukan")]
    BinaryMissing,
    #[error("parameter tidak valid: {0}")]
    Invalid(String),
    #[error("gagal memulai ffmpeg: {0}")]
    Spawn(String),
    #[error("gagal menulis frame: {0}")]
    Io(String),
    #[error("ffmpeg gagal (status {status}): {stderr}")]
    Ffmpeg { status: String, stderr: String },
    #[error("tidak ada encoder H.264 yang tersedia di build FFmpeg ini")]
    NoH264Encoder,
}

/// Parameter encode.
#[derive(Debug, Clone, PartialEq)]
pub struct EncodeSpec {
    pub width: u32,
    pub height: u32,
    /// Frame per detik; harus sama dengan fps frame yang dipipe.
    pub fps: u32,
    /// Kualitas H.264 (0..=51, makin kecil makin baik). Default 20.
    pub crf: u8,
    /// `pix_fmt` input pada pipe; default `rgb0` (frame RGBA dari renderer).
    pub input_pix_fmt: String,
}

impl EncodeSpec {
    pub fn new(width: u32, height: u32, fps: u32) -> Self {
        Self {
            width,
            height,
            fps,
            crf: 20,
            input_pix_fmt: "rgb0".into(),
        }
    }

    /// Validasi batas supaya parameter salah tidak menjadi perintah ffmpeg aneh.
    pub fn validate(&self) -> Result<(), EncodeError> {
        if self.width == 0 || self.height == 0 || self.width > 16384 || self.height > 16384 {
            return Err(EncodeError::Invalid(format!(
                "dimensi {}x{}",
                self.width, self.height
            )));
        }
        // Banyak encoder H.264 hardware menuntut dimensi genap (4:2:0).
        if self.width % 2 != 0 || self.height % 2 != 0 {
            return Err(EncodeError::Invalid(
                "dimensi harus genap untuk 4:2:0".into(),
            ));
        }
        if self.fps == 0 || self.fps > 240 {
            return Err(EncodeError::Invalid(format!("fps {}", self.fps)));
        }
        if self.crf > 51 {
            return Err(EncodeError::Invalid(format!("crf {}", self.crf)));
        }
        if !matches!(
            self.input_pix_fmt.as_str(),
            "rgb0" | "rgba" | "bgra" | "rgb24"
        ) {
            return Err(EncodeError::Invalid(format!(
                "pix_fmt input {}",
                self.input_pix_fmt
            )));
        }
        Ok(())
    }

    /// Bytes per frame yang diharapkan pada pipe.
    pub fn frame_bytes(&self) -> usize {
        let bpp = match self.input_pix_fmt.as_str() {
            "rgb24" => 3,
            _ => 4,
        };
        self.width as usize * self.height as usize * bpp
    }
}

/// Encoder yang sedang berjalan.
pub struct FrameEncoder {
    child: Child,
    stdin: Option<BufWriter<std::process::ChildStdin>>,
    final_path: PathBuf,
    tmp_path: PathBuf,
    spec: EncodeSpec,
    frames: u64,
    encoder: &'static str,
}

impl std::fmt::Debug for FrameEncoder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FrameEncoder")
            .field("encoder", &self.encoder)
            .field("spec", &self.spec)
            .field("frames", &self.frames)
            .field("final_path", &self.final_path)
            .finish()
    }
}

impl FrameEncoder {
    pub fn encoder_name(&self) -> &'static str {
        self.encoder
    }
    pub fn frames_written(&self) -> u64 {
        self.frames
    }

    /// Tulis satu frame mentah (harus tepat `spec.frame_bytes()`).
    pub fn write_frame(&mut self, frame: &[u8]) -> Result<(), EncodeError> {
        if frame.len() != self.spec.frame_bytes() {
            return Err(EncodeError::Invalid(format!(
                "ukuran frame {} byte, harap {}",
                frame.len(),
                self.spec.frame_bytes()
            )));
        }
        let w = self
            .stdin
            .as_mut()
            .ok_or_else(|| EncodeError::Io("stdin tertutup".into()))?;
        w.write_all(frame)
            .map_err(|e| EncodeError::Io(e.to_string()))?;
        self.frames += 1;
        Ok(())
    }

    /// Tutup pipe, tunggu ffmpeg, verifikasi exit status, lalu rename atomik.
    pub fn finish(mut self) -> Result<PathBuf, EncodeError> {
        drop(self.stdin.take());
        let out = self
            .child
            .wait_with_output()
            .map_err(|e| EncodeError::Spawn(e.to_string()))?;
        if !out.status.success() {
            let _ = std::fs::remove_file(&self.tmp_path);
            return Err(EncodeError::Ffmpeg {
                status: out.status.to_string(),
                stderr: String::from_utf8_lossy(&out.stderr)
                    .lines()
                    .rev()
                    .take(4)
                    .collect::<Vec<_>>()
                    .join(" | "),
            });
        }
        if self.frames == 0 {
            let _ = std::fs::remove_file(&self.tmp_path);
            return Err(EncodeError::Invalid("tidak ada frame yang ditulis".into()));
        }
        std::fs::rename(&self.tmp_path, &self.final_path)
            .map_err(|e| EncodeError::Io(e.to_string()))?;
        Ok(self.final_path)
    }
}

/// Muxer ffmpeg dari ekstensi tujuan; hanya container yang didukung.
fn muxer_for(path: &Path) -> Result<&'static str, EncodeError> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .ok_or_else(|| {
            EncodeError::Invalid(format!("ekstensi output hilang: {}", path.display()))
        })?;
    match ext.as_str() {
        "mp4" | "m4v" => Ok("mp4"),
        "mov" => Ok("mov"),
        "mkv" => Ok("matroska"),
        other => Err(EncodeError::Invalid(format!(
            "container tidak didukung: .{other}"
        ))),
    }
}

/// Pilih encoder H.264 pertama yang tersedia di build ffmpeg.
pub fn pick_h264_encoder(ffmpeg: &Path) -> Result<&'static str, EncodeError> {
    if !ffmpeg.is_file() {
        return Err(EncodeError::BinaryMissing);
    }
    let out = Command::new(ffmpeg)
        .args(["-hide_banner", "-encoders"])
        .stdin(Stdio::null())
        .output()
        .map_err(|e| EncodeError::Spawn(e.to_string()))?;
    if !out.status.success() {
        return Err(EncodeError::Spawn(format!(
            "-encoders gagal: {}",
            out.status
        )));
    }
    let text = String::from_utf8_lossy(&out.stdout);
    H264_ENCODERS
        .iter()
        .find(|e| {
            text.lines()
                .any(|l| l.split_whitespace().nth(1) == Some(**e))
        })
        .copied()
        .ok_or(EncodeError::NoH264Encoder)
}

/// Mulai encode ke `final_path` (atomik via `.part` di direktori yang sama).
pub fn start(
    ffmpeg: &Path,
    spec: &EncodeSpec,
    final_path: &Path,
) -> Result<FrameEncoder, EncodeError> {
    spec.validate()?;
    if !ffmpeg.is_file() {
        return Err(EncodeError::BinaryMissing);
    }
    let encoder = pick_h264_encoder(ffmpeg)?;
    let parent = final_path.parent().unwrap_or_else(|| Path::new("."));
    std::fs::create_dir_all(parent).map_err(|e| EncodeError::Io(e.to_string()))?;
    // `foo.mp4` → `foo.mp4.part-123` (ekstensi tetap terlihat untuk log/debug;
    // muxer ditetapkan eksplisit di bawah, bukan ditebak dari nama).
    let mut tmp_os = final_path.as_os_str().to_owned();
    tmp_os.push(format!(".part-{}", std::process::id()));
    let tmp_path = PathBuf::from(tmp_os);

    let mut cmd = Command::new(ffmpeg);
    cmd.args(["-hide_banner", "-loglevel", "error", "-nostdin"])
        .args(["-f", "rawvideo", "-pix_fmt", &spec.input_pix_fmt])
        .args(["-s", &format!("{}x{}", spec.width, spec.height)])
        .args(["-r", &spec.fps.to_string()])
        .args(["-i", "pipe:0"])
        .args(["-an", "-c:v", encoder])
        .args(["-pix_fmt", "yuv420p", "-movflags", "+faststart"]);
    // libopenh264 tidak memakai -crf; pakai bitrate tetap yang wajar. Encoder
    // OS lain memakai -qp/-cq sesuai dukungan; untuk S1 hanya libopenh264 dan
    // fallback kualitas default yang diuji.
    if encoder == "libopenh264" {
        cmd.args(["-b:v", "8M"]);
    } else {
        cmd.args(["-crf", &spec.crf.to_string()]);
    }
    // Nama sementara berakhiran .part-<pid> membuat ffmpeg tidak bisa menebak
    // muxer (tidak ada ekstensi dikenal), jadi format ditetapkan eksplisit
    // dari ekstensi tujuan. Tanpa ini ffmpeg gagal di "Error opening output".
    cmd.args(["-f", muxer_for(final_path)?]);
    cmd.arg(tmp_path.as_os_str())
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    let mut child = cmd.spawn().map_err(|e| EncodeError::Spawn(e.to_string()))?;
    let stdin = child
        .stdin
        .take()
        .ok_or_else(|| EncodeError::Spawn("stdin tidak tersedia".into()))?;
    Ok(FrameEncoder {
        child,
        stdin: Some(BufWriter::with_capacity(spec.frame_bytes(), stdin)),
        final_path: final_path.to_path_buf(),
        tmp_path,
        spec: spec.clone(),
        frames: 0,
        encoder,
    })
}
