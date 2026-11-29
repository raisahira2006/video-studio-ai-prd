//! Uji bahwa implementasi kanonikalisasi Rust **identik** dengan fixture
//! bersama yang juga diperiksa sisi TypeScript (IMPLEMENTATION §5.4).
//!
//! Fixture: `packages/contracts/fixtures/canonical-hash.json`.

use media_core::canon;
use serde_json::Value;

fn fixture() -> Vec<Value> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../packages/contracts/fixtures/canonical-hash.json");
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("fixture tidak terbaca ({}): {e}", path.display()));
    serde_json::from_str::<Vec<Value>>(&text).expect("fixture JSON valid")
}

#[test]
fn rust_canonicalization_matches_shared_fixture() {
    let cases = fixture();
    assert!(cases.len() >= 4, "fixture terlalu sedikit");
    for c in cases {
        let name = c["name"].as_str().unwrap_or("?").to_string();
        let input = &c["json"];
        let want_canon = c["canonical"].as_str().expect("canonical").to_string();
        let want_hash = c["sha256"].as_str().expect("sha256").to_string();

        let got_canon = canon::canonicalize(input).expect("canonicalize");
        assert_eq!(
            got_canon, want_canon,
            "case '{name}': bentuk kanonik berbeda"
        );

        let got_hash = canon::content_hash(input).expect("hash");
        assert_eq!(
            got_hash, want_hash,
            "case '{name}': sha256 berbeda dari fixture"
        );
    }
}
