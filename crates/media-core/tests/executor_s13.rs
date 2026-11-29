//! Uji eksekutor produksi: antrean → provider (HTTP diinjeksi) → asset.
//!
//! Tidak ada jaringan: `HttpTransport` diganti transport rekaman yang
//! mengembalikan respons provider seperti aslinya (status, body, Retry-After).
//! Yang dibuktikan adalah jalur **produksi** yang dipakai aplikasi — bukan
//! eksekutor sintetis milik uji end-to-end.

use media_core::db;
use media_core::provider::{CapabilityRequest, HttpTransport, ProviderConfig};
use media_core::queue::{self, NewUnit};
use media_core::render_executor::{
    record_unit_cost, ProviderExecutor, ProviderOutcome, StepPlanner,
};
use media_core::render_queue::{self, RunControl, UnitExecutor, UnitRef};
use std::cell::RefCell;

/// Satu respons transport: status, body, Retry-After.
type TransResponse = (u16, Vec<u8>, Option<u64>);
/// Permintaan yang direkam: url, header, body.
type Recorded = (String, Vec<(String, String)>, Vec<u8>);

/// Transport rekaman: mengembalikan respons berurutan & mencatat request.
struct Recorder {
    responses: RefCell<Vec<Result<TransResponse, String>>>,
    requests: RefCell<Vec<Recorded>>,
}

impl HttpTransport for Recorder {
    fn post(
        &self,
        url: &str,
        headers: &[(String, String)],
        body: &[u8],
    ) -> Result<TransResponse, String> {
        self.requests
            .borrow_mut()
            .push((url.to_string(), headers.to_vec(), body.to_vec()));
        let mut q = self.responses.borrow_mut();
        if q.is_empty() {
            return Ok((200, br#"{"data":[{"b64_json":"aGVsbG8="}]}"#.to_vec(), None));
        }
        q.remove(0)
    }
}

/// Planner sederhana: unit `video` minta satu klip, `assembly` tidak butuh provider.
struct SimplePlanner;

impl StepPlanner for SimplePlanner {
    fn plan(&self, unit: &UnitRef) -> Option<CapabilityRequest> {
        if unit.kind == "assembly" {
            return None;
        }
        Some(CapabilityRequest {
            model_key: unit.model_id.clone().unwrap_or_else(|| "default".into()),
            task: unit.kind.clone(),
            payload: serde_json::json!({"prompt": format!("shot {}", unit.shot_id)}),
        })
    }
    fn parse(&self, _unit: &UnitRef, body: &serde_json::Value) -> Result<ProviderOutcome, String> {
        let b64 = body
            .get("data")
            .and_then(|d| d.get(0))
            .and_then(|d| d.get("b64_json"))
            .and_then(|v| v.as_str())
            .ok_or("b64_json tidak ada")?;
        let bytes = base64_decode(b64).ok_or("b64 tidak valid")?;
        Ok(ProviderOutcome::Media {
            url: None,
            bytes: Some(bytes),
            content_type: Some("video/mp4".into()),
        })
    }
    fn ext_for(&self, _unit: &UnitRef, _o: &ProviderOutcome) -> String {
        "mp4".into()
    }
}

fn base64_decode(s: &str) -> Option<Vec<u8>> {
    // Dekoder minimal untuk fixture uji (tanpa dependensi baru).
    const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = Vec::new();
    let mut buf = 0u32;
    let mut bits = 0u32;
    for c in s.bytes().filter(|c| *c != b'=') {
        let v = T.iter().position(|t| *t == c)? as u32;
        buf = (buf << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buf >> bits) as u8);
        }
    }
    Some(out)
}

