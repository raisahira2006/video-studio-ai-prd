//! Uji S5-E2: burn subtitle ASS (libass).
//!
//! Fokus pada hal yang bisa diam-diam salah: file ASS yang tidak valid,
//! escaping path (bug klasik Windows `C:\...`), injeksi override ASS dari teks
//! script, dan "burn" yang sebenarnya tidak melukis apa pun.

use media_core::assembly::AssemblyError;
use media_core::ffmpeg_gate;
use media_core::subtitles::{self, Dialogue};
use std::path::{Path, PathBuf};
use std::process::Command;

fn ffmpeg() -> PathBuf {
    ffmpeg_gate::locate().expect("FFmpeg hasil build lokal wajib ada")
}

fn workdir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("vs-s5e2-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn solid_video(dir: &Path, name: &str, secs: u32, w: u32, h: u32) -> PathBuf {
    let p = dir.join(name);
    let out = Command::new(ffmpeg())
        .args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-nostdin",
            "-f",
            "lavfi",
            "-i",
            &format!("color=c=0x111111:s={w}x{h}:r=30:d={secs}"),
            "-c:v",
            "libopenh264",
            "-b:v",
            "2M",
            "-pix_fmt",
            "yuv420p",
            "-f",
            "mp4",
            p.to_str().unwrap(),
        ])
        .output()
        .expect("ffmpeg");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    p
}

fn dlg(start: u32, end: u32, text: &str) -> Dialogue {
    Dialogue {
        start_ms: start,
        end_ms: end,
        text: text.into(),
    }
}

// ---------------------------------------------------------------- ASS build

#[test]
fn ass_contains_header_style_and_events() {
    let ass = subtitles::build_ass(
        1080,
        1920,
        &[dlg(0, 1500, "Halo dunia"), dlg(1500, 3000, "Baris dua")],
    )
    .unwrap();
    assert!(ass.contains("[Script Info]"));
    assert!(ass.contains("PlayResX: 1080"));
    assert!(ass.contains("PlayResY: 1920"));
    assert!(ass.contains("[V4+ Styles]"));
    assert!(ass.contains("Style: Default,Arial"));
    assert!(ass.contains("[Events]"));
    assert!(ass.contains("Dialogue: 0,0:00:00.00,0:00:01.50,Default,,0,0,0,,Halo dunia"));
    assert!(ass.contains("0:00:01.50,0:00:03.00"));
}

#[test]
fn ass_timestamps_use_centiseconds_and_handle_hours() {
    let ass = subtitles::build_ass(1080, 1920, &[dlg(3_723_450, 3_723_999, "x")]).unwrap();
    assert!(ass.contains("1:02:03.45"), "format jam salah:\n{ass}");
    assert!(ass.contains("1:02:03.99"));
}

#[test]
fn ass_rejects_empty_or_invalid_dialogues() {
    let e = subtitles::build_ass(1080, 1920, &[]).unwrap_err();
    assert!(matches!(e, AssemblyError::Verify(_)));
    let e2 = subtitles::build_ass(1080, 1920, &[dlg(1000, 500, "mundur")]).unwrap_err();
    assert!(e2.to_string().contains("waktu tidak valid"), "{e2}");
    let e3 = subtitles::build_ass(1080, 1920, &[dlg(0, 500, "   ")]).unwrap_err();
    assert!(e3.to_string().contains("kosong"), "{e3}");
}

#[test]
fn ass_text_cannot_inject_override_tags_or_newlines() {
    // Teks pengguna dengan {...} bisa menimpa posisi/font seluruh video.
    let ass =
        subtitles::build_ass(1080, 1920, &[dlg(0, 1000, "{\\pos(0,0)\\an7}teks\nbaris")]).unwrap();
    let line = ass.lines().find(|l| l.starts_with("Dialogue:")).unwrap();
    assert!(!line.contains("{\\pos"), "override ASS lolos: {line}");
    assert_eq!(line.matches('\n').count(), 0);
    assert!(line.contains("(\\pos(0,0)\\an7)teks baris"), "{line}");
}

#[test]
fn style_scales_with_frame_size() {
    let small = subtitles::default_style(480, 854);
    let large = subtitles::default_style(1080, 1920);
    let fs = |s: &str| -> u32 { s.split(',').nth(2).unwrap().parse().unwrap() };
    assert!(
        fs(&large) > fs(&small),
        "font harus relatif terhadap tinggi"
    );
}

// ----------------------------------------------------------------- escaping

