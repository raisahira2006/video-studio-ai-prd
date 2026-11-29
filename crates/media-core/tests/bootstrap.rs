//! Uji bootstrap DB — dijalankan `cargo test -p media-core` (dan gerbang CI).
//!
//! Yang diuji adalah **perilaku**, bukan angka: skema yang dipasang dibandingkan
//! dengan `db/schema.sql` yang dibaca langsung dari disk, dan migrasi diuji dari
//! DB bersih maupun DB yang tertinggal satu versi.

use media_core::db::{self, DbStatus, Migration};
use rusqlite::Connection;

fn tmpdir(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "vs-s0-{tag}-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn repo_file(rel: &str) -> String {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(rel);
    std::fs::read_to_string(p).unwrap()
}

fn objects(conn: &Connection) -> Vec<(String, String)> {
    let mut st = conn
        .prepare("SELECT type, name FROM sqlite_master WHERE name NOT LIKE 'sqlite_%' ORDER BY type, name")
        .unwrap();
    let rows = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
    rows.map(|r| r.unwrap()).collect()
}

#[test]
fn fresh_db_installs_embedded_schema_exactly_as_on_disk() {
    let dir = tmpdir("fresh");
    let path = dir.join("app.db");
    let (_conn, st) = db::open(&path).unwrap();

    // Reference: skema + seed dieksekusi apa adanya dari berkas, persis seperti
    // yang dilakukan Python conformance test.
    let refc = Connection::open_in_memory().unwrap();
    refc.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
    refc.execute_batch(&repo_file("db/schema.sql")).unwrap();
    refc.execute_batch(&repo_file("db/seed.sql")).unwrap();

    assert_eq!(st.schema_version, db::MIGRATIONS.last().unwrap().version);
    assert_eq!(
        st.app_schema_version,
        db::MIGRATIONS.last().unwrap().version
    );
    // "Dimuat apa adanya": objek baseline == objek berkas; selisihnya hanya
    // yang ditambahkan migrasi (tabel + 2 indeks).
    let added: Vec<(String, String)> = objects(&_conn)
        .into_iter()
        .filter(|o| !objects(&refc).contains(o))
        .collect();
    assert_eq!(
        added,
        vec![
            // urutan mengikuti `objects()` = ORDER BY type, name
            ("index".into(), "ix_ilb_item".into()),
            ("index".into(), "ix_ilb_time".into()),
            ("index".into(), "ix_job_state".into()),
            ("index".into(), "ix_unit_state".into()),
            ("index".into(), "ux_unit_request".into()),
            ("table".into(), "item_library_event".into()),
            ("table".into(), "item_library_state".into()),
        ],
        "baseline must add nothing beyond declared migrations' objects"
    );
    let t: i64 = refc
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(
        st.tables,
        t + 3,
        "baseline + item_library_event + item_library_state + schema_migrations (berkas baseline tidak menulis barisnya)"
    );
    assert_eq!(st.views, 6);
    assert!(st.foreign_keys);
    assert_eq!(st.journal_mode.to_lowercase(), "wal");
    assert!(st.integrity_ok);
    assert!(st.schema_fingerprint.is_some());
}

