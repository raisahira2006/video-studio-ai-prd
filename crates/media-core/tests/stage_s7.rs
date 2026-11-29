//! Uji S7 (mesin status): satu command untuk wizard & kanban, guard per §2.1.
//!
//! Yang dibuktikan: setiap guard punya jalan "boleh" dan "ditolak", maju hanya
//! satu langkah, mundur selalu boleh kecuali saat render berjalan, dan UI tidak
//! punya jalan lain menulis `pipeline_stage`.

use media_core::db;
use media_core::stage::{self, Stage, StageError};
use media_core::{queue, script};

fn setup(tag: &str) -> (rusqlite::Connection, std::path::PathBuf) {
    let d = std::env::temp_dir().join(format!("vs-s7-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let path = d.join("app.db");
    let (conn, _) = db::open(&path).unwrap();
    conn.execute(
        "INSERT INTO workspace (id,name,slug) VALUES ('ws','WS','ws')",
        [],
    )
    .unwrap();
    (conn, path)
}

fn project(conn: &rusqlite::Connection, id: &str) {
    conn.execute(
        "INSERT INTO project (id,workspace_id,title,category_id) VALUES (?1,'ws','P','short')",
        [id],
    )
    .unwrap();
}

fn brief(conn: &rusqlite::Connection, id: &str, topic: &str) {
    // id brief unik; pemanggilan kedua di satu proyek memakai suffix urut.
    let n: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM brief WHERE project_id = ?1",
            [id],
            |r| r.get(0),
        )
        .unwrap();
    conn.execute(
        "INSERT INTO brief (id,project_id,topic) VALUES (?1,?2,?3)",
        rusqlite::params![format!("b-{id}-{n}"), id, topic],
    )
    .unwrap();
}

fn shots(conn: &rusqlite::Connection, id: &str, roles: &[(&str, &str, Option<&str>)]) {
    let base: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM shot WHERE project_id = ?1",
            [id],
            |r| r.get(0),
        )
        .unwrap();
    for (i, (shot_id, role, asset_kind)) in roles.iter().enumerate() {
        let kind = asset_kind.unwrap_or("video");
        let i = base as usize + i;
        conn.execute(
            "INSERT INTO shot (id,project_id,order_index,role,target_duration_ms,asset_kind)
             VALUES (?1,?2,?3,?4,3000,?5)",
            rusqlite::params![format!("{id}-{shot_id}"), id, i as i64, role, kind],
        )
        .unwrap();
    }
}

fn template(conn: &rusqlite::Connection, id: &str, slots: &[&str]) {
    conn.execute(
        "INSERT INTO template (id,name,category_id,aspect_ratio,engine,manifest_json,required_slots_json)
         VALUES (?1,'T','short','9:16','html_react','{}',?2)",
        rusqlite::params![id, serde_json::to_string(slots).unwrap()],
    )
    .unwrap();
}

fn approve_script(conn: &rusqlite::Connection, id: &str) -> String {
    let content = serde_json::json!({"hook":"h","shots":[{"vo":"v"}],"cta":"c"});
    script::insert_generated(conn, id, &content, "id-ID", None, None).unwrap();
    script::approve(conn, id).unwrap().approved_hash.unwrap()
}

fn ready_variant(conn: &rusqlite::Connection, id: &str) {
    conn.execute(
        "INSERT INTO project_variant (id,project_id,platform,aspect_ratio,status)
         VALUES (?1,?2,'youtube_shorts','9:16','ready')",
        rusqlite::params![format!("v-{id}"), id],
    )
    .unwrap();
}

// ------------------------------------------------------------ satu-satunya penulis

#[test]
fn stage_starts_at_idea_and_only_set_stage_writes_it() {
    let (conn, _) = setup("init");
    project(&conn, "p");
    assert_eq!(stage::current_stage(&conn, "p").unwrap(), Stage::Idea);
    stage::set_stage(&conn, "p", Stage::Script).unwrap_err(); // brief belum ada
    assert_eq!(
        stage::current_stage(&conn, "p").unwrap(),
        Stage::Idea,
        "gagal guard tidak boleh mengubah stage"
    );
}

#[test]
fn unknown_project_is_reported() {
    let (conn, _) = setup("nop");
    let e = stage::current_stage(&conn, "tidak-ada").unwrap_err();
    assert!(matches!(e, StageError::NotFound(_)));
}

