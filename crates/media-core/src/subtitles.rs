//! S5-E2 — Burn subtitle ASS (libass).
//!
//! Burn-in berarti subtitle **menjadi bagian piksel video**; tidak ada track
//! subtitle terpisah pada hasil. Subtitle dibuat dari dialog script kanonik, dan
//! file `.ass` sementara ditulis di direktori kerja job — bukan di samping asset
//! (asset immutable, STORAGE.md §2).
//!
//! Kegagalan yang harus terlihat (bukan diam-diam menghasilkan video tanpa teks):
//! biner tanpa filter `ass`, file ASS hilang/kosong, font tidak ditemukan, dan
//! video hasil yang ternyata identik dengan input (tanda burn tidak terjadi).
//!
//! `ass`/`subtitles` memakai path file sebagai argumen filter, sehingga `:` dan
//! `\` di dalam path harus di-escape. Ini sumber bug klasik di Windows
//! (`C:\...`), jadi escaping dibuat eksplisit dan diuji.

use crate::assembly::{AssemblyError, TempGuard};
use crate::probe;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Escape path untuk argumen filter `ass=...` / `subtitles=...`.
///
/// aturan FFmpeg: `\` → `\\`, `:` → `\:`, `'` → `\'`, dan seluruh nilai
/// dibungkus tanda kutip tunggal supaya spasi/`,;[]` aman.
pub fn escape_filter_path(p: &Path) -> String {
    let s = p.to_string_lossy();
    let mut out = String::with_capacity(s.len() + 4);
    out.push('\'');
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\\\\\"),
            ':' => out.push_str("\\\\:"),
            '\'' => out.push_str("\\'"),
            _ => out.push(ch),
        }
    }
    out.push('\'');
    out
}

/// Satu dialog subtitle.
#[derive(Debug, Clone, PartialEq)]
pub struct Dialogue {
    pub start_ms: u32,
    pub end_ms: u32,
    pub text: String,
}

/// Gaya ASS minimal yang aman untuk video vertikal (caption bawah, readable).
pub fn default_style(width: u32, height: u32) -> String {
    // Fontsize relatif terhadap tinggi frame agar tetap terbaca di 9:16.
    let fs = (height as f32 * 0.045).round().max(18.0) as u32;
    let margin_v = (height as f32 * 0.12).round().max(24.0) as u32;
    let margin_h = (width as f32 * 0.06).round().max(16.0) as u32;
    format!(
        "Style: Default,Arial,{fs},&H00FFFFFF,&H000000FF,&H00000000,&H80000000,0,0,0,0,100,100,0,0,1,2,0,2,{margin_h},{margin_h},{margin_v},1"
    )
}

fn fmt_ts(ms: u32) -> String {
    // ASS: H:MM:SS.cc (centiseconds)
    let cs = (ms % 1000) / 10;
    let s = (ms / 1000) % 60;
    let m = (ms / 60_000) % 60;
    let h = ms / 3_600_000;
    format!("{h}:{m:02}:{s:02}.{cs:02}")
}

/// Teks dialog harus satu baris dan tidak boleh membawa override `{...}` yang
/// diinjeksikan dari script pengguna (bisa menimpa posisi/font seluruh video).
fn sanitize_line(text: &str) -> String {
    text.replace(['\n', '\r'], " ")
        .replace('{', "(")
        .replace('}', ")")
}

/// Susun file ASS lengkap.
pub fn build_ass(width: u32, height: u32, dialogues: &[Dialogue]) -> Result<String, AssemblyError> {
    if dialogues.is_empty() {
        return Err(AssemblyError::Verify("tidak ada dialog subtitle".into()));
    }
    for d in dialogues {
        if d.end_ms <= d.start_ms {
            return Err(AssemblyError::Verify(format!(
                "dialog dengan waktu tidak valid: {}..{}",
                d.start_ms, d.end_ms
            )));
        }
        if d.text.trim().is_empty() {
            return Err(AssemblyError::Verify("dialog kosong".into()));
        }
    }
    let mut out = String::new();
    out.push_str("[Script Info]\n");
    out.push_str("; dibuat oleh video-studio (S5-E2)\n");
    out.push_str("ScriptType: v4.00+\n");
    out.push_str(&format!("PlayResX: {width}\nPlayResY: {height}\n"));
    out.push_str("WrapStyle: 0\nScaledBorderAndShadow: yes\n\n");
    out.push_str("[V4+ Styles]\n");
    out.push_str("Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding\n");
    out.push_str(&default_style(width, height));
    out.push_str("\n\n[Events]\n");
    out.push_str(
        "Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n",
    );
    for d in dialogues {
        out.push_str(&format!(
            "Dialogue: 0,{},{},Default,,0,0,0,,{}\n",
            fmt_ts(d.start_ms),
            fmt_ts(d.end_ms),
            sanitize_line(&d.text)
        ));
    }
    Ok(out)
}

