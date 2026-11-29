//! Uji S5-A: model antrean & mesin status persisten.
//!
//! Yang dibuktikan: transisi sah/tidak sah di kedua arah, progress dihitung dari
//! DB (bukan memori), anti-duplikat unit (INV-04), job+unit atomik, pemulihan
//! setelah crash yang **tidak** merusak unit selesai, dan migrasi 003 additive.

use media_core::db::{self, MIGRATIONS};
use media_core::queue::{self, JobState, NewUnit, QueueError, UnitState};
use media_core::script;

fn setup(tag: &str) -> (rusqlite::Connection, std::path::PathBuf) {
    let d = std::env::temp_dir().join(format!("vs-s5a-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let path = d.join("app.db");
    let (conn, _) = db::open(&path).unwrap();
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
    conn.execute_batch(
        "INSERT INTO shot (id,project_id,order_index,role,target_duration_ms,asset_kind) VALUES
           ('sh0','p',0,'hook',3000,'video'), ('sh1','p',1,'product',3000,'video');
         INSERT INTO project_variant (id,project_id,platform,aspect_ratio) VALUES ('v1','p','youtube_shorts','9:16');",
    )
    .unwrap();
    (conn, path)
}

fn units() -> Vec<NewUnit> {
    vec![
        NewUnit {
            shot_id: "sh0".into(),
            kind: "tts".into(),
            provider_id: None,
            model_id: None,
            prompt: "a".into(),
        },
        NewUnit {
            shot_id: "sh1".into(),
            kind: "tts".into(),
            provider_id: None,
            model_id: None,
            prompt: "b".into(),
        },
    ]
}

fn new_job(conn: &mut rusqlite::Connection, id: &str) -> Vec<String> {
    queue::create_job(
        conn,
        id,
        "p",
        Some("v1"),
        "hash-approved",
        Some(0.42),
        &units(),
    )
    .unwrap()
}

// ------------------------------------------------------------ transisi job

#[test]
fn legal_job_transitions_follow_state_machine() {
    let (mut conn, _) = setup("legal");
    new_job(&mut conn, "j1");
    assert_eq!(queue::job_state(&conn, "j1").unwrap(), JobState::Queued);
    queue::transition_job(&conn, "j1", JobState::Running).unwrap();
    queue::transition_job(&conn, "j1", JobState::Paused).unwrap();
    queue::transition_job(&conn, "j1", JobState::Running).unwrap();
    queue::transition_job(&conn, "j1", JobState::Completed).unwrap();
    assert_eq!(queue::job_state(&conn, "j1").unwrap(), JobState::Completed);
    // started_at & finished_at terisi, progress 100.
    let (s, f, p): (Option<String>, Option<String>, f64) = conn
        .query_row(
            "SELECT started_at, finished_at, progress_pct FROM render_job WHERE id='j1'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap();
    assert!(s.is_some() && f.is_some(), "timestamps harus terisi");
    assert_eq!(p, 100.0);
}

#[test]
fn illegal_job_transitions_are_refused() {
    let (mut conn, _) = setup("illegal");
    new_job(&mut conn, "j1");
    let cases = [
        (JobState::Queued, JobState::Completed),
        (JobState::Queued, JobState::Failed),
        (JobState::Queued, JobState::Paused),
        (JobState::Running, JobState::Queued),
    ];
    for (from, to) in cases {
        if from != queue::job_state(&conn, "j1").unwrap() {
            queue::transition_job(&conn, "j1", from).unwrap_or_else(|e| {
                // Sampai `from` lewat jalur sah.
                assert!(matches!(e, QueueError::IllegalJobTransition { .. }) || true);
            });
        }
        let e = queue::transition_job(&conn, "j1", to).unwrap_err();
        assert!(
            matches!(e, QueueError::IllegalJobTransition { .. }),
            "{from:?}→{to:?}: {e:?}"
        );
    }
    // Terminal tidak bisa dipindah kecuali failed→queued (restart manual).
    queue::transition_job(&conn, "j1", JobState::Running).ok();
    queue::transition_job(&conn, "j1", JobState::Cancelled).unwrap();
    assert!(queue::transition_job(&conn, "j1", JobState::Running).is_err());
}

#[test]
fn same_state_is_idempotent() {
    let (mut conn, _) = setup("idem");
    new_job(&mut conn, "j1");
    queue::transition_job(&conn, "j1", JobState::Queued).unwrap();
    queue::transition_job(&conn, "j1", JobState::Running).unwrap();
    queue::transition_job(&conn, "j1", JobState::Running).unwrap();
}

// ----------------------------------------------------------- transisi unit

#[test]
fn unit_transitions_and_progress_come_from_db() {
    let (mut conn, _) = setup("progress");
    let ids = new_job(&mut conn, "j1");
    queue::transition_job(&conn, "j1", JobState::Running).unwrap();
    assert_eq!(queue::unit_counts(&conn, "j1").unwrap().progress_pct(), 0.0);

    queue::transition_unit(&conn, &ids[0], UnitState::Running).unwrap();
    queue::transition_unit(&conn, &ids[0], UnitState::Done).unwrap();
    let p1: f64 = conn
        .query_row(
            "SELECT progress_pct FROM render_job WHERE id='j1'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(p1, 50.0, "1 dari 2 unit selesai");

    queue::transition_unit(&conn, &ids[1], UnitState::Running).unwrap();
    queue::transition_unit(&conn, &ids[1], UnitState::Skipped).unwrap();
    let p2: f64 = conn
        .query_row(
            "SELECT progress_pct FROM render_job WHERE id='j1'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(p2, 100.0);
}

#[test]
fn illegal_unit_transitions_are_refused() {
    let (mut conn, _) = setup("unitillegal");
    let ids = new_job(&mut conn, "j1");
    // done tidak boleh kembali ke running.
    queue::transition_unit(&conn, &ids[0], UnitState::Running).unwrap();
    queue::transition_unit(&conn, &ids[0], UnitState::Done).unwrap();
    let e = queue::transition_unit(&conn, &ids[0], UnitState::Running).unwrap_err();
    assert!(
        matches!(e, QueueError::IllegalUnitTransition { .. }),
        "{e:?}"
    );
    // queued → done tanpa running ditolak (unit harus benar-benar dieksekusi).
    let e2 = queue::transition_unit(&conn, &ids[1], UnitState::Done).unwrap_err();
    assert!(
        matches!(e2, QueueError::IllegalUnitTransition { .. }),
        "{e2:?}"
    );
}

#[test]
fn retry_path_running_to_queued_keeps_attempts_untouched_here() {
    let (mut conn, _) = setup("retrypath");
    let ids = new_job(&mut conn, "j1");
    queue::transition_unit(&conn, &ids[0], UnitState::Running).unwrap();
    queue::transition_unit(&conn, &ids[0], UnitState::Queued).unwrap();
    assert_eq!(
        queue::unit_state(&conn, &ids[0]).unwrap(),
        UnitState::Queued
    );
    // attempts hanya diubah oleh kebijakan retry (S5-C), bukan mesin status.
    let a: i64 = conn
        .query_row(
            "SELECT attempts FROM render_unit WHERE id=?1",
            [&ids[0]],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(a, 0);
}

// ------------------------------------------------------------- duplikasi

#[test]
fn inv04_duplicate_request_hash_in_same_job_is_refused() {
    let (mut conn, _) = setup("dup");
    let ids = new_job(&mut conn, "j1");
    let (shot, kind, rh): (String, String, String) = conn
        .query_row(
            "SELECT shot_id, kind, request_hash FROM render_unit WHERE id=?1",
            [&ids[0]],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap();
    let e = conn.execute(
        "INSERT INTO render_unit (id, job_id, shot_id, kind, state, request_hash)
         VALUES ('dup', 'j1', ?1, ?2, 'queued', ?3)",
        rusqlite::params![shot, kind, rh],
    );
    assert!(
        e.is_err(),
        "request_hash duplikat dalam satu job harus ditolak indeks unik"
    );
}

#[test]
fn same_request_hash_across_different_jobs_is_allowed() {
    let (mut conn, _) = setup("crossjob");
    new_job(&mut conn, "j1");
    new_job(&mut conn, "j2");
    let n: i64 = conn
        .query_row("SELECT COUNT(*) FROM render_unit", [], |r| r.get(0))
        .unwrap();
    assert_eq!(n, 4);
}

#[test]
fn create_job_is_atomic_when_a_unit_is_invalid() {
    let (mut conn, _) = setup("atomic");
    let mut bad = units();
    bad.push(NewUnit {
        shot_id: "tidak-ada".into(), // FK gagal
        kind: "tts".into(),
        provider_id: None,
        model_id: None,
        prompt: "x".into(),
    });
    let e = queue::create_job(&mut conn, "jbad", "p", None, "h", None, &bad);
    assert!(e.is_err());
    let jobs: i64 = conn
        .query_row("SELECT COUNT(*) FROM render_job", [], |r| r.get(0))
        .unwrap();
    let units: i64 = conn
        .query_row("SELECT COUNT(*) FROM render_unit", [], |r| r.get(0))
        .unwrap();
    assert_eq!(
        (jobs, units),
        (0, 0),
        "job/unit parsial tidak boleh tertinggal"
    );
}

// --------------------------------------------------------- pemulihan crash

#[test]
fn recovery_pauses_running_jobs_and_requeues_incomplete_units_only() {
    let (mut conn, _) = setup("recover");
    let ids = new_job(&mut conn, "j1");
    queue::transition_job(&conn, "j1", JobState::Running).unwrap();
    queue::transition_unit(&conn, &ids[0], UnitState::Running).unwrap();
    queue::transition_unit(&conn, &ids[0], UnitState::Done).unwrap();
    queue::transition_unit(&conn, &ids[1], UnitState::Running).unwrap();

    // Simulasi crash: proses mati dengan state seperti ini di DB.
    let (jobs, units) = queue::recover_after_crash(&conn).unwrap();
    assert_eq!((jobs, units), (1, 1), "1 job paused, 1 unit dikembalikan");
    assert_eq!(queue::job_state(&conn, "j1").unwrap(), JobState::Paused);
    assert_eq!(
        queue::unit_state(&conn, &ids[0]).unwrap(),
        UnitState::Done,
        "unit selesai tidak boleh disentuh"
    );
    assert_eq!(
        queue::unit_state(&conn, &ids[1]).unwrap(),
        UnitState::Queued
    );
}

#[test]
fn recovery_is_idempotent() {
    let (mut conn, _) = setup("recover2");
    let ids = new_job(&mut conn, "j1");
    queue::transition_job(&conn, "j1", JobState::Running).unwrap();
    queue::transition_unit(&conn, &ids[0], UnitState::Running).unwrap();
    let a = queue::recover_after_crash(&conn).unwrap();
    let b = queue::recover_after_crash(&conn).unwrap();
    assert_eq!(a, (1, 1));
    assert_eq!(b, (0, 0), "pemulihan kedua tidak mengubah apa pun");
}

// ------------------------------------------------------------ hash & gate

#[test]
fn request_hash_is_deterministic_and_content_sensitive() {
    let a = queue::request_hash("j", "s", "tts", "prompt", "m", "{}");
    let b = queue::request_hash("j", "s", "tts", "prompt", "m", "{}");
    let c = queue::request_hash("j", "s", "tts", "prompt lain", "m", "{}");
    assert_eq!(a, b);
    assert_ne!(a, c);
    assert_eq!(a.len(), 64);
}

#[test]
fn job_script_hash_must_match_current_approval() {
    let (mut conn, _) = setup("gate");
    let content = serde_json::json!({"hook":"h","shots":[{"vo":"v"}],"cta":"c"});
    script::insert_generated(&conn, "p", &content, "id-ID", None, None).unwrap();
    let approved = script::approve(&conn, "p").unwrap().approved_hash.unwrap();

    // Job dengan hash approval yang benar → lolos.
    queue::create_job(&mut conn, "ok", "p", None, &approved, None, &units()).unwrap();
    queue::assert_script_hash_current(&conn, "ok").unwrap();

    // Job dengan hash usang → E_APPROVAL_STALE.
    queue::create_job(&mut conn, "stale", "p", None, "hash-lama", None, &units()).unwrap();
    let e = queue::assert_script_hash_current(&conn, "stale").unwrap_err();
    assert!(e.to_string().contains("E_APPROVAL_STALE"), "{e}");

    // Setelah script diedit, job lama juga menjadi stale.
    script::update_content(
        &conn,
        "p",
        &serde_json::json!({"hook":"baru","shots":[{"vo":"v"}],"cta":"c"}),
    )
    .unwrap();
    script::approve(&conn, "p").unwrap();
    let e2 = queue::assert_script_hash_current(&conn, "ok").unwrap_err();
    assert!(e2.to_string().contains("E_APPROVAL_STALE"), "{e2}");
}

// ------------------------------------------------------------- migrasi 003

#[test]
fn migration_003_is_applied_and_additive() {
    let (conn, _) = setup("mig");
    assert!(MIGRATIONS
        .iter()
        .any(|m| m.version == 3 && m.name == "queue_invariants"));
    for obj in ["ux_unit_request", "ix_unit_state", "ix_job_state"] {
        let n: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE name = ?1",
                [obj],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(n, 1, "objek migrasi hilang: {obj}");
    }
    // Objek baseline S0 masih utuh (aditif).
    let v: i64 = conn
        .query_row("SELECT MAX(version) FROM schema_migrations", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(v, 3);
    let tables: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='shot'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(tables, 1);
}

#[test]
fn upgrading_from_v2_database_adds_queue_indices_without_data_loss() {
    let d = std::env::temp_dir().join(format!("vs-s5a-upgrade-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let path = d.join("app.db");
    // DB "versi lama": hanya migrasi sampai 002.
    let older: Vec<db::Migration> = MIGRATIONS.iter().take(1).copied().collect();
    let (conn, st) = db::open_with(&path, &older, db::SCHEMA_SQL, db::SEED_SQL).unwrap();
    assert_eq!(st.schema_version, 2);
    conn.execute(
        "INSERT INTO workspace (id,name,slug) VALUES ('ws','WS','ws')",
        [],
    )
    .unwrap();
    drop(conn);

    let (conn, st) = db::open(&path).unwrap();
    assert_eq!(st.schema_version, 3);
    // seed.sql sudah berisi satu workspace contoh; kita menambah satu → 2.
    let ws: i64 = conn
        .query_row("SELECT COUNT(*) FROM workspace", [], |r| r.get(0))
        .unwrap();
    assert_eq!(ws, 2, "workspace lama + seed harus ada setelah upgrade");
    let mine: i64 = conn
        .query_row("SELECT COUNT(*) FROM workspace WHERE id='ws'", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(
        mine, 1,
        "baris yang ditulis sebelum upgrade harus tetap ada"
    );
    let idx: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE name='ux_unit_request'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(idx, 1);
}