// ------------------------------------------------------------ guard: brief

#[test]
fn script_stage_requires_brief_with_topic() {
    let (conn, _) = setup("brief");
    project(&conn, "p");
    assert_eq!(
        stage::set_stage(&conn, "p", Stage::Script).unwrap_err(),
        StageError::BriefMissing
    );

    // Brief kosong (spasi) tidak dihitung.
    brief(&conn, "p", "   ");
    assert_eq!(
        stage::set_stage(&conn, "p", Stage::Script).unwrap_err(),
        StageError::BriefMissing
    );

    brief(&conn, "p", "Topik nyata");
    assert_eq!(
        stage::set_stage(&conn, "p", Stage::Script).unwrap(),
        Stage::Script
    );
}

// ------------------------------------------------------------ guard: script

#[test]
fn assets_stage_requires_script_version() {
    let (conn, _) = setup("script");
    project(&conn, "p");
    brief(&conn, "p", "t");
    stage::set_stage(&conn, "p", Stage::Script).unwrap();
    assert_eq!(
        stage::set_stage(&conn, "p", Stage::Assets).unwrap_err(),
        StageError::ScriptEmpty
    );

    script::insert_generated(
        &conn,
        "p",
        &serde_json::json!({"hook":"h","shots":[{"vo":"v"}],"cta":"c"}),
        "id-ID",
        None,
        None,
    )
    .unwrap();
    assert_eq!(
        stage::set_stage(&conn, "p", Stage::Assets).unwrap(),
        Stage::Assets
    );
}

// ------------------------------------------------------------ guard: assets

#[test]
fn template_stage_requires_every_shot_to_have_a_visual_source() {
    let (conn, _) = setup("assets");
    project(&conn, "p");
    brief(&conn, "p", "t");
    stage::set_stage(&conn, "p", Stage::Script).unwrap();
    script::insert_generated(
        &conn,
        "p",
        &serde_json::json!({"hook":"h","shots":[{"vo":"v"}],"cta":"c"}),
        "id-ID",
        None,
        None,
    )
    .unwrap();
    stage::set_stage(&conn, "p", Stage::Assets).unwrap();

    shots(
        &conn,
        "p",
        &[("s0", "hook", Some("video")), ("s1", "cta", Some("none"))],
    );
    // s1 asset_kind = 'none' dan tanpa generated_asset → ditolak, shot-nya disebut.
    match stage::set_stage(&conn, "p", Stage::Template).unwrap_err() {
        StageError::NoAssetRequiredShot { shot } => assert!(shot.contains("s1"), "{shot}"),
        other => panic!("{other:?}"),
    }

    // Shot dengan generated_asset_id boleh asset_kind 'none'.
    conn.execute("INSERT INTO asset (id,sha256,kind,rel_path,ext,bytes,source_kind) VALUES ('a1',?1,'video','assets/x.mp4','mp4',10,'ai_generated')", ["0".repeat(64)]).unwrap();
    conn.execute(
        "UPDATE shot SET generated_asset_id='a1' WHERE id='p-s1'",
        [],
    )
    .unwrap();
    assert_eq!(
        stage::set_stage(&conn, "p", Stage::Template).unwrap(),
        Stage::Template
    );
}

// ------------------------------------------------------------ guard: template

#[test]
fn review_stage_requires_template_and_filled_slots() {
    let (conn, _) = setup("template");
    project(&conn, "p");
    brief(&conn, "p", "t");
    stage::set_stage(&conn, "p", Stage::Script).unwrap();
    script::insert_generated(
        &conn,
        "p",
        &serde_json::json!({"hook":"h","shots":[{"vo":"v"}],"cta":"c"}),
        "id-ID",
        None,
        None,
    )
    .unwrap();
    stage::set_stage(&conn, "p", Stage::Assets).unwrap();
    shots(&conn, "p", &[("s0", "hook", Some("video"))]);
    stage::set_stage(&conn, "p", Stage::Template).unwrap();

    // Tanpa template.
    let e = stage::set_stage(&conn, "p", Stage::Review).unwrap_err();
    assert!(e.to_string().contains("belum memilih template"), "{e}");

    template(&conn, "tpl", &["hook", "cta"]);
    conn.execute("UPDATE project SET template_id='tpl' WHERE id='p'", [])
        .unwrap();
    // Slot 'cta' belum ada shot-nya.
    match stage::set_stage(&conn, "p", Stage::Review).unwrap_err() {
        StageError::TemplateSlotMissing(m) => assert!(m.contains("cta"), "{m}"),
        other => panic!("{other:?}"),
    }

    shots(&conn, "p", &[("s1", "cta", Some("image"))]);
    assert_eq!(
        stage::set_stage(&conn, "p", Stage::Review).unwrap(),
        Stage::Review
    );
}

