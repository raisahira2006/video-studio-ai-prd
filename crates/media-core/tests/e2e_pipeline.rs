//! Uji end-to-end (S7–S10) pada **proses aplikasi nyata**, bukan unit terpisah.
//!
//! Setiap modul sudah diuji sendiri. Ini membuktikan hal yang berbeda dan lebih
//! penting: **rangkaiannya** berjalan pada satu DB aplikasi, memakai command
//! yang sama dengan yang dipanggil UI, dan menghasilkan artefak.
//!
//! Alur (persis seperti wizard):
//!   workspace → project (idea) → brief → script → assets? → template →
//!   compliance → approval → stage render → job + unit → eksekusi → assembly
//!   → file MP4 nyata → stage done.
//!
//! Uji berjalan tanpa jaringan dan tanpa provider: eksekutor unit diganti
//! eksekutor sintetis yang membuat file nyata. Yang dibuktikan adalah
//! kontrak antar-modul, bukan kualitas model AI.

use media_core::db;
use media_core::render_queue::{self, RunControl, UnitExecutor, UnitOutcome, UnitRef};
use media_core::{assembly, assets, compliance, queue, script, stage, subtitles};
use std::path::PathBuf;
use std::process::Command;

struct Env {
    dir: PathBuf,
    conn: rusqlite::Connection,
}

fn setup(tag: &str) -> Env {
    let dir = std::env::temp_dir().join(format!("vs-e2e-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let (conn, _) = db::open(&dir.join("app.db")).unwrap();
    conn.execute(
        "INSERT INTO workspace (id,name,slug) VALUES ('ws','Studio','studio')",
        [],
    )
    .unwrap();
    Env { dir, conn }
}

fn ffmpeg() -> Option<PathBuf> {
    media_core::ffmpeg_gate::locate()
}

/// Eksekutor sintetis: membuat satu klip MP4 nyata per shot.
struct ClipMaker<'a> {
    ffmpeg: &'a std::path::Path,
    out_dir: PathBuf,
    made: Vec<String>,
    fail_on: Option<String>,
}

impl UnitExecutor for ClipMaker<'_> {
    fn run(&mut self, unit: &UnitRef) -> UnitOutcome {
        if self.fail_on.as_deref() == Some(unit.shot_id.as_str()) {
            return UnitOutcome::Retryable("simulasi gagal".into());
        }
        let path = self.out_dir.join(format!("{}.mp4", unit.shot_id));
        let out = Command::new(self.ffmpeg)
            .args([
                "-hide_banner",
                "-loglevel",
                "error",
                "-nostdin",
                "-f",
                "lavfi",
                "-i",
                "color=c=0x102030:s=192x336:r=30:d=1",
                "-c:v",
                "libopenh264",
                "-b:v",
                "1M",
                "-pix_fmt",
                "yuv420p",
                "-f",
                "mp4",
            ])
            .arg(&path)
            .output()
            .expect("ffmpeg harus jalan");
        if !out.status.success() {
            return UnitOutcome::Fatal(String::from_utf8_lossy(&out.stderr).to_string());
        }
        self.made.push(unit.shot_id.clone());
        UnitOutcome::Done {
            output_asset_id: None,
            cost_usd: 0.0,
        }
    }
}

// ---------------------------------------------------------------- alur penuh

