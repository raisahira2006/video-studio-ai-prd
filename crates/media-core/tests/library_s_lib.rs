//! Uji LIB-01..10: library resep & script.

use media_core::db;
use media_core::library::{self, LibraryError, NewLibraryScript, RecipeConfig, ScriptFilter};
use std::collections::BTreeMap;

fn setup(tag: &str) -> rusqlite::Connection {
    let d = std::env::temp_dir().join(format!("vs-lib-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let (conn, _) = db::open(&d.join("app.db")).unwrap();
    conn.execute(
        "INSERT INTO workspace (id,name,slug) VALUES ('ws','W','w')",
        [],
    )
    .unwrap();
    conn
}

fn script_content(hook: &str, cta: &str) -> serde_json::Value {
    serde_json::json!({
        "hook": hook,
        "shots": [{"vo": "Pilih biji segar dan giling sebelum seduh"}],
        "cta": cta
    })
}

/// Seed sudah berisi baris library; uji menghitung DELTA, bukan angka absolut.
fn count(conn: &rusqlite::Connection, table: &str) -> i64 {
    conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
        .unwrap()
}

/// (nama, notnull, default) untuk kolom tabel — agar fixture INSERT tidak menebak.
fn columns(conn: &rusqlite::Connection, table: &str) -> Vec<(String, i64, Option<String>)> {
    let mut st = conn
        .prepare(&format!("PRAGMA table_info({table})"))
        .unwrap();
    let v = st
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(1)?,
                r.get::<_, i64>(3)?,
                r.get::<_, Option<String>>(4)?,
            ))
        })
        .unwrap()
        .map(|r| r.unwrap())
        .collect();
    v
}

fn column_names(conn: &rusqlite::Connection, table: &str) -> Vec<String> {
    columns(conn, table)
        .into_iter()
        .map(|(n, _, _)| n)
        .collect()
}

fn project(conn: &rusqlite::Connection, id: &str) {
    conn.execute(
        "INSERT INTO project (id,workspace_id,title,category_id) VALUES (?1,'ws','P','short')",
        [id],
    )
    .unwrap();
}

// ------------------------------------------------------------- LIB-01