// ------------------------------------------------------------ guard: render

fn to_review(conn: &rusqlite::Connection) {
    project(conn, "p");
    brief(conn, "p", "t");
    stage::set_stage(conn, "p", Stage::Script).unwrap();
    script::insert_generated(
        conn,
        "p",
        &serde_json::json!({"hook":"h","shots":[{"vo":"v"}],"cta":"c"}),
        "id-ID",
        None,
        None,
    )
    .unwrap();
    stage::set_stage(conn, "p", Stage::Assets).unwrap();
    shots(conn, "p", &[("s0", "hook", Some("video"))]);
    stage::set_stage(conn, "p", Stage::Template).unwrap();
    template(conn, "tpl", &["hook"]);
    conn.execute("UPDATE project SET template_id='tpl' WHERE id='p'", [])
        .unwrap();
    stage::set_stage(conn, "p", Stage::Review).unwrap();
}

#[test]
fn render_stage_requires_fresh_approval() {
    let (conn, _) = setup("render1");
    to_review(&conn);
    // Belum ada approval.
    match stage::set_stage(&conn, "p", Stage::Render).unwrap_err() {
        StageError::ApprovalStale(_) => {}
        other => panic!("{other:?}"),
    }
}

#[test]
fn render_stage_requires_acked_estimate() {
    let (conn, _) = setup("render2");
    to_review(&conn);
    approve_script(&conn, "p");
    let e = stage::set_stage(&conn, "p", Stage::Render).unwrap_err();
    assert_eq!(e, StageError::EstimateUnacked);

    conn.execute(
        "UPDATE project SET metadata_json='{\"estimate_ack\":true}' WHERE id='p'",
        [],
    )
    .unwrap();
    assert_eq!(
        stage::set_stage(&conn, "p", Stage::Render).unwrap(),
        Stage::Render
    );
}

#[test]
fn render_stage_blocked_by_compliance_fail_variant() {
    let (conn, _) = setup("render3");
    to_review(&conn);
    approve_script(&conn, "p");
    conn.execute(
        "UPDATE project SET metadata_json='{\"estimate_ack\":true}' WHERE id='p'",
        [],
    )
    .unwrap();
    // Varian yang gagal compliance → view gate can_render = 0.
    ready_variant(&conn, "p");
    conn.execute(
        "UPDATE project_variant SET status='failed' WHERE id='v-p'",
        [],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO compliance_check (id,project_id,variant_id,ruleset_id,status)
         VALUES ('c1','p','v-p','rs_shopee_2026_11','fail')",
        [],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO compliance_finding (check_id,rule_code,severity,message) VALUES ('c1','SH-02','error','x')",
        [],
    )
    .unwrap();
    let e = stage::set_stage(&conn, "p", Stage::Render).unwrap_err();
    assert!(matches!(e, StageError::PreflightFailed(_)), "{e:?}");
}

#[test]
fn stale_approval_blocks_render_after_edit() {
    let (conn, _) = setup("render4");
    to_review(&conn);
    approve_script(&conn, "p");
    conn.execute(
        "UPDATE project SET metadata_json='{\"estimate_ack\":true}' WHERE id='p'",
        [],
    )
    .unwrap();
    // Edit isi → approval lama menjadi basi.
    script::update_content(
        &conn,
        "p",
        &serde_json::json!({"hook":"baru","shots":[{"vo":"v"}],"cta":"c"}),
    )
    .unwrap();
    let e = stage::set_stage(&conn, "p", Stage::Render).unwrap_err();
    assert!(matches!(e, StageError::ApprovalStale(_)), "{e:?}");
}

// ------------------------------------------------------------ guard: done/archived