#[test]
fn full_wizard_to_render_artifact() {
    let ff = match ffmpeg() {
        Some(f) => f,
        None => panic!("FFmpeg hasil build wajib ada untuk uji end-to-end (lihat scripts/build-ffmpeg-lgpl.sh)"),
    };
    let mut e = setup("full");
    let conn = &mut e.conn;

    // 1. Proyek baru (idea) + brief
    conn.execute(
        "INSERT INTO project (id,workspace_id,title,category_id) VALUES ('p','ws','Demo','short')",
        [],
    )
    .unwrap();
    assert_eq!(stage::current_stage(conn, "p").unwrap(), stage::Stage::Idea);
    assert!(matches!(
        stage::set_stage(conn, "p", stage::Stage::Script).unwrap_err(),
        stage::StageError::BriefMissing
    ));

    conn.execute(
        "INSERT INTO brief (id,project_id,topic) VALUES ('b','p','cara memilih kopi')",
        [],
    )
    .unwrap();
    assert_eq!(
        stage::set_stage(conn, "p", stage::Stage::Script).unwrap(),
        stage::Stage::Script
    );

    // 2. Script (dua shot) + assets-visual per shot
    let content = serde_json::json!({
        "hook": "Kopi pagi kamu bisa lebih enak",
        "shots": [
            {"vo": "Pilih biji segar", "visual": "close-up biji"},
            {"vo": "Giling sebelum seduh", "visual": "grinder"}
        ],
        "cta": "Coba minggu ini"
    });
    let ver = script::insert_generated(conn, "p", &content, "id-ID", None, None).unwrap();
    assert_eq!(ver.version, 1);

    // Shot harus ada dulu (asset_kind video) agar stage template lolos.
    conn.execute(
        "INSERT INTO shot (id,project_id,order_index,role,target_duration_ms,asset_kind) VALUES
           ('s0','p',0,'hook',3000,'video'),('s1','p',1,'body',3000,'video')",
        [],
    )
    .unwrap();
    assert_eq!(
        stage::set_stage(conn, "p", stage::Stage::Assets).unwrap(),
        stage::Stage::Assets
    );

    // 3. Template (satu slot wajib 'hook')
    conn.execute(
        "INSERT INTO template (id,name,category_id,aspect_ratio,engine,manifest_json,required_slots_json)
         VALUES ('tpl','Basic','short','9:16','html_react','{}','[\"hook\"]')",
        [],
    )
    .unwrap();
    conn.execute("UPDATE project SET template_id='tpl' WHERE id='p'", [])
        .unwrap();
    assert_eq!(
        stage::set_stage(conn, "p", stage::Stage::Template).unwrap(),
        stage::Stage::Template
    );
    assert_eq!(
        stage::set_stage(conn, "p", stage::Stage::Review).unwrap(),
        stage::Stage::Review
    );

    // 4. Compliance: belum ada varian → tidak memblokir apapun; evaluasi bersih
    let facts = compliance::Facts {
        ai_level: Some(0),
        duration_s: Some(6.0),
        aspect_ratio: Some("9:16".into()),
        // Aturan Shopee meminta shot product/usage/benefit (SH-03) dan
        // kategori produk fisik (SH-11/14) — alur nyata memenuhinya, bukan
        // melonggarkan aturan.
        shot_roles: vec![
            "hook".into(),
            "product".into(),
            "usage".into(),
            "benefit".into(),
            "cta".into(),
        ],
        dynamic_s: Some(6.0),
        music_license_ok: Some(true),
        product_category: Some("food".into()),
        disclosures: vec!["Konten dihasilkan AI".into()],
        texts: vec![content["hook"].as_str().unwrap().to_string()],
        visual_hash: Some("h".into()),
        ..Default::default()
    };
    let rep = compliance::evaluate(conn, "rs_shopee_2026_11", &facts).unwrap();
    // Durasi 6 detik melanggar SH-10 (15–60 dtk) → fail: bukti bahwa gate benar-benar bekerja.
    assert_eq!(rep.status, "fail");
    let facts_ok = compliance::Facts {
        duration_s: Some(30.0),
        ..facts.clone()
    };
    let rep2 = compliance::evaluate(conn, "rs_shopee_2026_11", &facts_ok).unwrap();
    assert_eq!(rep2.status, "pass", "temuan: {:?}", rep2.findings);

    // 5. Approval + konfirmasi estimasi → render
    let approved = script::approve(conn, "p").unwrap().approved_hash.unwrap();
    conn.execute(
        "UPDATE project SET metadata_json='{\"estimate_ack\":true}' WHERE id='p'",
        [],
    )
    .unwrap();
    assert_eq!(
        stage::set_stage(conn, "p", stage::Stage::Render).unwrap(),
        stage::Stage::Render
    );

    // 6. Job render; gate approval proyek dicek (IPC render_create memakai ini)
    queue::assert_script_hash_current_for(conn, "p", &approved).unwrap();
    assert!(queue::assert_script_hash_current_for(conn, "p", "hash-palsu").is_err());

    let units: Vec<queue::NewUnit> = ["s0", "s1"]
        .iter()
        .map(|s| queue::NewUnit {
            shot_id: (*s).into(),
            kind: "video".into(),
            provider_id: None,
            model_id: None,
            prompt: format!("klip {s}"),
        })
        .collect();
    let unit_ids = queue::create_job(conn, "j1", "p", None, &approved, Some(0.0), &units).unwrap();
    assert_eq!(unit_ids.len(), 2);

    // 7. Eksekusi: unit membuat klip nyata
    let clips = e.dir.join("clips");
    std::fs::create_dir_all(&clips).unwrap();
    let mut exec = ClipMaker {
        ffmpeg: &ff,
        out_dir: clips.clone(),
        made: Vec::new(),
        fail_on: None,
    };
    let st = render_queue::run_job(conn, "j1", &mut exec, &RunControl::default()).unwrap();
    assert_eq!(st, queue::JobState::Completed, "job harus selesai");
    assert_eq!(exec.made, vec!["s0", "s1"], "urutan shot terjaga");

    // 8. Assembly: concat klip + subtitle + audio, lalu verifikasi hasil
    let seg0 = clips.join("s0.mp4");
    let seg1 = clips.join("s1.mp4");
    let joined =
        assembly::concat_segments(&ff, &[seg0, seg1], &e.dir.join("joined.mp4"), 30, 192, 336)
            .unwrap();

    // Audio: dua tone dicampur
    let tone = |name: &str, f: u32| -> PathBuf {
        let p = e.dir.join(name);
        let out = Command::new(&ff)
            .args([
                "-hide_banner",
                "-loglevel",
                "error",
                "-nostdin",
                "-f",
                "lavfi",
                "-i",
                &format!("sine=frequency={f}:sample_rate=48000:duration=2"),
                "-c:a",
                "aac",
                "-f",
                "ipod",
            ])
            .arg(&p)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        p
    };
    let vo = tone("vo.m4a", 440);
    let music = tone("music.m4a", 220);
    let mixed = assembly::mix_audio(
        &ff,
        &[vo, music],
        &[None, Some(0.2)],
        &assembly::MixSpec::default(),
        &e.dir.join("mix.m4a"),
    )
    .unwrap();

    // Subtitle dari VO script → burn
    let ass = e.dir.join("subs.ass");
    subtitles::write_ass(
        &ass,
        &subtitles::build_ass(
            192,
            336,
            &[subtitles::Dialogue {
                start_ms: 0,
                end_ms: 1000,
                text: "Pilih biji segar".into(),
            }],
        )
        .unwrap(),
    )
    .unwrap();
    let burned = subtitles::burn(&ff, &joined, &ass, &e.dir.join("burned.mp4")).unwrap();
    let final_mp4 = assembly::mux_av(&ff, &burned, Some(&mixed), &e.dir.join("final.mp4")).unwrap();

    // 9. Verifikasi artefak nyata
    let info = media_core::probe::probe(&final_mp4).unwrap();
    assert!(info.has_audio, "video final harus punya audio");
    assert_eq!(info.audio_codec.as_deref(), Some("aac"));
    assert!(
        (info.duration_s - 2.0).abs() < 0.6,
        "durasi {} tidak wajar",
        info.duration_s
    );
    assert_eq!((info.width, info.height), (192, 336));
    let size = std::fs::metadata(&final_mp4).unwrap().len();
    assert!(size > 3_000, "file final terlalu kecil: {size}");

    // 10. Daftarkan sebagai asset & varian ready → stage done
    let imported = assets::import(
        conn,
        &e.dir.join("library"),
        &assets::ImportSpec::upload(&final_mp4),
    )
    .unwrap();
    conn.execute(
        "INSERT INTO project_variant (id,project_id,platform,aspect_ratio,status,final_asset_id)
         VALUES ('v1','p','youtube_shorts','9:16','ready',?1)",
        [&imported.asset_id],
    )
    .unwrap();
    assert_eq!(
        stage::set_stage(conn, "p", stage::Stage::Done).unwrap(),
        stage::Stage::Done
    );

    // 11. Kanban & antrean mencerminkan keadaan akhir
    let board = stage::board(conn, "ws").unwrap();
    assert_eq!(board.len(), 1);
    assert_eq!(board[0].stage, "done");
    let rows = stage::queue_rows(conn, "p").unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].progress_pct, 100.0);
}

