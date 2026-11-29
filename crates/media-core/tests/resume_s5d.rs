//! Pemulihan setelah interupsi (S5-D) — diuji lewat **proses anak nyata** yang
//! di-kill `SIGKILL` di tengah pengerjaan unit.
//!
//! Batas uji ini sengaja ditaruh di level proses: pemeriksaan "pemulihan setelah
//! crash" yang hanya mensimulasikan state di memori tidak membuktikan apa pun
//! tentang data yang benar-benar tertulis ke disk saat proses mati.
//!
//! Alur:
//! 1. Proses anak membuka DB, membuat job 3 unit, lalu mengerjakan unit dengan
//!    eksekutor lambat yang menandai dirinya di stdout sebelum tidur.
//! 2. Proses induk menunggu tanda itu (bukti unit benar-benar `running` dan
//!    tercatat), lalu `SIGKILL` — tanpa penutupan rapi, tanpa commit akhir.
//! 3. Induk membuka DB yang sama dan menjalankan `recover_after_crash`, lalu
//!    melanjutkan job. Yang diperiksa: unit `done` utuh, unit yang terputus
//!    diulang, tidak ada duplikasi, hasil akhir identik dengan eksekusi tanpa
//!    interupsi.

use media_core::db;
use media_core::queue::{self, JobState, NewUnit, UnitState};
use media_core::render_queue::{self, RunControl, UnitExecutor, UnitOutcome, UnitRef};
use std::io::{Read, Write};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

const CHILD_ENV: &str = "VS_S5D_CHILD_DB";
const CHILD_MARKER: &str = "UNIT_RUNNING";
const PER_UNIT_MS: u64 = 400;

/// Proses anak: mengerjakan job lalu tidur di tiap unit sampai dibunuh.
fn child_body(path: &str) {
    let (mut conn, _) = db::open(std::path::Path::new(path)).unwrap();
    conn.execute(
        "INSERT OR IGNORE INTO workspace (id,name,slug) VALUES ('ws','WS','ws')",
        [],
    )
    .unwrap();
    conn.execute(
        "INSERT OR IGNORE INTO project (id,workspace_id,title,category_id) VALUES ('p','ws','P','short')",
        [],
    )
    .unwrap();
    for (i, shot) in ["s0", "s1", "s2"].iter().enumerate() {
        conn.execute(
            "INSERT OR IGNORE INTO shot (id,project_id,order_index,role,target_duration_ms,asset_kind)
             VALUES (?1,'p',?2,'hook',3000,'video')",
            rusqlite::params![shot, i as i64],
        )
        .unwrap();
    }
    let units: Vec<NewUnit> = ["s0", "s1", "s2"]
        .iter()
        .map(|s| NewUnit {
            shot_id: (*s).into(),
            kind: "tts".into(),
            provider_id: None,
            model_id: None,
            prompt: format!("vo {s}"),
        })
        .collect();
    if queue::job_state(&conn, "jc").is_err() {
        match queue::create_job(&mut conn, "jc", "p", None, "h", None, &units) {
            Ok(_) => {}
            Err(e) => {
                println!("CHILD_ERR create_job: {e}");
                std::io::stdout().flush().unwrap();
                return;
            }
        }
    }

    for shot in ["s0", "s1", "s2"] {
        seed_asset(&conn, &format!("asset-{shot}"));
    }

    struct Slow;
    impl UnitExecutor for Slow {
        fn run(&mut self, u: &UnitRef) -> UnitOutcome {
            // Asset harus sudah ada sebelum dirujuk (FK).
            let c = rusqlite::Connection::open(std::env::var(CHILD_ENV).unwrap()).unwrap();
            seed_asset(&c, &format!("asset-{}", u.shot_id));
            drop(c);
            // Tanda ke induk SETELAH unit ditandai `running` di DB — induk
            // membunuh kita tepat pada momen ini.
            println!("{CHILD_MARKER} {}\n", u.shot_id);
            std::io::stdout().flush().unwrap();
            std::thread::sleep(std::time::Duration::from_millis(PER_UNIT_MS));
            UnitOutcome::Done {
                output_asset_id: Some(format!("asset-{}", u.shot_id)),
                cost_usd: 0.01,
            }
        }
    }
    if let Err(e) = render_queue::run_job(&mut conn, "jc", &mut Slow, &RunControl::default()) {
        println!("CHILD_ERR run_job: {e}");
    }
    println!("CHILD_FINISHED");
}