#[test]
fn done_stage_requires_ready_variant() {
    let (conn, _) = setup("done");
    to_review(&conn);
    approve_script(&conn, "p");
    conn.execute(
        "UPDATE project SET metadata_json='{\"estimate_ack\":true}' WHERE id='p'",
        [],
    )
    .unwrap();
    stage::set_stage(&conn, "p", Stage::Render).unwrap();
    let e = stage::set_stage(&conn, "p", Stage::Done).unwrap_err();
    assert_eq!(e, StageError::NoReadyVariant);

    ready_variant(&conn, "p");
    assert_eq!(
        stage::set_stage(&conn, "p", Stage::Done).unwrap(),
        Stage::Done
    );
}

#[test]
fn archived_requires_no_running_job_and_backwards_is_allowed() {
    let (conn, _) = setup("arch");
    to_review(&conn);
    approve_script(&conn, "p");
    conn.execute(
        "UPDATE project SET metadata_json='{\"estimate_ack\":true}' WHERE id='p'",
        [],
    )
    .unwrap();
    stage::set_stage(&conn, "p", Stage::Render).unwrap();
    ready_variant(&conn, "p");
    stage::set_stage(&conn, "p", Stage::Done).unwrap();

    // Job berjalan → menolak arsip.
    let mut c = conn;
    queue::create_job(
        &mut c,
        "j1",
        "p",
        None,
        "h",
        None,
        &[queue::NewUnit {
            shot_id: "p-s0".into(),
            kind: "tts".into(),
            provider_id: None,
            model_id: None,
            prompt: "x".into(),
        }],
    )
    .unwrap();
    queue::transition_job(&c, "j1", queue::JobState::Running).unwrap();
    assert_eq!(
        stage::set_stage(&c, "p", Stage::Archived).unwrap_err(),
        StageError::RenderRunning
    );

    queue::transition_job(&c, "j1", queue::JobState::Completed).unwrap();
    assert_eq!(
        stage::set_stage(&c, "p", Stage::Archived).unwrap(),
        Stage::Archived
    );

    // Mundur dari archived → review (selalu boleh) dan archived_at dibersihkan.
    conn_exec_archived(&c);
    assert_eq!(
        stage::set_stage(&c, "p", Stage::Review).unwrap(),
        Stage::Review
    );
    let archived_at: Option<String> = c
        .query_row("SELECT archived_at FROM project WHERE id='p'", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert!(
        archived_at.is_none(),
        "kembali dari arsip harus menghapus archived_at"
    );
}

fn conn_exec_archived(conn: &rusqlite::Connection) {
    conn.execute(
        "UPDATE project SET archived_at='2026-11-30' WHERE id='p'",
        [],
    )
    .unwrap();
}

// ------------------------------------------------------------ bentuk transisi

#[test]
fn forward_movement_must_be_one_step() {
    let (conn, _) = setup("onestep");
    project(&conn, "p");
    brief(&conn, "p", "t");
    let e = stage::set_stage(&conn, "p", Stage::Template).unwrap_err();
    assert!(matches!(e, StageError::IllegalTransition(_)), "{e:?}");
    assert!(e.to_string().contains("satu langkah"), "{e}");
}

#[test]
fn backwards_is_always_allowed() {
    let (conn, _) = setup("back");
    to_review(&conn);
    assert_eq!(
        stage::set_stage(&conn, "p", Stage::Idea).unwrap(),
        Stage::Idea
    );
    let only_guarded: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM render_job WHERE project_id='p' AND state='running'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(only_guarded, 0);
}

#[test]
fn leaving_render_with_running_job_is_refused() {
    let (conn, _) = setup("leaveRender");
    let mut c = conn;
    to_review(&c);
    approve_script(&c, "p");
    c.execute(
        "UPDATE project SET metadata_json='{\"estimate_ack\":true}' WHERE id='p'",
        [],
    )
    .unwrap();
    stage::set_stage(&c, "p", Stage::Render).unwrap();
    queue::create_job(
        &mut c,
        "j1",
        "p",
        None,
        "h",
        None,
        &[queue::NewUnit {
            shot_id: "p-s0".into(),
            kind: "tts".into(),
            provider_id: None,
            model_id: None,
            prompt: "x".into(),
        }],
    )
    .unwrap();
    queue::transition_job(&c, "j1", queue::JobState::Running).unwrap();
    assert_eq!(
        stage::set_stage(&c, "p", Stage::Review).unwrap_err(),
        StageError::RenderRunning
    );
    queue::transition_job(&c, "j1", queue::JobState::Paused).unwrap();
    assert_eq!(
        stage::set_stage(&c, "p", Stage::Review).unwrap(),
        Stage::Review
    );
}

#[test]
fn moving_to_same_stage_is_idempotent() {
    let (conn, _) = setup("same");
    project(&conn, "p");
    assert_eq!(
        stage::set_stage(&conn, "p", Stage::Idea).unwrap(),
        Stage::Idea
    );
}

// ------------------------------------------------------------ kanban & wizard

#[test]
fn kanban_board_excludes_archived_and_other_workspaces() {
    let (conn, _) = setup("board");
    project(&conn, "p1");
    project(&conn, "p2");
    brief(&conn, "p1", "t");
    stage::set_stage(&conn, "p1", Stage::Script).unwrap();
    conn.execute(
        "UPDATE project SET archived_at='2026-11-30', pipeline_stage='archived' WHERE id='p2'",
        [],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO workspace (id,name,slug) VALUES ('ws2','WS2','ws2')",
        [],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO project (id,workspace_id,title,category_id) VALUES ('p3','ws2','X','short')",
        [],
    )
    .unwrap();

    let b = stage::board(&conn, "ws").unwrap();
    let ids: Vec<&str> = b.iter().map(|c| c.project_id.as_str()).collect();
    assert_eq!(ids, vec!["p1"], "board: {ids:?}");
    assert_eq!(b[0].stage, "script");
    assert_eq!(b.len(), 1);
}

#[test]
fn next_step_reports_target_and_reason_for_disabled_button() {
    let (conn, _) = setup("next");
    project(&conn, "p");
    let (to, guard) = stage::next_step(&conn, "p").unwrap().unwrap();
    assert_eq!(to, Stage::Script);
    assert_eq!(guard, Some(StageError::BriefMissing));

    brief(&conn, "p", "t");
    let (to2, guard2) = stage::next_step(&conn, "p").unwrap().unwrap();
    assert_eq!(to2, Stage::Script);
    assert_eq!(guard2, None, "guard terpenuhi → tombol aktif");
}

#[test]
fn queue_rows_report_progress_and_errors() {
    let (conn, _) = setup("queue");
    let mut c = conn;
    project(&c, "p");
    shots(&c, "p", &[("s0", "hook", Some("video"))]);
    queue::create_job(
        &mut c,
        "j1",
        "p",
        None,
        "h",
        None,
        &[queue::NewUnit {
            shot_id: "p-s0".into(),
            kind: "tts".into(),
            provider_id: None,
            model_id: None,
            prompt: "x".into(),
        }],
    )
    .unwrap();
    let rows = stage::queue_rows(&c, "p").unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].state, "queued");
    assert_eq!(rows[0].units_total, 1);
    assert_eq!(rows[0].progress_pct, 0.0);
}

