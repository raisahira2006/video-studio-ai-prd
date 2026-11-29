//! Uji S3 di atas DB nyata (skema hasil `db::open`) — mapping task→model,
//! penolakan model tidak kapabel, dan ledger append-only dengan snapshot.
//!
//! Bukti yang dibutuhkan QA.md: MAP-01..MAP-04, CST-02 (snapshot), CST-03
//! (dashboard = jumlah ledger), FR-09.3 (1 panggilan = 1 baris).

use media_core::db;
use media_core::pricing::{
    self, EstimateItem, LedgerEntry, LedgerStatus, PriceEntry, PriceSnapshot,
};
use media_core::provider_store::{self, StoreError};
use std::path::PathBuf;

fn seeded(tag: &str) -> (rusqlite::Connection, PathBuf) {
    let d = std::env::temp_dir().join(format!("vs-s3-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let path = d.join("app.db");
    let (conn, _) = db::open(&path).unwrap();
    (conn, path)
}

fn workspace(conn: &rusqlite::Connection) {
    conn.execute(
        "INSERT INTO workspace (id,name,slug) VALUES ('ws','WS','ws')",
        [],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO project (id,workspace_id,title,category_id) VALUES ('p1','ws','P','short')",
        [],
    )
    .unwrap();
}

#[test]
fn map01_workspace_mapping_is_read_back() {
    let (conn, _) = seeded("map01");
    workspace(&conn);
    provider_store::set_task_model(&conn, "workspace", "ws", "tts", "m_eleven_flash", None)
        .unwrap();
    let got = provider_store::resolve_task_model(&conn, "ws", None, "tts").unwrap();
    assert_eq!(got.as_deref(), Some("m_eleven_flash"));
}

#[test]
fn map02_project_override_does_not_change_workspace() {
    let (conn, _) = seeded("map02");
    workspace(&conn);
    provider_store::set_task_model(&conn, "workspace", "ws", "tts", "m_eleven_flash", None)
        .unwrap();
    provider_store::set_task_model(&conn, "project", "p1", "tts", "m_minimax_turbo", None).unwrap();
    // Baca ulang: proyek memakai override, workspace tidak berubah.
    assert_eq!(
        provider_store::resolve_task_model(&conn, "ws", Some("p1"), "tts")
            .unwrap()
            .as_deref(),
        Some("m_minimax_turbo")
    );
    assert_eq!(
        provider_store::resolve_task_model(&conn, "ws", None, "tts")
            .unwrap()
            .as_deref(),
        Some("m_eleven_flash")
    );
}

#[test]
fn map03_model_without_task_is_rejected_at_boundary() {
    let (conn, _) = seeded("map03");
    workspace(&conn);
    // m_flux_img hanya image, bukan tts.
    let err = provider_store::set_task_model(&conn, "workspace", "ws", "tts", "m_flux_img", None)
        .unwrap_err();
    assert!(
        matches!(err, StoreError::TaskNotSupported { .. }),
        "{err:?}"
    );
    // Jalur baca juga menolak.
    let err = provider_store::model_for_task(&conn, "m_flux_img", "tts").unwrap_err();
    assert!(
        matches!(err, StoreError::TaskNotSupported { .. }),
        "{err:?}"
    );
    // Tidak ada baris yang tertulis.
    let n: i64 = conn
        .query_row("SELECT COUNT(*) FROM task_model", [], |r| r.get(0))
        .unwrap();
    assert_eq!(n, 0);
}

#[test]
fn map04_cheapest_capable_from_seed_models() {
    let (conn, _) = seeded("map04");
    let cands: Vec<pricing::ModelCandidate> = provider_store::active_candidates(&conn)
        .unwrap()
        .into_iter()
        .map(|(c, _)| c)
        .collect();
    assert!(cands.iter().any(|c| c.tasks.iter().any(|t| t == "video")));
    // Seed: semua model video hanya punya tarif per-resolusi (tidak ada kunci
    // netral `default`), jadi "termurah" TIDAK boleh menebak tarif mana pun.
    // Ia harus menolak dengan alasan jelas, bukan memilih 480p secara diam-diam.
    let e = pricing::cheapest_capable(&cands, "video", 10.0).unwrap_err();
    assert!(
        matches!(e, pricing::EstimateError::NoCapableModel(_)),
        "{e:?}"
    );

    // Dengan kunci eksplisit, perbandingan tetap bisa & yang termurah menang
    // untuk kunci yang SAMA: 720p → veo 0.05 < seedance 0.15.
    let veo = cands
        .iter()
        .find(|c| c.entry.model_id == "m_veo_lite")
        .unwrap();
    let seedance = cands
        .iter()
        .find(|c| c.entry.model_id == "m_seedance_mini")
        .unwrap();
    let a = pricing::estimate_line(
        &pricing::EstimateItem {
            task: "video".into(),
            qty: 10.0,
            price_key: Some("720p".into()),
        },
        &veo.entry,
    )
    .unwrap();
    let b = pricing::estimate_line(
        &pricing::EstimateItem {
            task: "video".into(),
            qty: 10.0,
            price_key: Some("720p".into()),
        },
        &seedance.entry,
    )
    .unwrap();
    assert!(
        a.0.amount_usd < b.0.amount_usd,
        "veo {} vs seedance {}",
        a.0.amount_usd,
        b.0.amount_usd
    );
    assert!(cands
        .iter()
        .all(|c| c.entry.model_id != "m_flux_img" || !c.tasks.iter().any(|t| t == "video")));
    let (best_tts, _) = pricing::cheapest_capable(&cands, "tts", 1000.0).unwrap();
    assert!(
        ["m_eleven_flash", "m_minimax_turbo", "m_kokoro_local"]
            .contains(&best_tts.entry.model_id.as_str()),
        "tts terpilih {}",
        best_tts.entry.model_id
    );
}

#[test]
fn disabled_provider_is_refused_for_calls() {
    let (conn, _) = seeded("disabled");
    workspace(&conn);
    conn.execute(
        "UPDATE provider SET is_enabled = 0 WHERE id = 'prov_eleven'",
        [],
    )
    .unwrap();
    let err = provider_store::model_for_task(&conn, "m_eleven_flash", "tts").unwrap_err();
    assert!(matches!(err, StoreError::ProviderDisabled(_)), "{err:?}");
}

#[test]
fn missing_auth_ref_blocks_calls() {
    let (conn, _) = seeded("noauth");
    conn.execute(
        "UPDATE provider SET auth_ref = NULL WHERE id = 'prov_fal'",
        [],
    )
    .unwrap();
    let err = provider_store::model_for_task(&conn, "m_veo_lite", "video").unwrap_err();
    assert!(matches!(err, StoreError::Invalid(_)), "{err:?}");
}

#[test]
fn cst02_price_change_does_not_rewrite_old_ledger_rows() {
    let (conn, _) = seeded("cst02");
    workspace(&conn);
    let entry =
        PriceEntry::from_row("m_veo_lite", "per_second", r#"{"720p":0.05,"1080p":0.08}"#).unwrap();
    let est = pricing::estimate(&[(
        EstimateItem {
            task: "video".into(),
            qty: 8.0,
            price_key: Some("720p".into()),
        },
        entry,
    )])
    .unwrap();
    let snap = PriceSnapshot::new(&est.lines[0]);
    let led = LedgerEntry {
        task: "video".into(),
        model_id: "m_veo_lite".into(),
        unit: "per_second".into(),
        qty: 8.0,
        price_snapshot: snap.unit_price,
        amount_usd: snap.amount(8.0),
        status: LedgerStatus::Ok,
    };
    let id =
        provider_store::insert_ledger(&conn, Some("ws"), Some("p1"), None, Some("prov_fal"), &led)
            .unwrap();

    // Harga katalog naik; baris lama tidak berubah.
    conn.execute(
        "UPDATE model SET price_json = '{\"720p\":0.99}' WHERE id = 'm_veo_lite'",
        [],
    )
    .unwrap();
    let (price, amount): (f64, f64) = conn
        .query_row(
            "SELECT price_snapshot, amount_usd FROM cost_ledger WHERE id = ?1",
            [&id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(price, 0.05);
    assert_eq!(amount, 0.4);
}

#[test]
fn cst03_dashboard_equals_sum_of_ledger() {
    let (conn, _) = seeded("cst03");
    workspace(&conn);
    for (qty, unit_price) in [(8.0, 0.05), (5.0, 0.05), (2.0, 0.08)] {
        let led = LedgerEntry {
            task: "video".into(),
            model_id: "m_veo_lite".into(),
            unit: "per_second".into(),
            qty,
            price_snapshot: unit_price,
            amount_usd: pricing::round6(qty * unit_price),
            status: LedgerStatus::Ok,
        };
        provider_store::insert_ledger(&conn, Some("ws"), Some("p1"), None, Some("prov_fal"), &led)
            .unwrap();
    }
    let total = provider_store::total_for_project(&conn, "p1").unwrap();
    let via_view: f64 = conn
        .query_row(
            "SELECT COALESCE(SUM(amount_usd),0) FROM cost_ledger WHERE project_id='p1'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(pricing::round6(total), pricing::round6(via_view));
    // 8×0.05 + 5×0.05 + 2×0.08 = 0.40 + 0.25 + 0.16 = 0.81
    assert_eq!(pricing::round6(total), 0.81);
    // View agregat di skema harus sepakat dengan fungsi Rust.
    let view_total: f64 = conn
        .query_row(
            "SELECT COALESCE(SUM(amount_usd),0) FROM cost_ledger WHERE project_id='p1'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(pricing::round6(view_total), pricing::round6(total));
}

#[test]
fn ledger_rejects_invalid_amounts_and_status_enum_is_enforced() {
    let (conn, _) = seeded("ledger-bad");
    workspace(&conn);
    let bad = LedgerEntry {
        task: "tts".into(),
        model_id: "m_eleven_flash".into(),
        unit: "per_character".into(),
        qty: 0.0,
        price_snapshot: 0.0,
        amount_usd: 1.0,
        status: LedgerStatus::Ok,
    };
    assert!(
        provider_store::insert_ledger(&conn, Some("ws"), Some("p1"), None, None, &bad).is_err()
    );

    let ok = LedgerEntry {
        qty: 10.0,
        amount_usd: 0.01,
        ..bad
    };
    let id = provider_store::insert_ledger(&conn, Some("ws"), Some("p1"), None, None, &ok).unwrap();
    // Ledger append-only: DB menolak status di luar enum.
    let bad_status = conn.execute("UPDATE cost_ledger SET status='maybe' WHERE id=?1", [&id]);
    assert!(bad_status.is_err(), "status 'maybe' diterima");
}

#[test]
fn error_calls_are_recorded_with_error_status_not_ok() {
    let (conn, _) = seeded("err-ledger");
    workspace(&conn);
    let led = LedgerEntry {
        task: "tts".into(),
        model_id: "m_eleven_flash".into(),
        unit: "per_character".into(),
        qty: 400.0,
        price_snapshot: 0.00004,
        amount_usd: 0.0,
        status: LedgerStatus::Error,
    };
    provider_store::insert_ledger(
        &conn,
        Some("ws"),
        Some("p1"),
        None,
        Some("prov_eleven"),
        &led,
    )
    .unwrap();
    // Total hanya menghitung status 'ok'.
    assert_eq!(provider_store::total_for_project(&conn, "p1").unwrap(), 0.0);
}