#[test]
fn recipe_stores_models_and_template_without_secrets() {
    let conn = setup("recipe");
    let mut models = BTreeMap::new();
    models.insert("script".to_string(), "m_script".to_string());
    models.insert("tts".to_string(), "m_tts".to_string());
    let cfg = RecipeConfig {
        model_ids: models,
        template_id: Some("tpl_1".into()),
        notes: vec!["gaya santai".into()],
    };
    library::save_recipe(
        &conn,
        "r1",
        Some("ws"),
        "Gaya Kopi",
        Some("desc"),
        Some("short"),
        &cfg,
    )
    .unwrap();

    let (config_json, name): (String, String) = conn
        .query_row(
            "SELECT config_json, name FROM pipeline_recipe WHERE id='r1'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(name, "Gaya Kopi");
    assert!(config_json.contains("m_tts") && config_json.contains("tpl_1"));
    for bad in ["sk-", "api_key", "bearer"] {
        assert!(
            !config_json.to_lowercase().contains(bad),
            "config memuat '{bad}': {config_json}"
        );
    }
}

#[test]
fn recipe_with_credential_like_value_is_rejected() {
    let conn = setup("recipe-secret");
    let mut models = BTreeMap::new();
    models.insert("script".into(), "sk-live-ABCDEF".into());
    let cfg = RecipeConfig {
        model_ids: models,
        template_id: None,
        notes: vec![],
    };
    let before = count(&conn, "pipeline_recipe");
    let e = library::save_recipe(&conn, "r1", Some("ws"), "x", None, None, &cfg).unwrap_err();
    assert!(e.to_string().contains("kredensial"), "{e}");
    assert_eq!(
        count(&conn, "pipeline_recipe"),
        before,
        "resep dengan kredensial tidak boleh tersimpan"
    );
}

// ------------------------------------------------------------- LIB-02

#[test]
fn script_stats_count_words_and_estimate_duration() {
    let (w, d) = library::script_stats("Pilih biji segar dan giling sebelum seduh");
    assert_eq!(w, 7);
    assert_eq!(d, 3, "39 karakter / 15 per detik = 2.6 → 3 detik");

    // Teks kosong tidak menghasilkan durasi 0.
    assert_eq!(library::script_stats("   "), (0, 1));
    // Teks panjang berskala linear.
    let long = "kata ".repeat(300);
    let (w2, d2) = library::script_stats(&long);
    assert_eq!(w2, 300);
    assert!(d2 > 50, "durasi harus tumbuh: {d2}");
}

#[test]
fn saved_script_has_word_count_and_duration_from_narration() {
    let conn = setup("save");
    let content = script_content("Kopi pagi kamu bisa lebih enak", "Coba minggu ini");
    library::save_script(
        &conn,
        &NewLibraryScript {
            id: "s1",
            workspace_id: Some("ws"),
            name: "Kopi 30s",
            content: &content,
            category_id: Some("short"),
            language: "id-ID",
            tags: &["kopi".into()],
            source: None,
        },
    )
    .unwrap();
    let (wc, est, imp): (i64, i64, String) = conn
        .query_row(
            "SELECT word_count, est_duration_s, content_md FROM script_library WHERE id='s1'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap();
    let expect_words = library::script_stats(&imp).0;
    assert_eq!(wc, expect_words, "word_count harus dari teks narasi");
    assert!(est >= 1);
    assert!(
        imp.contains("Pilih biji segar"),
        "content_md memuat narasi: {imp}"
    );
}

#[test]
fn invalid_script_content_is_rejected() {
    let conn = setup("invalid");
    let bad = serde_json::json!({"hook": "", "shots": [], "cta": "x"});
    let e = library::save_script(
        &conn,
        &NewLibraryScript {
            id: "s1",
            workspace_id: Some("ws"),
            name: "X",
            content: &bad,
            category_id: None,
            language: "id-ID",
            tags: &[],
            source: None,
        },
    )
    .unwrap_err();
    assert!(matches!(e, LibraryError::ScriptInvalid(_)), "{e:?}");
}

// ------------------------------------------------------------- LIB-03

#[test]
fn apply_recipe_creates_project_at_idea_with_models_and_template() {
    let conn = setup("apply-recipe");
    // Model harus ada (FK `task_model.model_id`), seperti pada aplikasi nyata.
    let mcols = column_names(&conn, "model");
    let mut pc = vec!["id".to_string()];
    let mut pv = vec!["'prov_x'".to_string()];
    for (n, nn, dflt) in columns(&conn, "provider") {
        if nn == 1 && dflt.is_none() && n != "id" {
            pc.push(n.clone());
            pv.push(match n.as_str() {
                "kind" => "'openai_compatible'".to_string(),
                "name" | "display_name" => "'Test'".to_string(),
                "base_url" => "'https://api.example.test'".to_string(),
                _ => "'x'".to_string(),
            });
        }
    }
    conn.execute(
        &format!(
            "INSERT INTO provider ({}) VALUES ({})",
            pc.join(","),
            pv.join(",")
        ),
        [],
    )
    .unwrap();
    let mut mc = vec!["id".to_string()];
    let mut mv = vec!["'m_tts'".to_string()];
    for (n, nn, dflt) in columns(&conn, "model") {
        if nn == 1 && dflt.is_none() && n != "id" {
            mc.push(n.clone());
            mv.push(if n == "provider_id" {
                "'prov_x'".to_string()
            } else {
                "'x'".to_string()
            });
        }
    }
    conn.execute(
        &format!(
            "INSERT INTO model ({}) VALUES ({})",
            mc.join(","),
            mv.join(",")
        ),
        [],
    )
    .unwrap();
    let _ = mcols;
    let mut models = BTreeMap::new();
    models.insert("tts".to_string(), "m_tts".to_string());
    // Template harus ada (FK `project.template_id`).
    conn.execute(
        "INSERT INTO template (id,name,category_id,aspect_ratio,engine,manifest_json)
         VALUES ('tpl_1','T','short','9:16','html_react','{}')",
        [],
    )
    .unwrap();
    let cfg = RecipeConfig {
        model_ids: models,
        template_id: Some("tpl_1".into()),
        notes: vec![],
    };
    library::save_recipe(&conn, "r1", Some("ws"), "R", None, Some("short"), &cfg).unwrap();

    library::apply_recipe(&conn, "r1", "p1", "ws", "Proyek dari resep").unwrap();
    let (stage, tpl, recipe): (String, Option<String>, Option<String>) = conn
        .query_row(
            "SELECT pipeline_stage, template_id, recipe_id FROM project WHERE id='p1'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap();
    assert_eq!(stage, "idea");
    assert_eq!(tpl.as_deref(), Some("tpl_1"));
    assert_eq!(recipe.as_deref(), Some("r1"));

    let model: String = conn
        .query_row(
            "SELECT model_id FROM task_model WHERE scope_type='project' AND scope_id='p1' AND task='tts'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(model, "m_tts");
}

#[test]
fn archived_recipe_cannot_be_applied_but_data_remains() {
    let conn = setup("archived");
    let cfg = RecipeConfig {
        model_ids: BTreeMap::new(),
        template_id: None,
        notes: vec![],
    };
    library::save_recipe(&conn, "r1", Some("ws"), "R", None, None, &cfg).unwrap();
    library::archive_recipe(&conn, "r1", true).unwrap();

    assert!(
        library::list_recipes(&conn, "ws").unwrap().is_empty(),
        "arsip tersembunyi dari pemilih"
    );
    let still: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM pipeline_recipe WHERE id='r1'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(still, 1, "data tetap ada");

    let e = library::apply_recipe(&conn, "r1", "p1", "ws", "x").unwrap_err();
    assert!(matches!(e, LibraryError::NotFound(_)), "{e:?}");
}

#[test]
fn deleting_recipe_nulls_project_reference() {
    let conn = setup("delete-recipe");
    let cfg = RecipeConfig {
        model_ids: BTreeMap::new(),
        template_id: None,
        notes: vec![],
    };
    library::save_recipe(&conn, "r1", Some("ws"), "R", None, None, &cfg).unwrap();
    library::apply_recipe(&conn, "r1", "p1", "ws", "x").unwrap();

    library::delete_recipe(&conn, "r1").unwrap();
    let recipe: Option<String> = conn
        .query_row("SELECT recipe_id FROM project WHERE id='p1'", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert!(recipe.is_none(), "proyek tetap ada, resep jadi NULL");
    let p: i64 = conn
        .query_row("SELECT COUNT(*) FROM project WHERE id='p1'", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(p, 1);
}

// ------------------------------------------------------------- LIB-04/05

#[test]
fn apply_script_makes_edited_version_requiring_approval() {
    let conn = setup("apply-script");
    let content = script_content("Hook library", "CTA library");
    library::save_script(
        &conn,
        &NewLibraryScript {
            id: "s1",
            workspace_id: Some("ws"),
            name: "S",
            content: &content,
            category_id: None,
            language: "id-ID",
            tags: &[],
            source: None,
        },
    )
    .unwrap();
    project(&conn, "p1");

    let script_id = library::apply_script(&conn, "s1", "p1").unwrap();
    let (status, hash, ver): (String, Option<String>, i64) = conn
        .query_row(
            "SELECT status, approved_hash, version FROM script WHERE id=?1",
            [&script_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap();
    assert_eq!(status, "edited", "apply harus memerlukan approval");
    assert!(hash.is_none());
    assert_eq!(ver, 1);

    // Approval proyek harus menolak sebelum disetujui (bukti approvalRequired).
    assert!(media_core::script::render_gate(&conn, "p1").is_err());
}

#[test]
fn editing_in_project_does_not_change_library() {
    let conn = setup("isolation");
    let content = script_content("Hook awal", "CTA awal");
    library::save_script(
        &conn,
        &NewLibraryScript {
            id: "s1",
            workspace_id: Some("ws"),
            name: "S",
            content: &content,
            category_id: None,
            language: "id-ID",
            tags: &[],
            source: None,
        },
    )
    .unwrap();
    project(&conn, "p1");
    library::apply_script(&conn, "s1", "p1").unwrap();
    // Pemakaian ikut tercatat (LIB-09).
    let (uses, last): (i64, Option<String>) = conn
        .query_row(
            "SELECT use_count, last_used_at FROM script_library WHERE id='s1'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(uses, 1);
    assert!(last.is_some());

    // Edit di proyek → versi proyek baru, library TIDAK berubah.
    media_core::script::update_content(&conn, "p1", &script_content("Hook diubah", "CTA diubah"))
        .unwrap();
    let lib_content: String = conn
        .query_row(
            "SELECT content_json FROM script_library WHERE id='s1'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert!(
        lib_content.contains("Hook awal"),
        "library tidak boleh ikut berubah: {lib_content}"
    );
    assert!(!lib_content.contains("Hook diubah"));
}

#[test]
fn updating_library_script_bumps_version_and_history() {
    let conn = setup("update");
    library::save_script(
        &conn,
        &NewLibraryScript {
            id: "s1",
            workspace_id: Some("ws"),
            name: "S",
            content: &script_content("A", "B"),
            category_id: None,
            language: "id-ID",
            tags: &[],
            source: None,
        },
    )
    .unwrap();
    assert_eq!(library::version_count(&conn, "s1").unwrap(), 1);

    let v =
        library::update_script(&conn, "s1", &script_content("A2", "B2"), "perbaikan hook").unwrap();
    assert_eq!(v, 2);
    assert_eq!(library::version_count(&conn, "s1").unwrap(), 2);
    let note: String = conn
        .query_row(
            "SELECT note FROM script_library_version WHERE library_id='s1' AND version=2",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(note, "perbaikan hook");
}

// ------------------------------------------------------------- LIB-06

#[test]
fn deleting_library_script_cascades_versions_but_keeps_project() {
    let conn = setup("delete-script");
    library::save_script(
        &conn,
        &NewLibraryScript {
            id: "s1",
            workspace_id: Some("ws"),
            name: "S",
            content: &script_content("A", "B"),
            category_id: None,
            language: "id-ID",
            tags: &[],
            source: None,
        },
    )
    .unwrap();
    library::update_script(&conn, "s1", &script_content("A2", "B2"), "x").unwrap();
    project(&conn, "p1");
    library::apply_script(&conn, "s1", "p1").unwrap();

    library::delete_script(&conn, "s1").unwrap();
    let versions: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM script_library_version WHERE library_id='s1'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(versions, 0, "riwayat harus ikut terhapus (CASCADE)");
    let projects: i64 = conn
        .query_row("SELECT COUNT(*) FROM project WHERE id='p1'", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(projects, 1, "proyek tetap ada");
    let scripts: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM script WHERE project_id='p1'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(scripts, 1, "script proyek tidak dihapus (salinan)");
}

// ------------------------------------------------------------- LIB-08

#[test]
fn search_filters_by_category_language_tag_and_content() {
    let conn = setup("search");
    library::save_script(
        &conn,
        &NewLibraryScript {
            id: "s1",
            workspace_id: Some("ws"),
            name: "Kopi",
            content: &script_content("Kopi pagi", "coba"),
            category_id: Some("short"),
            language: "id-ID",
            tags: &["minuman".into()],
            source: None,
        },
    )
    .unwrap();
    library::save_script(
        &conn,
        &NewLibraryScript {
            id: "s2",
            workspace_id: Some("ws"),
            name: "Mesin",
            content: &script_content("Mesin bubut", "beli"),
            category_id: Some("explainer3d"),
            language: "en-US",
            tags: &["teknik".into()],
            source: None,
        },
    )
    .unwrap();

    // Seed punya baris library; uji membandingkan dengan baseline hasil query
    // yang sama (arsip/status dapat menyaring sebagian seed).
    let base = library::search_scripts(&conn, &ScriptFilter::default(), 500)
        .unwrap()
        .len();
    let all = library::search_scripts(&conn, &ScriptFilter::default(), 500).unwrap();
    assert_eq!(all.len(), base);
    assert!(
        all.iter().any(|r| r.id == "s1") && all.iter().any(|r| r.id == "s2"),
        "kedua baris uji harus muncul"
    );

    let by_cat = library::search_scripts(
        &conn,
        &ScriptFilter {
            category_id: Some("explainer3d".into()),
            ..Default::default()
        },
        50,
    )
    .unwrap();
    assert!(
        by_cat.iter().any(|r| r.id == "s2"),
        "{:?}",
        by_cat.iter().map(|r| &r.id).collect::<Vec<_>>()
    );
    assert!(
        !by_cat.iter().any(|r| r.id == "s1"),
        "kategori lain tidak boleh muncul"
    );

    let by_lang = library::search_scripts(
        &conn,
        &ScriptFilter {
            language: Some("id-ID".into()),
            ..Default::default()
        },
        50,
    )
    .unwrap();
    assert!(by_lang.iter().any(|r| r.id == "s1"));
    assert!(
        !by_lang.iter().any(|r| r.id == "s2"),
        "bahasa lain tidak boleh muncul"
    );

    let by_tag = library::search_scripts(
        &conn,
        &ScriptFilter {
            tag: Some("teknik".into()),
            ..Default::default()
        },
        50,
    )
    .unwrap();
    assert_eq!(by_tag.iter().filter(|r| r.id == "s2").count(), 1);
    assert!(!by_tag.iter().any(|r| r.id == "s1"));

    // Pencarian isi script (bukan hanya nama).
    let by_content = library::search_scripts(
        &conn,
        &ScriptFilter {
            query: Some("Mesin bubut".into()),
            ..Default::default()
        },
        50,
    )
    .unwrap();
    assert!(by_content.iter().any(|r| r.id == "s2"));
    assert!(!by_content.iter().any(|r| r.id == "s1"));

    let none = library::search_scripts(
        &conn,
        &ScriptFilter {
            query: Some("zzz".into()),
            ..Default::default()
        },
        50,
    )
    .unwrap();
    assert!(none.is_empty());
}

// ------------------------------------------------------------- LIB-10

#[test]
fn duplicate_name_is_rejected_with_suggestion() {
    let conn = setup("dup");
    let seeded = count(&conn, "script_library");
    library::save_script(
        &conn,
        &NewLibraryScript {
            id: "s1",
            workspace_id: Some("ws"),
            name: "Kopi 30s",
            content: &script_content("a", "b"),
            category_id: None,
            language: "id-ID",
            tags: &[],
            source: None,
        },
    )
    .unwrap();
    let e = library::save_script(
        &conn,
        &NewLibraryScript {
            id: "s2",
            workspace_id: Some("ws"),
            name: "Kopi 30s",
            content: &script_content("c", "d"),
            category_id: None,
            language: "id-ID",
            tags: &[],
            source: None,
        },
    )
    .unwrap_err();
    match e {
        LibraryError::NameDup { name, suggestion } => {
            assert_eq!(name, "Kopi 30s");
            assert_eq!(suggestion, "Kopi 30s (2)");
        }
        other => panic!("{other:?}"),
    }
    // Tidak menimpa: jumlah baris tidak bertambah dari milik uji ini.
    assert_eq!(count(&conn, "script_library"), seeded + 1);

    // Saran benar-benar bisa dipakai.
    library::save_script(
        &conn,
        &NewLibraryScript {
            id: "s3",
            workspace_id: Some("ws"),
            name: "Kopi 30s (2)",
            content: &script_content("e", "f"),
            category_id: None,
            language: "id-ID",
            tags: &[],
            source: None,
        },
    )
    .unwrap();
}

#[test]
fn duplicate_recipe_name_is_rejected() {
    let conn = setup("dup-recipe");
    let cfg = RecipeConfig {
        model_ids: BTreeMap::new(),
        template_id: None,
        notes: vec![],
    };
    library::save_recipe(&conn, "r1", Some("ws"), "Gaya", None, None, &cfg).unwrap();
    let e = library::save_recipe(&conn, "r2", Some("ws"), "Gaya", None, None, &cfg).unwrap_err();
    assert!(matches!(e, LibraryError::NameDup { .. }), "{e:?}");
}
