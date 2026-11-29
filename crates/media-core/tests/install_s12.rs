//! Uji S12: preflight installer & first-run (FR-16, INS-01..INS-16).
//!
//! Yang bisa dibuktikan di satu mesin Linux adalah **logika** gerbang dan
//! aturan batas kerasnya. Verifikasi installer nyata di Windows/macOS (NSIS,
//! notarisasi) tetap NOT VERIFIED dan tidak diklaim di sini.

use media_core::install::{self, Category, CheckReport, FirstRunReport, MachineFacts, Os};

fn good_facts(os: Os) -> MachineFacts {
    MachineFacts {
        os: Some(match os {
            Os::Windows => "windows".into(),
            Os::Macos => "macos".into(),
            Os::Linux => "linux".into(),
        }),
        os_version: Some(match os {
            Os::Windows => "10.0.22631".into(),
            Os::Macos => "14.2.1".into(),
            Os::Linux => "6.8.0-138-generic".into(),
        }),
        arch: Some("x86_64".into()),
        free_disk_mb: Some(5_000),
        ffmpeg_path: Some("/opt/vs/bin/ffmpeg".into()),
        webview_major: Some(120),
        blender_path: Some("/usr/bin/blender".into()),
        writable: Some(true),
        elevation_available: Some(true),
    }
}

fn failing(report: &CheckReport) -> Vec<&str> {
    report
        .checks
        .iter()
        .filter(|c| !c.passed && !c.optional)
        .map(|c| c.requirement_id)
        .collect()
}

// --------------------------------------------------------------- paritas (INS-13)

#[test]
fn all_three_os_have_all_five_categories() {
    let reports: Vec<CheckReport> = Os::ALL
        .iter()
        .map(|os| install::preflight(*os, &good_facts(*os)))
        .collect();
    assert_eq!(reports.len(), 3);
    let violations = install::parity_violations(&reports);
    assert!(violations.is_empty(), "paritas kurang: {violations:?}");
    for r in &reports {
        for cat in Category::ALL {
            assert!(
                r.categories().contains(&cat),
                "{:?} tidak punya kategori {:?}",
                r.os,
                cat
            );
        }
    }
}

#[test]
fn parity_check_detects_a_missing_os_and_a_missing_category() {
    let only_linux = vec![install::preflight(Os::Linux, &good_facts(Os::Linux))];
    let v = install::parity_violations(&only_linux);
    let names: Vec<&str> = v.iter().map(|(n, _)| n.as_str()).collect();
    assert!(
        names.contains(&"windows") && names.contains(&"macos"),
        "{v:?}"
    );

    // Buat laporan yang kehilangan kategori Binary → dilaporkan.
    let mut rep = install::preflight(Os::Linux, &good_facts(Os::Linux));
    rep.checks.retain(|c| c.category != Category::Binary);
    let v2 = install::parity_violations(&[rep]);
    assert!(
        v2.iter()
            .any(|(n, cats)| n == "linux" && cats.contains(&Category::Binary)),
        "{v2:?}"
    );
}

// ------------------------------------------------------------- gerbang A

#[test]
fn complete_machine_passes_without_blocking() {
    for os in Os::ALL {
        let r = install::preflight(os, &good_facts(os));
        assert!(r.ok(), "{os:?} gagal: {:?}", r.blocking());
        assert!(r.disabled_features().is_empty());
    }
}

#[test]
fn disk_low_blocks_before_copying_files() {
    let mut f = good_facts(Os::Linux);
    f.free_disk_mb = Some(100);
    let r = install::preflight(Os::Linux, &f);
    assert_eq!(failing(&r), vec!["RQ-03"]);
    let (id, detail) = r.blocking().unwrap();
    assert_eq!(id, "RQ-03");
    assert!(
        detail.contains("E_DISK_LOW") && detail.contains("800"),
        "{detail}"
    );
}

#[test]
fn missing_webview_blocks_and_offers_manual_command() {
    let mut f = good_facts(Os::Windows);
    f.webview_major = None;
    let r = install::preflight(Os::Windows, &f);
    assert!(failing(&r).contains(&"RQ-WEBVIEW"), "{:?}", failing(&r));
    let c = r
        .checks
        .iter()
        .find(|c| c.requirement_id == "RQ-WEBVIEW")
        .unwrap();
    assert!(c.detail.contains("winget install"), "{}", c.detail);
    assert!(
        !c.detail.contains("--accept"),
        "perintah tidak boleh menerima EULA otomatis"
    );
}

#[test]
fn wrong_os_is_refused_with_explicit_error() {
    let mut f = good_facts(Os::Windows);
    f.os = Some("linux".into());
    let r = install::preflight(Os::Windows, &f);
    assert!(!r.ok());
    assert!(
        r.errors.iter().any(|(id, _)| id == "E_OS_UNSUPPORTED"),
        "{:?}",
        r.errors
    );
}

#[test]
fn old_os_version_is_blocked() {
    let mut f = good_facts(Os::Macos);
    f.os_version = Some("11.7".into()); // di bawah 12.0
    let r = install::preflight(Os::Macos, &f);
    assert!(failing(&r).contains(&"RQ-OS"), "{:?}", failing(&r));

    f.os_version = Some("12.0".into());
    let r2 = install::preflight(Os::Macos, &f);
    assert!(!failing(&r2).contains(&"RQ-OS"));
}

