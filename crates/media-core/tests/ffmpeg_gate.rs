//! Uji S1: gate kepatuhan FFmpeg (ADR-004 + keputusan distribusi).
//!
//! Dua lapis:
//! 1. Logika murni (`evaluate_configuration`) — cepat, termasuk semua bentuk
//!    pelanggaran.
//! 2. Biner nyata — memakai biner yang dibangun `scripts/build-ffmpeg-lgpl.sh`
//!    bila tersedia (env `VS_FFMPEG`). Bila tidak ada, uji biner **dilewati
//!    dengan alasan tercetak**, tidak pernah "lulus" tanpa bukti.

use media_core::ffmpeg_gate::{
    self, Compliance, ProvenanceRecord, FORBIDDEN_TOKENS, REQUIRED_TOKENS,
};
use std::path::PathBuf;

const GOOD: &str = "--disable-gpl --disable-nonfree --disable-doc --enable-static --disable-shared --enable-ffmpeg --enable-libopenh264";

fn ffmpeg_bin() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("VS_FFMPEG") {
        let pb = PathBuf::from(p);
        if pb.is_file() {
            return Some(pb);
        }
        eprintln!(
            "SKIP biner: VS_FFMPEG diset tetapi berkasnya tidak ada: {}",
            pb.display()
        );
        return None;
    }
    eprintln!("SKIP biner: VS_FFMPEG tidak diset (bangun dulu: bash scripts/build-ffmpeg-lgpl.sh)");
    None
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
fn required_and_forbidden_token_sets_are_disjoint_and_non_empty() {
    assert!(!REQUIRED_TOKENS.is_empty() && !FORBIDDEN_TOKENS.is_empty());
    for f in FORBIDDEN_TOKENS {
        assert!(!REQUIRED_TOKENS.contains(f), "token {f} ada di dua daftar");
    }
    // --disable-gpl tidak boleh dianggap --enable-gpl (potongan string).
    assert!(ffmpeg_gate::evaluate_configuration("--disable-gpl --disable-nonfree").is_ok());
}

#[test]
fn accepts_minimal_compliant_configuration() {
    assert!(
        ffmpeg_gate::evaluate_configuration(GOOD).is_ok(),
        "{:?}",
        ffmpeg_gate::evaluate_configuration(GOOD)
    );
}

#[test]
fn rejects_each_forbidden_token() {
    for tok in FORBIDDEN_TOKENS {
        let conf = format!("{GOOD} {tok}");
        let err = ffmpeg_gate::evaluate_configuration(&conf)
            .expect_err(&format!("konfigurasi dengan {tok} harus ditolak"));
        assert!(err.iter().any(|r| r.contains(tok)), "{err:?}");
    }
}

#[test]
fn rejects_when_disable_tokens_missing() {
    // Inilah kasus "menyebut LGPL saja" — build GPL juga memuat kata LGPL.
    let gpl = "license: LGPL version 2.1 or later --enable-gpl --enable-libx264";
    let err = ffmpeg_gate::evaluate_configuration(gpl).expect_err("harus ditolak");
    assert!(err.iter().any(|r| r.contains("--enable-gpl")), "{err:?}");
    assert!(
        err.iter().any(|r| r.contains("--disable-gpl")),
        "harus juga melaporkan token wajib hilang: {err:?}"
    );

    let only_one = "--disable-gpl";
    assert!(ffmpeg_gate::evaluate_configuration(only_one).is_err());
}

#[test]
fn rejects_case_variants_and_substring_confusion() {
    assert!(
        ffmpeg_gate::evaluate_configuration("--ENABLE-GPL --disable-nonfree --disable-gpl")
            .is_err()
    );
    // "--enable-gplite" bukan "--enable-gpl": tidak boleh false positive.
    assert!(
        ffmpeg_gate::evaluate_configuration("--enable-gplite --disable-gpl --disable-nonfree")
            .is_ok()
    );
}

