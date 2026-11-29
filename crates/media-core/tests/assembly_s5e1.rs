//! Uji S5-E1: mix audio ACC + concat + mux.
//!
//! Uji ini memakai FFmpeg hasil build lokal (gate kepatuhan) — bila biner tidak
//! ada, uji **gagal**, bukan dilewati diam-diam ("lulus tanpa biner" adalah
//! cacat yang pernah diperbaiki di S1).

use media_core::assembly::{self, AssemblyError, MixSpec};
use media_core::ffmpeg_gate;
use std::path::{Path, PathBuf};
use std::process::Command;

fn ffmpeg() -> PathBuf {
    ffmpeg_gate::locate()
        .expect("FFmpeg hasil build lokal wajib ada (lihat scripts/build-ffmpeg-lgpl.sh)")
}

fn workdir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("vs-s5e1-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Tone sinusoid dengan frekuensi & durasi tertentu.
fn tone(dir: &Path, name: &str, freq: u32, secs: f32) -> PathBuf {
    let p = dir.join(name);
    let out = Command::new(ffmpeg())
        .args([
            "-hide_banner".to_string(),
            "-loglevel".to_string(),
            "error".to_string(),
            "-nostdin".to_string(),
            "-f".to_string(),
            "lavfi".to_string(),
            "-i".to_string(),
            format!("sine=frequency={freq}:sample_rate=48000:duration={secs}"),
            "-c:a".to_string(),
            "aac".to_string(),
            "-b:a".to_string(),
            "128k".to_string(),
            "-f".to_string(),
            "ipod".to_string(),
            p.display().to_string(),
        ])
        .output()
        .expect("ffmpeg harus bisa dijalankan");
    assert!(
        out.status.success(),
        "gagal membuat tone: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    p
}

/// Video warna solid dengan durasi tertentu.
fn solid_video(dir: &Path, name: &str, secs: u32, w: u32, h: u32) -> PathBuf {
    let p = dir.join(name);
    let out = Command::new(ffmpeg())
        .args([
            "-hide_banner".to_string(),
            "-loglevel".to_string(),
            "error".to_string(),
            "-nostdin".to_string(),
            "-f".to_string(),
            "lavfi".to_string(),
            "-i".to_string(),
            format!("color=c=0x223344:s={w}x{h}:r=30:d={secs}"),
            "-c:v".to_string(),
            "libopenh264".to_string(),
            "-b:v".to_string(),
            "2M".to_string(),
            "-pix_fmt".to_string(),
            "yuv420p".to_string(),
            "-f".to_string(),
            "mp4".to_string(),
            p.display().to_string(),
        ])
        .output()
        .expect("ffmpeg harus bisa dijalankan");
    assert!(
        out.status.success(),
        "gagal membuat video: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    p
}

#[test]
fn required_capabilities_exist_in_build() {
    // Build membuang filter tanpa dependensi TANPA galat — jadi keberadaan
    // ass/subtitles harus dibuktikan, bukan diasumsikan dari -buildconf.
    let f = ffmpeg();
    let have = assembly::available_filters(&f).unwrap();
    for need in ["ass", "subtitles", "amix", "concat", "aresample"] {
        assert!(
            have.iter().any(|h| h == need),
            "filter '{need}' hilang dari biner"
        );
    }
}

#[test]
fn mix_two_inputs_produces_aac_with_requested_params() {
    let d = workdir("mix");
    let a = tone(&d, "vo.m4a", 440, 1.0);
    let b = tone(&d, "music.m4a", 220, 1.0);
    let out = d.join("mix.m4a");
    let spec = MixSpec::default();
    let p = assembly::mix_audio(&ffmpeg(), &[a, b], &[None, Some(0.2)], &spec, &out).unwrap();
    assert_eq!(p, out);
    assert!(out.is_file() && std::fs::metadata(&out).unwrap().len() > 1000);
    // Tidak ada sisa file .part-*
    let leftovers: Vec<_> = std::fs::read_dir(&d)
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_name().to_string_lossy().contains(".part-"))
        .collect();
    assert!(
        leftovers.is_empty(),
        "file sementara tertinggal: {leftovers:?}"
    );
}

#[test]
fn mix_rejects_empty_input_and_bad_spec() {
    let d = workdir("mixbad");
    let spec = MixSpec::default();
    let e = assembly::mix_audio(&ffmpeg(), &[], &[], &spec, &d.join("x.m4a")).unwrap_err();
    assert!(matches!(e, AssemblyError::NoInput), "{e:?}");

    let a = tone(&d, "a.m4a", 440, 0.5);
    let bad = MixSpec {
        sample_rate: 1_000,
        ..MixSpec::default()
    }; // di luar rentang
    let e2 = assembly::mix_audio(
        &ffmpeg(),
        std::slice::from_ref(&a),
        &[None],
        &bad,
        &d.join("y.m4a"),
    )
    .unwrap_err();
    assert!(e2.to_string().contains("sample_rate"), "{e2}");

    let bad2 = MixSpec {
        bitrate_kbps: 4000,
        ..MixSpec::default()
    };
    let e3 = assembly::mix_audio(&ffmpeg(), &[a], &[None], &bad2, &d.join("z.m4a")).unwrap_err();
    assert!(e3.to_string().contains("bitrate"), "{e3}");
}

#[test]
fn mix_fails_closed_when_input_missing() {
    let d = workdir("mixmissing");
    let spec = MixSpec::default();
    let e = assembly::mix_audio(
        &ffmpeg(),
        &[d.join("tidak-ada.m4a")],
        &[None],
        &spec,
        &d.join("o.m4a"),
    )
    .unwrap_err();
    assert!(e.to_string().contains("input tidak ada"), "{e}");
    assert!(
        !d.join("o.m4a").exists(),
        "tidak boleh ada output saat input hilang"
    );
}

#[test]
fn concat_two_segments_yields_summed_duration() {
    let d = workdir("concat");
    let s1 = solid_video(&d, "a.mp4", 1, 192, 336);
    let s2 = solid_video(&d, "b.mp4", 1, 192, 336);
    let out = d.join("joined.mp4");
    let p = assembly::concat_segments(&ffmpeg(), &[s1, s2], &out, 30, 192, 336).unwrap();
    assert_eq!(p, out);
    let ffprobe = media_core::probe::locate().unwrap();
    let info = media_core::probe::probe_with(&ffprobe, &out).unwrap();
    assert!(
        (info.duration_s - 2.0).abs() < 0.15,
        "durasi {} ≠ ~2 detik",
        info.duration_s
    );
    assert_eq!((info.width, info.height), (192, 336));
}

#[test]
fn concat_refuses_mismatched_resolution_instead_of_rescaling() {
    let d = workdir("concatmismatch");
    let s1 = solid_video(&d, "a.mp4", 1, 192, 336);
    let s2 = solid_video(&d, "b.mp4", 1, 320, 240);
    let e = assembly::concat_segments(&ffmpeg(), &[s1, s2], &d.join("o.mp4"), 30, 192, 336)
        .unwrap_err();
    assert!(e.to_string().contains("resolusi segmen"), "{e}");
    assert!(!d.join("o.mp4").exists());
}

#[test]
fn concat_refuses_segment_without_video() {
    let d = workdir("concatnoaudio");
    let v = solid_video(&d, "a.mp4", 1, 192, 336);
    let a = tone(&d, "a.m4a", 440, 1.0);
    let e =
        assembly::concat_segments(&ffmpeg(), &[v, a], &d.join("o.mp4"), 30, 192, 336).unwrap_err();
    assert!(e.to_string().contains("tanpa video"), "{e}");
}

#[test]
fn mux_adds_audio_to_video() {
    let d = workdir("mux");
    let v = solid_video(&d, "v.mp4", 1, 192, 336);
    let a1 = tone(&d, "a.m4a", 440, 1.0);
    let a2 = tone(&d, "b.m4a", 220, 1.0);
    let mixed = assembly::mix_audio(
        &ffmpeg(),
        &[a1, a2],
        &[None, Some(0.3)],
        &MixSpec::default(),
        &d.join("m.m4a"),
    )
    .unwrap();
    let out = d.join("final.mp4");
    let p = assembly::mux_av(&ffmpeg(), &v, Some(&mixed), &out).unwrap();
    assert_eq!(p, out);
    let ffprobe = media_core::probe::locate().unwrap();
    let info = media_core::probe::probe_with(&ffprobe, &out).unwrap();
    assert!(info.has_audio, "hasil mux harus punya audio");
    assert_eq!(info.audio_codec.as_deref(), Some("aac"));
}

#[test]
fn mux_video_only_is_allowed_but_audio_missing_video_is_not() {
    let d = workdir("mux2");
    let v = solid_video(&d, "v.mp4", 1, 192, 336);
    let out = d.join("silent.mp4");
    assembly::mux_av(&ffmpeg(), &v, None, &out).unwrap();
    let ffprobe = media_core::probe::locate().unwrap();
    let info = media_core::probe::probe_with(&ffprobe, &out).unwrap();
    assert!(!info.has_audio);

    let e =
        assembly::mux_av(&ffmpeg(), &d.join("tidak-ada.mp4"), None, &d.join("x.mp4")).unwrap_err();
    assert!(e.to_string().contains("video tidak ada"), "{e}");
}

#[test]
fn failed_ffmpeg_run_leaves_no_partial_output() {
    let d = workdir("partial");
    // Segmen korup → ffmpeg gagal; tidak boleh ada file output sama sekali.
    let bad = d.join("bad.mp4");
    std::fs::write(&bad, b"bukan mp4").unwrap();
    let out = d.join("o.mp4");
    let _ = assembly::concat_segments(&ffmpeg(), &[bad], &out, 30, 192, 336);
    assert!(!out.exists(), "output tidak boleh ada setelah kegagalan");
    let leftovers: Vec<_> = std::fs::read_dir(&d)
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_name().to_string_lossy().contains(".part-"))
        .collect();
    assert!(
        leftovers.is_empty(),
        "file sementara tertinggal: {leftovers:?}"
    );
}
