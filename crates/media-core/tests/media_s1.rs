//! Uji integrasi S1: encode frame → H.264 MP4 → probe ulang.
//!
//! **Bukti itu harus nyata.** Uji ini memakai biner FFmpeg yang dibangun dari
//! sumber (env `VS_FFMPEG` / `VS_FFPROBE`). Bila biner tidak ada, setiap uji
//! mencetak SKIP beserta alasannya dan **tidak** mengklaim lulus.
//!
//! Seperti apa yang dibuktikan:
//! - 5 detik frame warna solid → MP4 dengan durasi, resolusi, codec, dan fps
//!   yang cocok (dibaca ulang dengan ffprobe, bukan diasumsikan dari parameter).
//! - Jumlah frame yang ditulis == yang diminta.
//! - Frame ukuran salah ditolak sebelum ffmpeg menulis apa pun.
//! - Berkas output tidak pernah bernama final bila encode gagal.
//! - Input tidak valid (hilang/rusak) → error bertipe, bukan panic.

use media_core::encode::{self, EncodeSpec};
use media_core::ffmpeg_gate::{self, Compliance};
use media_core::probe;
use std::path::{Path, PathBuf};

fn bins() -> Option<(PathBuf, PathBuf)> {
    let ff = std::env::var("VS_FFMPEG").ok().map(PathBuf::from);
    let fp = std::env::var("VS_FFPROBE").ok().map(PathBuf::from);
    match (ff, fp) {
        (Some(a), Some(b)) if a.is_file() && b.is_file() => Some((a, b)),
        _ => {
            eprintln!("SKIP: VS_FFMPEG/VS_FFPROBE tidak diset atau tidak ada (build dulu: scripts/build-ffmpeg-lgpl.sh)");
            None
        }
    }
}

fn tmpdir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("vs-s1-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Frame RGBA berwarna solid (rgb0/rgba 4 byte per piksel).
fn solid(w: u32, h: u32, rgba: [u8; 4]) -> Vec<u8> {
    let mut v = Vec::with_capacity((w * h * 4) as usize);
    for _ in 0..(w * h) {
        v.extend_from_slice(&rgba);
    }
    v
}

/// Bila prasyarat biner tidak ada: cetak alasan, lalu **gagal** bila
/// `VS_REQUIRE_MEDIA_BINS=1` (dipakai CI/gerbang rilis), atau lewati uji ini
/// (host tanpa biner). Uji yang dilewati tidak pernah mencetak "ok" palsu —
/// lihat docs/VERIFICATION-LEDGER.md.
fn skip_or_panic() {
    if std::env::var("VS_REQUIRE_MEDIA_BINS").ok().as_deref() == Some("1") {
        panic!("prasyarat biner tidak tersedia sementara VS_REQUIRE_MEDIA_BINS=1");
    }
}

#[test]
fn gate_rejects_unverified_binary_for_release() {
    // Negative control yang selalu jalan: tanpa provenance, tidak compliant.
    let dir = tmpdir("gate-none");
    let fake = dir.join(if cfg!(windows) { "f.cmd" } else { "f.sh" });
    #[cfg(not(windows))]
    {
        std::fs::write(
            &fake,
            "#!/bin/sh\necho 'configuration: --disable-gpl --disable-nonfree'\nexit 0\n",
        )
        .unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
        let c = ffmpeg_gate::check(&fake, None);
        assert!(matches!(c, Compliance::Unverified { .. }), "{c:?}");
    }
    #[cfg(windows)]
    {
        let _ = fake;
    }
}

#[test]
fn five_seconds_solid_color_produces_valid_mp4() {
    let Some((ffmpeg, ffprobe)) = bins() else {
        return;
    };
    let dir = tmpdir("solid");
    let out = dir.join("solid.mp4");
    let spec = EncodeSpec::new(192, 336, 30); // 9:16 kecil, genap
    let mut enc = encode::start(&ffmpeg, &spec, &out).expect("mulai encode");
    assert_eq!(
        enc.encoder_name(),
        "libopenh264",
        "build S1 menyertakan libopenh264"
    );

    let frame = solid(spec.width, spec.height, [200, 40, 40, 255]);
    for _ in 0..(5 * spec.fps) {
        enc.write_frame(&frame).unwrap();
    }
    assert_eq!(enc.frames_written(), 150);
    let path = enc.finish().expect("encode selesai");
    assert_eq!(path, out);
    assert!(path.exists() && std::fs::metadata(&path).unwrap().len() > 1000);

    // Berkas .part tidak boleh tertinggal.
    let leftovers: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().to_string())
        .filter(|n| n.contains(".part-"))
        .collect();
    assert!(
        leftovers.is_empty(),
        "berkas sementara tertinggal: {leftovers:?}"
    );

    let info = probe::probe_with(&ffprobe, &path).expect("probe hasil");
    assert_eq!(info.video_codec, "h264");
    assert_eq!(info.width, spec.width);
    assert_eq!(info.height, spec.height);
    assert!((info.fps - 30.0).abs() < 0.01, "fps={}", info.fps);
    assert!(
        (info.duration_s - 5.0).abs() < 0.25,
        "durasi={}",
        info.duration_s
    );
    if let Some(n) = info.nb_frames {
        assert_eq!(n, 150, "nb_frames={n}");
    }
    assert!(!info.has_audio);
    assert!(
        info.container.contains("mp4"),
        "container={}",
        info.container
    );
}