/// Eksekutor penghitung untuk melanjutkan job di proses induk.
struct Counting {
    ran: Vec<String>,
    counter: &'static AtomicUsize,
}
impl UnitExecutor for Counting {
    fn run(&mut self, u: &UnitRef) -> UnitOutcome {
        self.ran.push(u.shot_id.clone());
        self.counter.fetch_add(1, Ordering::SeqCst);
        UnitOutcome::Done {
            output_asset_id: Some(format!("asset-{}", u.shot_id)),
            cost_usd: 0.01,
        }
    }
}

/// Buat asset sungguhan (FK `render_unit.output_asset_id` mengarah ke `asset`).
fn seed_asset(conn: &rusqlite::Connection, id: &str) {
    conn.execute(
        "INSERT OR IGNORE INTO asset (id, sha256, kind, rel_path, ext, bytes, source_kind)
         VALUES (?1, ?2, 'audio', ?3, 'mp3', 1000, 'tts')",
        rusqlite::params![id, "0".repeat(64), format!("assets/x/{id}.mp3")],
    )
    .unwrap();
}

fn fresh_db(tag: &str) -> (std::path::PathBuf, rusqlite::Connection) {
    let d = std::env::temp_dir().join(format!("vs-s5d-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let path = d.join("app.db");
    let (conn, _) = db::open(&path).unwrap();
    (path, conn)
}

/// Wajib dijalankan sebagai satu-satunya uji di file ini (fork + sinyal).
#[test]
fn kill_9_mid_unit_then_recover_preserves_completed_units() {
    if std::env::var(CHILD_ENV).is_ok() {
        // Mode anak: jalankan badan lalu keluar (normalnya kita dibunuh dulu).
        child_body(&std::env::var(CHILD_ENV).unwrap());
        return;
    }

    let (path, conn) = fresh_db("kill");
    drop(conn);

    // 1. Jalankan anak.
    let exe = std::env::var("CARGO_BIN_EXE_s5d_child").ok();
    let mut cmd = match exe {
        Some(bin) => Command::new(bin),
        None => {
            // Fallback: jalankan uji ini sendiri dalam mode anak.
            let mut c = Command::new(std::env::current_exe().unwrap());
            c.arg("kill_9_mid_unit_then_recover_preserves_completed_units")
                .arg("--exact")
                .arg("--nocapture")
                .arg("--test-threads=1");
            c
        }
    };
    let mut child = cmd
        .env(CHILD_ENV, path.to_str().unwrap())
        .stdout(Stdio::piped())
        .spawn()
        .expect("proses anak harus bisa dijalankan");

    // 2. Tunggu tanda pertama (unit sedang running), lalu bunuh.
    let stdout = child.stdout.take().unwrap();
    let mut reader = std::io::BufReader::new(stdout);
    let mut line = String::new();
    let mut marker_seen = false;
    let mut progress: Vec<f64> = Vec::new();
    loop {
        line.clear();
        use std::io::BufRead;
        if reader.read_line(&mut line).unwrap_or(0) == 0 {
            break;
        }
        if line.trim_start().starts_with(CHILD_MARKER) {
            marker_seen = true;
            // Baca state di disk tepat saat unit running.
            let c = rusqlite::Connection::open(&path).unwrap();
            let running: i64 = c
                .query_row(
                    "SELECT COUNT(*) FROM render_unit WHERE state='running'",
                    [],
                    |r| r.get(0),
                )
                .unwrap();
            progress.push(running as f64);
            break;
        }
    }
    if !marker_seen {
        let mut rest = String::new();
        let _ = reader.read_to_string(&mut rest);
        panic!("anak tidak melaporkan unit running; output: {rest}");
    }
    assert_eq!(
        progress[0], 1.0,
        "tepat satu unit tercatat running saat interupsi"
    );

    child.kill().expect("SIGKILL harus berhasil");
    let status = child.wait().unwrap();
    assert!(
        !status.success(),
        "anak harus mati tidak normal, dapat {status:?}"
    );

    // 3. Buka DB setelah mati paksa.
    let (mut conn, st) = db::open(&path).unwrap();
    assert!(st.integrity_ok, "integritas DB setelah SIGKILL");
    let units_before = queue::unit_counts(&conn, "jc").unwrap();
    // State tepat saat SIGKILL bergantung pada di titik mana sinyal tiba: unit
    // sebelumnya bisa sudah commit `done`. Yang wajib benar: ada tepat satu unit
    // `running` yang tertinggal (bukti pembunuhan di tengah unit) dan totalnya
    // utuh (tidak ada unit hilang/duplikat).
    assert_eq!(
        units_before.running, 1,
        "tepat satu unit tertinggal running di disk"
    );
    assert_eq!(
        units_before.total(),
        3,
        "tidak ada unit hilang setelah kill"
    );
    assert_eq!(units_before.failed, 0);

    // 4. Pemulihan.
    let (jobs, requeued) = queue::recover_after_crash(&conn).unwrap();
    assert_eq!(
        (jobs, requeued),
        (1, 1),
        "1 job paused, 1 unit dikembalikan"
    );
    assert_eq!(queue::job_state(&conn, "jc").unwrap(), JobState::Paused);
    let after = queue::unit_counts(&conn, "jc").unwrap();
    assert_eq!(
        after.running, 0,
        "tidak ada unit tersisa running setelah pemulihan"
    );
    assert_eq!(
        after.queued + after.done,
        3,
        "unit yang belum selesai dikembalikan ke queued"
    );
    assert_eq!(
        after.done, units_before.done,
        "unit done dipertahankan apa adanya"
    );

    // 5. Lanjutkan: ketiga unit dikerjakan, tidak ada yang dobel.
    static RUNS: AtomicUsize = AtomicUsize::new(0);
    let mut exec = Counting {
        ran: Vec::new(),
        counter: &RUNS,
    };
    let final_state =
        render_queue::run_job(&mut conn, "jc", &mut exec, &RunControl::default()).unwrap();
    assert_eq!(final_state, JobState::Completed);
    // Unit yang sudah done sebelum crash tidak diulang; sisanya dikerjakan
    // berurutan menurut `order_index`.
    let expected: Vec<String> = ["s0", "s1", "s2"]
        .iter()
        .skip(units_before.done as usize)
        .map(|s| s.to_string())
        .collect();
    assert_eq!(
        exec.ran, expected,
        "urutan shot tetap terjaga & tanpa duplikasi"
    );
    let done = queue::unit_counts(&conn, "jc").unwrap();
    assert_eq!(done.done, 3);
    assert_eq!(done.total(), 3, "tidak ada unit duplikat");
    let progress: f64 = conn
        .query_row(
            "SELECT progress_pct FROM render_job WHERE id='jc'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(progress, 100.0);
}

/// Skenario kedua: interupsi SETELAH satu unit benar-benar selesai. Unit yang
/// sudah `done` tidak boleh diulang setelah pemulihan.
#[test]
fn completed_units_survive_crash_and_are_not_rerun() {
    let (_path, mut conn) = fresh_db("partial");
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
    let units: Vec<NewUnit> = ["s0", "s1", "s2"]
        .iter()
        .map(|s| NewUnit {
            shot_id: (*s).into(),
            kind: "tts".into(),
            provider_id: None,
            model_id: None,
            prompt: format!("vo {s}"),
        })
        .collect();
    queue::create_job(&mut conn, "jp", "p", None, "h", None, &units).unwrap();

    // Simulasikan proses yang mati: unit 0 selesai, unit 1 sedang jalan.
    queue::transition_job(&conn, "jp", JobState::Running).unwrap();
    let ids: Vec<String> = {
        let mut st = conn
            .prepare("SELECT id FROM render_unit WHERE job_id='jp' ORDER BY shot_id")
            .unwrap();
        let v = st
            .query_map([], |r| r.get(0))
            .unwrap()
            .map(|r| r.unwrap())
            .collect();
        v
    };
    queue::transition_unit(&conn, &ids[0], UnitState::Running).unwrap();
    queue::transition_unit(&conn, &ids[0], UnitState::Done).unwrap();
    seed_asset(&conn, "asset-s0");
    conn.execute(
        "UPDATE render_unit SET output_asset_id='asset-s0' WHERE id=?1",
        [&ids[0]],
    )
    .unwrap();
    queue::transition_unit(&conn, &ids[1], UnitState::Running).unwrap();

    let (_, requeued) = queue::recover_after_crash(&conn).unwrap();
    assert_eq!(requeued, 1);
    assert_eq!(
        queue::unit_state(&conn, &ids[0]).unwrap(),
        UnitState::Done,
        "unit selesai tidak boleh diubah"
    );
    let asset: Option<String> = conn
        .query_row(
            "SELECT output_asset_id FROM render_unit WHERE id=?1",
            [&ids[0]],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(
        asset.as_deref(),
        Some("asset-s0"),
        "artefak unit selesai utuh"
    );

    static N: AtomicUsize = AtomicUsize::new(0);
    seed_asset(&conn, "asset-s1");
    seed_asset(&conn, "asset-s2");
    let mut exec = Counting {
        ran: Vec::new(),
        counter: &N,
    };
    let st = render_queue::run_job(&mut conn, "jp", &mut exec, &RunControl::default()).unwrap();
    assert_eq!(st, JobState::Completed);
    assert_eq!(
        exec.ran,
        vec!["s1", "s2"],
        "unit done tidak dieksekusi ulang"
    );
    // Panjang hasil akhir = 3, tidak ada yang dobel.
    let total: i64 = conn
        .query_row("SELECT COUNT(*) FROM render_unit", [], |r| r.get(0))
        .unwrap();
    assert_eq!(total, 3);
}

/// Tiga kali interupsi beruntun pada job yang sama: setiap kali dibunuh di
/// tengah unit, dipulihkan, lalu lanjut. Hasil akhir harus sama persis dengan
/// eksekusi tanpa interupsi (3 unit, tanpa duplikasi, progress 100%).
#[test]
fn repeated_interruptions_converge_without_duplication() {
    let (path, conn) = fresh_db("repeat");
    drop(conn);
    use std::io::BufRead;

    let mut total_done = 0i64;
    for round in 0..3 {
        let mut child = Command::new(std::env::current_exe().unwrap())
            .arg("kill_9_mid_unit_then_recover_preserves_completed_units")
            .arg("--exact")
            .arg("--nocapture")
            .arg("--test-threads=1")
            .env(CHILD_ENV, path.to_str().unwrap())
            .stdout(Stdio::piped())
            .spawn()
            .expect("anak harus jalan");
        let stdout = child.stdout.take().unwrap();
        let mut reader = std::io::BufReader::new(stdout);
        let mut line = String::new();
        let mut saw_marker = false;
        loop {
            line.clear();
            if reader.read_line(&mut line).unwrap_or(0) == 0 {
                break;
            }
            if line.trim_start().starts_with(CHILD_MARKER) {
                saw_marker = true;
                break;
            }
            if line.contains("CHILD_FINISHED") {
                break;
            }
        }
        child.kill().ok();
        child.wait().ok();
        if !saw_marker {
            // Semua unit sudah selesai pada putaran sebelumnya.
            break;
        }

        let (conn, st) = db::open(&path).unwrap();
        assert!(st.integrity_ok, "putaran {round}: integritas DB");
        let (_, requeued) = queue::recover_after_crash(&conn).unwrap();
        assert_eq!(requeued, 1, "putaran {round}: tepat satu unit dipulihkan");
        let counts = queue::unit_counts(&conn, "jc").unwrap();
        assert_eq!(
            counts.total(),
            3,
            "putaran {round}: jumlah unit tidak berubah"
        );
        assert_eq!(
            counts.running, 0,
            "putaran {round}: tidak ada running tersisa"
        );
        assert!(
            i64::from(counts.done) >= total_done,
            "putaran {round}: unit done tidak boleh berkurang"
        );
        total_done = i64::from(counts.done);
    }

    // Selesaikan sisanya (bila anak sempat menyelesaikan semuanya, job sudah
    // completed — itu hasil yang sah, bukan kegagalan).
    let (mut conn, _) = db::open(&path).unwrap();
    let st = if queue::job_state(&conn, "jc").unwrap() == JobState::Completed {
        JobState::Completed
    } else {
        static N: AtomicUsize = AtomicUsize::new(0);
        let mut exec = Counting {
            ran: Vec::new(),
            counter: &N,
        };
        render_queue::run_job(&mut conn, "jc", &mut exec, &RunControl::default()).unwrap()
    };
    assert_eq!(st, JobState::Completed);
    let counts = queue::unit_counts(&conn, "jc").unwrap();
    assert_eq!(
        (counts.done, counts.total()),
        (3, 3),
        "hasil akhir utuh setelah 3 interupsi"
    );
    // Tidak ada unit yang dikerjakan lebih dari sekali: total baris tetap 3.
    let rows: i64 = conn
        .query_row("SELECT COUNT(*) FROM render_unit", [], |r| r.get(0))
        .unwrap();
    assert_eq!(rows, 3);
}