#[test]
fn kanban_columns_match_fsd() {
    let cols: Vec<&str> = Stage::kanban_columns().iter().map(|s| s.as_str()).collect();
    assert_eq!(
        cols,
        vec!["idea", "script", "assets", "template", "review", "render", "done"]
    );
}

/// Regresi (ditemukan saat S7): id script dulu `sha256(konten)`, sehingga dua
/// proyek dengan script identik menabrak PRIMARY KEY. Script yang sama di dua
/// proyek adalah hal biasa (template/preset), bukan kondisi error.
#[test]
fn identical_script_content_in_two_projects_does_not_collide() {
    let (conn, _) = setup("collide");
    let content = serde_json::json!({"hook":"h","shots":[{"vo":"v"}],"cta":"c"});
    project(&conn, "p1");
    project(&conn, "p2");
    let a = script::insert_generated(&conn, "p1", &content, "id-ID", None, None).unwrap();
    let b = script::insert_generated(&conn, "p2", &content, "id-ID", None, None).unwrap();
    assert_ne!(a.id, b.id, "id harus unik per proyek, bukan per konten");
    assert_eq!(
        a.content_json, b.content_json,
        "konten identik tetap tersimpan identik"
    );

    // Approval keduanya independen.
    script::approve(&conn, "p1").unwrap();
    assert!(script::render_gate(&conn, "p1").is_ok());
    assert!(
        script::render_gate(&conn, "p2").is_err(),
        "approval p1 tidak boleh membuka p2"
    );
}