#[test]
fn unsupported_arch_is_blocked() {
    let mut f = good_facts(Os::Linux);
    f.arch = Some("i686".into());
    let r = install::preflight(Os::Linux, &f);
    assert!(failing(&r).contains(&"RQ-ARCH"), "{:?}", failing(&r));
}

// ------------------------------------------------- batas keras (INS-11/INS-15)

#[test]
fn no_generated_command_accepts_agreements_or_auto_yes() {
    // Semua perintah yang bisa muncul di laporan harus lolos aturan INS-11.
    let mut bad: Vec<&str> = Vec::new();
    for os in Os::ALL {
        for kind in ["webview2", "webkitgtk", "appimage", "blender"] {
            let cmd = install::manual_command(os, kind);
            if !cmd.is_empty() && !install::command_is_acceptable(&cmd) {
                bad.push(kind);
            }
        }
    }
    assert!(bad.is_empty(), "perintah melanggar INS-11: {bad:?}");

    // Kontrol negatif: bentuk terlarang memang terdeteksi.
    for forbidden in [
        "apt-get install -y libwebkit2gtk-4.1-0",
        "apt install --accept-licenses x",
        "installer /quiet",
        "brew install --yes x",
    ] {
        assert!(
            !install::command_is_acceptable(forbidden),
            "'{forbidden}' harus ditolak"
        );
    }
}

#[test]
fn linux_without_write_permission_reports_no_sudo_with_copyable_command() {
    let mut f = good_facts(Os::Linux);
    f.writable = Some(false);
    let r = install::preflight(Os::Linux, &f);
    let c = r
        .checks
        .iter()
        .find(|c| c.requirement_id == "RQ-WRITABLE")
        .expect("harus ada cek RQ-WRITABLE");
    assert!(!c.passed && !c.optional, "E_NO_SUDO harus memblokir");
    assert!(c.detail.contains("E_NO_SUDO"), "{}", c.detail);
    assert!(
        c.detail.contains("sudo apt install"),
        "harus memberi perintah untuk disalin: {}",
        c.detail
    );
    // Aplikasi tidak menjalankan sudo sendiri — hanya menampilkan teks.
    assert!(!c.detail.contains("-y"), "{}", c.detail);
}

// ----------------------------------------------------- opsional (INS-06/INS-16)

#[test]
fn missing_blender_does_not_block_and_disables_only_3d() {
    let mut f = good_facts(Os::Linux);
    f.blender_path = None;
    let r = install::preflight(Os::Linux, &f);
    assert!(
        r.ok(),
        "Blender opsional tidak boleh memblokir: {:?}",
        r.blocking()
    );
    assert_eq!(r.disabled_features(), vec!["blender_3d"]);
    let c = r
        .checks
        .iter()
        .find(|c| c.requirement_id == "RQ-BLENDER")
        .unwrap();
    assert!(c.detail.contains("Three.js"), "{}", c.detail);
}

#[test]
fn missing_ffmpeg_disables_render_but_not_the_install() {
    let mut f = good_facts(Os::Linux);
    f.ffmpeg_path = None;
    let r = install::preflight(Os::Linux, &f);
    assert!(
        r.ok(),
        "FFmpeg diperiksa di first-run, bukan memblokir instalasi"
    );
    assert!(r.disabled_features().contains(&"render"));
}

// ---------------------------------------------------------------- first run

#[test]
fn first_run_reports_each_missing_runtime_as_banner() {
    let mut f = good_facts(Os::Linux);
    f.ffmpeg_path = None;
    f.blender_path = None;
    let rep: FirstRunReport = install::first_run(&f, false, false);
    assert!(!rep.can_render);
    assert!(!rep.has_api_key);
    assert!(!rep.library_writable);
    assert!(rep.disabled_features.contains(&"render"));
    assert!(rep.disabled_features.contains(&"blender_3d"));
    assert_eq!(rep.banners.len(), 4, "{:?}", rep.banners);
    assert!(rep.banners.iter().any(|b| b.contains("Blender")));
    assert!(rep.banners.iter().any(|b| b.contains("API key")));
}

#[test]
fn first_run_with_everything_present_has_no_banner() {
    let rep = install::first_run(&good_facts(Os::Linux), true, true);
    assert!(rep.can_render);
    assert!(rep.banners.is_empty(), "{:?}", rep.banners);
    assert!(rep.disabled_features.is_empty());
}

// -------------------------------------------------------------- notarisasi

#[test]
fn notarization_guidance_never_tells_user_to_disable_gatekeeper() {
    let e = install::notarization_guidance(false, true).unwrap_err();
    assert!(e.starts_with("E_NOTARIZATION"), "{e}");
    assert!(e.contains("Open Anyway"), "{e}");
    assert!(e.contains("Jangan menonaktifkan Gatekeeper"), "{e}");
    assert!(!e.to_lowercase().contains("spctl --master-disable"), "{e}");

    let e2 = install::notarization_guidance(false, false).unwrap_err();
    assert!(e2.contains("belum dinotarisasi"), "{e2}");

    assert!(install::notarization_guidance(true, false).is_ok());
}
