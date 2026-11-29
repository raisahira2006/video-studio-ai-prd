//! Uji S11: adaptif — impor metrik (AD-02/03), eksperimen (AD-04), statistik
//! (AD-05/06), revisi kerangka (AD-07/08), jendela waktu (AD-10).

use media_core::adaptive::{
    self, AdaptiveError, EvidenceInput, NewExperiment, DEFAULT_K, MIN_SAMPLES,
};
use media_core::db;

fn setup(tag: &str) -> rusqlite::Connection {
    let d = std::env::temp_dir().join(format!("vs-s11-{tag}-{}", std::process::id()));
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

// ------------------------------------------------------------ impor (AD-02/03)

#[test]
fn clean_csv_imports_all_rows() {
    let csv = "measured_at,external_video_id,views,view_3s_rate,likes\n2026-11-01,v1,1000,0.42,55\n2026-11-02,v2,2000,0.51,80\n";
    let (rows, rep) = adaptive::parse_metrics_csv(csv);
    assert_eq!(rep.rows_imported, 2);
    assert_eq!(rep.rows_skipped, 0);
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].values.len(), 3);
    assert_eq!(rows[1].external_video_id.as_deref(), Some("v2"));
}

#[test]
fn empty_metric_cells_are_never_filled_with_estimates() {
    // AD-03: kolom kosong → NULL + unavailable_json, bukan 0.
    let csv = "measured_at,views,view_3s_rate,likes\n2026-11-01,1000,,5\n";
    let (rows, _) = adaptive::parse_metrics_csv(csv);
    assert_eq!(rows.len(), 1);
    let keys: Vec<&str> = rows[0].values.iter().map(|(k, _)| k.as_str()).collect();
    assert!(keys.contains(&"views"));
    assert!(
        !keys.contains(&"view_3s_rate"),
        "kolom kosong tidak boleh masuk values: {keys:?}"
    );

    let conn = setup("empty");
    conn.execute(
        "INSERT INTO channel_account (id,workspace_id,platform,handle) VALUES ('acc','ws','tiktok','@x')",
        [],
    )
    .unwrap();
    let rep = adaptive::ImportReport {
        rows_imported: 1,
        rows_skipped: 0,
        skip_reasons: vec![],
    };
    adaptive::import_rows(&conn, "acc", &rows, &rep, "tiktok").unwrap();
    let (rate, unavailable): (Option<f64>, String) = conn
        .query_row(
            "SELECT view_3s_rate, unavailable_json FROM video_metric LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert!(rate.is_none(), "metrik kosong harus NULL, dapat {rate:?}");
    assert!(unavailable.contains("view_3s_rate"), "{unavailable}");
}

#[test]
fn broken_csv_rows_are_counted_not_crashing() {
    // AD-02: baris rusak → rows_skipped, baris valid tetap masuk.
    let csv = "measured_at,views,likes\n2026-11-01,1000,5\n2026-11-02,NOT_A_NUMBER,7\n2026-11-03,500\n,900,3\n2026-11-04,700,9\n";
    let (rows, rep) = adaptive::parse_metrics_csv(csv);
    assert_eq!(rows.len(), 2);
    assert_eq!(rep.rows_imported, 2, "hanya baris valid");
    assert_eq!(
        rep.rows_skipped, 3,
        "1 bukan angka + 1 kolom kurang + 1 tanpa tanggal"
    );
    assert!(!rep.skip_reasons.is_empty());
    assert!(
        rep.skip_reasons.iter().any(|r| r.contains("bukan angka")),
        "{:?}",
        rep.skip_reasons
    );
}

#[test]
fn csv_without_date_column_is_rejected_with_reason() {
    let (rows, rep) = adaptive::parse_metrics_csv("views,likes\n10,1\n");
    assert!(rows.is_empty());
    assert_eq!(rep.rows_imported, 0);
    assert!(
        rep.skip_reasons[0].contains("measured_at"),
        "{:?}",
        rep.skip_reasons
    );
}

#[test]
fn quoted_csv_values_are_parsed() {
    let csv = "measured_at,external_video_id,views\n2026-11-01,\"vid,123\",42\n";
    let (rows, _) = adaptive::parse_metrics_csv(csv);
    assert_eq!(rows[0].external_video_id.as_deref(), Some("vid,123"));
}

// --------------------------------------------------------- eksperimen (AD-04)

#[test]
fn two_variables_are_refused() {
    let conn = setup("multi");
    let exp = NewExperiment {
        id: "e1",
        workspace_id: "ws",
        variable: "hook_formula",
        hypothesis: "hook lebih spesifik menaikkan 3s",
        primary_metric: "view_3s_rate",
    };
    match adaptive::create_experiment(&conn, &exp, &["hook_formula", "length"]) {
        Err(AdaptiveError::MultiVariable(v)) => {
            assert!(v.contains("hook_formula") && v.contains("length"))
        }
        other => panic!("{other:?}"),
    }
    adaptive::create_experiment(&conn, &exp, &["hook_formula"]).unwrap();
}

#[test]
fn hypothesis_is_required_before_creating_arms() {
    let conn = setup("hyp");
    let exp = NewExperiment {
        id: "e1",
        workspace_id: "ws",
        variable: "hook_formula",
        hypothesis: "   ",
        primary_metric: "view_3s_rate",
    };
    assert_eq!(
        adaptive::create_experiment(&conn, &exp, &["hook_formula"]).unwrap_err(),
        AdaptiveError::HypothesisRequired
    );

    // Eksperimen dibuat lewat jalur lain dengan hipotesis kosong → arm ditolak.
    conn.execute(
        "INSERT INTO experiment (id,workspace_id,variable,hypothesis,primary_metric) VALUES ('e2','ws','hook_formula','','view_3s_rate')",
        [],
    )
    .unwrap();
    assert_eq!(
        adaptive::add_arm(&conn, "e2", "control").unwrap_err(),
        AdaptiveError::HypothesisRequired
    );
}

#[test]
fn arms_can_be_added_after_valid_hypothesis() {
    let conn = setup("arms");
    conn.execute(
        "INSERT INTO experiment (id,workspace_id,variable,hypothesis,primary_metric) VALUES ('e1','ws','hook_formula','h','view_3s_rate')",
        [],
    )
    .unwrap();
    adaptive::add_arm(&conn, "e1", "control").unwrap();
    adaptive::add_arm(&conn, "e1", "v1").unwrap();
    let n: i64 = conn
        .query_row("SELECT COUNT(*) FROM experiment_arm", [], |r| r.get(0))
        .unwrap();
    assert_eq!(n, 2);
}

// ------------------------------------------------------------ statistik (AD-05/06)

#[test]
fn alpha_matches_documented_examples() {
    // ADAPTIVE.md: n=0 → 0; n=90, k=30 → 0.75; n=12, k=30 → 12/42.
    assert!((adaptive::alpha(0, 30.0) - 0.0).abs() < 1e-12);
    assert!((adaptive::alpha(90, 30.0) - 0.75).abs() < 1e-12);
    assert!((adaptive::alpha(12, 30.0) - 12.0 / 42.0).abs() < 1e-12);
    // n ≫ k → mendekati 1.
    assert!(adaptive::alpha(10_000, 30.0) > 0.99);
    // k tidak wajar tidak membuat pembagian nol.
    assert_eq!(adaptive::alpha(5, 0.0), 1.0);
    assert_eq!(adaptive::alpha(0, 0.0), 0.0);
}

#[test]
fn insufficient_samples_leave_weight_untouched() {
    // AD-05: n=9 → bobot tidak berubah; n=10 → boleh dihitung.
    let w9 = adaptive::effective_weight(0.5, 0.9, 9, DEFAULT_K);
    assert!(!w9.sufficient);
    assert_eq!(w9.effective, 0.5, "bobot prior dipertahankan");
    assert_eq!(w9.alpha, 0.0);

    let w10 = adaptive::effective_weight(0.5, 0.9, MIN_SAMPLES, DEFAULT_K);
    assert!(w10.sufficient);
    assert!(
        w10.effective > 0.5,
        "dengan sampel cukup bobot bergeser ke observed"
    );
}

#[test]
fn effective_weight_formula_is_exact() {
    // prior=0.4, observed=0.8, n=30, k=30 → α=0.5 → 0.4*0.5 + 0.8*0.5 = 0.6
    let w = adaptive::effective_weight(0.4, 0.8, 30, 30.0);
    assert!((w.alpha - 0.5).abs() < 1e-12);
    assert!((w.effective - 0.6).abs() < 1e-12, "{w:?}");

    // n kecil: α=10/40=0.25 → 0.4*0.75 + 0.8*0.25 = 0.5
    let w2 = adaptive::effective_weight(0.4, 0.8, 10, 30.0);
    assert!((w2.effective - 0.5).abs() < 1e-12, "{w2:?}");

    // n besar: α=90/120=0.75 → 0.4*0.25 + 0.8*0.75 = 0.7
    let w3 = adaptive::effective_weight(0.4, 0.8, 90, 30.0);
    assert!((w3.effective - 0.7).abs() < 1e-12, "{w3:?}");
}

#[test]
fn effective_weight_never_overshoots_within_bounds() {
    // Sanity: hasil selalu di antara prior dan observed.
    for n in [10, 30, 300] {
        let w = adaptive::effective_weight(0.2, 0.9, n, 30.0);
        assert!(
            w.effective >= 0.2 - 1e-12 && w.effective <= 0.9 + 1e-12,
            "n={n} → {w:?}"
        );
    }
}

// -------------------------------------------------------------- jendela (AD-10)

fn insert_metric(conn: &rusqlite::Connection, id: &str, measured_at: &str, rate: f64) {
    conn.execute(
        "INSERT INTO video_metric (id, measured_at, view_3s_rate, source) VALUES (?1,?2,?3,'csv')",
        rusqlite::params![id, measured_at, rate],
    )
    .unwrap();
}

#[test]
fn comparison_uses_equal_length_windows() {
    let conn = setup("windows");
    conn.execute(
        "INSERT INTO workspace (id,name,slug) VALUES ('ws2','W','w2')",
        [],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO project (id,workspace_id,title,category_id) VALUES ('p','ws2','P','short')",
        [],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO experiment (id,workspace_id,variable,hypothesis,primary_metric) VALUES ('e','ws2','hook_formula','h','view_3s_rate')",
        [],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO experiment_arm (id,experiment_id,arm_key) VALUES ('a1','e','v1')",
        [],
    )
    .unwrap();
    // Baseline 7 hari: 2026-11-01..08 dengan rata-rata 0.40
    for (i, d) in ["01", "02", "03", "04", "05", "06", "07"]
        .iter()
        .enumerate()
    {
        let _ = i;
        insert_metric(
            &conn,
            &format!("b{d}"),
            &format!("2026-11-{d}T00:00:00Z"),
            0.40,
        );
    }
    // Periode baru 7 hari: 2026-11-08..15 rata-rata 0.60
    for d in ["08", "09", "10", "11", "12", "13", "14"] {
        insert_metric(
            &conn,
            &format!("n{d}"),
            &format!("2026-11-{d}T00:00:00Z"),
            0.60,
        );
    }
    // Rentang 30 hari yang akan menggeser hasil bila dipakai (0.40 x banyak).
    let first = adaptive::compare_windows(
        &conn,
        "a1",
        "view_3s_rate",
        "2026-11-08",
        "2026-11-15",
        "2026-11-01",
        "2026-11-08",
    )
    .unwrap();
    assert_eq!(
        first.current, 0.0,
        "arm_id belum dipakai di metrik → 0 hasil (data belum tertaut)"
    );
    assert_eq!(
        (first.n_current, first.n_baseline),
        (0, 0),
        "sampel nol harus dilaporkan, bukan disembunyikan"
    );

    // Tautkan metrik ke arm lalu bandingkan.
    conn.execute("UPDATE video_metric SET arm_id='a1'", [])
        .unwrap();
    let w = adaptive::compare_windows(
        &conn,
        "a1",
        "view_3s_rate",
        "2026-11-08",
        "2026-11-15",
        "2026-11-01",
        "2026-11-08",
    )
    .unwrap();
    assert!((w.baseline - 0.40).abs() < 1e-9, "baseline {}", w.baseline);
    assert!(
        (w.current - 0.60).abs() < 1e-9,
        "periode baru {}",
        w.current
    );
    assert_eq!((w.n_baseline, w.n_current), (7, 7), "jendela 7v7: {w:?}");
}

// ----------------------------------------------------------- revisi (AD-07/08)

#[test]
fn revision_is_always_proposed_never_auto_approved() {
    let conn = setup("rev");
    let id = adaptive::propose_revision(
        &conn,
        "ws",
        "vs/pack",
        "1.0.0",
        "1.1.0",
        r#"{"after":{"hook":0.6}}"#,
        "[]",
    )
    .unwrap();
    let status: String = conn
        .query_row(
            "SELECT status FROM framework_revision WHERE id=?1",
            [&id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(status, "proposed", "tidak boleh ada revisi auto-approved");
    // Bobot aktif belum berubah sebelum approve.
    assert!(adaptive::active_weight(&conn, "vs/pack", "hook")
        .unwrap()
        .is_none());
}

#[test]
fn rejected_revision_does_not_change_behaviour() {
    let conn = setup("rev-reject");
    let id = adaptive::propose_revision(
        &conn,
        "ws",
        "vs/pack",
        "1.0.0",
        "1.1.0",
        r#"{"after":{"hook":0.6}}"#,
        "[]",
    )
    .unwrap();
    adaptive::decide_revision(&conn, &id, false, "bukti kurang").unwrap();
    let status: String = conn
        .query_row(
            "SELECT status FROM framework_revision WHERE id=?1",
            [&id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(status, "rejected");
    assert!(
        adaptive::active_weight(&conn, "vs/pack", "hook")
            .unwrap()
            .is_none(),
        "revisi ditolak tidak mengubah bobot"
    );
}

#[test]
fn approved_revision_becomes_active_weight() {
    let conn = setup("rev-approve");
    let id = adaptive::propose_revision(
        &conn,
        "ws",
        "vs/pack",
        "1.0.0",
        "1.1.0",
        r#"{"after":{"hook":0.6}}"#,
        "[]",
    )
    .unwrap();
    adaptive::decide_revision(&conn, &id, true, "bukti cukup").unwrap();
    let w = adaptive::active_weight(&conn, "vs/pack", "hook").unwrap();
    assert_eq!(w, Some(0.6));
}

#[test]
fn evidence_records_confidence_and_alpha() {
    let conn = setup("evidence");
    let w = adaptive::record_evidence(
        &conn,
        &EvidenceInput {
            scope_type: "workspace",
            scope_id: "ws",
            signal: "hook_formula:common_mistake",
            sample_n: 90,
            observed_value: 0.7,
            k: 30.0,
            experiment_id: None,
            prior: 0.5,
        },
    )
    .unwrap();
    assert!((w.alpha - 0.75).abs() < 1e-12);
    let (alpha, conf): (f64, String) = conn
        .query_row(
            "SELECT alpha, confidence FROM framework_evidence LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert!((alpha - 0.75).abs() < 1e-12);
    assert_eq!(conf, "high");

    // Sampel kurang → confidence low.
    adaptive::record_evidence(
        &conn,
        &EvidenceInput {
            scope_type: "workspace",
            scope_id: "ws",
            signal: "length:30-40",
            sample_n: 5,
            observed_value: 0.5,
            k: 30.0,
            experiment_id: None,
            prior: 0.5,
        },
    )
    .unwrap();
    let conf2: String = conn
        .query_row(
            "SELECT confidence FROM framework_evidence WHERE signal='length:30-40'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(conf2, "low");
}

/// Cacat yang ditemukan saat review S12: `metric` diinterpolasi ke SQL.
/// Nama kolom dari pemanggil luar harus ditolak bila bukan kolom yang dikenal.
#[test]
fn unknown_metric_name_is_rejected_before_touching_sql() {
    let conn = setup("inject");
    let e = adaptive::compare_windows(
        &conn,
        "a1",
        "views) FROM video_metric; DROP TABLE video_metric; --",
        "2026-11-01",
        "2026-11-08",
        "2026-10-01",
        "2026-10-08",
    )
    .unwrap_err();
    assert!(e.to_string().contains("E_METRIC_UNKNOWN"), "{e}");
    // Tabel masih ada.
    let n: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE name='video_metric'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(n, 1);
}

// ------------------------------------------------------- rollback (AD-09)

#[test]
fn rollback_restores_previous_approved_weights_and_keeps_metrics() {
    let conn = setup("ad09");
    let id1 = adaptive::propose_revision(
        &conn,
        "ws",
        "vs/pack",
        "1.0.0",
        "1.1.0",
        r#"{"after":{"hook":0.6}}"#,
        "[]",
    )
    .unwrap();
    adaptive::decide_revision(&conn, &id1, true, "ok").unwrap();
    let id2 = adaptive::propose_revision(
        &conn,
        "ws",
        "vs/pack",
        "1.1.0",
        "1.2.0",
        r#"{"after":{"hook":0.9}}"#,
        "[]",
    )
    .unwrap();
    adaptive::decide_revision(&conn, &id2, true, "ok").unwrap();
    assert_eq!(
        adaptive::active_weight(&conn, "vs/pack", "hook").unwrap(),
        Some(0.9)
    );

    // Metrik lama harus tetap ada setelah rollback.
    conn.execute("INSERT INTO video_metric (id, measured_at, view_3s_rate, source) VALUES ('m1','2026-11-01',0.5,'csv')", [])
        .unwrap();

    let prev = adaptive::rollback_revision(&conn, "vs/pack", "bukti tidak cukup").unwrap();
    assert_eq!(prev.as_deref(), Some(id1.as_str()));
    assert_eq!(
        adaptive::active_weight(&conn, "vs/pack", "hook").unwrap(),
        Some(0.6),
        "bobot kembali ke versi sebelumnya"
    );
    let status: String = conn
        .query_row(
            "SELECT status FROM framework_revision WHERE id=?1",
            [&id2],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(status, "rolled_back", "jejak audit dipertahankan");
    let metrics: i64 = conn
        .query_row("SELECT COUNT(*) FROM video_metric", [], |r| r.get(0))
        .unwrap();
    assert_eq!(metrics, 1, "data metrik lama tidak boleh dihapus");
}

#[test]
fn rollback_with_no_approved_revision_is_reported_not_silent() {
    let conn = setup("ad09-empty");
    assert!(adaptive::rollback_revision(&conn, "vs/pack", "x")
        .unwrap()
        .is_none());
    assert!(adaptive::active_weight_list(&conn, "vs/pack")
        .unwrap()
        .is_empty());
}