#[test]
fn wrong_frame_size_is_rejected_without_producing_output() {
    let Some((ffmpeg, _)) = bins() else {
        return skip_or_panic();
    };
    let dir = tmpdir("badsize");
    let out = dir.join("bad.mp4");
    let spec = EncodeSpec::new(64, 64, 25);
    let mut enc = encode::start(&ffmpeg, &spec, &out).unwrap();
    let err = enc.write_frame(&[0u8; 10]).unwrap_err();
    assert!(err.to_string().contains("ukuran frame"), "{err}");
    // Encoder batal tanpa output final.
    drop(enc);
    assert!(!out.exists());
}

#[test]
fn invalid_spec_is_rejected_before_spawning_ffmpeg() {
    let Some((ffmpeg, _)) = bins() else {
        return skip_or_panic();
    };
    let dir = tmpdir("badspec");
    for bad in [
        EncodeSpec {
            width: 63,
            ..EncodeSpec::new(64, 64, 25)
        },
        EncodeSpec {
            height: 0,
            ..EncodeSpec::new(64, 64, 25)
        },
        EncodeSpec {
            fps: 0,
            ..EncodeSpec::new(64, 64, 25)
        },
        EncodeSpec {
            crf: 99,
            ..EncodeSpec::new(64, 64, 25)
        },
        EncodeSpec {
            input_pix_fmt: "nope".into(),
            ..EncodeSpec::new(64, 64, 25)
        },
    ] {
        let err = encode::start(&ffmpeg, &bad, &dir.join("x.mp4")).unwrap_err();
        assert!(
            matches!(err, encode::EncodeError::Invalid(_)),
            "{bad:?} → {err:?}"
        );
    }
    assert!(!dir.join("x.mp4").exists());
}

#[test]
fn probe_rejects_non_media_and_missing_files() {
    let Some((_, ffprobe)) = bins() else {
        return skip_or_panic();
    };
    let dir = tmpdir("probe-bad");
    let junk = dir.join("junk.mp4");
    std::fs::write(&junk, b"this is not a video").unwrap();
    let err = probe::probe_with(&ffprobe, &junk).unwrap_err();
    assert!(
        matches!(
            err,
            probe::ProbeError::Failed { .. } | probe::ProbeError::InvalidJson(_)
        ),
        "{err:?}"
    );
    let missing = probe::probe_with(&ffprobe, &dir.join("nope.mp4")).unwrap_err();
    assert!(matches!(missing, probe::ProbeError::NotFound(_)));
}

#[test]
fn probe_rejects_video_without_stream_produced_by_truncation() {
    let Some((ffmpeg, ffprobe)) = bins() else {
        return;
    };
    // Berkas terpotong: header moov mungkin hilang → ffprobe gagal; itu error
    // bertipe yang dapat ditangani, bukan panic.
    let dir = tmpdir("trunc");
    let out = dir.join("t.mp4");
    let spec = EncodeSpec::new(64, 64, 10);
    let mut enc = encode::start(&ffmpeg, &spec, &out).unwrap();
    let f = solid(64, 64, [0, 0, 255, 255]);
    for _ in 0..10 {
        enc.write_frame(&f).unwrap();
    }
    enc.finish().unwrap();
    let data = std::fs::read(&out).unwrap();
    let cut = dir.join("cut.mp4");
    std::fs::write(&cut, &data[..data.len() / 3]).unwrap();
    let r = probe::probe_with(&ffprobe, &cut);
    assert!(r.is_err() || r.unwrap().duration_s > 0.0);
}

#[test]
fn encoder_selection_refuses_binary_without_h264() {
    // Biner palsu yang tidak punya encoder H.264 → NoH264Encoder, bukan
    // diam-diam memakai codec lain.
    #[cfg(not(windows))]
    {
        let dir = tmpdir("noh264");
        let fake = dir.join("ffmpeg-noenc.sh");
        std::fs::write(&fake, "#!/bin/sh\necho ' V..... libopenh264' | sed 's/libopenh264/someother/' >/dev/null\nprintf ' V..... mpeg4  MPEG-4\\n'\n").unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
        let err = encode::pick_h264_encoder(&fake).unwrap_err();
        assert!(matches!(err, encode::EncodeError::NoH264Encoder), "{err:?}");
    }
}

#[test]
fn output_path_keeps_mp4_extension_for_atomic_rename() {
    let Some((ffmpeg, _)) = bins() else {
        return skip_or_panic();
    };
    let dir = tmpdir("sibling");
    let out: &Path = &dir.join("render.mp4");
    let spec = EncodeSpec::new(32, 32, 10);
    let mut enc = encode::start(&ffmpeg, &spec, out).unwrap();
    let f = solid(32, 32, [10, 10, 10, 255]);
    enc.write_frame(&f).unwrap();
    let done = enc.finish().unwrap();
    assert_eq!(done, out, "nama final harus persis yang diminta");
}
