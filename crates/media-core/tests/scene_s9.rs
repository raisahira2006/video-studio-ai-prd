//! Uji S9: animasi 3D — aturan yang bisa membuat render mahal salah total.
//!
//! Semua uji memakai data, tidak butuh GPU/Blender. Fokus: E3D-01..E3D-06 dan
//! E3D-08 (jalur render), plus kejujuran laporan precheck (daftar "tidak
//! diperiksa").

use media_core::db;
use media_core::scene::{self, Beat, Cue, FactRow, ObjectSample, PrecheckReport, SceneError};

fn setup(tag: &str) -> rusqlite::Connection {
    let d = std::env::temp_dir().join(format!("vs-s9-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let (conn, _) = db::open(&d.join("app.db")).unwrap();
    conn.execute(
        "INSERT INTO workspace (id,name,slug) VALUES ('ws','WS','ws')",
        [],
    )
    .unwrap();
    conn.execute("INSERT INTO project (id,workspace_id,title,category_id) VALUES ('p','ws','P','explainer3d')", [])
        .unwrap();
    conn
}

fn fact(id: &str, value: &str, status: &str, source: Option<&str>) -> FactRow {
    FactRow {
        id: id.into(),
        claim: format!("klaim {id}"),
        value: value.into(),
        unit: None,
        source_url: source.map(|s| s.into()),
        status: status.into(),
    }
}

// ------------------------------------------------------------- rantai (E3D-01)

#[test]
fn decision_without_new_problem_breaks_chain() {
    let beats = vec![
        Beat {
            id: "b1".into(),
            kind: "problem".into(),
            title: "x".into(),
            new_problem: None,
        },
        Beat {
            id: "b2".into(),
            kind: "decision".into(),
            title: "y".into(),
            new_problem: None,
        },
    ];
    match scene::validate_chain(&beats).unwrap_err() {
        SceneError::ChainBroken { beat } => assert_eq!(beat, "b2"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn decision_with_empty_or_whitespace_new_problem_breaks_chain() {
    for np in ["", "   ", "\n\t"] {
        let beats = vec![Beat {
            id: "b".into(),
            kind: "decision".into(),
            title: "t".into(),
            new_problem: Some(np.into()),
        }];
        assert!(
            matches!(
                scene::validate_chain(&beats),
                Err(SceneError::ChainBroken { .. })
            ),
            "np={np:?}"
        );
    }
}

#[test]
fn complete_chain_passes() {
    let beats = vec![
        Beat {
            id: "b1".into(),
            kind: "problem".into(),
            title: "problem".into(),
            new_problem: None,
        },
        Beat {
            id: "b2".into(),
            kind: "decision".into(),
            title: "decision".into(),
            new_problem: Some("masalah baru".into()),
        },
        Beat {
            id: "b3".into(),
            kind: "result".into(),
            title: "hasil".into(),
            new_problem: None,
        },
    ];
    assert!(scene::validate_chain(&beats).is_ok());
}

// ------------------------------------------------------------- angka (E3D-02)

#[test]
fn number_without_fact_is_rejected() {
    let facts = vec![fact(
        "f1",
        "1038",
        "checked",
        Some("https://example.com/src"),
    )];
    let e = scene::validate_numbers(&["1.038".into(), "2500".into()], &facts).unwrap_err();
    match e {
        SceneError::NumberNoFact { value } => assert_eq!(value, "2500"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn doubtful_fact_cannot_be_used() {
    let facts = vec![fact("f1", "1038", "doubtful", Some("https://example.com"))];
    match scene::validate_numbers(&["1038".into()], &facts).unwrap_err() {
        SceneError::FactUnusable { id, status } => {
            assert_eq!(id, "f1");
            assert_eq!(status, "doubtful");
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn checked_fact_without_source_is_not_usable() {
    for src in [None, Some(""), Some("   ")] {
        let facts = vec![fact("f1", "40", "checked", src)];
        assert!(
            matches!(
                scene::validate_numbers(&["40".into()], &facts),
                Err(SceneError::FactUnusable { .. })
            ),
            "source={src:?}"
        );
    }
}

#[test]
fn number_matching_tolerates_thousand_separators_and_percent() {
    let facts = vec![
        fact("f1", "1.038", "checked", Some("https://x")),
        fact("f2", "32%", "checked", Some("https://x")),
    ];
    scene::validate_numbers(
        &["1038".into(), "1,038".into(), "32%".into(), "32".into()],
        &facts,
    )
    .unwrap();
}

#[test]
fn extract_numbers_finds_standalone_and_percent() {
    let nums = scene::extract_numbers("Kecepatan naik 32% dan 1.038 unit, CR-V 2024");
    assert!(nums.contains(&"32%".to_string()), "{nums:?}");
    assert!(nums.contains(&"1.038".to_string()), "{nums:?}");
    assert!(nums.contains(&"2024".to_string()), "{nums:?}");
}

// ------------------------------------------------------- cue berbasis kata (E3D-03)

#[test]
fn absolute_timestamps_in_scene_are_rejected() {
    let hits = scene::absolute_time_hits(
        "const t = 1.5; camera.position; cursor.at(2.4); period seconds: 3;",
    );
    assert!(
        !hits.is_empty(),
        "tidak ada temuan untuk source yang jelas memakai detik"
    );
    assert!(hits.iter().any(|h| h.contains("t =")), "{hits:?}");
    assert!(hits.iter().any(|h| h.contains("seconds:")), "{hits:?}");
}

#[test]
fn word_based_cues_are_not_flagged() {
    let clean = "const t = T('S05','bar') + 0.12; const u = T('S06','retak');";
    assert!(
        scene::absolute_time_hits(clean).is_empty(),
        "{:?}",
        scene::absolute_time_hits(clean)
    );
}

#[test]
fn aspect_ratio_is_not_mistaken_for_timestamp() {
    // '9:16' adalah rasio; tidak boleh dilaporkan sebagai 0:03-style timestamp.
    let hits = scene::absolute_time_hits("const aspect = '9:16'; render(1080,1920);");
    assert!(hits.is_empty(), "{hits:?}");
}

#[test]
fn cue_resolves_to_word_index_and_reports_missing_word() {
    let sentences = vec![(
        "S05".to_string(),
        "Piston bergerak naik dan turun".to_string(),
    )];
    let cue = Cue {
        sentence_id: "S05".into(),
        word: "naik".into(),
        nth: 0,
        offset_s: 0.12,
    };
    let idx = scene::resolve_cue(&cue, &sentences).unwrap();
    assert!(idx > 0.0);

    // Kata tidak ada.
    let bad = Cue {
        sentence_id: "S05".into(),
        word: "dihantam".into(),
        nth: 0,
        offset_s: 0.0,
    };
    assert!(matches!(
        scene::resolve_cue(&bad, &sentences),
        Err(SceneError::CueWordNotFound { .. })
    ));

    // nth melebihi kemunculan.
    let bad2 = Cue {
        sentence_id: "S05".into(),
        word: "naik".into(),
        nth: 3,
        offset_s: 0.0,
    };
    assert!(matches!(
        scene::resolve_cue(&bad2, &sentences),
        Err(SceneError::CueWordNotFound { .. })
    ));

    // Kalimat tidak dikenal.
    let bad3 = Cue {
        sentence_id: "S99".into(),
        word: "naik".into(),
        nth: 0,
        offset_s: 0.0,
    };
    assert!(matches!(
        scene::resolve_cue(&bad3, &sentences),
        Err(SceneError::CueWordNotFound { .. })
    ));
}

#[test]
fn cue_requires_word_boundary_match() {
    let sentences = vec![("S1".to_string(), "katup dan katupnya".to_string())];
    let cue = Cue {
        sentence_id: "S1".into(),
        word: "katup".into(),
        nth: 0,
        offset_s: 0.0,
    };
    assert!(scene::resolve_cue(&cue, &sentences).is_ok());
    // 'katup' ke-2 tidak ada sebagai kata utuh ('katupnya' bukan 'katup').
    let cue2 = Cue {
        sentence_id: "S1".into(),
        word: "katup".into(),
        nth: 1,
        offset_s: 0.0,
    };
    assert!(matches!(
        scene::resolve_cue(&cue2, &sentences),
        Err(SceneError::CueWordNotFound { .. })
    ));
}

// --------------------------------------------------------- token risiko (E3D-04)

#[test]
fn numbers_and_acronyms_are_low_confidence() {
    for t in ["1038", "32%", "CR-V", "AI", "2024"] {
        assert!(scene::is_low_confidence_token(t), "{t}");
    }
    for t in ["katup", "naik", ""] {
        assert!(!scene::is_low_confidence_token(t), "{t}");
    }
}

// -------------------------------------------------------------- precheck (E3D-06)

fn ok_sample(frame: u32, camera: [f64; 3], brightness: f64) -> ObjectSample {
    ObjectSample {
        frame,
        visible: true,
        camera: Some(camera),
        brightness: Some(brightness),
    }
}

#[test]
fn clean_animation_passes_precheck() {
    let series = vec![
        ok_sample(0, [0.0, 0.0, 5.0], 0.5),
        ok_sample(1, [0.0, 0.0, 5.0], 0.5),
        ok_sample(2, [0.0, 0.1, 5.0], 0.5),
    ];
    let facts = vec![fact("f1", "40", "checked", Some("https://x"))];
    let rep = scene::precheck(
        &[("piston".into(), series)],
        &["40".into()],
        &facts,
        1.0,
        0.4,
    );
    assert_eq!(rep.status, "pass", "{rep:?}");
    assert!(rep.camera_jumps.is_empty() && rep.one_frame_flashes.is_empty());
}

#[test]
fn camera_jump_is_detected_with_frame_number() {
    let series = vec![
        ok_sample(0, [0.0, 0.0, 5.0], 0.5),
        ok_sample(1, [10.0, 0.0, 5.0], 0.5), // lompatan 10 unit
        ok_sample(2, [10.0, 0.0, 5.0], 0.5),
    ];
    let rep = scene::precheck(&[("p".into(), series)], &[], &[], 1.0, 0.4);
    assert_eq!(rep.camera_jumps, vec![1], "{rep:?}");
    assert_eq!(rep.status, "fail");
}

#[test]
fn object_reappearing_after_disappearing_is_detected() {
    let series = vec![
        ok_sample(0, [0.0; 3], 0.5),
        ObjectSample {
            frame: 1,
            visible: false,
            camera: None,
            brightness: None,
        },
        ok_sample(2, [0.0; 3], 0.5),
    ];
    let rep = scene::precheck(&[("katup".into(), series)], &[], &[], 1.0, 0.4);
    assert_eq!(rep.reappeared_objects, vec!["katup"]);
    assert_eq!(rep.status, "fail");
}

#[test]
fn one_frame_flash_peak_is_reported() {
    let series = vec![
        ok_sample(0, [0.0; 3], 0.4),
        ok_sample(1, [0.0; 3], 0.95), // kilatan satu frame
        ok_sample(2, [0.0; 3], 0.4),
    ];
    let rep = scene::precheck(&[("lensa".into(), series)], &[], &[], 1.0, 0.4);
    assert_eq!(rep.one_frame_flashes, vec![1], "{rep:?}");
}

#[test]
fn sustained_brightness_is_not_a_flash() {
    let series = vec![
        ok_sample(0, [0.0; 3], 0.4),
        ok_sample(1, [0.0; 3], 0.95),
        ok_sample(2, [0.0; 3], 0.95),
        ok_sample(3, [0.0; 3], 0.4),
    ];
    let rep = scene::precheck(&[("lampu".into(), series)], &[], &[], 1.0, 0.4);
    assert!(rep.one_frame_flashes.is_empty(), "{rep:?}");
}

#[test]
fn precheck_reports_unsourced_numbers_and_limits_disclosure() {
    let facts = vec![fact("f1", "40", "checked", Some("https://x"))];
    let rep = scene::precheck(&[], &["40".into(), "77".into()], &facts, 1.0, 0.4);
    assert_eq!(rep.unsourced_numbers, vec!["77"]);
    assert_eq!(rep.status, "fail");
    assert!(
        !rep.not_checked.is_empty(),
        "daftar 'tidak diperiksa' harus ada (E3D-09)"
    );
}

// ----------------------------------------------------------- jalur render (E3D-08)

#[test]
fn needs_real_mesh_without_blender_is_reported() {
    assert_eq!(scene::render_path(false, false).unwrap(), "threejs");
    assert_eq!(scene::render_path(true, true).unwrap(), "blender");
    assert_eq!(
        scene::render_path(true, false).unwrap_err(),
        SceneError::BlenderMissing
    );
}

// ------------------------------------------------------- persist & gate (E3D-05)

#[test]
fn failed_scene_blocks_render_and_pass_clears_gate() {
    let conn = setup("gate");
    conn.execute(
        "INSERT INTO scene_file (id,project_id,shot_index,engine,code_path,check_status)
         VALUES ('sc1','p',2,'threejs','scenes/a.tsx','pending')",
        [],
    )
    .unwrap();
    // Pending → blokir.
    let e = scene::render_gate(&conn, "p").unwrap_err();
    assert!(e.to_string().contains("pending"), "{e}");
    assert!(e.to_string().contains("scene sc1"), "{e}");

    let ok = PrecheckReport {
        status: "pass".into(),
        camera_jumps: vec![],
        reappeared_objects: vec![],
        one_frame_flashes: vec![],
        unsourced_numbers: vec![],
        not_checked: vec![],
    };
    scene::persist_check(&conn, "sc1", &ok).unwrap();
    scene::render_gate(&conn, "p").unwrap();

    // Fail → blokir lagi (bukan "sekali pass selalu pass").
    let bad = PrecheckReport {
        status: "fail".into(),
        camera_jumps: vec![7],
        ..ok
    };
    scene::persist_check(&conn, "sc1", &bad).unwrap();
    let e2 = scene::render_gate(&conn, "p").unwrap_err();
    assert!(matches!(e2, SceneError::PrecheckFailed(_)));
}

#[test]
fn time_binding_round_trips_through_db() {
    let conn = setup("binding");
    conn.execute(
        "INSERT INTO shot (id,project_id,order_index,role,target_duration_ms,asset_kind)
         VALUES ('s1','p',0,'hook',3000,'three_scene')",
        [],
    )
    .unwrap();
    assert!(scene::time_binding(&conn, "s1").unwrap().is_none());
    let cue = Cue {
        sentence_id: "S05".into(),
        word: "bar".into(),
        nth: 1,
        offset_s: 0.12,
    };
    scene::save_time_binding(&conn, "s1", &cue).unwrap();
    assert_eq!(scene::time_binding(&conn, "s1").unwrap(), Some(cue));
}
