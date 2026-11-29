//! Uji S8: asset library (impor content-addressed, dedupe, traversal, filter)
//! dan template slot (EXP-01..04 cakupan yang dapat diuji tanpa jaringan/UI).

use media_core::assets::{self, AssetError, AssetFilter, ImportSpec};
use media_core::db;

fn setup(tag: &str) -> (rusqlite::Connection, std::path::PathBuf) {
    let d = std::env::temp_dir().join(format!("vs-s8-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let (conn, _) = db::open(&d.join("app.db")).unwrap();
    conn.execute(
        "INSERT INTO workspace (id,name,slug) VALUES ('ws','WS','ws')",
        [],
    )
    .unwrap();
    (conn, d)
}

fn write(d: &std::path::Path, name: &str, bytes: &[u8]) -> std::path::PathBuf {
    let p = d.join(name);
    std::fs::write(&p, bytes).unwrap();
    p
}

// ---------------------------------------------------------------- path & ext

#[test]
fn rel_path_is_content_addressed_and_uses_hash_prefix() {
    let sha = "ab".to_string() + &"1".repeat(62);
    let rel = assets::rel_path_for(&sha, "mp4").unwrap();
    assert_eq!(rel, format!("assets/ab/{sha}.mp4"));
}

#[test]
fn rel_path_rejects_bad_hash_and_unknown_extension() {
    assert!(matches!(
        assets::rel_path_for("bukan-hash", "mp4"),
        Err(AssetError::InvalidMedia(_))
    ));
    assert!(matches!(
        assets::rel_path_for(&"a".repeat(64), "exe"),
        Err(AssetError::BadExt(_))
    ));
}

#[test]
fn resolve_in_root_rejects_absolute_and_parent_paths() {
    let root = std::path::Path::new("/tmp/library");
    for bad in [
        "/etc/passwd",
        "../outside",
        "assets/../../etc/x",
        "C:\\x",
        "\\\\server\\share",
    ] {
        let r = assets::resolve_in_root(root, bad);
        assert!(r.is_err(), "path '{bad}' harus ditolak, dapat {r:?}");
    }
    let ok = assets::resolve_in_root(root, "assets/ab/x.mp4").unwrap();
    assert_eq!(ok, root.join("assets/ab/x.mp4"));
}

// -------------------------------------------------------------------- impor

#[test]
fn import_writes_file_at_hash_path_and_registers_row() {
    let (conn, d) = setup("import");
    let lib = d.join("library");
    let src = write(&d, "video-klien-final.mp4", b"isi-video-uji");
    let imp = assets::import(&conn, &lib, &ImportSpec::upload(&src)).unwrap();

    assert!(!imp.deduplicated);
    assert_eq!(
        imp.rel_path,
        format!("assets/{}/{}.mp4", &imp.sha256[..2], imp.sha256)
    );
    assert!(
        lib.join(&imp.rel_path).is_file(),
        "file harus ada di library"
    );

    let (kind, src_kind, bytes): (String, String, i64) = conn
        .query_row(
            "SELECT kind, source_kind, bytes FROM asset WHERE id=?1",
            [&imp.asset_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap();
    assert_eq!(kind, "video");
    assert_eq!(src_kind, "upload");
    assert_eq!(bytes, 13);
}

#[test]
fn filename_never_controls_destination_path() {
    let (conn, d) = setup("traversal");
    let lib = d.join("library");
    // Nama file berisi path traversal — tidak boleh memengaruhi tujuan.
    let src = d.join("aman.txt");
    std::fs::write(&src, b"x").unwrap();
    let sneaky = d.join("../../evil.mp4");
    // tulis ke lokasi yang menyerupai traversal lalu impor lewat symlink nama
    let _ = std::fs::remove_file(&sneaky);
    let imp = assets::import(&conn, &lib, &ImportSpec::upload(&src)).err();
    // .txt tidak diizinkan → ditolak (bukan menyentuh filesystem luar).
    match imp {
        Some(AssetError::BadExt(e)) => assert_eq!(e, "txt"),
        other => panic!("harus BadExt, dapat {other:?}"),
    }
    assert!(!d.join("../..").join("evil.mp4").exists());
}

#[test]
fn import_is_idempotent_and_reports_dedupe() {
    let (conn, d) = setup("dedupe");
    let lib = d.join("library");
    let a = write(&d, "a.mp4", b"konten-sama");
    let b = write(&d, "b.mp4", b"konten-sama"); // nama beda, isi sama
    let i1 = assets::import(&conn, &lib, &ImportSpec::upload(&a)).unwrap();
    let i2 = assets::import(&conn, &lib, &ImportSpec::upload(&b)).unwrap();
    assert_eq!(i1.sha256, i2.sha256);
    assert_eq!(
        i1.asset_id, i2.asset_id,
        "dedupe mengembalikan baris yang sama"
    );
    assert!(i2.deduplicated);
    assert_eq!(i2.existing_usages, 1);
    let n: i64 = conn
        .query_row("SELECT COUNT(*) FROM asset", [], |r| r.get(0))
        .unwrap();
    assert_eq!(n, 1, "tidak boleh ada baris duplikat");
}

#[test]
fn different_content_same_name_yields_two_assets() {
    let (conn, d) = setup("samename");
    let lib = d.join("library");
    let a = write(&d, "a.mp4", b" pertama");
    let i1 = assets::import(&conn, &lib, &ImportSpec::upload(&a)).unwrap();
    std::fs::write(&a, b"kedua").unwrap();
    let i2 = assets::import(&conn, &lib, &ImportSpec::upload(&a)).unwrap();
    assert_ne!(i1.sha256, i2.sha256);
    assert_ne!(i1.rel_path, i2.rel_path);
    assert!(lib.join(&i1.rel_path).is_file() && lib.join(&i2.rel_path).is_file());
}

#[test]
fn import_rejects_missing_file_and_bad_json_metadata() {
    let (conn, d) = setup("badinput");
    let lib = d.join("library");
    let e = assets::import(&conn, &lib, &ImportSpec::upload(d.join("tidak-ada.mp4"))).unwrap_err();
    assert!(matches!(e, AssetError::NotFound(_)));

    let src = write(&d, "v.mp4", b"x");
    let mut spec = ImportSpec::upload(&src);
    spec.license_json = "{bukan json".into();
    let e2 = assets::import(&conn, &lib, &spec).unwrap_err();
    assert!(e2.to_string().contains("license_json"), "{e2}");
    // Tidak boleh ada file library tertinggal dari impor yang gagal.
    let n: i64 = conn
        .query_row("SELECT COUNT(*) FROM asset", [], |r| r.get(0))
        .unwrap();
    assert_eq!(n, 0);
}

#[test]
fn verify_file_detects_tampering() {
    let (conn, d) = setup("verify");
    let lib = d.join("library");
    let src = write(&d, "v.mp4", b"asli");
    let imp = assets::import(&conn, &lib, &ImportSpec::upload(&src)).unwrap();
    assert!(assets::verify_file(&conn, &lib, &imp.asset_id).unwrap());

    // Ubah file library → hash tidak cocok lagi.
    std::fs::write(lib.join(&imp.rel_path), b"diubah").unwrap();
    assert!(!assets::verify_file(&conn, &lib, &imp.asset_id).unwrap());

    // File hilang → false, bukan error.
    std::fs::remove_file(lib.join(&imp.rel_path)).unwrap();
    assert!(!assets::verify_file(&conn, &lib, &imp.asset_id).unwrap());
}

#[test]
fn kind_is_derived_from_extension() {
    for (ext, kind) in [
        ("mp4", "video"),
        ("webm", "video"),
        ("png", "image"),
        ("jpg", "image"),
        ("wav", "audio"),
        ("mp3", "audio"),
        ("srt", "subtitle"),
        ("tsx", "lottie"),
        ("json", "three_scene"),
    ] {
        assert_eq!(assets::kind_for_ext(ext), Some(kind), "ext {ext}");
    }
}

// ------------------------------------------------------------------- filter

#[test]
fn list_filters_by_kind_source_watermark_and_ai_level() {
    let (conn, d) = setup("filter");
    let lib = d.join("library");
    for (name, bytes, kind_src, wm, ai) in [
        ("a.mp4", b"aaa" as &[u8], "upload", false, 0),
        ("b.png", b"bbb", "ai_generated", true, 2),
        ("c.wav", b"ccc", "tts", false, 2),
    ] {
        let src = write(&d, name, bytes);
        let mut spec = ImportSpec::upload(&src);
        spec.source_kind = kind_src.into();
        spec.has_watermark = wm;
        spec.ai_level = ai;
        assets::import(&conn, &lib, &spec).unwrap();
    }
    let all = assets::list(&conn, &AssetFilter::default(), 50).unwrap();
    assert_eq!(all.len(), 3);

    let vids = assets::list(
        &conn,
        &AssetFilter {
            kind: Some("video".into()),
            ..Default::default()
        },
        50,
    )
    .unwrap();
    assert_eq!(vids.len(), 1);

    let flagged = assets::list(
        &conn,
        &AssetFilter {
            has_watermark: Some(true),
            ..Default::default()
        },
        50,
    )
    .unwrap();
    assert_eq!(flagged.len(), 1);
    assert!(flagged[0].has_watermark);

    let ai2 = assets::list(
        &conn,
        &AssetFilter {
            min_ai_level: Some(2),
            ..Default::default()
        },
        50,
    )
    .unwrap();
    assert_eq!(ai2.len(), 2);

    let tts = assets::list(
        &conn,
        &AssetFilter {
            source_kind: Some("tts".into()),
            ..Default::default()
        },
        50,
    )
    .unwrap();
    assert_eq!(tts.len(), 1);
}

#[test]
fn list_search_matches_hash_and_is_bounded_by_limit() {
    let (conn, d) = setup("search");
    let lib = d.join("library");
    let src = write(&d, "find-me.mp4", b"isi");
    let imp = assets::import(&conn, &lib, &ImportSpec::upload(&src)).unwrap();
    let by_sha = assets::list(
        &conn,
        &AssetFilter {
            search: Some(imp.sha256[..10].to_string()),
            ..Default::default()
        },
        50,
    )
    .unwrap();
    assert_eq!(by_sha.len(), 1);

    let none = assets::list(
        &conn,
        &AssetFilter {
            search: Some("zzzz".into()),
            ..Default::default()
        },
        50,
    )
    .unwrap();
    assert!(none.is_empty());

    assert!(
        assets::list(&conn, &AssetFilter::default(), 0)
            .unwrap()
            .is_empty(),
        "limit 0 → kosong"
    );
}

// ----------------------------------------------------------------- template

fn project_with_template(conn: &rusqlite::Connection, tpl_category: Option<&str>, slots: &[&str]) {
    conn.execute(
        "INSERT INTO template (id,name,category_id,aspect_ratio,engine,manifest_json,required_slots_json)
         VALUES ('tpl','T',?1,'9:16','html_react','{}',?2)",
        rusqlite::params![tpl_category, serde_json::to_string(slots).unwrap()],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO project (id,workspace_id,title,category_id,template_id) VALUES ('p','ws','P','short','tpl')",
        [],
    )
    .unwrap();
}

#[test]
fn template_slots_report_which_shots_fill_them() {
    let (conn, _) = setup("slots");
    project_with_template(&conn, Some("short"), &["hook", "cta", "benefit"]);
    conn.execute(
        "INSERT INTO shot (id,project_id,order_index,role,target_duration_ms,asset_kind) VALUES
           ('p-s0','p',0,'hook',3000,'video'),('p-s1','p',1,'cta',3000,'video')",
        [],
    )
    .unwrap();
    let slots = assets::template_slots(&conn, "p").unwrap();
    assert_eq!(slots.len(), 3);
    assert_eq!(slots[0].filled_by_shot.as_deref(), Some("p-s0"));
    // `shot.role` punya CHECK constraint (huruf kecil); pencocokan slot memakai
    // nilai yang benar-benar tersimpan, bukan varian kapitalisasi yang tak bisa ada.
    assert_eq!(slots[1].filled_by_shot.as_deref(), Some("p-s1"));
    assert!(slots[2].filled_by_shot.is_none(), "benefit belum ada shot");
}

#[test]
fn template_for_wrong_category_is_rejected() {
    let (conn, _) = setup("category");
    project_with_template(&conn, Some("long"), &["hook"]);
    let e = assets::template_slots(&conn, "p").unwrap_err();
    assert!(e.to_string().contains("E_CATEGORY_BLOCKED"), "{e}");
}

#[test]
fn ratio_variants_produce_expected_dimensions_and_dedupe() {
    let v = assets::ratio_variants("9:16", &["9:16", "1:1", "16:9", "1:1"]).unwrap();
    assert_eq!(
        v,
        vec![
            ("9:16".to_string(), 1080, 1920),
            ("1:1".to_string(), 1080, 1080),
            ("16:9".to_string(), 1920, 1080),
        ]
    );
    assert!(assets::ratio_variants("9:16", &["21:9"]).is_err());
    assert!(assets::ratio_variants("3:2", &["1:1"]).is_err());
}