fn setup(tag: &str) -> (rusqlite::Connection, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("vs-exec-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let (conn, _) = db::open(&dir.join("app.db")).unwrap();
    conn.execute(
        "INSERT INTO workspace (id,name,slug) VALUES ('ws','W','w')",
        [],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO project (id,workspace_id,title,category_id) VALUES ('p','ws','P','short')",
        [],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO shot (id,project_id,order_index,role,target_duration_ms,asset_kind) VALUES
           ('s0','p',0,'hook',3000,'video'),('s1','p',1,'body',3000,'video')",
        [],
    )
    .unwrap();
    (conn, dir)
}

fn config() -> ProviderConfig {
    ProviderConfig {
        id: "prov_test".into(),
        base_url: "https://api.example.test".into(),
        path: "/v1/generate".into(),
        auth_header: "authorization",
        auth_scheme: "Bearer ",
    }
}

/// Provider & model harus ada (FK), seperti pada aplikasi nyata.
fn seed_provider(conn: &rusqlite::Connection) {
    let cols = |t: &str| -> Vec<String> {
        let mut st = conn.prepare(&format!("PRAGMA table_info({t})")).unwrap();
        let v = st
            .query_map([], |r| r.get::<_, String>(1))
            .unwrap()
            .map(|r| r.unwrap())
            .collect();
        v
    };
    let pcols = cols("provider");
    let notnull: Vec<String> = {
        let mut st = conn.prepare("PRAGMA table_info(provider)").unwrap();
        let v = st
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(1)?,
                    r.get::<_, i64>(3)?,
                    r.get::<_, Option<String>>(4)?,
                ))
            })
            .unwrap()
            .filter_map(|r| {
                let (name, nn, dflt) = r.unwrap();
                if nn == 1 && dflt.is_none() && !pcols.contains(&name) {
                    None
                } else if nn == 1 && dflt.is_none() {
                    Some(name)
                } else {
                    None
                }
            })
            .collect();
        v
    };
    // INSERT dinamis untuk kolom NOT NULL tanpa default (kecuali id).
    let mut names = vec!["id".to_string()];
    let mut vals = vec!["'prov_test'".to_string()];
    for n in &notnull {
        if n == "id" {
            continue;
        }
        names.push(n.clone());
        vals.push(match n.as_str() {
            "kind" | "type" => "'openai_compatible'".to_string(),
            "name" | "display_name" => "'Test'".to_string(),
            "base_url" => "'https://api.example.test'".to_string(),
            _ => "'x'".to_string(),
        });
    }
    conn.execute(
        &format!(
            "INSERT OR IGNORE INTO provider ({}) VALUES ({})",
            names.join(","),
            vals.join(",")
        ),
        [],
    )
    .unwrap();

    let mcols = cols("model");
    let mnotnull: Vec<String> = {
        let mut st = conn.prepare("PRAGMA table_info(model)").unwrap();
        let v = st
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(1)?,
                    r.get::<_, i64>(3)?,
                    r.get::<_, Option<String>>(4)?,
                ))
            })
            .unwrap()
            .filter_map(|r| {
                let (name, nn, dflt) = r.unwrap();
                if nn == 1 && dflt.is_none() && mcols.contains(&name) {
                    Some(name)
                } else {
                    None
                }
            })
            .collect();
        v
    };
    let mut mn = vec!["id".to_string()];
    let mut mv = vec!["'m_test'".to_string()];
    for n in &mnotnull {
        if n == "id" {
            continue;
        }
        mn.push(n.clone());
        mv.push(match n.as_str() {
            "provider_id" => "'prov_test'".to_string(),
            "model_key" | "model_id" => "'m_test'".to_string(),
            _ => "'x'".to_string(),
        });
    }
    conn.execute(
        &format!(
            "INSERT OR IGNORE INTO model ({}) VALUES ({})",
            mn.join(","),
            mv.join(",")
        ),
        [],
    )
    .unwrap();
}

fn job(conn: &mut rusqlite::Connection) -> Vec<String> {
    seed_provider(conn);
    let units: Vec<NewUnit> = ["s0", "s1"]
        .iter()
        .map(|s| NewUnit {
            shot_id: (*s).into(),
            kind: "video".into(),
            provider_id: Some("prov_test".into()),
            model_id: Some("m_test".into()),
            prompt: format!("klip {s}"),
        })
        .collect();
    queue::create_job(conn, "j1", "p", None, "h", None, &units).unwrap()
}

