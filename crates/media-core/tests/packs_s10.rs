//! Uji S10: paket berversi (semver, update MINOR/MAJOR, ZIP aman, rollback).

use media_core::db;
use media_core::packs::{self, BumpKind, PackError, Semver};
use std::io::Write;

fn setup(tag: &str) -> rusqlite::Connection {
    let d = std::env::temp_dir().join(format!("vs-s10-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let (conn, _) = db::open(&d.join("app.db")).unwrap();
    conn.execute(
        "INSERT INTO workspace (id,name,slug) VALUES ('ws','WS','ws')",
        [],
    )
    .unwrap();
    conn
}

/// Bangun ZIP (deflate) sederhana tanpa dependensi eksternal zip.
fn make_zip(files: &[(&str, &str)]) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    let mut central: Vec<u8> = Vec::new();
    for (name, content) in files {
        let offset = out.len() as u32;
        let raw = content.as_bytes();
        let mut enc =
            flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
        enc.write_all(raw).unwrap();
        let comp = enc.finish().unwrap();
        let crc = crc32(raw);
        // local header
        out.extend_from_slice(&[0x50, 0x4b, 0x03, 0x04]);
        out.extend_from_slice(&20u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&8u16.to_le_bytes()); // deflate
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&(comp.len() as u32).to_le_bytes());
        out.extend_from_slice(&(raw.len() as u32).to_le_bytes());
        out.extend_from_slice(&(name.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(&comp);
        // central directory
        central.extend_from_slice(&[0x50, 0x4b, 0x01, 0x02]);
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&8u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&(comp.len() as u32).to_le_bytes());
        central.extend_from_slice(&(raw.len() as u32).to_le_bytes());
        central.extend_from_slice(&(name.len() as u16).to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u32.to_le_bytes());
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(name.as_bytes());
    }
    let cd_offset = out.len() as u32;
    let cd_size = central.len() as u32;
    out.extend_from_slice(&central);
    out.extend_from_slice(&[0x50, 0x4b, 0x05, 0x06]);
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&(files.len() as u16).to_le_bytes());
    out.extend_from_slice(&(files.len() as u16).to_le_bytes());
    out.extend_from_slice(&cd_size.to_le_bytes());
    out.extend_from_slice(&cd_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

fn crc32(data: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for (i, t) in table.iter_mut().enumerate() {
        let mut c = i as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 {
                0xEDB8_8320 ^ (c >> 1)
            } else {
                c >> 1
            };
        }
        *t = c;
    }
    let mut crc = 0xFFFF_FFFFu32;
    for b in data {
        crc = table[((crc ^ *b as u32) & 0xFF) as usize] ^ (crc >> 8);
    }
    crc ^ 0xFFFF_FFFF
}

fn install_pack(conn: &rusqlite::Connection, id: &str, versions: &[(&str, serde_json::Value)]) {
    conn.execute(
        "INSERT INTO pack (id,kind,display_name,origin) VALUES (?1,'skill','N','bundled')",
        [id],
    )
    .unwrap();
    for (v, contract) in versions {
        let manifest = serde_json::json!({"contract": contract});
        conn.execute(
            "INSERT INTO pack_version (id,pack_id,version,manifest_json,content_hash)
             VALUES (?1,?2,?3,?4,?5)",
            rusqlite::params![
                format!("{id}-{v}"),
                id,
                v,
                manifest.to_string(),
                format!("h-{v}")
            ],
        )
        .unwrap();
    }
    // Terpasang = versi PERTAMA (pemanggil menguji update dari situ). Memakai
    // versi terakhir membuat check_update melihat "tidak ada perubahan" —
    // inilah yang ditangkap uji (left: None).
    let latest = versions.first().unwrap().0;
    conn.execute(
        "INSERT INTO pack_install (id,pack_id,version,channel) VALUES (?1,?2,?3,'stable')",
        rusqlite::params![format!("i-{id}"), id, latest],
    )
    .unwrap();
}

// ------------------------------------------------------------------ semver

#[test]
fn semver_compares_numerically_not_lexically() {
    let a = Semver::parse("1.9.0").unwrap();
    let b = Semver::parse("1.10.0").unwrap();
    assert!(b > a, "1.10.0 harus lebih baru dari 1.9.0");
    assert_eq!(b.bump_kind(&a), BumpKind::Minor);
}

#[test]
fn semver_rejects_invalid_forms() {
    for bad in ["1.2", "1.2.3.4", "01.2.3", "1.2.x", "", "v1.2.3", "1..3"] {
        assert!(
            matches!(Semver::parse(bad), Err(PackError::BadVersion(_))),
            "{bad}"
        );
    }
}

#[test]
fn bump_kind_distinguishes_patch_minor_major() {
    let base = Semver::parse("2.3.4").unwrap();
    assert_eq!(
        Semver::parse("2.3.5").unwrap().bump_kind(&base),
        BumpKind::Patch
    );
    assert_eq!(
        Semver::parse("2.4.0").unwrap().bump_kind(&base),
        BumpKind::Minor
    );
    assert_eq!(
        Semver::parse("3.0.0").unwrap().bump_kind(&base),
        BumpKind::Major
    );
    assert_eq!(
        Semver::parse("2.3.4").unwrap().bump_kind(&base),
        BumpKind::None
    );
}

#[test]
fn display_ref_is_vendor_name_at_semver() {
    assert_eq!(
        packs::display_ref("video-studio/hook-lab", "1.1.0"),
        "video-studio/hook-lab@1.1.0"
    );
}

// --------------------------------------------------------------- update

#[test]
fn minor_update_needs_no_confirmation() {
    let conn = setup("minor");
    install_pack(
        &conn,
        "vs/hook",
        &[
            ("1.0.0", serde_json::json!({"a":1})),
            ("1.1.0", serde_json::json!({"a":1})),
        ],
    );
    let c = packs::check_update(&conn, "vs/hook", "1.1.0").unwrap();
    assert_eq!(c.kind, BumpKind::Minor);
    assert!(!c.needs_confirmation);
    assert!(c.contract_diff.is_none());
    packs::apply_update(&conn, "vs/hook", "1.1.0", false).unwrap();
}

#[test]
fn major_update_requires_confirmation_and_shows_contract_diff() {
    let conn = setup("major");
    install_pack(
        &conn,
        "vs/play",
        &[
            (
                "1.4.0",
                serde_json::json!({"input":"brief","output":"script"}),
            ),
            (
                "2.0.0",
                serde_json::json!({"input":"brief","output":"script","extra":"score"}),
            ),
        ],
    );
    let c = packs::check_update(&conn, "vs/play", "2.0.0").unwrap();
    assert_eq!(c.kind, BumpKind::Major);
    assert!(c.needs_confirmation);
    let diff = c.contract_diff.unwrap();
    assert!(diff.contains("+ extra"), "{diff}");
    assert_eq!(
        diff.trim(),
        "+ extra: \"score\"",
        "hanya kunci baru yang berubah: {diff}"
    );

    // Tanpa konfirmasi → ditolak, versi tidak berubah.
    let e = packs::apply_update(&conn, "vs/play", "2.0.0", false).unwrap_err();
    assert!(
        e.to_string().contains("E_PACK_CONFIRMATION_REQUIRED"),
        "{e}"
    );
    let v: String = conn
        .query_row(
            "SELECT version FROM pack_install WHERE pack_id='vs/play'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(v, "1.4.0", "penolakan tidak boleh mengubah versi terpasang");

    packs::apply_update(&conn, "vs/play", "2.0.0", true).unwrap();
}

#[test]
fn contract_diff_reports_removed_and_changed_keys() {
    let conn = setup("diff");
    install_pack(
        &conn,
        "vs/x",
        &[
            (
                "1.0.0",
                serde_json::json!({"keep":1,"gone":2,"change":"old"}),
            ),
            ("2.0.0", serde_json::json!({"keep":1,"change":"new"})),
        ],
    );
    let d = packs::contract_diff(&conn, "vs/x", "1.0.0", "2.0.0").unwrap();
    assert!(d.contains("- gone"), "{d}");
    assert!(d.contains("~ change"), "{d}");
    assert!(
        !d.contains("keep"),
        "kunci tak berubah tidak perlu muncul: {d}"
    );
}

#[test]
fn update_without_install_is_reported() {
    let conn = setup("noinstall");
    assert!(matches!(
        packs::check_update(&conn, "tidak/ada", "1.0.0"),
        Err(PackError::PackMissing(_))
    ));
}

// ------------------------------------------------------------- zip aman

fn manifest_zip(extra_files: &[(&str, &str)]) -> Vec<u8> {
    let m = serde_json::json!({"id":"vs/demo","version":"1.0.0","kind":"skill","display_name":"Demo","contract":{}});
    let json = m.to_string();
    let mut files: Vec<(&str, &str)> = vec![("manifest.json", json.as_str())];
    files.extend_from_slice(extra_files);
    make_zip(&files)
}

#[test]
fn valid_zip_is_parsed_with_manifest_and_files() {
    let zip = manifest_zip(&[("skills/demo/SKILL.md", "# demo")]);
    let insp = packs::inspect_zip(&zip, 100).unwrap();
    assert_eq!(insp.manifest.id, "vs/demo");
    assert_eq!(insp.manifest.version, "1.0.0");
    assert!(insp.files.iter().any(|f| f == "skills/demo/SKILL.md"));
}

#[test]
fn zip_without_manifest_is_rejected_with_reason() {
    let zip = make_zip(&[("readme.md", "x")]);
    match packs::inspect_zip(&zip, 100) {
        Err(PackError::ManifestInvalid(m)) => assert!(m.contains("manifest.json tidak ada"), "{m}"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn zip_with_path_traversal_is_rejected() {
    for evil in [
        "../outside.sh",
        "a/../../etc/passwd",
        "/abs/path",
        "C:\\win\\x",
        "dir\\..\\up",
    ] {
        let zip = manifest_zip(&[(evil, "x")]);
        match packs::inspect_zip(&zip, 100) {
            Err(PackError::ZipUnsafe(m)) => assert!(m.contains("berbahaya"), "{m}"),
            other => panic!("entri '{evil}' harus ditolak, dapat {other:?}"),
        }
    }
}

#[test]
fn invalid_manifest_json_and_bad_semver_are_rejected() {
    let bad_json = make_zip(&[("manifest.json", "{bukan json")]);
    assert!(matches!(
        packs::inspect_zip(&bad_json, 100),
        Err(PackError::ManifestInvalid(_))
    ));

    let m = serde_json::json!({"id":"vs/demo","version":"1.0","kind":"skill"});
    let s = m.to_string();
    let bad_ver = make_zip(&[("manifest.json", s.as_str())]);
    assert!(matches!(
        packs::inspect_zip(&bad_ver, 100),
        Err(PackError::BadVersion(_))
    ));

    let m2 = serde_json::json!({"id":"vs/demo","version":"1.0.0","kind":"unknown"});
    let s2 = m2.to_string();
    let bad_kind = make_zip(&[("manifest.json", s2.as_str())]);
    match packs::inspect_zip(&bad_kind, 100) {
        Err(PackError::ManifestInvalid(m)) => assert!(m.contains("kind"), "{m}"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn non_zip_input_is_rejected() {
    assert!(matches!(
        packs::inspect_zip(b"bukan zip sama sekali", 100),
        Err(PackError::ManifestInvalid(_))
    ));
}

// -------------------------------------------------------------- rollback

#[test]
fn rollback_returns_to_previous_semver_not_lexical_order() {
    let conn = setup("rollback");
    install_pack(
        &conn,
        "vs/r",
        &[
            ("1.9.0", serde_json::json!({})),
            ("1.10.0", serde_json::json!({})),
            ("1.11.0", serde_json::json!({})),
        ],
    );
    // Rollback = mundur satu langkah semver, bukan memilih versi terjauh:
    // terpasang 1.9.0 (versi awal) tidak punya versi lebih kecil.
    assert!(matches!(
        packs::rollback(&conn, "vs/r"),
        Err(PackError::NoPreviousVersion(_))
    ));

    conn.execute(
        "UPDATE pack_install SET version='1.11.0' WHERE pack_id='vs/r'",
        [],
    )
    .unwrap();
    assert_eq!(
        packs::rollback(&conn, "vs/r").unwrap(),
        "1.10.0",
        "1.10.0 bukan 1.9.0 walau urutannya leksikal lebih kecil"
    );
    assert_eq!(packs::rollback(&conn, "vs/r").unwrap(), "1.9.0");
}

#[test]
fn project_lock_records_version_and_hash_and_survives_update() {
    let conn = setup("lock");
    install_pack(
        &conn,
        "vs/l",
        &[
            ("1.0.0", serde_json::json!({})),
            ("2.0.0", serde_json::json!({})),
        ],
    );
    conn.execute(
        "INSERT INTO project (id,workspace_id,title,category_id) VALUES ('p','ws','P','short')",
        [],
    )
    .unwrap();
    // Kembalikan ke 1.0.0 lalu kunci.
    conn.execute(
        "UPDATE pack_install SET version='1.0.0' WHERE pack_id='vs/l'",
        [],
    )
    .unwrap();
    packs::lock_project(&conn, "p", "vs/l").unwrap();
    let (v, h) = packs::locked_version(&conn, "p", "vs/l").unwrap().unwrap();
    assert_eq!((v.as_str(), h.as_str()), ("1.0.0", "h-1.0.0"));

    // Update paket tidak mengubah kunci proyek (PK-03).
    packs::apply_update(&conn, "vs/l", "2.0.0", true).unwrap();
    let (v2, _) = packs::locked_version(&conn, "p", "vs/l").unwrap().unwrap();
    assert_eq!(v2, "1.0.0", "kunci proyek tidak boleh ikut berubah");
}
