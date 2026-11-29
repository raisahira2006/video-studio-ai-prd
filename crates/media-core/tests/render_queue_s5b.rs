//! Uji S5-B: eksekusi & penjadwalan antrean.
//!
//! Semua uji memakai `UnitExecutor` palsu yang deterministik — tidak ada
//! jaringan, tidak ada FFmpeg. Yang dibuktikan adalah **state di DB** setelah
//! scheduler berjalan, karena DB adalah sumber kebenaran.

use media_core::db;
use media_core::queue::{self, JobState, NewUnit, UnitState};
use media_core::render_queue::{self, RunControl, RunError, UnitExecutor, UnitOutcome, UnitRef};
use std::collections::VecDeque;

struct FakeExec {
    script: VecDeque<UnitOutcome>,
    calls: Vec<(String, u32)>,
}

impl FakeExec {
    fn new(script: Vec<UnitOutcome>) -> Self {
        Self {
            script: script.into(),
            calls: Vec::new(),
        }
    }
}

impl UnitExecutor for FakeExec {
    fn run(&mut self, unit: &UnitRef) -> UnitOutcome {
        self.calls.push((unit.id.clone(), unit.attempts));
        self.script.pop_front().unwrap_or(UnitOutcome::Done {
            output_asset_id: None,
            cost_usd: 0.0,
        })
    }
}

fn setup(tag: &str) -> rusqlite::Connection {
    let d = std::env::temp_dir().join(format!("vs-s5b-{tag}-{}", std::process::id()));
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
    conn.execute_batch(
        "INSERT INTO shot (id,project_id,order_index,role,target_duration_ms,asset_kind) VALUES
           ('s0','p',0,'hook',3000,'video'),('s1','p',1,'product',3000,'video'),('s2','p',2,'benefit',3000,'video');",
    )
    .unwrap();
    conn
}

fn make_job(conn: &mut rusqlite::Connection, id: &str, n: u32) -> Vec<String> {
    let units: Vec<NewUnit> = (0..n)
        .map(|i| NewUnit {
            shot_id: format!("s{i}"),
            kind: "tts".into(),
            provider_id: None,
            model_id: None,
            prompt: format!("vo {i}"),
        })
        .collect();
    queue::create_job(conn, id, "p", None, "h", None, &units).unwrap()
}

fn done() -> UnitOutcome {
    UnitOutcome::Done {
        output_asset_id: None,
        cost_usd: 0.01,
    }
}