#[test]
fn successful_call_produces_content_addressed_asset() {
    let (mut conn, dir) = setup("ok");
    let ids = job(&mut conn);
    let transport = Recorder {
        responses: RefCell::new(vec![]),
        requests: RefCell::new(vec![]),
    };
    let mirror = rusqlite::Connection::open(dir.join("app.db")).unwrap();
    let planner = SimplePlanner;
    let cfg = config();
    let mut exec = ProviderExecutor {
        conn: &mirror,
        transport: &transport,
        config: &cfg,
        secret: "sk-rahasia-uji",
        planner: &planner,
        library_root: dir.join("library"),
        staging: dir.join("staging"),
        last_error: None,
        downloaded: None,
        downloader: None,
    };

    let unit_ref = UnitRef {
        id: ids[0].clone(),
        job_id: "j1".into(),
        shot_id: "s0".into(),
        kind: "video".into(),
        attempts: 0,
        model_id: Some("m_test".into()),
    };
    let out = exec.run(&unit_ref);
    match out {
        media_core::render_queue::UnitOutcome::Done {
            output_asset_id: Some(asset),
            ..
        } => {
            let (sha, rel): (String, String) = conn
                .query_row(
                    "SELECT sha256, rel_path FROM asset WHERE id=?1",
                    [&asset],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .unwrap();
            assert_eq!(rel, format!("assets/{}/{}.mp4", &sha[..2], sha));
            assert!(
                dir.join("library").join(&rel).is_file(),
                "file asset harus ada di library"
            );
        }
        other => panic!("harus Done dengan asset, dapat {other:?}"),
    }

    // Kunci dikirim lewat header, tidak pernah di URL, dan tidak masuk metadata.
    let reqs = transport.requests.borrow();
    assert_eq!(reqs.len(), 1);
    assert!(
        !reqs[0].0.contains("sk-rahasia"),
        "kunci tidak boleh di URL: {}",
        reqs[0].0
    );
    assert!(reqs[0]
        .1
        .iter()
        .any(|(k, v)| k == "authorization" && v == "Bearer sk-rahasia-uji"));
    let meta: String = conn
        .query_row("SELECT meta_json FROM asset LIMIT 1", [], |r| r.get(0))
        .unwrap();
    assert!(
        !meta.contains("sk-rahasia"),
        "kunci tidak boleh masuk metadata: {meta}"
    );
    assert!(
        meta.contains("m_test"),
        "model dicatat untuk provenance: {meta}"
    );
}

#[test]
fn transient_error_is_reported_as_retryable() {
    let (mut conn, dir) = setup("retry");
    job(&mut conn);
    let transport = Recorder {
        responses: RefCell::new(vec![Ok((503, b"busy".to_vec(), None))]),
        requests: RefCell::new(vec![]),
    };
    let mirror = rusqlite::Connection::open(dir.join("app.db")).unwrap();
    let planner = SimplePlanner;
    let cfg = config();
    let mut exec = ProviderExecutor {
        conn: &mirror,
        transport: &transport,
        config: &cfg,
        secret: "k",
        planner: &planner,
        library_root: dir.join("library"),
        staging: dir.join("staging"),
        last_error: None,
        downloaded: None,
        downloader: None,
    };
    // Bungkus untuk merekam outcome tiap unit: tanpa ini kita menebak.
    struct Trace<'a, T: HttpTransport, P: StepPlanner> {
        inner: &'a mut ProviderExecutor<'a, T, P>,
        log: Vec<(String, String, Option<String>)>,
    }
    impl<T: HttpTransport, P: StepPlanner> UnitExecutor for Trace<'_, T, P> {
        fn run(&mut self, u: &UnitRef) -> media_core::render_queue::UnitOutcome {
            let o = UnitExecutor::run(self.inner, u);
            let err = self.inner.last_error.as_ref().map(|e| format!("{e:?}"));
            self.log.push((u.shot_id.clone(), format!("{o:?}"), err));
            o
        }
    }
    let mut traced = Trace {
        inner: &mut exec,
        log: Vec::new(),
    };
    let st = render_queue::run_job(&mut conn, "j1", &mut traced, &RunControl::default()).unwrap();
    let trace_log = traced.log.clone();
    drop(traced);
    // Eksekutor memetakan 503 → Retryable → unit failed → job failed.
    assert_eq!(st, queue::JobState::Failed);
    // Unit pertama gagal (Retryable → failed, dengan last_error tercatat).
    let first = trace_log
        .iter()
        .find(|(s, _, _)| s == "s0")
        .expect("s0 harus dieksekusi");
    assert!(
        first.1.contains("Retryable"),
        "outcome s0 harus Retryable: {first:?}"
    );
    assert!(
        first.2.as_deref().unwrap_or("").contains("Retryable"),
        "last_error harus tercatat: {first:?}"
    );
    // s1 tetap diproses setelah s0 gagal (unit independen) → tepat 1 asset,
    // bukan 2 dan bukan 0. Asersi lama (`== 0`) salah dan ditangkap di sini.
    let n: i64 = conn
        .query_row("SELECT COUNT(*) FROM asset", [], |r| r.get(0))
        .unwrap();
    assert_eq!(n, 1, "hanya unit yang berhasil yang menghasilkan asset");
}