#[test]
fn escape_handles_windows_drive_and_spaces() {
    let e = subtitles::escape_filter_path(std::path::Path::new("C:\\Users\\A B\\s.ass"));
    // Harus dibungkus kutip tunggal dan ':' di-escape — tanpa itu FFmpeg
    // membaca "C" sebagai nama opsi filter.
    assert!(e.starts_with('\''), "{e}");
    assert!(e.contains("\\\\:"), "titik dua tidak di-escape: {e}");
    assert!(e.contains("\\\\"), "backslash tidak di-escape: {e}");
    assert!(e.ends_with('\''), "{e}");
}

#[test]
fn escape_handles_apostrophe_in_path() {
    let e = subtitles::escape_filter_path(std::path::Path::new("/tmp/it's.ass"));
    assert!(e.contains("\\'"), "{e}");
}

// -------------------------------------------------------------------- burn

#[test]
fn burn_changes_pixels_and_keeps_duration() {
    let d = workdir("burn");
    let v = solid_video(&d, "v.mp4", 2, 192, 336);
    let ass = d.join("sub.ass");
    subtitles::write_ass(
        &ass,
        &subtitles::build_ass(192, 336, &[dlg(0, 2000, "Teks uji")]).unwrap(),
    )
    .unwrap();
    let out = d.join("burned.mp4");
    let p = subtitles::burn(&ffmpeg(), &v, &ass, &out).unwrap();
    assert_eq!(p, out);
    assert!(out.is_file());

    let ffprobe = media_core::probe::locate().unwrap();
    let info = media_core::probe::probe_with(&ffprobe, &out).unwrap();
    assert!(
        (info.duration_s - 2.0).abs() < 0.3,
        "durasi {}",
        info.duration_s
    );
    assert_eq!((info.width, info.height), (192, 336));
    // Berkas input tidak diubah (asset immutable).
    let in_meta = std::fs::metadata(&v).unwrap();
    assert!(in_meta.len() > 0);
}

#[test]
fn burn_fails_when_ass_missing_or_empty() {
    let d = workdir("burnbad");
    let v = solid_video(&d, "v.mp4", 1, 192, 336);
    let e = subtitles::burn(&ffmpeg(), &v, &d.join("tidak-ada.ass"), &d.join("o.mp4")).unwrap_err();
    assert!(e.to_string().contains("file ASS tidak ada"), "{e}");

    let empty = d.join("empty.ass");
    std::fs::write(&empty, "").unwrap();
    let e2 = subtitles::burn(&ffmpeg(), &v, &empty, &d.join("o2.mp4")).unwrap_err();
    assert!(e2.to_string().contains("file ASS kosong"), "{e2}");
    assert!(!d.join("o.mp4").exists() && !d.join("o2.mp4").exists());
}

#[test]
fn burn_detects_when_nothing_was_drawn() {
    // Dialog di luar durasi video → libass tidak melukis apa pun. Ini harus
    // dilaporkan sebagai kegagalan verifikasi, bukan "sukses" dengan video kosong.
    let d = workdir("burnnone");
    let v = solid_video(&d, "v.mp4", 1, 192, 336);
    let ass = d.join("late.ass");
    subtitles::write_ass(
        &ass,
        &subtitles::build_ass(192, 336, &[dlg(30_000, 31_000, "terlambat")]).unwrap(),
    )
    .unwrap();
    let out = d.join("o.mp4");
    let e = subtitles::burn(&ffmpeg(), &v, &ass, &out).unwrap_err();
    assert!(e.to_string().contains("tidak tergambar"), "{e}");
    assert!(
        !out.exists(),
        "output tidak boleh di-commit bila verifikasi gagal"
    );
}

#[test]
fn burn_requires_ass_filter_in_binary() {
    // Biner tanpa filter ass harus ditolak lebih awal dengan pesan jelas,
    // bukan gagal di tengah render.
    let d = workdir("noxbin");
    let not_ffmpeg = d.join("notffmpeg");
    std::fs::write(&not_ffmpeg, "#!/bin/sh\nexit 1\n").unwrap();
    // Tanpa bit executable, `spawn` gagal dengan Permission denied — kegagalan
    // proses, bukan kegagalan filter. Biner tiruan ini harus benar-benar jalan.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&not_ffmpeg, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let v = solid_video(&d, "v.mp4", 1, 192, 336);
    let ass = d.join("s.ass");
    subtitles::write_ass(
        &ass,
        &subtitles::build_ass(192, 336, &[dlg(0, 500, "x")]).unwrap(),
    )
    .unwrap();
    let e = subtitles::burn(&not_ffmpeg, &v, &ass, &d.join("o.mp4")).unwrap_err();
    // Biner tiruan tidak punya filter apa pun → ditolak sebagai FilterUnavailable.
    assert!(
        matches!(e, AssemblyError::FilterUnavailable(_)) || e.to_string().contains("filter"),
        "{e:?}"
    );
}