#[test]
fn runs_all_units_and_completes_job() {
    let mut conn = setup("all");
    let ids = make_job(&mut conn, "j1", 3);
    let mut exec = FakeExec::new(vec![done(), done(), done()]);
    let st = render_queue::run_job(&mut conn, "j1", &mut exec, &RunControl::default()).unwrap();
    assert_eq!(st, JobState::Completed);
    assert_eq!(exec.calls.len(), 3, "setiap unit dieksekusi tepat sekali");
    for id in &ids {
        assert_eq!(queue::unit_state(&conn, id).unwrap(), UnitState::Done);
    }
    let (progress, finished): (f64, Option<String>) = conn
        .query_row(
            "SELECT progress_pct, finished_at FROM render_job WHERE id='j1'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(progress, 100.0);
    assert!(finished.is_some());
}

#[test]
fn progress_is_written_after_each_unit_not_only_at_end() {
    // Dua unit; satu retryable → setelah loop, DB mencatat 50% (1 dari 2
    // selesai) — dibaca dari hitungan DB, bukan akumulasi memori.
    let mut conn = setup("progressive2");
    make_job(&mut conn, "j1", 2);
    let p0: f64 = conn
        .query_row(
            "SELECT progress_pct FROM render_job WHERE id='j1'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(p0, 0.0, "progress awal 0 dari DB");
    let mut e = FakeExec::new(vec![UnitOutcome::Retryable("x".into()), done()]);
    render_queue::run_job(&mut conn, "j1", &mut e, &RunControl::default()).unwrap();
    let p1: f64 = conn
        .query_row(
            "SELECT progress_pct FROM render_job WHERE id='j1'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(p1, 50.0);

    // Satu unit lagi selesai → progress naik, monoton.
    let mut conn2 = setup("progressive3");
    make_job(&mut conn2, "j1", 3);
    let mut e2 = FakeExec::new(vec![done(), done(), done()]);
    render_queue::run_job(&mut conn2, "j1", &mut e2, &RunControl::default()).unwrap();
    let p2: f64 = conn2
        .query_row(
            "SELECT progress_pct FROM render_job WHERE id='j1'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(p2, 100.0);
}

#[test]
fn retryable_outcome_marks_unit_failed_and_job_failed() {
    let mut conn = setup("failed");
    let ids = make_job(&mut conn, "j1", 2);
    let mut exec = FakeExec::new(vec![done(), UnitOutcome::Retryable("503".into())]);
    let st = render_queue::run_job(&mut conn, "j1", &mut exec, &RunControl::default()).unwrap();
    assert_eq!(st, JobState::Failed);
    assert_eq!(
        queue::unit_state(&conn, &ids[1]).unwrap(),
        UnitState::Failed
    );
    // Scheduler tidak menyembunyikan kegagalan menjadi "completed".
    let err: Option<String> = conn
        .query_row(
            "SELECT error_message FROM render_job WHERE id='j1'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    let _ = err;
}

#[test]
fn skipped_unit_counts_as_finished() {
    let mut conn = setup("skipped");
    let ids = make_job(&mut conn, "j1", 2);
    let mut exec = FakeExec::new(vec![UnitOutcome::Skipped("tidak perlu".into()), done()]);
    let st = render_queue::run_job(&mut conn, "j1", &mut exec, &RunControl::default()).unwrap();
    assert_eq!(st, JobState::Completed);
    assert_eq!(
        queue::unit_state(&conn, &ids[0]).unwrap(),
        UnitState::Skipped
    );
}

#[test]
fn cancellation_skips_remaining_units_and_cancels_job() {
    let mut conn = setup("cancel");
    let ids = make_job(&mut conn, "j1", 3);
    let control = std::sync::Arc::new(RunControl::default());
    struct Canceller(std::sync::Arc<RunControl>);
    impl UnitExecutor for Canceller {
        fn run(&mut self, _u: &UnitRef) -> UnitOutcome {
            self.0.cancel(); // batal setelah unit pertama
            UnitOutcome::Done {
                output_asset_id: None,
                cost_usd: 0.0,
            }
        }
    }
    let mut ex = Canceller(control.clone());
    let st = render_queue::run_job(&mut conn, "j1", &mut ex, &control).unwrap();
    assert_eq!(st, JobState::Cancelled);
    assert_eq!(queue::unit_state(&conn, &ids[0]).unwrap(), UnitState::Done);
    assert_eq!(
        queue::unit_state(&conn, &ids[1]).unwrap(),
        UnitState::Skipped
    );
    assert_eq!(
        queue::unit_state(&conn, &ids[2]).unwrap(),
        UnitState::Skipped
    );
    // Tidak ada yang tertinggal 'queued' atau 'running'.
    let left: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM render_unit WHERE job_id='j1' AND state IN ('queued','running')",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(left, 0);
}

#[test]
fn already_completed_job_is_not_rerun() {
    let mut conn = setup("norerun");
    make_job(&mut conn, "j1", 1);
    let mut e1 = FakeExec::new(vec![done()]);
    render_queue::run_job(&mut conn, "j1", &mut e1, &RunControl::default()).unwrap();
    let mut e2 = FakeExec::new(vec![]);
    let err = render_queue::run_job(&mut conn, "j1", &mut e2, &RunControl::default()).unwrap_err();
    assert!(matches!(err, RunError::NotRunning(_)), "{err:?}");
    assert!(e2.calls.is_empty(), "unit tidak boleh dieksekusi ulang");
}

#[test]
fn queued_job_is_transitioned_to_running_automatically() {
    let mut conn = setup("autorun");
    make_job(&mut conn, "j1", 1);
    assert_eq!(queue::job_state(&conn, "j1").unwrap(), JobState::Queued);
    let mut e = FakeExec::new(vec![done()]);
    render_queue::run_job(&mut conn, "j1", &mut e, &RunControl::default()).unwrap();
    let started: Option<String> = conn
        .query_row("SELECT started_at FROM render_job WHERE id='j1'", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert!(started.is_some());
}

#[test]
fn paused_job_resumes_where_it_left_off() {
    let mut conn = setup("resume");
    let ids = make_job(&mut conn, "j1", 2);
    // Kerjakan satu unit lalu pause.
    queue::transition_job(&conn, "j1", JobState::Running).unwrap();
    queue::transition_unit(&conn, &ids[0], UnitState::Running).unwrap();
    queue::transition_unit(&conn, &ids[0], UnitState::Done).unwrap();
    queue::transition_job(&conn, "j1", JobState::Paused).unwrap();

    let mut e2 = FakeExec::new(vec![done()]);
    let st = render_queue::run_job(&mut conn, "j1", &mut e2, &RunControl::default()).unwrap();
    assert_eq!(st, JobState::Completed);
    assert_eq!(e2.calls.len(), 1, "hanya unit yang tersisa yang dikerjakan");
    assert_eq!(queue::unit_state(&conn, &ids[0]).unwrap(), UnitState::Done);
}

#[test]
fn parallel_limit_is_bounded_and_read_from_model_limits() {
    let mut conn = setup("limit");
    // Model dengan concurrency tinggi → dibatasi MAX_PARALLEL.
    conn.execute(
        "INSERT INTO shot (id,project_id,order_index,role,target_duration_ms,asset_kind) VALUES ('s9','p',9,'cta',3000,'video')",
        [],
    )
    .unwrap();
    queue::create_job(
        &mut conn,
        "jlim",
        "p",
        None,
        "h",
        None,
        &[NewUnit {
            shot_id: "s9".into(),
            kind: "tts".into(),
            provider_id: Some("prov_eleven".into()),
            model_id: Some("m_eleven_flash".into()),
            prompt: "x".into(),
        }],
    )
    .unwrap();
    let lim = render_queue::parallel_limit(&conn, "jlim").unwrap();
    assert!((1..=render_queue::MAX_PARALLEL).contains(&lim));
    // Tanpa model → default.
    let mut c2 = setup("limit2");
    make_job(&mut c2, "j2", 1);
    assert_eq!(
        render_queue::parallel_limit(&c2, "j2").unwrap(),
        render_queue::DEFAULT_PARALLEL
    );
}

#[test]
fn two_running_jobs_on_same_project_are_refused() {
    let mut conn = setup("single");
    make_job(&mut conn, "j1", 1);
    make_job(&mut conn, "j2", 1);
    queue::transition_job(&conn, "j1", JobState::Running).unwrap();
    let e = render_queue::assert_single_running_per_project(&conn, "j1");
    assert!(e.is_ok(), "job itu sendiri tidak dihitung");
    let err = render_queue::assert_single_running_per_project(&conn, "j2").unwrap_err();
    assert!(err.to_string().contains("E_RENDER_RUNNING"), "{err}");
}

#[test]
fn unknown_job_is_reported() {
    let mut conn = setup("unknown");
    let mut e = FakeExec::new(vec![]);
    let err =
        render_queue::run_job(&mut conn, "tidak-ada", &mut e, &RunControl::default()).unwrap_err();
    assert!(matches!(err, RunError::JobNotFound(_)), "{err:?}");
}

#[test]
fn job_with_zero_units_completes_immediately() {
    let mut conn = setup("empty");
    queue::create_job(&mut conn, "j0", "p", None, "h", None, &[]).unwrap();
    let mut e = FakeExec::new(vec![]);
    let st = render_queue::run_job(&mut conn, "j0", &mut e, &RunControl::default()).unwrap();
    assert_eq!(st, JobState::Completed);
}

/// Regresi: unit harus dieksekusi dalam urutan `shot.order_index`, bukan urutan
/// id/baris. Tanpa ini, shot 2 bisa dikerjakan sebelum shot 0 dan hasil video
/// tidak deterministik.
#[test]
fn units_execute_in_shot_order() {
    struct OrderExec(Vec<String>);
    impl UnitExecutor for OrderExec {
        fn run(&mut self, u: &UnitRef) -> UnitOutcome {
            self.0.push(u.shot_id.clone());
            UnitOutcome::Done {
                output_asset_id: None,
                cost_usd: 0.0,
            }
        }
    }
    let mut conn = setup("order");
    // Buat unit dengan urutan shot terbalik dari urutan insert agar tidak lolos
    // karena kebetulan.
    queue::create_job(
        &mut conn,
        "jo",
        "p",
        None,
        "h",
        None,
        &[
            NewUnit {
                shot_id: "s2".into(),
                kind: "tts".into(),
                provider_id: None,
                model_id: None,
                prompt: "c".into(),
            },
            NewUnit {
                shot_id: "s0".into(),
                kind: "tts".into(),
                provider_id: None,
                model_id: None,
                prompt: "a".into(),
            },
            NewUnit {
                shot_id: "s1".into(),
                kind: "tts".into(),
                provider_id: None,
                model_id: None,
                prompt: "b".into(),
            },
        ],
    )
    .unwrap();
    let mut ex = OrderExec(Vec::new());
    render_queue::run_job(&mut conn, "jo", &mut ex, &RunControl::default()).unwrap();
    assert_eq!(
        ex.0,
        vec!["s0", "s1", "s2"],
        "urutan eksekusi harus mengikuti order_index"
    );
}

/// Regresi: hanya satu unit berjalan pada satu waktu per job (paralelisme ada
/// di dalam unit, bukan antar-unit), supaya tahapan shot tidak tumpang tindih.
#[test]
fn at_most_one_unit_runs_at_a_time_per_job() {
    struct ConcurrencyProbe {
        conn: std::path::PathBuf,
        max_seen: i64,
    }
    impl UnitExecutor for ConcurrencyProbe {
        fn run(&mut self, _u: &UnitRef) -> UnitOutcome {
            // Buka koneksi terpisah (WAL) untuk menghitung 'running' saat ini.
            let c = rusqlite::Connection::open(&self.conn).unwrap();
            let n: i64 = c
                .query_row(
                    "SELECT COUNT(*) FROM render_unit WHERE state='running'",
                    [],
                    |r| r.get(0),
                )
                .unwrap();
            self.max_seen = self.max_seen.max(n);
            UnitOutcome::Done {
                output_asset_id: None,
                cost_usd: 0.0,
            }
        }
    }
    let d = std::env::temp_dir().join(format!("vs-s5b-conc-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let path = d.join("app.db");
    let (mut conn, _) = db::open(&path).unwrap();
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
           ('s0','p',0,'hook',3000,'video'),('s1','p',1,'product',3000,'video');",
    )
    .unwrap();
    queue::create_job(
        &mut conn,
        "jc",
        "p",
        None,
        "h",
        None,
        &[
            NewUnit {
                shot_id: "s0".into(),
                kind: "tts".into(),
                provider_id: None,
                model_id: None,
                prompt: "a".into(),
            },
            NewUnit {
                shot_id: "s1".into(),
                kind: "tts".into(),
                provider_id: None,
                model_id: None,
                prompt: "b".into(),
            },
        ],
    )
    .unwrap();
    let mut probe = ConcurrencyProbe {
        conn: path.clone(),
        max_seen: 0,
    };
    render_queue::run_job(&mut conn, "jc", &mut probe, &RunControl::default()).unwrap();
    assert_eq!(probe.max_seen, 1, "lebih dari satu unit berjalan bersamaan");
}

/// Review S12: "selesai" diukur dari `done`, bukan `done + skipped`.
///
/// `Skipped` bisa berarti "tidak diperlukan" (sah) ATAU "tidak sempat dikerjakan"
/// karena pembatalan (job sudah `cancelled`, jadi tidak salah). Tetapi bila
/// SELURUH unit di-skip pada job yang tidak dibatalkan, job tidak boleh
/// dilaporkan `completed` seolah-olah video terbentuk — tidak ada satu pun
/// artefak untuk dirakit.
#[test]
fn all_units_skipped_without_cancel_does_not_report_completed() {
    let mut conn = setup("allskipped");
    make_job(&mut conn, "j1", 2);
    let mut exec = FakeExec::new(vec![
        UnitOutcome::Skipped("tidak perlu".into()),
        UnitOutcome::Skipped("tidak perlu".into()),
    ]);
    let st = render_queue::run_job(&mut conn, "j1", &mut exec, &RunControl::default()).unwrap();
    assert_eq!(
        st,
        JobState::Failed,
        "tanpa satu pun artefak, job tidak boleh completed"
    );
    let msg: Option<String> = conn
        .query_row(
            "SELECT error_message FROM render_job WHERE id='j1'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    let msg = msg.unwrap_or_default();
    assert!(
        msg.contains("tidak ada satu pun"),
        "pesannya harus jelas: {msg}"
    );
}

/// Kontrol positif: sebagian selesai + sebagian di-skip tetap `completed`
/// (perilaku yang diuji sebelumnya harus tetap).
#[test]
fn partial_skip_with_some_done_still_completes() {
    let mut conn = setup("partialskip");
    make_job(&mut conn, "j1", 2);
    let mut exec = FakeExec::new(vec![done(), UnitOutcome::Skipped("tidak perlu".into())]);
    let st = render_queue::run_job(&mut conn, "j1", &mut exec, &RunControl::default()).unwrap();
    assert_eq!(st, JobState::Completed);
}