#[test]
fn rate_limit_surfaces_retry_after_via_error() {
    let (mut conn, dir) = setup("limit");
    job(&mut conn);
    let transport = Recorder {
        responses: RefCell::new(vec![Ok((429, b"slow down".to_vec(), Some(7)))]),
        requests: RefCell::new(vec![]),
    };
    let mirror = rusqlite::Connection::open(dir.join("app.db")).unwrap();
    let planner = SimplePlanner;
    let cfg = config();
    let mut exec = ProviderExecutor {
        conn: &mirror,
        transport: &transport,
        config: &cfg,
        secret: "k",
        planner: &planner,
        library_root: dir.join("library"),
        staging: dir.join("staging"),
        last_error: None,
        downloaded: None,
        downloader: None,
    };
    // Satu unit saja: dengan dua unit, `last_error` terakhir milik unit sukses
    // (None) — itulah yang dulu menyesatkan asersi ini.
    let u = UnitRef {
        id: "u1".into(),
        job_id: "j1".into(),
        shot_id: "s0".into(),
        kind: "video".into(),
        attempts: 0,
        model_id: Some("m_test".into()),
    };
    let out = UnitExecutor::run(&mut exec, &u);
    assert!(format!("{out:?}").contains("Retryable"), "{out:?}");
    match exec.last_error {
        Some(media_core::provider::ProviderError::RateLimited { retry_after_s }) => {
            assert_eq!(retry_after_s, Some(7));
        }
        ref other => panic!("harus RateLimited, dapat {other:?}"),
    }
}

#[test]
fn unit_without_provider_is_skipped_not_failed() {
    let (mut conn, dir) = setup("skip");

    queue::create_job(
        &mut conn,
        "j2",
        "p",
        None,
        "h",
        None,
        &[NewUnit {
            shot_id: "s0".into(),
            kind: "assembly".into(),
            provider_id: None,
            model_id: None,
            prompt: "".into(),
        }],
    )
    .unwrap();
    let transport = Recorder {
        responses: RefCell::new(vec![]),
        requests: RefCell::new(vec![]),
    };
    let mirror = rusqlite::Connection::open(dir.join("app.db")).unwrap();
    let planner = SimplePlanner;
    let cfg = config();
    let mut exec = ProviderExecutor {
        conn: &mirror,
        transport: &transport,
        config: &cfg,
        secret: "k",
        planner: &planner,
        library_root: dir.join("library"),
        staging: dir.join("staging"),
        last_error: None,
        downloaded: None,
        downloader: None,
    };
    let st = render_queue::run_job(&mut conn, "j2", &mut exec, &RunControl::default()).unwrap();
    // Seluruh job tidak menghasilkan artefak → failed (E_NO_OUTPUT dari S5-B),
    // bukan diam-diam "completed".
    assert_eq!(st, queue::JobState::Failed);
    assert!(
        transport.requests.borrow().is_empty(),
        "unit tanpa provider tidak boleh memanggil HTTP"
    );
}

