//! Uji EXP-01..04: ekspor varian (rasio, watermark, sidecar, preset).
//!
//! Butuh FFmpeg build lokal; bila tidak ada uji GAGAL (bukan dilewati).

use media_core::db;
use media_core::export::{self, ExportError, ExportTarget, PlatformPreset};
use std::path::{Path, PathBuf};
use std::process::Command;

fn ffmpeg() -> PathBuf {
    media_core::ffmpeg_gate::locate().expect("FFmpeg build lokal wajib ada")
}

fn workdir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("vs-exp-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Master 1 detik 1080x1920 dengan audio.
fn master(dir: &Path) -> PathBuf {
    let p = dir.join("master.mp4");
    let out = Command::new(ffmpeg())
        .args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-nostdin",
            "-f",
            "lavfi",
            "-i",
            "color=c=0x203040:s=1080x1920:r=30:d=1",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=440:sample_rate=48000:duration=1",
            "-c:v",
            "libopenh264",
            "-b:v",
            "4M",
            "-c:a",
            "aac",
            "-shortest",
            "-pix_fmt",
            "yuv420p",
        ])
        .arg(&p)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    p
}

// ------------------------------------------------------------ EXP-04 preset

#[test]
fn presets_cover_each_platform_and_ratio() {
    for (platform, ratio, w, h) in [
        ("youtube_shorts", "9:16", 1080, 1920),
        ("instagram", "1:1", 1080, 1080),
        ("youtube", "16:9", 1920, 1080),
        ("tiktok", "9:16", 1080, 1920),
    ] {
        let p = PlatformPreset::for_platform(platform, ratio).unwrap();
        assert_eq!((p.width, p.height), (w, h), "{platform} {ratio}");
        assert!(p.video_bitrate_kbps > 0 && p.audio_bitrate_kbps > 0);
        assert_eq!(p.fps, 30);
    }
    assert!(PlatformPreset::for_platform("twitter", "9:16").is_none());
    assert!(PlatformPreset::for_platform("youtube", "21:9").is_none());
}

// -------------------------------------------------------- EXP-04 + EXP-03

#[test]
fn export_produces_preset_dimensions_and_sidecar() {
    let d = workdir("one");
    let m = master(&d);
    let out = d.join("out.mp4");
    let target = ExportTarget {
        variant_id: "v1".into(),
        platform: "instagram".into(),
        aspect_ratio: "1:1".into(),
        disclosure: Some("Konten dihasilkan AI".into()),
        ai_level: 2,
    };
    let (path, side) = export::export_variant(&ffmpeg(), &m, &target, &out).unwrap();
    assert_eq!(path, out);

    // EXP-04: parameter hasil diverifikasi, bukan diasumsikan.
    let info = media_core::probe::probe(&out).unwrap();
    assert_eq!(
        (info.width, info.height),
        (1080, 1080),
        "harus di-pad ke 1:1"
    );
    assert!((info.fps - 30.0).abs() < 0.5);
    assert!(info.has_audio, "audio harus ikut (master punya audio)");

    // EXP-03: sidecar JSON berisi disclosure, level, hash.
    let side_path = export::sidecar_path(&out);
    assert!(side_path.is_file(), "sidecar harus ditulis");
    let raw = std::fs::read_to_string(&side_path).unwrap();
    let v: serde_json::Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(v["disclosure"], "Konten dihasilkan AI");
    assert_eq!(v["aiLevel"], 2);
    assert_eq!(v["width"], 1080);
    assert_eq!(v["outputSha256"].as_str().unwrap().len(), 64);
    assert_eq!(v["watermarkFree"], true);
    assert_eq!(side.output_sha256.len(), 64);
    // Sidecar bukan file sampah sementara.
    let leftovers = std::fs::read_dir(&d)
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_name().to_string_lossy().contains(".part-"));
    assert_eq!(leftovers.count(), 0);
}

#[test]
fn ai_level_two_without_disclosure_is_refused() {
    let d = workdir("noai");
    let m = master(&d);
    for disclosure in [None, Some("".to_string()), Some("   ".to_string())] {
        let t = ExportTarget {
            variant_id: "v".into(),
            platform: "tiktok".into(),
            aspect_ratio: "9:16".into(),
            disclosure,
            ai_level: 2,
        };
        let e = export::export_variant(&ffmpeg(), &m, &t, &d.join("x.mp4")).unwrap_err();
        assert!(matches!(e, ExportError::DisclosureMissing), "{e:?}");
        assert!(
            !d.join("x.mp4").exists(),
            "tidak boleh ada file saat ditolak"
        );
    }
    // ai_level 0 tidak butuh disclosure.
    let t0 = ExportTarget {
        variant_id: "v".into(),
        platform: "tiktok".into(),
        aspect_ratio: "9:16".into(),
        disclosure: None,
        ai_level: 0,
    };
    export::export_variant(&ffmpeg(), &m, &t0, &d.join("ok.mp4")).unwrap();
}

// ------------------------------------------------------------- EXP-01

#[test]
fn one_master_exports_three_ratios() {
    let d = workdir("ratios");
    let m = master(&d);
    let out_dir = d.join("exports");
    let batch =
        export::export_all_ratios(&ffmpeg(), &m, "tiktok", &["9:16", "1:1", "16:9"], &out_dir)
            .unwrap();
    assert_eq!(batch.len(), 3);
    let mut seen = Vec::new();
    for (path, side) in &batch {
        assert!(path.is_file());
        let info = media_core::probe::probe(path).unwrap();
        assert_eq!((info.width, info.height), (side.width, side.height));
        seen.push((side.aspect_ratio.clone(), info.width, info.height));
    }
    seen.sort();
    assert_eq!(
        seen,
        vec![
            ("16:9".to_string(), 1920, 1080),
            ("1:1".to_string(), 1080, 1080),
            ("9:16".to_string(), 1080, 1920),
        ]
    );
    // Tiap varian punya sidecar sendiri.
    for (path, _) in &batch {
        assert!(export::sidecar_path(path).is_file());
    }
}

#[test]
fn unknown_ratio_or_platform_is_rejected() {
    let d = workdir("bad");
    let m = master(&d);
    let t = ExportTarget {
        variant_id: "v".into(),
        platform: "twitter".into(),
        aspect_ratio: "9:16".into(),
        disclosure: None,
        ai_level: 0,
    };
    assert!(export::export_variant(&ffmpeg(), &m, &t, &d.join("a.mp4")).is_err());

    let t2 = ExportTarget {
        platform: "tiktok".into(),
        aspect_ratio: "21:9".into(),
        ..t
    };
    assert!(export::export_variant(&ffmpeg(), &m, &t2, &d.join("b.mp4")).is_err());
}

// ------------------------------------------------------------- EXP-02

#[test]
fn watermarked_master_is_refused_before_export() {
    let d = workdir("wm");
    let (conn, _) = db::open(&d.join("app.db")).unwrap();
    conn.execute(
        "INSERT INTO asset (id,sha256,kind,rel_path,ext,bytes,source_kind,has_watermark)
         VALUES ('a_clean',?1,'video','assets/x/clean.mp4','mp4',10,'upload',0),
                ('a_wm',?1,'video','assets/x/wm.mp4','mp4',10,'upload',1)",
        ["0".repeat(64)],
    )
    .unwrap();
    export::assert_master_clean(&conn, "a_clean").unwrap();
    assert!(matches!(
        export::assert_master_clean(&conn, "a_wm"),
        Err(ExportError::Watermark)
    ));
    assert!(export::assert_master_clean(&conn, "tidak-ada").is_err());
}