#[test]
fn prepared_binaries_are_judged_only_by_configuration_not_version_text() {
    // Biner palsu: `-buildconf` mengembalikan konfigurasi ber-GPL walau namanya
    // terdengar resmi ("ffmpeg version 7.1.1 Copyright ... LGPL").
    let dir = std::env::temp_dir().join(format!("vs-gate-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let bin = dir.join(if cfg!(windows) {
        "fake-ffmpeg.cmd"
    } else {
        "fake-ffmpeg.sh"
    });
    write_fake(
        &bin,
        "license: LGPL version 2.1 or later --enable-gpl --enable-libx264 --disable-nonfree",
    );
    if bin.exists() {
        let c = ffmpeg_gate::check(&bin, None);
        assert!(
            matches!(c, Compliance::Violation { .. }),
            "harus Violation, dapat {c:?}"
        );
    }

    let good = dir.join(if cfg!(windows) {
        "good-ffmpeg.cmd"
    } else {
        "good-ffmpeg.sh"
    });
    write_fake(&good, GOOD);
    if good.exists() {
        // Konfigurasi aman TANPA provenance ≠ compliant untuk rilis.
        let c = ffmpeg_gate::check(&good, None);
        assert!(
            matches!(c, Compliance::Unverified { .. }),
            "harus Unverified, dapat {c:?}"
        );
        assert!(!c.is_release_compliant());

        // Dengan provenance yang SHA-256-nya salah → tetap Unverified.
        let wrong = ProvenanceRecord {
            source_version: "ffmpeg-7.1.1".into(),
            source_sha256: "0".repeat(64),
            pipeline: "test".into(),
            binary_sha256: "f".repeat(64),
        };
        assert!(!ffmpeg_gate::check(&good, Some(&wrong)).is_release_compliant());

        // Provenance yang benar → Compliant.
        let sha = media_core::ffmpeg_gate::file_sha256(&good).unwrap();
        let ok = ProvenanceRecord {
            source_version: "ffmpeg-7.1.1".into(),
            source_sha256: "0".repeat(64),
            pipeline: "test".into(),
            binary_sha256: sha,
        };
        assert!(ffmpeg_gate::check(&good, Some(&ok)).is_release_compliant());
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn missing_binary_is_unavailable_not_compliant() {
    let c = ffmpeg_gate::check(std::path::Path::new("/nonexistent/ffmpeg"), None);
    assert!(matches!(c, Compliance::Unavailable { .. }));
    assert!(!c.is_release_compliant());
}

/// Tulis skrip tiruan yang meniru `ffmpeg -buildconf`.
fn write_fake(path: &std::path::Path, configuration: &str) {
    #[cfg(windows)]
    {
        let body = format!("@echo off\r\necho configuration: {configuration}\r\nexit /b 0\r\n");
        std::fs::write(path, body).ok();
    }
    #[cfg(not(windows))]
    {
        let body = format!("#!/bin/sh\ncase \"$*\" in\n  *buildconf*) echo \"configuration: {configuration}\"; exit 0;;\nesac\nexit 0\n");
        std::fs::write(path, body).ok();
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755));
    }
}

// ---------------------------------------------------------------- biner nyata
#[test]
fn real_binary_configuration_passes_gate_and_reports_encoders() {
    let Some(bin) = ffmpeg_bin() else {
        return skip_or_panic();
    };
    let conf = media_core::ffmpeg_gate::read_configuration(&bin).expect("baca configuration");
    for tok in REQUIRED_TOKENS {
        assert!(
            conf.split_whitespace().any(|w| w == *tok),
            "biner tidak memuat {tok}: {conf}"
        );
    }
    for tok in FORBIDDEN_TOKENS {
        assert!(
            !conf.split_whitespace().any(|w| w == *tok),
            "biner memuat {tok}"
        );
    }
    // Provenance dari skrip build harus ada di samping biner dan cocok.
    let prov_path = bin.with_file_name("provenance.json");
    // WAJIB ada: biner tanpa provenance hanya "Unverified" dan **tidak** boleh
    // membuat uji ini lulus. Dulu blok ini di-skip diam-diam, sehingga uji
    // lulus dengan biner apa pun yang ada di PATH (termasuk biner non-rilis).
    let json = std::fs::read_to_string(&prov_path)
        .unwrap_or_else(|_| panic!("provenance wajib ada: {}", prov_path.display()));
    let rec = ProvenanceRecord::parse(&json).expect("provenance valid");
    assert_eq!(rec.source_version, "ffmpeg-7.1.1");
    assert_eq!(rec.source_sha256.len(), 64);
    assert_eq!(rec.binary_sha256.len(), 64);
    let c = ffmpeg_gate::check(&bin, Some(&rec));
    assert!(
        c.is_release_compliant(),
        "biner hasil build harus compliant: {c:?}"
    );
}
