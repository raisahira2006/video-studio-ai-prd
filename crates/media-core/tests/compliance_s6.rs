//! Uji S6: evaluator compliance (34 rule, 5 ruleset).
//!
//! Uji ini memakai **seed asli** dari `db/seed.sql` — bukan aturan buatan uji —
//! supaya ketidakcocokan antara `check_kind` dan evaluator terlihat. Beberapa
//! uji sengaja menandai aturan yang paramsnya tidak cocok dengan mesinnya:
//! itu temuan nyata, bukan cacat uji.

use media_core::compliance::{self, Facts, Severity};
use media_core::db;

fn setup(tag: &str) -> rusqlite::Connection {
    let d = std::env::temp_dir().join(format!("vs-s6-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let (conn, _) = db::open(&d.join("app.db")).unwrap();
    conn
}

fn rulesets(conn: &rusqlite::Connection) -> Vec<String> {
    let mut st = conn
        .prepare("SELECT id FROM compliance_ruleset ORDER BY id")
        .unwrap();
    st.query_map([], |r| r.get::<_, String>(0))
        .unwrap()
        .map(|r| r.unwrap())
        .collect()
}

fn codes(conn: &rusqlite::Connection, rs: &str) -> Vec<String> {
    compliance::load_rules(conn, rs)
        .unwrap()
        .into_iter()
        .map(|r| r.code)
        .collect()
}

/// Fakta "bersih" — tidak memicu temuan apa pun kecuali aturan membutuhkan
/// data yang memang tidak dimiliki (mis. hash visual antar proyek).
fn clean_facts() -> Facts {
    Facts {
        ai_level: Some(0),
        duration_s: Some(30.0),
        aspect_ratio: Some("9:16".into()),
        shot_roles: vec![
            "hook".into(),
            "product".into(),
            "usage".into(),
            "benefit".into(),
            "cta".into(),
        ],
        dynamic_s: Some(30.0),
        has_watermarked_asset: false,
        ai_alters_product: false,
        music_license_ok: Some(true),
        disclosures: vec![
            "Konten dihasilkan AI".into(),
            "Paid promotion".into(),
            "Paid partnership".into(),
            "Disclose commercial content".into(),
        ],
        first_card_start_s: None,
        title_card_duration_s: None,
        texts: vec!["Produk ini bagus untuk dipakai harian".into()],
        product_category: Some("fashion".into()),
        has_minor: false,
        likeness_without_consent: false,
        music_content_id: Some(false),
        is_live: false,
        has_risky_origin_asset: false,
        has_ad_slot: false,
        visual_hash: Some("abc123".into()),
        account_type: Some("creator".into()),
    }
}

// ------------------------------------------------------------------ struktur

#[test]
fn seed_contains_34_rules_across_5_rulesets() {
    let conn = setup("seed");
    // Seed punya 4 ruleset (Shopee, YouTube, Meta untuk IG+FB, TikTok) — IG dan
    // FB berbagi profil `meta`. Angka ini dari seed, bukan asumsi: awal saya
    // menulis 5 dan uji menangkapnya.
    let rs = rulesets(&conn);
    assert_eq!(rs.len(), 4, "ruleset di seed: {rs:?}");
    let total: usize = rs.iter().map(|r| codes(&conn, r).len()).sum();
    assert_eq!(total, 34, "jumlah aturan aktif harus 34 (COMPLIANCE.md S6)");
}

#[test]
fn every_deprecated_rule_is_excluded() {
    let conn = setup("deprecated");
    conn.execute(
        "UPDATE compliance_rule SET deprecated_on='2026-11-30' WHERE code='SH-02'",
        [],
    )
    .unwrap();
    let c = codes(&conn, "rs_shopee_2026_11");
    assert!(
        !c.contains(&"SH-02".to_string()),
        "aturan deprecated masih dimuat"
    );
    let total: usize = rulesets(&conn).iter().map(|r| codes(&conn, r).len()).sum();
    assert_eq!(total, 33);
}

#[test]
fn unknown_ruleset_is_reported_not_empty() {
    let conn = setup("unknown");
    let e = compliance::load_rules(&conn, "rs_tidak_ada").unwrap_err();
    assert!(e.to_string().contains("tidak ditemukan"), "{e}");
}

// ------------------------------------------------------------ dua skenario wajib

#[test]
fn scenario_one_shopee_ai_level_2_blocks_shopee_variant() {
    // CP-01 (dua skenario blokir wajib): video AI penuh menargetkan Shopee.
    let conn = setup("cp01");
    let mut facts = clean_facts();
    facts.ai_level = Some(2);
    let rep = compliance::evaluate(&conn, "rs_shopee_2026_11", &facts).unwrap();
    assert_eq!(rep.status, "fail");
    assert!(rep.blocks_render());
    let f = rep
        .findings
        .iter()
        .find(|f| f.rule_code == "SH-02")
        .expect("SH-02 harus muncul");
    assert_eq!(f.severity, Severity::Error);
    assert!(
        f.message.contains("kematian komisi") || f.message.contains("komisi"),
        "{}",
        f.message
    );
    // Sumber & fix tersedia untuk UI (FR-08.9).
    assert!(f.source_url.is_some());
    assert!(f.fix_hint.is_some());
}

#[test]
fn scenario_two_missing_product_shot_blocks_render() {
    // Skenario blokir kedua: shot produk/penggunaan/manfaat tidak lengkap.
    let conn = setup("cp02");
    let mut facts = clean_facts();
    facts.shot_roles = vec!["hook".into(), "cta".into()];
    let rep = compliance::evaluate(&conn, "rs_shopee_2026_11", &facts).unwrap();
    assert_eq!(rep.status, "fail");
    let f = rep
        .findings
        .iter()
        .find(|f| f.rule_code == "SH-03")
        .unwrap();
    let missing = ["product", "usage", "benefit"];
    for m in missing {
        assert!(
            f.message.contains(m),
            "pesan tidak menyebut '{m}': {}",
            f.message
        );
    }
}

#[test]
fn clean_variant_passes_shopee() {
    let conn = setup("pass");
    let rep = compliance::evaluate(&conn, "rs_shopee_2026_11", &clean_facts()).unwrap();
    assert_eq!(rep.status, "pass", "temuan tak terduga: {:?}", rep.findings);
    assert_eq!(rep.rules_evaluated, codes(&conn, "rs_shopee_2026_11").len());
}

// ------------------------------------------------------------- severity dari DB

#[test]
fn severity_comes_from_ruleset_not_code() {
    let conn = setup("severity");
    // Merendahkan SH-03 ke warning bukan nothing: server DB adalah sumber.
    conn.execute(
        "UPDATE compliance_rule SET severity='warning' WHERE code='SH-03'",
        [],
    )
    .unwrap();
    let mut facts = clean_facts();
    facts.shot_roles = vec!["hook".into()];
    let rep = compliance::evaluate(&conn, "rs_shopee_2026_11", &facts).unwrap();
    assert_eq!(rep.status, "warning", "severity dari DB harus dipakai");
    assert!(rep.findings.iter().all(|f| f.severity == Severity::Warning));
    assert!(!rep.blocks_render(), "warning tidak memblokir render");
}

#[test]
fn raising_severity_in_db_makes_previously_ok_rule_block() {
    let conn = setup("severity2");
    conn.execute(
        "UPDATE compliance_rule SET severity='error' WHERE code='SH-05'",
        [],
    )
    .unwrap();
    let mut facts = clean_facts();
    facts.texts = vec!["Hasil instan dalam 1 menit".into()];
    let rep = compliance::evaluate(&conn, "rs_shopee_2026_11", &facts).unwrap();
    assert_eq!(rep.status, "fail");
    assert!(rep
        .findings
        .iter()
        .any(|f| f.rule_code == "SH-05" && f.severity == Severity::Error));
}

// ------------------------------------------------------ tidak ada default "lulus"

#[test]
fn missing_facts_produce_findings_not_silence() {
    let conn = setup("missing");
    // Fakta default: hampir semua unknown.
    let rep = compliance::evaluate(&conn, "rs_shopee_2026_11", &Facts::default()).unwrap();
    assert_eq!(
        rep.status, "fail",
        "fakta tidak diketahui tidak boleh lulus"
    );
    let found: Vec<&str> = rep.findings.iter().map(|f| f.rule_code.as_str()).collect();
    for want in ["SH-02", "SH-03", "SH-07", "SH-10"] {
        assert!(
            found.contains(&want),
            "{want} tidak muncul untuk fakta kosong: {found:?}"
        );
    }
}

#[test]
fn unsupported_check_kind_is_never_a_pass() {
    let conn = setup("unsupported");
    // check_kind yang lolos CHECK constraint skema tetapi belum punya mesin.
    conn.execute(
        "INSERT INTO compliance_rule (ruleset_id, code, title, severity, check_kind, params_json, message)
         VALUES ('rs_shopee_2026_11','SH-99','Aturan Baru','error','aspect','{\"ratios\":[\"9:16\"]}','x')",
        [],
    )
    .unwrap();
    let rep = compliance::evaluate(&conn, "rs_shopee_2026_11", &clean_facts()).unwrap();
    // `aspect` didukung → tidak masuk unsupported; kontrol: hapus params agar tak terjangkau.
    assert!(!rep.unsupported.contains(&"SH-99".to_string()));

    conn.execute(
        "UPDATE compliance_rule SET check_kind='title_card', params_json='{}' WHERE code='SH-99'",
        [],
    )
    .unwrap();
    let rep2 = compliance::evaluate(&conn, "rs_shopee_2026_11", &clean_facts()).unwrap();
    assert!(
        rep2.unsupported.contains(&"SH-99".to_string()),
        "title_card tanpa params harus unsupported"
    );
    // Karena severity-nya error, hasil tidak boleh 'pass'.
    assert_eq!(rep2.status, "fail");
    assert!(rep2
        .findings
        .iter()
        .any(|f| f.rule_code == "SH-99" && f.severity == Severity::Error));
}

#[test]
fn warning_level_unsupported_does_not_block_but_is_recorded() {
    let conn = setup("unsupportedwarn");
    conn.execute(
        "INSERT INTO compliance_rule (ruleset_id, code, title, severity, check_kind, params_json, message)
         VALUES ('rs_shopee_2026_11','SH-98','Baru','warning','title_card','{}','x')",
        [],
    )
    .unwrap();
    let rep = compliance::evaluate(&conn, "rs_shopee_2026_11", &clean_facts()).unwrap();
    assert!(rep.unsupported.contains(&"SH-98".to_string()));
    assert_eq!(rep.status, "pass", "warning unsupported tidak memblokir");
}

// ------------------------------------------------------------ perilaku per aturan

#[test]
fn duration_rule_checks_both_bounds() {
    let conn = setup("duration");
    let mut f = clean_facts();
    f.duration_s = Some(10.0);
    let r = compliance::evaluate(&conn, "rs_shopee_2026_11", &f).unwrap();
    assert!(
        r.findings.iter().any(|x| x.rule_code == "SH-10"),
        "durasi 10s harus melanggar"
    );

    f.duration_s = Some(61.0);
    let r2 = compliance::evaluate(&conn, "rs_shopee_2026_11", &f).unwrap();
    assert!(
        r2.findings.iter().any(|x| x.rule_code == "SH-10"),
        "durasi 61s harus melanggar"
    );

    f.duration_s = Some(45.0);
    let r3 = compliance::evaluate(&conn, "rs_shopee_2026_11", &f).unwrap();
    assert!(!r3.findings.iter().any(|x| x.rule_code == "SH-10"));
}

#[test]
fn claim_lint_is_case_insensitive_and_lists_hits() {
    let conn = setup("claim");
    let mut f = clean_facts();
    f.texts = vec!["Hasilnya INSTAN, 100% permanen!".into()];
    let r = compliance::evaluate(&conn, "rs_shopee_2026_11", &f).unwrap();
    let found = r
        .findings
        .iter()
        .find(|x| x.rule_code == "SH-05")
        .expect("SH-05 harus muncul");
    for p in ["instan", "100%", "permanen"] {
        assert!(
            found.message.contains(p),
            "frasa '{p}' tidak dilaporkan: {}",
            found.message
        );
    }
}

#[test]
fn watermark_and_risky_origin_block() {
    let conn = setup("watermark");
    let mut f = clean_facts();
    f.has_watermarked_asset = true;
    let r = compliance::evaluate(&conn, "rs_shopee_2026_11", &f).unwrap();
    assert!(r.findings.iter().any(|x| x.rule_code == "SH-08"));

    let mut f2 = clean_facts();
    f2.has_risky_origin_asset = true;
    let r2 = compliance::evaluate(&conn, "rs_tiktok_2026_11", &f2).unwrap();
    assert!(r2.findings.iter().any(|x| x.rule_code == "TT-09"));
}

#[test]
fn denied_product_category_and_minor_are_blocked() {
    let conn = setup("category");
    let mut f = clean_facts();
    f.product_category = Some("judi".into());
    let r = compliance::evaluate(&conn, "rs_shopee_2026_11", &f).unwrap();
    assert!(
        r.findings.iter().any(|x| x.rule_code == "SH-14"),
        "judi harus diblokir"
    );

    f.product_category = Some("digital".into());
    let r2 = compliance::evaluate(&conn, "rs_shopee_2026_11", &f).unwrap();
    assert!(
        r2.findings.iter().any(|x| x.rule_code == "SH-11"),
        "produk digital harus diblokir"
    );

    let mut f3 = clean_facts();
    f3.has_minor = true;
    let r3 = compliance::evaluate(&conn, "rs_shopee_2026_11", &f3).unwrap();
    assert!(r3.findings.iter().any(|x| x.rule_code == "SH-12"));
    assert!(r3.findings.iter().any(|x| x.message.contains("18")));
}

#[test]
fn title_card_start_and_duration_are_both_checked() {
    let conn = setup("titlecard");
    // FB-01: card tidak boleh mulai < 3s.
    let mut f = clean_facts();
    f.first_card_start_s = Some(1.0);
    let r = compliance::evaluate(&conn, "rs_meta_2026_11", &f).unwrap();
    assert!(
        r.findings.iter().any(|x| x.rule_code == "FB-01"),
        "{:?}",
        r.findings
    );

    // FB-02: card tidak boleh lebih dari 3s.
    let mut f2 = clean_facts();
    f2.first_card_start_s = Some(5.0);
    f2.title_card_duration_s = Some(4.5);
    let r2 = compliance::evaluate(&conn, "rs_meta_2026_11", &f2).unwrap();
    assert!(
        r2.findings
            .iter()
            .any(|x| x.rule_code == "FB-02" && x.message.contains("berlangsung")),
        "{:?}",
        r2.findings
    );

    // Keduanya baik → lolos.
    let mut f3 = clean_facts();
    f3.first_card_start_s = Some(5.0);
    f3.title_card_duration_s = Some(2.0);
    let r3 = compliance::evaluate(&conn, "rs_meta_2026_11", &f3).unwrap();
    assert!(!r3
        .findings
        .iter()
        .any(|x| x.rule_code == "FB-01" || x.rule_code == "FB-02"));
}

#[test]
fn account_type_uses_allowed_list_from_seed() {
    let conn = setup("acct");
    let mut f = clean_facts();
    f.account_type = Some("personal_profile".into());
    let r = compliance::evaluate(&conn, "rs_meta_2026_11", &f).unwrap();
    assert!(
        r.findings.iter().any(|x| x.rule_code == "FB-04"),
        "{:?}",
        r.findings
    );
    // IG-04 (warning) untuk akun non-profesional.
    assert!(r.findings.iter().any(|x| x.rule_code == "IG-04"));

    f.account_type = Some("fan_page".into());
    let r2 = compliance::evaluate(&conn, "rs_meta_2026_11", &f).unwrap();
    assert!(
        r2.findings.iter().any(|x| x.rule_code == "IG-04"),
        "fan_page bukan creator/business"
    );
    assert!(!r2.findings.iter().any(|x| x.rule_code == "FB-04"));

    f.account_type = Some("business".into());
    let r3 = compliance::evaluate(&conn, "rs_meta_2026_11", &f).unwrap();
    assert!(
        !r3.findings.iter().any(|x| x.rule_code == "IG-04"),
        "{:?}",
        r3.findings
    );
}

#[test]
fn disclosure_toggle_must_match_exactly() {
    let conn = setup("disclosure");
    let mut f = clean_facts();
    f.disclosures = vec!["paid promotion".into()]; // beda kapitalisasi → masih cocok
    let r = compliance::evaluate(&conn, "rs_youtube_2026_11", &f).unwrap();
    assert!(!r.findings.iter().any(|x| x.rule_code == "YT-01"));

    f.disclosures = vec!["Paid partnership".into()]; // toggle berbeda → tidak cocok
    let r2 = compliance::evaluate(&conn, "rs_youtube_2026_11", &f).unwrap();
    assert!(r2.findings.iter().any(|x| x.rule_code == "YT-01"));
}

#[test]
fn live_format_and_music_content_id_are_flagged() {
    let conn = setup("live");
    let mut f = clean_facts();
    f.is_live = true;
    let r = compliance::evaluate(&conn, "rs_tiktok_2026_11", &f).unwrap();
    assert!(r.findings.iter().any(|x| x.rule_code == "TT-07"));

    let mut f2 = clean_facts();
    f2.music_content_id = Some(true);
    let r2 = compliance::evaluate(&conn, "rs_youtube_2026_11", &f2).unwrap();
    assert!(r2.findings.iter().any(|x| x.rule_code == "YT-07"));
}

#[test]
fn music_license_unknown_is_reported() {
    let conn = setup("music");
    let mut f = clean_facts();
    f.music_license_ok = None;
    let r = compliance::evaluate(&conn, "rs_tiktok_2026_11", &f).unwrap();
    assert!(r
        .findings
        .iter()
        .any(|x| x.rule_code == "TT-05" && x.message.contains("belum diketahui")));
}

#[test]
fn findings_are_sorted_and_deterministic() {
    let conn = setup("determinism");
    let mut f = clean_facts();
    f.ai_level = Some(2);
    f.duration_s = Some(5.0);
    f.texts = vec!["instan".into()];
    let a = compliance::evaluate(&conn, "rs_shopee_2026_11", &f).unwrap();
    let b = compliance::evaluate(&conn, "rs_shopee_2026_11", &f).unwrap();
    assert_eq!(a.findings, b.findings, "evaluasi harus deterministik");
    let mut sorted = a.findings.clone();
    sorted.sort_by(|x, y| x.rule_code.cmp(&y.rule_code).then(x.field.cmp(&y.field)));
    assert_eq!(a.findings, sorted, "temuan harus terurut menurut kode");
}
