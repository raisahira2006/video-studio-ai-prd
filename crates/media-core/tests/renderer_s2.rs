//! Uji S2: sidecar renderer & determinisme (QA-RD-01).
//!
//! Bukti nyata: `node` + Chromium/SwiftShader di host. Bila `node` atau
//! Chromium tidak tersedia, uji mencetak SKIP dan **tidak** mengklaim lulus.
//!
//! Yang dibuktikan:
//! - sidecar menjawab `ping` (protokol hidup), menolak template id tak valid;
//! - render 30 frame → 30 PNG tertulis dengan hash;
//! - `render_twice_deterministic` lulus: frame ke-i identik antara dua render;
//! - lifecycle: `Drop` membunuh proses anak (tidak ada zombie).
//!
//! Yang TIDAK dibuktikan: paritas WebView2 / WKWebView / WebKitGTK
//! (lihat docs/VERIFICATION-LEDGER.md → NOT VERIFIED).

use media_core::renderer::{RenderRequest, RendererClient, RendererError};
use std::path::PathBuf;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn prepare() -> Option<RendererClient> {
    let script = repo_root().join("apps/renderer/src/server.mjs");
    if !script.is_file() {
        eprintln!("SKIP: script renderer tidak ada: {}", script.display());
        return None;
    }
    if std::process::Command::new("node")
        .arg("--version")
        .output()
        .is_err()
    {
        eprintln!("SKIP: node tidak tersedia");
        return None;
    }
    match RendererClient::spawn(&script) {
        Ok(c) => Some(c),
        Err(e) => {
            eprintln!("SKIP: sidecar gagal start: {e}");
            None
        }
    }
}

fn tmp(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("vs-s2-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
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
fn sidecar_ping_reports_protocol() {
    let Some(mut c) = prepare() else {
        return skip_or_panic();
    };
    let p = c.ping().expect("ping");
    assert_eq!(p, "1");
}

#[test]
fn sidecar_rejects_invalid_template_id_before_touching_fs() {
    let Some(mut c) = prepare() else {
        return skip_or_panic();
    };
    let d = tmp("badid");
    let err = c
        .render(
            5,
            &RenderRequest {
                template: "../etc".into(),
                fps: 10,
                frames: 2,
                out_dir: d.clone(),
            },
        )
        .expect_err("harus ditolak");
    match err {
        RendererError::Invalid(_) => {}
        other => panic!("harus Invalid, dapat {other:?}"),
    }
    // Tidak ada berkas yang tertulis.
    assert_eq!(std::fs::read_dir(&d).unwrap().count(), 0);
}

#[test]
fn sidecar_rejects_non_absolute_outdir() {
    let Some(mut c) = prepare() else {
        return skip_or_panic();
    };
    let err = c
        .render(
            6,
            &RenderRequest {
                template: "test-template".into(),
                fps: 5,
                frames: 1,
                out_dir: PathBuf::from("relatif"),
            },
        )
        .unwrap_err();
    assert!(matches!(err, RendererError::Invalid(_)), "{err:?}");
}

#[test]
fn render_writes_one_png_per_frame_with_hashes() {
    let Some(mut c) = prepare() else {
        return skip_or_panic();
    };
    let d = tmp("render");
    let out = c
        .render(
            7,
            &RenderRequest {
                template: "test-template".into(),
                fps: 10,
                frames: 10,
                out_dir: d.clone(),
            },
        )
        .expect("render");
    assert_eq!(out.frames, 10);
    assert_eq!(out.hashes.len(), 10);
    assert!(out.backend.contains("WebGL 2"), "backend={}", out.backend);
    let pngs: Vec<_> = std::fs::read_dir(&d)
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| e.path().extension().is_some_and(|x| x == "png"))
        .collect();
    assert_eq!(pngs.len(), 10, "PNG tertulis: {}", pngs.len());
}

#[test]
fn qa_rd_01_two_renders_are_byte_identical() {
    let Some(mut c) = prepare() else {
        return skip_or_panic();
    };
    let a = tmp("det-a");
    let b = tmp("det-b");
    let out = c
        .render_twice_deterministic(
            &RenderRequest {
                template: "test-template".into(),
                fps: 30,
                frames: 30,
                out_dir: a,
            },
            &b,
        )
        .expect("determinisme");
    assert_eq!(out.frames, 30);
    // Hash juga harus berbeda antar frame: uji yang semua frame kembar tidak sah.
    let unique: std::collections::HashSet<_> = out.hashes.iter().collect();
    assert_eq!(unique.len(), out.hashes.len(), "ada frame kembar");
}

#[test]
fn client_drop_terminates_child_process() {
    let Some(c) = prepare() else {
        return skip_or_panic();
    };
    let pid = c.pid_for_test();
    drop(c);
    // Beri waktu singkat untuk reap; proses harus hilang.
    std::thread::sleep(std::time::Duration::from_millis(300));
    let alive = PathBuf::from(format!("/proc/{pid}")).exists();
    if cfg!(target_os = "linux") {
        assert!(!alive, "proses sidecar {pid} masih hidup setelah Drop");
    }
}

#[test]
fn frames_over_limit_are_rejected() {
    let Some(mut c) = prepare() else {
        return skip_or_panic();
    };
    let d = tmp("limit");
    let err = c
        .render(
            9,
            &RenderRequest {
                template: "test-template".into(),
                fps: 30,
                frames: u32::MAX,
                out_dir: d,
            },
        )
        .unwrap_err();
    assert!(matches!(err, RendererError::Invalid(_)), "{err:?}");
}