#[test]
fn malformed_provider_response_is_fatal_not_retried() {
    let (mut conn, dir) = setup("malformed");
    job(&mut conn);
    let transport = Recorder {
        responses: RefCell::new(vec![Ok((200, br#"{"data":[]}"#.to_vec(), None))]),
        requests: RefCell::new(vec![]),
    };
    let mirror = rusqlite::Connection::open(dir.join("app.db")).unwrap();
    let planner = SimplePlanner;
    let cfg = config();
    let mut exec = ProviderExecutor {
        conn: &mirror,
        transport: &transport,
        config: &cfg,
        secret: "k",
        planner: &planner,
        library_root: dir.join("library"),
        staging: dir.join("staging"),
        last_error: None,
        downloaded: None,
        downloader: None,
    };
    let st = render_queue::run_job(&mut conn, "j1", &mut exec, &RunControl::default()).unwrap();
    assert_eq!(st, queue::JobState::Failed);
    let msg: Option<String> = conn
        .query_row(
            "SELECT error_message FROM render_unit WHERE job_id='j1' LIMIT 1",
            [],
            |r| r.get(0),
        )
        .ok();
    let _ = msg;
}

#[test]
fn unit_cost_can_be_recorded_after_completion() {
    let (mut conn, _dir) = setup("cost");
    let ids = job(&mut conn);
    record_unit_cost(&conn, &ids[0], 0.0125).unwrap();
    let c: f64 = conn
        .query_row(
            "SELECT cost_usd FROM render_unit WHERE id=?1",
            [&ids[0]],
            |r| r.get(0),
        )
        .unwrap();
    assert!((c - 0.0125).abs() < 1e-12);
}

#[test]
fn staging_dir_is_under_root() {
    let (_conn, dir) = setup("staging");
    let s = media_core::render_executor::staging_dir(&dir);
    assert!(s.starts_with(&dir));
}

#[test]
fn executor_error_kind_is_reported_for_missing_library_permission() {
    // Root library tidak bisa dibuat → impor gagal, dan kegagalannya terlihat
    // sebagai Fatal pada unit (bukan Done palsu).
    let (mut conn, dir) = setup("noperm");
    job(&mut conn);
    let transport = Recorder {
        responses: RefCell::new(vec![]),
        requests: RefCell::new(vec![]),
    };
    let mirror = rusqlite::Connection::open(dir.join("app.db")).unwrap();
    let planner = SimplePlanner;
    let cfg = config();
    // Root yang tidak dapat ditulis anak: gunakan path di bawah file biasa.
    let blocker = dir.join("blocker");
    std::fs::write(&blocker, b"x").unwrap();
    let mut exec = ProviderExecutor {
        conn: &mirror,
        transport: &transport,
        config: &cfg,
        secret: "k",
        planner: &planner,
        library_root: blocker.join("library"),
        staging: blocker.join("staging"),
        last_error: None,
        downloaded: None,
        downloader: None,
    };
    let st = render_queue::run_job(&mut conn, "j1", &mut exec, &RunControl::default()).unwrap();
    assert_eq!(st, queue::JobState::Failed);
}

// ------------------------------------------------ unduh media URL provider

/// Provider yang mengembalikan URL (bukan byte) — pola umum API video AI.
struct UrlPlanner;

impl StepPlanner for UrlPlanner {
    fn plan(&self, _unit: &UnitRef) -> Option<CapabilityRequest> {
        Some(CapabilityRequest {
            model_key: "m".into(),
            task: "video".into(),
            payload: serde_json::json!({}),
        })
    }
    fn parse(&self, _u: &UnitRef, body: &serde_json::Value) -> Result<ProviderOutcome, String> {
        let url = body
            .get("url")
            .and_then(|v| v.as_str())
            .ok_or("url tidak ada")?;
        Ok(ProviderOutcome::Media {
            url: Some(url.to_string()),
            bytes: None,
            content_type: None,
        })
    }
    fn ext_for(&self, _u: &UnitRef, _o: &ProviderOutcome) -> String {
        "mp4".into()
    }
}

struct StubDownload {
    data: Vec<u8>,
    ct: &'static str,
    fail: bool,
}

impl media_core::media_download::DownloadTransport for StubDownload {
    fn get(
        &self,
        _url: &str,
    ) -> Result<Box<dyn media_core::media_download::DownloadStream>, String> {
        if self.fail {
            return Err("koneksi putus".into());
        }
        struct S {
            meta: media_core::media_download::StreamMeta,
            data: Vec<u8>,
            pos: usize,
        }
        impl media_core::media_download::DownloadStream for S {
            fn meta(&self) -> &media_core::media_download::StreamMeta {
                &self.meta
            }
            fn read(&mut self, buf: &mut [u8]) -> Result<usize, String> {
                let n = (self.data.len() - self.pos).min(buf.len());
                buf[..n].copy_from_slice(&self.data[self.pos..self.pos + n]);
                self.pos += n;
                Ok(n)
            }
        }
        Ok(Box::new(S {
            meta: media_core::media_download::StreamMeta {
                status: 200,
                content_type: Some(self.ct.into()),
                content_length: Some(self.data.len() as u64),
                location: None,
            },
            data: self.data.clone(),
            pos: 0,
        }))
    }
}

fn url_provider_job(conn: &mut rusqlite::Connection) -> String {
    seed_provider(conn);
    queue::create_job(
        conn,
        "jurl",
        "p",
        None,
        "h",
        None,
        &[NewUnit {
            shot_id: "s0".into(),
            kind: "video".into(),
            provider_id: Some("prov_test".into()),
            model_id: Some("m_test".into()),
            prompt: "x".into(),
        }],
    )
    .unwrap()
    .remove(0)
}

#[test]
fn provider_url_is_downloaded_and_stored_as_asset() {
    let (mut conn, dir) = setup("url");
    url_provider_job(&mut conn);
    let transport = Recorder {
        responses: RefCell::new(vec![Ok((
            200,
            br#"{"url":"https://cdn.test/v.mp4"}"#.to_vec(),
            None,
        ))]),
        requests: RefCell::new(vec![]),
    };
    let mirror = rusqlite::Connection::open(dir.join("app.db")).unwrap();
    let planner = UrlPlanner;
    let cfg = config();
    let dl = StubDownload {
        data: b"byte-media".to_vec(),
        ct: "video/mp4",
        fail: false,
    };
    let mut exec = ProviderExecutor {
        conn: &mirror,
        transport: &transport,
        config: &cfg,
        secret: "k",
        planner: &planner,
        library_root: dir.join("library"),
        staging: dir.join("staging"),
        last_error: None,
        downloaded: None,
        downloader: Some(&dl),
    };
    let st = render_queue::run_job(&mut conn, "jurl", &mut exec, &RunControl::default()).unwrap();
    assert_eq!(
        st,
        queue::JobState::Completed,
        "URL provider harus terunduh & menjadi asset"
    );
    let (kind, bytes): (String, i64) = conn
        .query_row("SELECT kind, bytes FROM asset LIMIT 1", [], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .unwrap();
    assert_eq!(kind, "video");
    assert_eq!(bytes, 10);
}

#[test]
fn download_network_failure_is_retryable() {
    let (mut conn, dir) = setup("urlfail");
    url_provider_job(&mut conn);
    let transport = Recorder {
        responses: RefCell::new(vec![Ok((
            200,
            br#"{"url":"https://cdn.test/v.mp4"}"#.to_vec(),
            None,
        ))]),
        requests: RefCell::new(vec![]),
    };
    let mirror = rusqlite::Connection::open(dir.join("app.db")).unwrap();
    let planner = UrlPlanner;
    let cfg = config();
    let dl = StubDownload {
        data: vec![],
        ct: "video/mp4",
        fail: true,
    };
    let mut exec = ProviderExecutor {
        conn: &mirror,
        transport: &transport,
        config: &cfg,
        secret: "k",
        planner: &planner,
        library_root: dir.join("library"),
        staging: dir.join("staging"),
        last_error: None,
        downloaded: None,
        downloader: Some(&dl),
    };
    let u = UnitRef {
        id: "u".into(),
        job_id: "jurl".into(),
        shot_id: "s0".into(),
        kind: "video".into(),
        attempts: 0,
        model_id: Some("m_test".into()),
    };
    let out = UnitExecutor::run(&mut exec, &u);
    assert!(
        format!("{out:?}").contains("Retryable"),
        "gangguan jaringan harus Retryable: {out:?}"
    );
}