#[test]
fn schema_fingerprint_matches_external_sha256() {
    // Vektor uji FIPS + hash berkas nyata. Nilai pembanding adalah SHA-256
    // standar, sehingga implementasi lokal bisa diganti tanpa mengubah data.
    assert_eq!(
        db::schema_fingerprint(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    let bytes =
        std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../db/schema.sql"))
            .unwrap();
    let pre_image = String::from_utf8_lossy(&bytes).replace("\r\n", "\n");
    // fingerprint JSON 64 hex, tidak kosong
    let fp = db::schema_fingerprint(pre_image.as_bytes());
    assert_eq!(fp.len(), 64);
    assert!(fp.chars().all(|c| c.is_ascii_hexdigit()));
}

#[test]
fn reopen_is_idempotent() {
    let dir = tmpdir("reopen");
    let path = dir.join("app.db");
    let (_, first) = db::open(&path).unwrap();
    let (_, second) = db::open(&path).expect("reopen must not re-run baseline or migrations");
    assert_eq!(first, second);
}

#[test]
fn baseline_db_is_upgraded_by_migrations_without_data_loss() {
    // Skema mini milik uji ini sendiri: berkasnya memuat `schema_migrations`
    // + satu tabel data, tanpa baris versi. Bentuk ini persis seperti berkas
    // baseline pra-1.1 di repo, sehingga hasilnya tidak bergantung pada isi
    // `db/schema.sql` yang boleh berubah.
    const MINI_SCHEMA: &str = "CREATE TABLE schema_migrations (
          version INTEGER PRIMARY KEY,
          applied_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
          name TEXT NOT NULL
        );
        CREATE TABLE note (id TEXT PRIMARY KEY, body TEXT);";
    const MINI_SEED: &str = "";
    let m2 = Migration {
        version: 2,
        name: "add_note_flag",
        file: "ALTER TABLE note ADD COLUMN pinned INTEGER NOT NULL DEFAULT 0;
               CREATE TABLE tag (id TEXT PRIMARY KEY, note_id TEXT REFERENCES note(id) ON DELETE CASCADE);",
        verify_objects: Some(&["tag"]),
    };
    let dir = tmpdir("upgrade");
    let path = dir.join("app.db");
    // DB "versi lama": skema mini, tanpa migrasi yang diterapkan.
    let (conn, st) = db::open_with(&path, &[], MINI_SCHEMA, MINI_SEED).unwrap();
    assert_eq!(
        st.schema_version, 1,
        "open melengkapi baris baseline (versi 1) saat tabel schema_migrations ada tetapi berkas tidak mencatatnya"
    );
    assert_eq!(
        stmt2_versions(&conn),
        vec![1],
        "catatan baseline dilengkapi saat open (bukan dikarang: tabel ada ⇒ baseline terpasang)"
    );
    // Berkas mini tidak memuat baris versi; catatan audit dilengkapi `open`.
    // (Nilai 1 dibandingkan setelah open pertama, di bawah.)
    conn.execute(
        "INSERT INTO note (id, body) VALUES ('n1','isi pengguna')",
        [],
    )
    .unwrap();
    assert_eq!(
        conn.query_row("SELECT COUNT(*) FROM pragma_table_info('note')", [], |r| {
            r.get::<_, i64>(0)
        })
        .unwrap(),
        2
    );
    drop(conn);

    // Buka dengan aplikasi berikutnya → migrasi diterapkan, data tetap.
    // Rencana migrasi di uji ini adalah `m2` saja (skema mini, tidak menyentuh
    // tabel antrean), sehingga `app_schema_version` = versi m2.
    let (conn, st) = db::open_with(&path, &[m2], MINI_SCHEMA, MINI_SEED).unwrap();
    assert_eq!(st.app_schema_version, m2.version);
    assert_eq!(
        conn.query_row("SELECT COUNT(*) FROM note", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        1
    );
    assert_eq!(
        conn.query_row("SELECT body FROM note WHERE id='n1'", [], |r| r
            .get::<_, String>(0))
            .unwrap(),
        "isi pengguna"
    );
    assert_eq!(
        conn.query_row("SELECT COUNT(*) FROM pragma_table_info('note')", [], |r| {
            r.get::<_, i64>(0)
        })
        .unwrap(),
        3
    );
    // Versi tercatat tepat sekali per migrasi (idempoten), termasuk baseline.
    // Migrasi 002 hanya ditandai lewat objek yang ia buat (tabel `tag`).
    assert_eq!(db::schema_version(&conn).unwrap(), 2);
    let tags: i64 = conn
        .query_row("SELECT COUNT(*) FROM pragma_table_info('tag')", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(tags, 2);
    drop(conn);
    // Dua open berikutnya tetap aman (migrasi tidak diulang). `st.schema_version`
    // (MAX schema_migrations) yang menentukan, bukan keberadaan objek.
    for _ in 0..2 {
        let (conn, st2) = db::open_with(&path, &[m2], MINI_SCHEMA, MINI_SEED).unwrap();
        assert_eq!(st2.app_schema_version, 2);
        assert_eq!(st2.schema_version, 2);
        assert_eq!(
            conn.query_row("SELECT COUNT(*) FROM schema_migrations", [], |r| r
                .get::<_, i64>(0))
                .unwrap(),
            2
        );
    }
}

#[test]
fn baseline_without_migration_row_is_completed_then_migrated() {
    // Repo nyata: `db/schema.sql` memuat tabel schema_migrations, tetapi
    // file yang dipasang sebelum v1.7 tidak menulis baris versi 1. Setelah
    // `open`, baris itu wajib ada (audit tidak bolong) dan migrasi 002 ikut
    // tercatat — kedua keadaan diturunkan dari objek nyata.
    let dir = tmpdir("upgrade-real");
    let path = dir.join("app.db");
    let (conn, st) = db::open(&path).unwrap();
    assert_eq!(st.schema_version, db::MIGRATIONS.last().unwrap().version);
    let versions: Vec<i64> = {
        let mut s = conn
            .prepare("SELECT version FROM schema_migrations ORDER BY version")
            .unwrap();
        let rows = s.query_map([], |r| r.get(0)).unwrap();
        rows.map(|r| r.unwrap()).collect()
    };
    let want: Vec<i64> = (1..=db::MIGRATIONS.last().unwrap().version).collect();
    assert_eq!(versions, want);
    assert_eq!(
        conn.query_row(
            "SELECT COUNT(*) FROM pragma_table_info('item_library_event')",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        7,
        "kolom item_library_event: id, item_type, item_id, action, actor, detail_json, occurred_at"
    );
    assert_eq!(
        conn.query_row("SELECT COUNT(*) FROM item_library_event", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        0
    );
}

#[test]
fn new_migration_is_recorded_after_schema_objects() {
    // Migrasi berjalan dalam satu transaksi dengan pencatatan versi: bila SQL
    // gagal di tengah, tidak ada baris schema_migrations yang tertinggal.
    let dir = tmpdir("atomic");
    let path = dir.join("app.db");
    let broken = [
        Migration {
            version: 2,
            name: "ok",
            file: "CREATE TABLE ok_a (id INTEGER PRIMARY KEY);",
            verify_objects: None,
        },
        Migration {
            version: 3,
            name: "breaks",
            file: "CREATE TABLE ok_b (id INTEGER);\nTHIS IS NOT SQL;",
            verify_objects: None,
        },
    ];
    let err = db::open_with(&path, &broken, db::SCHEMA_SQL, db::SEED_SQL);
    assert!(err.is_err(), "broken migration must fail the open");
    let conn = Connection::open(&path).unwrap();
    assert_eq!(db::schema_version(&conn).unwrap(), 2);
    assert_eq!(
        conn.query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE name='ok_b'",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        0,
        "failed migration must roll back its DDL"
    );
}

#[test]
fn newer_db_is_refused_instead_of_guessed() {
    let dir = tmpdir("toonew");
    let path = dir.join("app.db");
    let (conn, _) = db::open(&path).unwrap();
    conn.execute(
        "INSERT INTO schema_migrations (version, name) VALUES (999, 'from-the-future')",
        [],
    )
    .unwrap();
    drop(conn);
    match db::open(&path) {
        Err(db::DbError::SchemaTooNew {
            db_version,
            app_version,
        }) => {
            assert_eq!(db_version, 999);
            assert_eq!(app_version, db::MIGRATIONS.last().unwrap().version);
        }
        other => panic!("expected SchemaTooNew, got {other:?}"),
    }
}

#[test]
fn migration_plan_is_checked() {
    let dup = [
        Migration {
            version: 2,
            name: "a",
            file: "",
            verify_objects: None,
        },
        Migration {
            version: 2,
            name: "b",
            file: "",
            verify_objects: None,
        },
    ];
    assert!(db::check_migration_plan(&dup).is_err());
    let gap = [Migration {
        version: 3,
        name: "a",
        file: "",
        verify_objects: None,
    }];
    assert!(db::check_migration_plan(&gap).is_err());
    let into_baseline = [Migration {
        version: 1,
        name: "a",
        file: "",
        verify_objects: None,
    }];
    assert!(db::check_migration_plan(&into_baseline).is_err());
    assert!(db::check_migration_plan(&[]).is_ok());
    // Rencana bawaan harus valid dan setiap berkas harus punya isi nyata.
    db::check_migration_plan(db::MIGRATIONS).unwrap();
    for m in db::MIGRATIONS {
        assert!(
            !m.file.trim().is_empty(),
            "migration {} is empty",
            m.version
        );
    }
}

#[test]
fn pragma_stripping_keeps_all_ddl() {
    // Strip PRAGMA tidak boleh menyentuh statement lain: jumlah CREATE di
    // hasil strip harus sama persis dengan berkas asli, dan foreign_keys tetap.
    let schema = repo_file("db/schema.sql");
    let stripped = media_core::db::strip_pragma_lines_for_test(&schema);
    let n = |s: &str| s.to_ascii_uppercase().matches("CREATE ").count();
    assert_eq!(n(&schema), n(&stripped));
    assert!(stripped.contains("PRAGMA foreign_keys = ON"));
    assert!(stripped
        .to_ascii_uppercase()
        .contains("CREATE TABLE IF NOT EXISTS SHOT"));
    assert!(!stripped.to_ascii_uppercase().contains("PRAGMA SYNCHRONOUS"));
}

#[test]
fn migration_002_forbids_unknown_actions() {
    let dir = tmpdir("check002");
    let path = dir.join("app.db");
    let (conn, _) = db::open(&path).unwrap();
    conn.execute(
        "INSERT INTO item_library_event (item_type,item_id,action) VALUES ('recipe','r1','create')",
        [],
    )
    .unwrap();
    let bad = conn.execute(
        "INSERT INTO item_library_event (item_type,item_id,action) VALUES ('recipe','r1','teleport')",
        [],
    );
    assert!(bad.is_err(), "CHECK on action must reject unknown values");
    let bad_type = conn.execute(
        "INSERT INTO item_library_event (item_type,item_id,action) VALUES ('model','r1','create')",
        [],
    );
    assert!(
        bad_type.is_err(),
        "CHECK on item_type must reject unknown values"
    );
}

#[test]
fn migration_is_additive_compared_to_baseline() {
    // DATABASE.md §7: migrasi wajib additive. Bukti: semua objek baseline
    // (tabel + view) masih ada setelah migrasi, dan semua tabel baru yang
    // ditambahkan berasal dari berkas migrasi — tidak ada yang hilang.
    let dir = tmpdir("additive");
    let path = dir.join("app.db");
    let (base, _) =
        db::open_with(&path.join("base.db"), &[], db::SCHEMA_SQL, db::SEED_SQL).unwrap();
    let base_objs: Vec<(String, String)> = objects(&base);
    drop(base);
    let (mig, st) = db::open(&dir.join("mig.db")).unwrap();
    let mig_objs: Vec<(String, String)> = objects(&mig);
    for o in &base_objs {
        assert!(mig_objs.contains(o), "object lost after migration: {o:?}");
    }
    // Setiap FK masih utuh dan PRAGMA foreign_keys aktif pada koneksi aplikasi.
    assert!(st.foreign_keys);
    let fk_violations: i64 = mig
        .query_row("SELECT COUNT(*) FROM pragma_foreign_key_check", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(fk_violations, 0);
}

#[test]
fn status_payload_is_serializable_for_ipc() {
    let dir = tmpdir("serde");
    let (_conn, st) = db::open(&dir.join("app.db")).unwrap();
    let json = serde_json::to_value(&st).unwrap();
    for key in [
        "path",
        "schemaVersion",
        "appSchemaVersion",
        "tables",
        "views",
        "triggers",
        "integrityOk",
        "journalMode",
        "foreignKeys",
    ] {
        assert!(json.get(key).is_some(), "missing IPC field {key}");
    }
    let round: DbStatus = serde_json::from_value(json).unwrap();
    assert_eq!(round, st);
}

fn stmt2_versions(conn: &Connection) -> Vec<i64> {
    let mut s = conn
        .prepare("SELECT version FROM schema_migrations ORDER BY version")
        .unwrap();
    s.query_map([], |r| r.get(0))
        .unwrap()
        .map(|r| r.unwrap())
        .collect()
}

// ------------------------------------------------- ADR-021: rekonsiliasi
#[test]
fn recorded_migration_with_missing_objects_is_refused_not_repaired() {
    let dir = tmpdir("mismatch");
    let path = dir.join("app.db");
    let (conn, _) = db::open(&path).unwrap();
    // Rusak skema secara fisik tetapi biarkan history mengaku versi 2.
    conn.execute_batch("DROP TABLE item_library_state;")
        .unwrap();
    drop(conn);
    match db::open(&path) {
        Err(db::DbError::SchemaMismatch { detail }) => {
            assert!(detail.contains("item_library_state"), "{detail}")
        }
        other => panic!("expected SchemaMismatch, got {other:?}"),
    }
}

#[test]
fn empty_history_with_existing_tables_is_refused() {
    // DB berisi skema tetapi tidak ada tabel history sama sekali: jangan
    // re-baseline diam-diam (ADR-021 poin 6–7).
    let dir = tmpdir("no-history");
    let path = dir.join("app.db");
    {
        let c = Connection::open(&path).unwrap();
        c.execute_batch("CREATE TABLE stray (id INTEGER PRIMARY KEY);")
            .unwrap();
    }
    match db::open(&path) {
        Err(db::DbError::SchemaMismatch { detail }) => {
            assert!(detail.contains("no schema_migrations"))
        }
        other => panic!("expected SchemaMismatch, got {other:?}"),
    }
}

#[test]
fn migration_state_is_deterministic_across_paths() {
    // Fresh DB dan DB yang di-upgrade dari baseline harus berakhir dengan
    // state history yang sama persis.
    let dir = tmpdir("determinism");
    let fresh_path = dir.join("fresh.db");
    let (_c1, s1) = db::open(&fresh_path).unwrap();
    let upgraded_path = dir.join("upgraded.db");
    {
        // Simulasikan berkas baseline lama: skema + seed, history kosong.
        let c = Connection::open(&upgraded_path).unwrap();
        c.execute_batch("PRAGMA foreign_keys=ON;").unwrap();
        c.execute_batch(&db::strip_pragma_lines_for_test(db::SCHEMA_SQL))
            .unwrap();
        c.execute_batch("DELETE FROM schema_migrations;").unwrap();
    }
    let (c2, s2) = db::open(&upgraded_path).unwrap();
    let hist = |c: &Connection| -> Vec<(i64, String)> {
        let mut st = c
            .prepare("SELECT version, name FROM schema_migrations ORDER BY version")
            .unwrap();
        st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap()
            .map(|r| r.unwrap())
            .collect()
    };
    let c1 = Connection::open(&fresh_path).unwrap();
    assert_eq!(hist(&c1), hist(&c2));
    assert_eq!(s1.schema_version, s2.schema_version);
    assert_eq!(s1.tables, s2.tables);
}

#[test]
fn integrity_is_validated_independently_of_history() {
    // Fixture deterministik. Catatan yang membuat uji ini akhirnya benar:
    // DB baru ditulis di WAL, sehingga file utama bisa masih 0 objek bila
    // dibaca koneksi lain. Karena itu: (1) salin bersama file -wal/-shm,
    // (2) buka salinan untuk checkpoint, (3) baru rusak byte record-nya.
    let dir = tmpdir("integrity");
    let good = dir.join("app.db");
    let (_c, st) = db::open(&good).unwrap();
    assert!(st.integrity_ok);
    assert_eq!(st.schema_version, db::MIGRATIONS.last().unwrap().version);

    let corrupt = dir.join("corrupt.db");
    for sfx in ["", "-wal", "-shm", "-journal"] {
        let src = dir.join(format!("app.db{sfx}"));
        if src.exists() {
            std::fs::copy(&src, dir.join(format!("corrupt.db{sfx}"))).unwrap();
        }
    }
    let offset = first_record_byte(&corrupt);
    {
        use std::io::{Read, Seek, SeekFrom, Write};
        let mut f = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(&corrupt)
            .unwrap();
        f.seek(SeekFrom::Start(offset)).unwrap();
        let mut b = [0u8; 1];
        f.read_exact(&mut b).unwrap();
        b[0] ^= 0xFF;
        f.seek(SeekFrom::Start(offset)).unwrap();
        f.write_all(&b).unwrap();
        f.sync_all().unwrap();
    }
    // History masih utuh dan mengaku versi 2.
    {
        let c = Connection::open(&corrupt).unwrap();
        let v: i64 = c
            .query_row("SELECT MAX(version) FROM schema_migrations", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(
            v,
            db::MIGRATIONS.last().unwrap().version,
            "history must stay intact"
        );
    }
    // Integrity_check sendiri menolak, terlepas dari history.
    match db::open(&corrupt) {
        Ok((_, s)) => assert!(
            !s.integrity_ok,
            "byte at {offset} corrupted but integrity reported ok"
        ),
        Err(db::DbError::Sqlite(_)) => {}
        Err(e) => panic!("unexpected {e:?}"),
    }
}

/// Offset byte record pertama pada halaman root b-tree sebuah tabel (bukan
/// `schema_migrations`, supaya history tetap utuh untuk asersi).
fn first_record_byte(path: &std::path::Path) -> u64 {
    let (root, page_size) = {
        let c = Connection::open(path).unwrap();
        // Konsolidasikan WAL ke file utama supaya mutasi byte efisien.
        c.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);").unwrap();
        let root: i64 = c
            .query_row(
                // Tabel yang pasti punya baris (kategori seed), agar halaman
                // root-nya berisi cell nyata.
                "SELECT rootpage FROM sqlite_master WHERE type = 'table' AND name = 'video_category'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        let ps: i64 = c.query_row("PRAGMA page_size", [], |r| r.get(0)).unwrap();
        (root as u64, ps as u64)
    };
    assert_eq!(page_size, 4096, "fixture assumes 4096-byte pages");
    let mut hdr = [0u8; 16];
    {
        use std::io::{Read, Seek, SeekFrom};
        let mut f = std::fs::File::open(path).unwrap();
        f.seek(SeekFrom::Start((root - 1) * page_size)).unwrap();
        f.read_exact(&mut hdr).unwrap();
    }
    let cell = u16::from_be_bytes([hdr[8], hdr[9]]) as u64;
    assert!(
        cell > 0 && cell < page_size - 16,
        "unexpected cell pointer {cell} on root {root}"
    );
    (root - 1) * page_size + cell + 3
}