/// Kegagalan di tengah alur harus berhenti, bukan melanjutkan dengan state
/// setengah jadi. Kontrol negatif untuk alur di atas.
#[test]
fn failing_unit_stops_the_pipeline_without_completing() {
    let ff = ffmpeg().expect("FFmpeg wajib ada");
    let mut e = setup("fail");
    let conn = &mut e.conn;
    conn.execute(
        "INSERT INTO project (id,workspace_id,title,category_id) VALUES ('p','ws','X','short')",
        [],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO brief (id,project_id,topic) VALUES ('b','p','t')",
        [],
    )
    .unwrap();
    stage::set_stage(conn, "p", stage::Stage::Script).unwrap();
    script::insert_generated(
        conn,
        "p",
        &serde_json::json!({"hook":"h","shots":[{"vo":"v"}],"cta":"c"}),
        "id-ID",
        None,
        None,
    )
    .unwrap();
    conn.execute(
        "INSERT INTO shot (id,project_id,order_index,role,target_duration_ms,asset_kind) VALUES
           ('s0','p',0,'hook',3000,'video'),('s1','p',1,'body',3000,'video')",
        [],
    )
    .unwrap();
    let hash = script::approve(conn, "p").unwrap().approved_hash.unwrap();
    stage::set_stage(conn, "p", stage::Stage::Assets).unwrap();

    let units: Vec<queue::NewUnit> = ["s0", "s1"]
        .iter()
        .map(|s| queue::NewUnit {
            shot_id: (*s).into(),
            kind: "video".into(),
            provider_id: None,
            model_id: None,
            prompt: "x".into(),
        })
        .collect();
    queue::create_job(conn, "j1", "p", None, &hash, None, &units).unwrap();
    let clips = e.dir.join("clips");
    std::fs::create_dir_all(&clips).unwrap();
    let mut exec = ClipMaker {
        ffmpeg: &ff,
        out_dir: clips,
        made: Vec::new(),
        fail_on: Some("s1".into()),
    };
    let st = render_queue::run_job(conn, "j1", &mut exec, &RunControl::default()).unwrap();
    assert_eq!(st, queue::JobState::Failed);
    assert_eq!(
        exec.made,
        vec!["s0"],
        "hanya shot sebelum kegagalan yang jadi"
    );
    // Stage proyek tidak boleh maju sendiri ke done.
    assert_ne!(stage::current_stage(conn, "p").unwrap(), stage::Stage::Done);
}

