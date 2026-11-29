//! Uji S5-C: kebijakan retry & backoff.
//!
//! Semua uji deterministik: jitter dipatok, tidak ada `sleep`, dan state
//! diperiksa di DB nyata (skema S0).

use media_core::db;
use media_core::provider::ProviderError;
use media_core::queue::{self, JobState, NewUnit};
use media_core::retry::{
    self, FixedJitter, RetryDecision, MAX_ATTEMPTS, MAX_BACKOFF_SECS, MAX_JITTER_MS,
};
use std::time::Duration;

fn setup(tag: &str) -> rusqlite::Connection {
    let d = std::env::temp_dir().join(format!("vs-s5c-{tag}-{}", std::process::id()));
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
        "INSERT INTO shot (id,project_id,order_index,role,target_duration_ms,asset_kind) VALUES ('s0','p',0,'hook',3000,'video');",
    )
    .unwrap();
    conn
}

fn unit(conn: &mut rusqlite::Connection, job: &str) -> String {
    queue::create_job(
        conn,
        job,
        "p",
        None,
        "h",
        None,
        &[NewUnit {
            shot_id: "s0".into(),
            kind: "tts".into(),
            provider_id: None,
            model_id: None,
            prompt: "x".into(),
        }],
    )
    .unwrap()
    .remove(0)
}

fn fail_unit(conn: &rusqlite::Connection, unit_id: &str) {
    queue::transition_unit(conn, unit_id, queue::UnitState::Running).unwrap();
    queue::transition_unit(conn, unit_id, queue::UnitState::Failed).unwrap();
}

// ---------------------------------------------------------------- backoff

#[test]
fn backoff_follows_documented_curve() {
    // min(60, 1 * 2^attempts) + jitter(0..500ms)
    let j = FixedJitter(0);
    assert_eq!(retry::backoff(0, &j), Duration::from_secs(1));
    assert_eq!(retry::backoff(1, &j), Duration::from_secs(2));
    assert_eq!(retry::backoff(2, &j), Duration::from_secs(4));
    assert_eq!(retry::backoff(3, &j), Duration::from_secs(8));
    assert_eq!(retry::backoff(4, &j), Duration::from_secs(16));
    assert_eq!(retry::backoff(5, &j), Duration::from_secs(32));
    assert_eq!(
        retry::backoff(6, &j),
        Duration::from_secs(MAX_BACKOFF_SECS),
        "dibatasi 60 detik"
    );
    assert_eq!(
        retry::backoff(50, &j),
        Duration::from_secs(MAX_BACKOFF_SECS),
        "tidak overflow"
    );
}

#[test]
fn jitter_adds_at_most_500ms() {
    for ms in [0u64, 1, 250, 499, 500] {
        let d = retry::backoff(2, &FixedJitter(ms));
        assert_eq!(d, Duration::from_millis(4000 + ms));
    }
    // Jitter di luar batas dipotong (bukan menambah tak terbatas).
    assert_eq!(
        retry::backoff(0, &FixedJitter(10_000)),
        Duration::from_millis(1000 + MAX_JITTER_MS)
    );
}

// ----------------------------------------------------------- klasifikasi

#[test]
fn retryable_errors_retry_with_incrementing_delay() {
    let j = FixedJitter(0);
    for attempts in 0..MAX_ATTEMPTS {
        match retry::decide(&ProviderError::Retryable, attempts, &j) {
            RetryDecision::Retry {
                delay,
                counts_as_attempt,
            } => {
                assert!(counts_as_attempt, "5xx harus menambah attempts");
                assert_eq!(delay, retry::backoff(attempts, &j));
            }
            other => panic!("attempts={attempts} → {other:?}"),
        }
    }
}

#[test]
fn retry_gives_up_after_five_attempts() {
    let j = FixedJitter(0);
    for attempts in [MAX_ATTEMPTS, MAX_ATTEMPTS + 1, 99] {
        match retry::decide(&ProviderError::Retryable, attempts, &j) {
            RetryDecision::GiveUp { reason } => assert!(reason.contains("percobaan"), "{reason}"),
            other => panic!("attempts={attempts} harus give up, dapat {other:?}"),
        }
    }
}