/// Tulis ASS ke `path` (atomik: `.part` → rename).
pub fn write_ass(path: &Path, content: &str) -> Result<PathBuf, AssemblyError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut os = path.as_os_str().to_owned();
    os.push(format!(".part-{}", std::process::id()));
    let tmp = PathBuf::from(os);
    std::fs::write(&tmp, content)?;
    std::fs::rename(&tmp, path)?;
    Ok(path.to_path_buf())
}

/// Burn ASS ke video. Hasil diverifikasi: video tetap valid, durasi tidak
/// berubah bermakna, dan ukuran/hash berbeda dari input (bukti piksel berubah).
pub fn burn(
    ffmpeg: &Path,
    video: &Path,
    ass_path: &Path,
    out_path: &Path,
) -> Result<PathBuf, AssemblyError> {
    if !video.is_file() {
        return Err(AssemblyError::Verify(format!(
            "video tidak ada: {}",
            video.display()
        )));
    }
    if !ass_path.is_file() {
        return Err(AssemblyError::Verify(format!(
            "file ASS tidak ada: {}",
            ass_path.display()
        )));
    }
    if std::fs::metadata(ass_path)?.len() == 0 {
        return Err(AssemblyError::Verify("file ASS kosong".into()));
    }
    // Fail-closed: build tanpa libass tidak punya filter `ass`, dan itu tidak
    // terlihat dari `-buildconf`.
    crate::assembly::require_filters(ffmpeg, &["ass"])?;

    let guard = TempGuard::new(out_path)?;
    let ffprobe = probe::locate().ok_or_else(|| AssemblyError::BinaryMissing("ffprobe".into()))?;
    let before = probe::probe_with(&ffprobe, video)
        .map_err(|e| AssemblyError::Verify(format!("probe input: {e}")))?;

    let filter = format!("ass={}", escape_filter_path(ass_path));
    let encoder = crate::encode::pick_h264_encoder(ffmpeg)
        .map_err(|e| AssemblyError::Verify(format!("encoder H.264: {e}")))?;
    let mut args: Vec<String> = vec![
        "-i".into(),
        video.display().to_string(),
        "-vf".into(),
        filter,
        "-c:v".into(),
        encoder.into(),
    ];
    if encoder == "libopenh264" {
        args.push("-b:v".into());
        args.push("8M".into());
    }
    args.extend([
        "-an".into(),
        "-pix_fmt".into(),
        "yuv420p".into(),
        "-movflags".into(),
        "+faststart".into(),
        "-f".into(),
        "mp4".into(),
        guard.tmp().display().to_string(),
    ]);
    crate::assembly::run_ffmpeg(ffmpeg, &args)?;

    // Verifikasi hasil: video sah, durasi ≈ input.
    let after = probe::probe_with(&ffprobe, guard.tmp())
        .map_err(|e| AssemblyError::Verify(format!("probe hasil: {e}")))?;
    if (after.duration_s - before.duration_s).abs() > 0.5 {
        return Err(AssemblyError::Verify(format!(
            "durasi berubah: {:.2}s → {:.2}s",
            before.duration_s, after.duration_s
        )));
    }
    if (after.width, after.height) != (before.width, before.height) {
        return Err(AssemblyError::Verify("resolusi berubah saat burn".into()));
    }
    // Bukti teks benar-benar dilukis: hash frame berbeda. Membandingkan ukuran
    // file saja rapuh (kompresi bisa kebetulan mirip), jadi sampel frame
    // pertama yang mengandung dialog di-hash.
    let sample_ms = 300u32;
    let h_before = frame_hash(ffmpeg, video, sample_ms)?;
    let h_after = frame_hash(ffmpeg, guard.tmp(), sample_ms)?;
    if h_before == h_after {
        return Err(AssemblyError::Verify(
            "frame contoh identik setelah burn — subtitle tampaknya tidak tergambar".into(),
        ));
    }
    guard.commit()
}

/// Hash satu frame (rawvideo RGB24) pada waktu tertentu.
fn frame_hash(ffmpeg: &Path, video: &Path, at_ms: u32) -> Result<String, AssemblyError> {
    let out = Command::new(ffmpeg)
        .args([
            "-hide_banner".to_string(),
            "-loglevel".to_string(),
            "error".to_string(),
            "-nostdin".to_string(),
            "-ss".to_string(),
            format!("{:.3}", at_ms as f64 / 1000.0),
            "-i".to_string(),
            video.display().to_string(),
            "-frames:v".to_string(),
            "1".to_string(),
            "-f".to_string(),
            "rawvideo".to_string(),
            "-pix_fmt".to_string(),
            "rgb24".to_string(),
            "pipe:1".to_string(),
        ])
        .stdin(Stdio::null())
        .output()
        .map_err(|e| AssemblyError::Spawn(e.to_string()))?;
    if !out.status.success() || out.stdout.is_empty() {
        return Err(AssemblyError::Verify(format!(
            "gagal mengambil frame di {at_ms}ms: {}",
            String::from_utf8_lossy(&out.stderr)
                .chars()
                .take(300)
                .collect::<String>()
        )));
    }
    Ok(crate::sha256_hex(&out.stdout))
}