/// Pemulihan setelah crash di tengah alur: aplikasi dibuka lagi, antrean
/// dilanjutkan, dan hasil akhirnya tetap utuh.
#[test]
fn recover_then_finish_yields_same_artifact() {
    let ff = ffmpeg().expect("FFmpeg wajib ada");
    let mut e = setup("recover");
    let conn = &mut e.conn;
    conn.execute(
        "INSERT INTO project (id,workspace_id,title,category_id) VALUES ('p','ws','R','short')",
        [],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO shot (id,project_id,order_index,role,target_duration_ms,asset_kind) VALUES
           ('s0','p',0,'hook',3000,'video'),('s1','p',1,'body',3000,'video')",
        [],
    )
    .unwrap();
    let units: Vec<queue::NewUnit> = ["s0", "s1"]
        .iter()
        .map(|s| queue::NewUnit {
            shot_id: (*s).into(),
            kind: "video".into(),
            provider_id: None,
            model_id: None,
            prompt: "x".into(),
        })
        .collect();
    queue::create_job(conn, "j1", "p", None, "h", None, &units).unwrap();

    // Simulasi crash saat s0 sedang jalan.
    queue::transition_job(conn, "j1", queue::JobState::Running).unwrap();
    let ids: Vec<String> = {
        let mut st = conn
            .prepare("SELECT id FROM render_unit WHERE job_id='j1' ORDER BY shot_id")
            .unwrap();
        let v = st
            .query_map([], |r| r.get::<_, String>(0))
            .unwrap()
            .map(|r| r.unwrap())
            .collect();
        v
    };
    queue::transition_unit(conn, &ids[0], queue::UnitState::Running).unwrap();

    // Aplikasi dibuka lagi → pemulihan otomatis.
    let (jobs, requeued) = queue::recover_after_crash(conn).unwrap();
    assert_eq!((jobs, requeued), (1, 1));

    let clips = e.dir.join("clips");
    std::fs::create_dir_all(&clips).unwrap();
    let mut exec = ClipMaker {
        ffmpeg: &ff,
        out_dir: clips.clone(),
        made: Vec::new(),
        fail_on: None,
    };
    let st = render_queue::run_job(conn, "j1", &mut exec, &RunControl::default()).unwrap();
    assert_eq!(st, queue::JobState::Completed);
    assert_eq!(exec.made, vec!["s0", "s1"]);

    let joined = assembly::concat_segments(
        &ff,
        &[clips.join("s0.mp4"), clips.join("s1.mp4")],
        &e.dir.join("out.mp4"),
        30,
        192,
        336,
    )
    .unwrap();
    let info = media_core::probe::probe(&joined).unwrap();
    assert!(
        (info.duration_s - 2.0).abs() < 0.3,
        "durasi setelah pemulihan {}",
        info.duration_s
    );
}