#[test]
fn rate_limit_does_not_count_as_attempt_and_honours_retry_after() {
    let j = FixedJitter(0);
    match retry::decide(
        &ProviderError::RateLimited {
            retry_after_s: Some(12),
        },
        0,
        &j,
    ) {
        RetryDecision::Retry {
            delay,
            counts_as_attempt,
        } => {
            assert!(!counts_as_attempt, "429 bukan kesalahan unit");
            assert_eq!(delay, Duration::from_secs(12));
        }
        other => panic!("{other:?}"),
    }
    // Tanpa Retry-After → pakai backoff eksponensial.
    match retry::decide(
        &ProviderError::RateLimited {
            retry_after_s: None,
        },
        3,
        &j,
    ) {
        RetryDecision::Retry {
            delay,
            counts_as_attempt,
        } => {
            assert!(!counts_as_attempt);
            assert_eq!(delay, Duration::from_secs(8));
        }
        other => panic!("{other:?}"),
    }
    // Retry-After raksasa dipotong ke batas.
    match retry::decide(
        &ProviderError::RateLimited {
            retry_after_s: Some(9999),
        },
        0,
        &j,
    ) {
        RetryDecision::Retry { delay, .. } => {
            assert_eq!(delay, Duration::from_secs(MAX_BACKOFF_SECS))
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn permanent_errors_never_retry() {
    let j = FixedJitter(0);
    for err in [
        ProviderError::AuthFailed,
        ProviderError::InvalidRequest("bad param".into()),
        ProviderError::Fatal("gone".into()),
    ] {
        for attempts in [0, 3, 10] {
            match retry::decide(&err, attempts, &j) {
                RetryDecision::GiveUp { .. } => {}
                other => panic!("{err:?} attempts={attempts} harus give up, dapat {other:?}"),
            }
        }
    }
}

// -------------------------------------------------------- penerapan ke DB

#[test]
fn retryable_failure_increments_attempts_and_requeues() {
    let mut conn = setup("apply");
    let id = unit(&mut conn, "j1");
    fail_unit(&conn, &id);
    let a0 = retry::attempts_of(&conn, &id).unwrap();
    assert_eq!((a0.attempts, a0.state.as_str()), (0, "failed"));

    let d = retry::decide(&ProviderError::Retryable, 0, &FixedJitter(0));
    let delay = retry::apply(&conn, &id, &d, "503").unwrap();
    assert_eq!(delay, Some(Duration::from_secs(1)));
    let a1 = retry::attempts_of(&conn, &id).unwrap();
    assert_eq!((a1.attempts, a1.state.as_str()), (1, "queued"));
}

#[test]
fn rate_limit_requeues_without_incrementing_attempts() {
    let mut conn = setup("ratelimit");
    let id = unit(&mut conn, "j1");
    fail_unit(&conn, &id);
    let d = retry::decide(
        &ProviderError::RateLimited {
            retry_after_s: Some(5),
        },
        0,
        &FixedJitter(0),
    );
    retry::apply(&conn, &id, &d, "429").unwrap();
    let a = retry::attempts_of(&conn, &id).unwrap();
    assert_eq!(
        (a.attempts, a.state.as_str()),
        (0, "queued"),
        "429 tidak menambah attempts"
    );
}

#[test]
fn attempts_exhaust_to_failed_job_with_reason() {
    let mut conn = setup("exhaust");
    let id = unit(&mut conn, "j1");
    queue::transition_job(&conn, "j1", JobState::Running).unwrap();
    // 5 kali gagal beruntun, attempts naik tiap kali.
    for expect in 1..=MAX_ATTEMPTS {
        fail_unit(&conn, &id);
        let d = retry::decide(&ProviderError::Retryable, expect - 1, &FixedJitter(0));
        retry::apply(&conn, &id, &d, "503").unwrap();
        assert_eq!(retry::attempts_of(&conn, &id).unwrap().attempts, expect);
    }
    // Percobaan ke-6 → give up.
    fail_unit(&conn, &id);
    let d = retry::decide(&ProviderError::Retryable, MAX_ATTEMPTS, &FixedJitter(0));
    assert!(matches!(d, RetryDecision::GiveUp { .. }));
    assert_eq!(
        retry::apply(&conn, &id, &d, "melewati 5 percobaan").unwrap(),
        None
    );
    assert_eq!(
        queue::unit_state(&conn, &id).unwrap(),
        queue::UnitState::Failed
    );
    assert_eq!(queue::job_state(&conn, "j1").unwrap(), JobState::Failed);
    let msg: Option<String> = conn
        .query_row(
            "SELECT error_message FROM render_job WHERE id='j1'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert!(msg.unwrap_or_default().contains("percobaan"));
}

#[test]
fn auth_failure_fails_job_immediately_without_retry() {
    let mut conn = setup("auth");
    let id = unit(&mut conn, "j1");
    queue::transition_job(&conn, "j1", JobState::Running).unwrap();
    fail_unit(&conn, &id);
    let d = retry::decide(&ProviderError::AuthFailed, 0, &FixedJitter(0));
    assert_eq!(retry::apply(&conn, &id, &d, "401").unwrap(), None);
    assert_eq!(queue::job_state(&conn, "j1").unwrap(), JobState::Failed);
    let msg: String = conn
        .query_row(
            "SELECT error_message FROM render_job WHERE id='j1'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert!(msg.contains("kredensial"), "{msg}");
    // Tidak ada attempts yang bertambah.
    assert_eq!(retry::attempts_of(&conn, &id).unwrap().attempts, 0);
}

#[test]
fn requeue_of_unit_not_in_failed_state_is_reported() {
    let mut conn = setup("wrongstate");
    let id = unit(&mut conn, "j1");
    // Unit masih queued: meng-"retry" di sini adalah bug pemanggil.
    let d = RetryDecision::Retry {
        delay: Duration::from_secs(1),
        counts_as_attempt: true,
    };
    let e = retry::apply(&conn, &id, &d, "x").unwrap_err();
    assert!(
        e.to_string().contains("tidak bisa dijadwalkan ulang"),
        "{e}"
    );
}

#[test]
fn pending_retries_counts_only_requeued_units() {
    let mut conn = setup("pending");
    let id = unit(&mut conn, "j1");
    assert_eq!(retry::pending_retries(&conn, "j1").unwrap(), 0);
    fail_unit(&conn, &id);
    let d = retry::decide(&ProviderError::Retryable, 0, &FixedJitter(0));
    retry::apply(&conn, &id, &d, "503").unwrap();
    assert_eq!(retry::pending_retries(&conn, "j1").unwrap(), 1);
}

#[test]
fn unknown_unit_is_reported() {
    let conn = setup("unknown");
    let e = retry::attempts_of(&conn, "tidak-ada").unwrap_err();
    assert!(e.to_string().contains("tidak ditemukan"), "{e}");
}

#[test]
fn deterministic_retry_sequence_is_reproducible() {
    // Simulasi penuh: 5 kegagalan 5xx, 1× 429 di tengah. Urutan delay harus
    // sama pada dua eksekusi (tidak ada randomness di luar jitter yang dipatok).
    fn run() -> Vec<u64> {
        let mut conn = setup(&format!("seq-{}", line!()));
        let id = unit(&mut conn, "j1");
        let j = FixedJitter(250);
        let mut delays = Vec::new();
        let mut attempts = 0;
        for ev in [
            ProviderError::Retryable,
            ProviderError::Retryable,
            ProviderError::RateLimited {
                retry_after_s: None,
            },
            ProviderError::Retryable,
            ProviderError::Retryable,
        ] {
            fail_unit(&conn, &id);
            let d = retry::decide(&ev, attempts, &j);
            if let Some(delay) = retry::apply(&conn, &id, &d, "x").unwrap() {
                delays.push(delay.as_millis() as u64);
            }
            attempts = retry::attempts_of(&conn, &id).unwrap().attempts;
        }
        delays.push(attempts as u64);
        delays
    }
    assert_eq!(run(), run());
    let seq = run();
    // 5xx(0)=1000+250, 5xx(1)=2000+250, 429(2)=4000+250, 5xx(2)=4000+250? attempts tetap 2
    assert_eq!(seq, vec![1250, 2250, 4250, 4250, 8250, 4]);
}

// --------------------------------------------- integrasi retry ↔ scheduler

use media_core::provider::ProviderError as PE;
use media_core::render_queue::{self, FallibleExecutor, RunControl, UnitOutcome, UnitRef};
use std::collections::VecDeque;

/// Eksekutor yang gagal sesuai skrip lalu melaporkan kesalahannya.
struct ScriptedExec {
    script: VecDeque<Result<(), PE>>,
    last: Option<PE>,
    runs: usize,
}

impl render_queue::UnitExecutor for ScriptedExec {
    fn run(&mut self, _u: &UnitRef) -> UnitOutcome {
        self.runs += 1;
        match self.script.pop_front().unwrap_or(Ok(())) {
            Ok(()) => {
                self.last = None;
                UnitOutcome::Done {
                    output_asset_id: None,
                    cost_usd: 0.0,
                }
            }
            Err(e) => {
                self.last = Some(e);
                UnitOutcome::Retryable("provider".into())
            }
        }
    }
}

impl FallibleExecutor for ScriptedExec {
    fn last_error(&self) -> Option<PE> {
        self.last.clone()
    }
}

fn run_with<S: FallibleExecutor>(
    conn: &mut rusqlite::Connection,
    job: &str,
    exec: &mut S,
) -> (media_core::queue::JobState, Vec<u64>) {
    let mut waits = Vec::new();
    let mut sleeper = |d: std::time::Duration| waits.push(d.as_millis() as u64);
    let st = render_queue::run_job_with_retry(
        conn,
        job,
        exec,
        &RunControl::default(),
        &FixedJitter(0),
        &mut sleeper,
    )
    .unwrap();
    (st, waits)
}

#[test]
fn transient_failure_is_retried_then_job_completes() {
    let mut conn = setup("glue1");
    let id = unit(&mut conn, "j1");
    let mut exec = ScriptedExec {
        script: VecDeque::from([Err(PE::Retryable), Ok(())]),
        last: None,
        runs: 0,
    };
    let (st, waits) = run_with(&mut conn, "j1", &mut exec);
    assert_eq!(st, JobState::Completed, "retry berhasil → job selesai");
    assert_eq!(exec.runs, 2, "unit dijalankan ulang sekali");
    assert_eq!(waits, vec![1000], "menunggu backoff 1 detik sebelum retry");
    assert_eq!(retry::attempts_of(&conn, &id).unwrap().attempts, 1);
    assert_eq!(
        queue::unit_state(&conn, &id).unwrap(),
        queue::UnitState::Done
    );
}

#[test]
fn auth_failure_does_not_retry_through_scheduler() {
    let mut conn = setup("glue2");
    unit(&mut conn, "j1");
    let mut exec = ScriptedExec {
        script: VecDeque::from([Err(PE::AuthFailed)]),
        last: None,
        runs: 0,
    };
    let (st, waits) = run_with(&mut conn, "j1", &mut exec);
    assert_eq!(st, JobState::Failed);
    assert_eq!(exec.runs, 1, "401 tidak diulang");
    assert!(waits.is_empty(), "tidak ada penantian");
}

#[test]
fn rate_limit_retries_without_burning_attempts() {
    let mut conn = setup("glue3");
    // Unit kedua kena 429 lalu sukses.
    conn.execute(
        "INSERT INTO shot (id,project_id,order_index,role,target_duration_ms,asset_kind) VALUES ('s1','p',1,'product',3000,'video')",
        [],
    )
    .unwrap();
    queue::create_job(
        &mut conn,
        "j1",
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
    let mut exec = ScriptedExec {
        script: VecDeque::from([
            Ok(()),
            Err(PE::RateLimited {
                retry_after_s: Some(7),
            }),
            Ok(()),
        ]),
        last: None,
        runs: 0,
    };
    let (st, waits) = run_with(&mut conn, "j1", &mut exec);
    assert_eq!(st, JobState::Completed);
    assert_eq!(exec.runs, 3);
    assert_eq!(waits, vec![7000], "menghormati Retry-After");
    let total_attempts: i64 = conn
        .query_row("SELECT SUM(attempts) FROM render_unit", [], |r| r.get(0))
        .unwrap();
    assert_eq!(total_attempts, 0, "429 tidak menambah attempts");
}

#[test]
fn persistent_transient_error_gives_up_after_five_attempts() {
    let mut conn = setup("glue4");
    let id = unit(&mut conn, "j1");
    let mut exec = ScriptedExec {
        script: VecDeque::from(vec![Err(PE::Retryable); 20]),
        last: None,
        runs: 0,
    };
    let (st, waits) = run_with(&mut conn, "j1", &mut exec);
    assert_eq!(st, JobState::Failed);
    assert_eq!(exec.runs, 6, "1 percobaan awal + 5 retry");
    assert_eq!(
        retry::attempts_of(&conn, &id).unwrap().attempts,
        MAX_ATTEMPTS
    );
    assert_eq!(waits, vec![1000, 2000, 4000, 8000, 16000]);
}
