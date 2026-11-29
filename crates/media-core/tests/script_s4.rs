//! Uji S4: kanonikalisasi hash, approval gate, versi script, INV-01/INV-05/INV-08.
//!
//! Bukti yang diminta IMPLEMENTATION §1 S4: "INV-01 diuji: render ditolak tanpa
//! hash sama". Uji ini memakai DB nyata (skema S0) dan **tidak** menyentuh UI.

use media_core::canon;
use media_core::db;
use media_core::script::{self, ScriptError};
use serde_json::{json, Value};

fn setup(tag: &str) -> rusqlite::Connection {
    let d = std::env::temp_dir().join(format!("vs-s4-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let (conn, _) = db::open(&d.join("app.db")).unwrap();
    conn.execute(
        "INSERT INTO workspace (id,name,slug) VALUES ('ws','WS','ws')",
        [],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO project (id,workspace_id,title,category_id) VALUES ('p','ws','P','short')",
        [],
    )
    .unwrap();
    conn
}

fn content(hook: &str) -> Value {
    json!({
        "hook": hook,
        "shots": [
            {"vo": "Ini shot pertama", "visual_prompt": "close up produk"},
            {"vo": "Ini shot kedua", "visual_prompt": "penggunaan"}
        ],
        "cta": "Beli sekarang"
    })
}

// ------------------------------------------------------------ kanonikalisasi

#[test]
fn canonical_form_is_sorted_compact_and_null_free() {
    let v = json!({"b":1,"a":[1,null,2.0],"c":{"z":null,"y":"x"},"d":true});
    let c = canon::canonicalize(&v).unwrap();
    assert_eq!(c, r#"{"a":[1,2],"b":1,"c":{"y":"x"},"d":true}"#);
    assert!(!c.contains(' '), "ada spasi: {c}");
}

#[test]
fn hash_is_order_independent_and_integer_normalized() {
    let a = json!({"x":1,"y":2});
    let b = json!({"y":2.0,"x":1});
    assert_eq!(
        canon::content_hash(&a).unwrap(),
        canon::content_hash(&b).unwrap()
    );
    // 30 vs 30.0 harus sama
    assert_eq!(
        canon::content_hash(&json!({"d":30})).unwrap(),
        canon::content_hash(&json!({"d":30.0})).unwrap()
    );
}

#[test]
fn hash_changes_when_content_changes() {
    assert_ne!(
        canon::content_hash(&content("A")).unwrap(),
        canon::content_hash(&content("B")).unwrap()
    );
}

#[test]
fn non_finite_numbers_are_rejected() {
    let v: Value = serde_json::from_str(r#"{"x":1e400}"#).unwrap_or(Value::Null);
    if v.is_null() {
        // serde_json menolak 1e400 saat parse; NaN tidak bisa dibuat dari JSON.
        return;
    }
    assert!(canon::content_hash(&v).is_err());
}

#[test]
fn deep_nesting_is_rejected_not_stack_overflow() {
    let mut v = json!(1);
    for _ in 0..100 {
        v = json!({"n": v});
    }
    let e = canon::canonicalize(&v).unwrap_err();
    assert!(matches!(e, canon::CanonError::TooDeep(_)), "{e:?}");
}

#[test]
fn nfc_normalization_merges_combining_marks() {
    let decomposed = "cafe\u{0301}";
    let composed = "café";
    assert_eq!(canon::normalize_nfc(decomposed), composed);
    assert_ne!(
        decomposed, composed,
        "fixture harus benar-benar berbeda byte"
    );
    // Setelah normalisasi, hash sama.
    let h1 = canon::content_hash(&json!({"t": canon::normalize_nfc(decomposed)})).unwrap();
    let h2 = canon::content_hash(&json!({"t": composed})).unwrap();
    assert_eq!(h1, h2);
}

// ------------------------------------------------------------ approval gate

#[test]
fn scr01_render_is_blocked_without_approval() {
    let conn = setup("scr01");
    script::insert_generated(&conn, "p", &content("halo"), "id-ID", None, None).unwrap();
    assert_eq!(
        script::render_gate(&conn, "p").unwrap_err(),
        ScriptError::NotApproved
    );
}

#[test]
fn approve_then_render_gate_passes_with_matching_hash() {
    let conn = setup("approve");
    let v = script::insert_generated(&conn, "p", &content("halo"), "id-ID", None, None).unwrap();
    let a = script::approve(&conn, "p").unwrap();
    assert_eq!(a.status, "approved");
    let expect = canon::content_hash(&serde_json::from_str(&v.content_json).unwrap()).unwrap();
    assert_eq!(a.approved_hash.as_deref(), Some(expect.as_str()));
    assert_eq!(script::render_gate(&conn, "p").unwrap(), expect);
}

#[test]
fn scr02_edit_after_approve_creates_new_version_and_blocks_render() {
    let conn = setup("scr02");
    script::insert_generated(&conn, "p", &content("halo"), "id-ID", None, None).unwrap();
    script::approve(&conn, "p").unwrap();
    // Render boleh sebelum edit.
    assert!(script::render_gate(&conn, "p").is_ok());

    let edited = script::update_content(&conn, "p", &content("halo baru")).unwrap();
    assert_eq!(edited.version, 2, "edit harus membuat versi baru");
    assert_eq!(edited.status, "edited");
    assert!(
        edited.approved_hash.is_none(),
        "approval tidak boleh diwarisi"
    );
    assert_eq!(
        script::render_gate(&conn, "p").unwrap_err(),
        ScriptError::NotApproved
    );
}

#[test]
fn scr05_versions_are_appended_not_overwritten() {
    let conn = setup("scr05");
    script::insert_generated(&conn, "p", &content("v1"), "id-ID", None, None).unwrap();
    script::update_content(&conn, "p", &content("v2")).unwrap();
    script::update_content(&conn, "p", &content("v3")).unwrap();
    let n: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM script WHERE project_id='p'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(n, 3);
    // Isi versi 1 tetap utuh.
    let v1: String = conn
        .query_row(
            "SELECT content_json FROM script WHERE project_id='p' AND version=1",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert!(v1.contains("v1"));
}

#[test]
fn identical_edit_does_not_create_a_version() {
    let conn = setup("noop-edit");
    let v = script::insert_generated(&conn, "p", &content("sama"), "id-ID", None, None).unwrap();
    let again = script::update_content(&conn, "p", &content("sama")).unwrap();
    assert_eq!(
        again.version, v.version,
        "isi identik tidak boleh menambah versi"
    );
}

#[test]
fn inv08_import_from_library_never_inherits_approval() {
    let conn = setup("inv08");
    script::insert_generated(&conn, "p", &content("lama"), "id-ID", None, None).unwrap();
    script::approve(&conn, "p").unwrap();
    let imp = script::script_import_probe(&conn, "p", &content("dari library")).unwrap();
    assert_eq!(imp.status, "edited");
    assert!(imp.approved_hash.is_none());
    assert_eq!(
        script::render_gate(&conn, "p").unwrap_err(),
        ScriptError::NotApproved
    );
}

#[test]
fn inv01_tampered_content_within_approved_row_is_stale() {
    let conn = setup("inv01");
    script::insert_generated(&conn, "p", &content("asli"), "id-ID", None, None).unwrap();
    script::approve(&conn, "p").unwrap();
    // Simulasi jalur liar: konten diubah langsung di baris approved tanpa
    // mengubah status/hash. Gate harus tetap menolak (bukan hanya percaya status).
    let tampered = canon::canonicalize(&content("diubah diam-diam")).unwrap();
    conn.execute(
        "UPDATE script SET content_json=?1 WHERE project_id='p' AND status='approved'",
        [tampered],
    )
    .unwrap();
    assert_eq!(
        script::render_gate(&conn, "p").unwrap_err(),
        ScriptError::ApprovalStale
    );
}

#[test]
fn invalid_content_is_rejected_before_persisting() {
    let conn = setup("invalid");
    for bad in [
        json!({"hook": "", "shots": [{"vo": "x"}], "cta": "c"}),
        json!({"hook": "h", "shots": [], "cta": "c"}),
        json!({"hook": "h", "shots": [{"vo": "  "}], "cta": "c"}),
        json!({"hook": "h", "cta": "c"}),
        json!("bukan objek"),
    ] {
        let e = script::insert_generated(&conn, "p", &bad, "id-ID", None, None).unwrap_err();
        assert!(matches!(e, ScriptError::InvalidContent(_)), "{bad} → {e:?}");
    }
    let n: i64 = conn
        .query_row("SELECT COUNT(*) FROM script", [], |r| r.get(0))
        .unwrap();
    assert_eq!(n, 0, "konten tidak valid tidak boleh tersimpan");
}

#[test]
fn invalid_transitions_are_refused() {
    let conn = setup("transitions");
    script::insert_generated(&conn, "p", &content("x"), "id-ID", None, None).unwrap();
    script::approve(&conn, "p").unwrap();
    // Approved tidak bisa di-reject langsung (harus lewat edit).
    let e = script::reject(&conn, "p").unwrap_err();
    assert!(matches!(e, ScriptError::InvalidTransition { .. }), "{e:?}");
    // Approve dua kali juga transisi tidak sah.
    let e2 = script::approve(&conn, "p").unwrap_err();
    assert!(
        matches!(e2, ScriptError::InvalidTransition { .. }),
        "{e2:?}"
    );
}

#[test]
fn abstract_view_gate_agrees_with_rust_gate() {
    // v_project_script_gate (SQL) dan script::render_gate (Rust) harus sepakat.
    let conn = setup("view-agree");
    script::insert_generated(&conn, "p", &content("x"), "id-ID", None, None).unwrap();
    let ok_before: i64 = conn
        .query_row(
            "SELECT script_ok FROM v_project_script_gate WHERE project_id='p'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(ok_before, 0);
    script::approve(&conn, "p").unwrap();
    let ok_after: i64 = conn
        .query_row(
            "SELECT script_ok FROM v_project_script_gate WHERE project_id='p'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(ok_after, 1);
    assert!(script::render_gate(&conn, "p").is_ok());
}

#[test]
fn project_not_found_is_reported_not_ignored() {
    let conn = setup("noproject");
    let e = script::insert_generated(&conn, "tidak-ada", &content("x"), "id-ID", None, None)
        .unwrap_err();
    assert!(matches!(e, ScriptError::ProjectNotFound(_)), "{e:?}");
}
