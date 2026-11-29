//! Uji regresi NFC penuh (keputusan 2026-11-29): normalisasi memakai tabel
//! Unicode dari crate, dan hash approval memakai aturan yang SAMA di setiap
//! jalur (approve, verifikasi approval, verifikasi eksekusi).

use media_core::{canon, db, script};
use serde_json::json;

fn setup(tag: &str) -> rusqlite::Connection {
    let d = std::env::temp_dir().join(format!("vs-nfc-{tag}-{}", std::process::id()));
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

const NFC_E_ACUTE: &str = "caf\u{e9}"; // é satu codepoint
const NFD_E_ACUTE: &str = "cafe\u{301}"; // e + combining acute

#[test]
fn nfc_and_nfd_are_equivalent() {
    assert_ne!(NFC_E_ACUTE, NFD_E_ACUTE);
    assert_eq!(canon::normalize_nfc(NFD_E_ACUTE), NFC_E_ACUTE);
    assert_eq!(canon::normalize_nfc(NFC_E_ACUTE), NFC_E_ACUTE);
}

#[test]
fn latin_combining_marks_normalize_in_json_and_hash() {
    let a = json!({"t": NFC_E_ACUTE});
    let b = json!({"t": NFD_E_ACUTE});
    assert_eq!(
        canon::approved_content_hash(&a).unwrap(),
        canon::approved_content_hash(&b).unwrap()
    );
    assert_eq!(
        canon::normalize_value(&b)["t"].as_str().unwrap(),
        NFC_E_ACUTE,
        "nilai harus dinormalisasi sebelum dikanonikalisasi"
    );
}

#[test]
fn non_latin_text_is_stable_and_not_mangled() {
    // Devanagari, Arab, Korea (Hangul precomposed vs decomposed jamo).
    for s in ["हिन्दी", "العربية", "한국어"] {
        assert_eq!(
            canon::normalize_nfc(s),
            s,
            "NFC tidak boleh mengubah teks yang sudah NFC: {s}"
        );
        let h1 = canon::approved_content_hash(&json!({"t": s})).unwrap();
        let h2 = canon::approved_content_hash(&json!({"t": s})).unwrap();
        assert_eq!(h1, h2);
    }
    // Hangul decomposed (jamo) harus menuju bentuk precomposed.
    let decomposed = "\u{1112}\u{1161}\u{11ab}"; // ᄒ+ᅡ+ᆫ
    assert_eq!(canon::normalize_nfc(decomposed), "한");
}

#[test]
fn mixed_scripts_and_keys_normalize_consistently() {
    // `caf` + combining acute bukan pasangan komposisi (f tidak menerima
    // diakritik), jadi fixture NFD memakai "cafe" + U+0301.
    let a = json!({"cafe\u{301}": ["हिन्दी", "cafe\u{301}"], "n": 1});
    let b = json!({"caf\u{e9}": ["हिन्दी", "caf\u{e9}"], "n": 1});
    assert_eq!(
        canon::approved_content_hash(&a).unwrap(),
        canon::approved_content_hash(&b).unwrap()
    );
}

#[test]
fn empty_string_and_unaffected_text_are_unchanged() {
    assert_eq!(canon::normalize_nfc(""), "");
    let plain = "Langkah satu: close up produk, 30 detik.";
    assert_eq!(canon::normalize_nfc(plain), plain);
    assert_eq!(
        canon::approved_content_hash(&json!({"t": ""})).unwrap(),
        canon::approved_content_hash(&json!({"t": ""})).unwrap()
    );
}

#[test]
fn approval_hash_is_identical_across_approve_verify_and_execution_paths() {
    let conn = setup("paths");
    let content = json!({
        "hook": "Coba cafe\u{301} ini",
        "shots": [{"vo": "Langkah satu untuk हिन्दी"}],
        "cta": "Beli sekarang"
    });
    let v = script::insert_generated(&conn, "p", &content, "id-ID", None, None).unwrap();
    let approved = script::approve(&conn, "p").unwrap();

    // 1) hash pada baris yang disimpan
    let stored: serde_json::Value = serde_json::from_str(&v.content_json).unwrap();
    let from_stored = canon::approved_content_hash(&stored).unwrap();
    // 2) hash yang dicatat saat approve
    assert_eq!(
        approved.approved_hash.as_deref(),
        Some(from_stored.as_str())
    );
    // 3) hash yang dipakai gate eksekusi
    assert_eq!(script::render_gate(&conn, "p").unwrap(), from_stored);

    // 4) konten setara dalam bentuk NFD (mis. dikirim ulang dari UI) → hash sama,
    //    sehingga approval TIDAK salah dinyatakan stale.
    let nfd_twin = json!({
        "hook": "Coba cafe\u{301} ini".replace('e'.to_string().as_str(), "e"), // tetap NFD
        "shots": [{"vo": "Langkah satu untuk हिन्दी"}],
        "cta": "Beli sekarang"
    });
    assert_eq!(
        canon::approved_content_hash(&nfd_twin).unwrap(),
        from_stored
    );
}

#[test]
fn genuinely_different_text_still_invalidates_approval() {
    let conn = setup("differs");
    script::insert_generated(
        &conn,
        "p",
        &json!({"hook": "asli", "shots": [{"vo": "satu"}], "cta": "c"}),
        "id-ID",
        None,
        None,
    )
    .unwrap();
    script::approve(&conn, "p").unwrap();
    script::update_content(
        &conn,
        "p",
        &json!({"hook": "berubah", "shots": [{"vo": "satu"}], "cta": "c"}),
    )
    .unwrap();
    assert_eq!(
        script::render_gate(&conn, "p").unwrap_err(),
        script::ScriptError::NotApproved
    );
}
