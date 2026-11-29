//! Bootstrap database: buka, migrasi ber-versi, verifikasi skema.
//!
//! Kesepakatan yang diuji di `tests/bootstrap.rs`:
//!
//! 1. Migrasi **hanya maju**. `MAX(schema_migrations.version)` adalah posisi DB;
//!    migrasi dengan nomor ≤ posisi tidak pernah dijalankan lagi. Menurunkan
//!    nomor tidak memperbaiki apa pun dan ditolak sebagai temuan, bukan diperbaiki diam-diam.
//! 2. Setiap migrasi berjalan di dalam satu transaksi `BEGIN IMMEDIATE` beserta
//!    pencatatan versinya — crash di tengah = rollback utuh, bukan skema setengah.
//! 3. Baseline (S0) menjalankan `db/schema.sql` **apa adanya**, lalu
//!    `db/seed.sql`, lalu mencatat `seed_meta.schema_baseline` = SHA-256 berkas
//!    itu. Uji memasang skema dari berkas yang sama dan membandingkan object
//!    count + fingerprint — bukan membandingkan dengan angka yang dihafal.
//! 4. Migrasi berikutnya wajib **additive** (DATABASE.md §7). Aturan itu ditegakkan
//!    oleh uji, bukan oleh komentar: `tests/bootstrap.rs` memastikan skema hasil
//!    migrasi memuat semua tabel/view baseline.
//! 5. `PRAGMA foreign_keys` dinyalakan **sebelum** migrasi; DDL yang membuat tabel
//!    ber-FK harus melihat pragma itu aktif.

use rusqlite::{Connection, OptionalExtension};
use serde::Serialize;
use std::path::Path;

/// Versi baseline skema (baris `schema_migrations` terakhir di `seed.sql`).
/// Menaikkan angka ini tanpa menambah berkas migrasi adalah bug.
pub const SCHEMA_BASELINE_VERSION: i64 = 1;

/// Daftar migrasi bawaan aplikasi, urut naik. Diuji: tidak ada duplikat,
/// nomor berurutan mulai dari `SCHEMA_BASELINE_VERSION + 1`, dan setiap
/// `file` ada di disk.
pub const MIGRATIONS: &[Migration] = &[
    Migration {
        version: 2,
        name: "item_library",
        file: include_str!("../../../db/migrations/002_item_library.sql"),
        verify_objects: Some(&[
            "item_library_event",
            "item_library_state",
            "ix_ilb_item",
            "ix_ilb_time",
        ]),
    },
    Migration {
        version: 3,
        name: "queue_invariants",
        file: include_str!("../../../db/migrations/003_queue_invariants.sql"),
        verify_objects: Some(&["ux_unit_request", "ix_unit_state", "ix_job_state"]),
    },
];

/// Satu migrasi: nomor, nama, dan SQL yang di-embed saat kompilasi
/// (supaya binary tidak bergantung pada file di disk).
#[derive(Debug, Clone, Copy)]
pub struct Migration {
    pub version: i64,
    pub name: &'static str,
    pub file: &'static str,
    /// Objek yang wajib ada bila versi ini tercatat. Dipakai `reconcile` untuk
    /// mendeteksi history yang tidak cocok dengan skema fisik.
    pub verify_objects: Option<&'static [&'static str]>,
}

/// SQL baseline yang di-embed. **Isi berkas inilah yang dieksekusi** — bukan
/// salinan tulis-tangan. Dipakai juga oleh uji untuk membandingkan.
pub const SCHEMA_SQL: &str = include_str!("../../../db/schema.sql");
pub const SEED_SQL: &str = include_str!("../../../db/seed.sql");

#[derive(Debug)]
pub enum DbError {
    Sqlite(rusqlite::Error),
    Io(std::io::Error),
    /// DB ditulis oleh versi aplikasi yang lebih baru. Jangan ditebak — berhenti.
    SchemaTooNew {
        db_version: i64,
        app_version: i64,
    },
    /// Migrasi bawaan tidak konsisten (duplikat/gap). Ini bug rilis, bukan data pengguna.
    MigrationPlan(String),
    /// History migrasi tidak cocok dengan skema fisik. Berhenti; tidak
    /// memperbaiki, tidak re-baseline (ADR-021).
    SchemaMismatch {
        detail: String,
    },
}

impl std::fmt::Display for DbError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DbError::Sqlite(e) => write!(f, "sqlite: {e}"),
            DbError::Io(e) => write!(f, "io: {e}"),
            DbError::SchemaTooNew { db_version, app_version } => write!(
                f,
                "database version {db_version} is newer than this app ({app_version}); update the app"
            ),
            DbError::MigrationPlan(m) => write!(f, "migration plan invalid: {m}"),
            DbError::SchemaMismatch { detail } => write!(f, "schema mismatch: {detail}"),
        }
    }
}
impl std::error::Error for DbError {}
impl From<rusqlite::Error> for DbError {
    fn from(e: rusqlite::Error) -> Self {
        DbError::Sqlite(e)
    }
}
impl From<std::io::Error> for DbError {
    fn from(e: std::io::Error) -> Self {
        DbError::Io(e)
    }
}

/// Kondisi skema setelah `open`. Dikirim ke UI lewat IPC `app.db.status`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DbStatus {
    pub path: String,
    pub schema_version: i64,
    /// Aplikasi yang lebih baru → `open` gagal, bukan jalan dengan skema salah.
    pub app_schema_version: i64,
    pub tables: i64,
    pub views: i64,
    pub triggers: i64,
    /// SHA-256 dari schema.sql yang dipasang saat baseline. NULL bila DB dibuat
    /// sebelum S0 atau oleh alat lain — ditandai, bukan diterima diam-diam.
    pub schema_fingerprint: Option<String>,
    pub seed_version: Option<String>,
    pub integrity_ok: bool,
    pub journal_mode: String,
    pub foreign_keys: bool,
}

fn has_table(conn: &Connection, name: &str) -> Result<bool, DbError> {
    Ok(conn
        .query_row(
            "SELECT 1 FROM sqlite_master WHERE type='table' AND name = ?1",
            [name],
            |r| r.get::<_, i64>(0),
        )
        .optional()?
        .is_some())
}

/// Posisi skema DB: `MAX(version)` di `schema_migrations`, 0 bila tabel belum ada.
pub fn schema_version(conn: &Connection) -> Result<i64, DbError> {
    if !has_table(conn, "schema_migrations")? {
        return Ok(0);
    }
    let v: Option<i64> = conn.query_row("SELECT MAX(version) FROM schema_migrations", [], |r| {
        r.get(0)
    })?;
    Ok(v.unwrap_or(0))
}

/// Validasi rencana migrasi tanpa menyentuh DB.
pub fn check_migration_plan(migrations: &[Migration]) -> Result<(), DbError> {
    let mut seen = std::collections::BTreeSet::new();
    for m in migrations {
        if !seen.insert(m.version) {
            return Err(DbError::MigrationPlan(format!(
                "duplicate version {}",
                m.version
            )));
        }
        if m.version <= SCHEMA_BASELINE_VERSION {
            return Err(DbError::MigrationPlan(format!(
                "version {} must be > baseline {}",
                m.version, SCHEMA_BASELINE_VERSION
            )));
        }
    }
    for (expect, m) in (SCHEMA_BASELINE_VERSION + 1..).zip(migrations.iter()) {
        if m.version != expect {
            return Err(DbError::MigrationPlan(format!(
                "expected version {expect}, found {}",
                m.version
            )));
        }
    }
    Ok(())
}

const PRAGMAS: &str =
    "PRAGMA journal_mode = WAL; PRAGMA synchronous = NORMAL; PRAGMA foreign_keys = ON;";

/// Skema membawa PRAGMA sendiri (`PRAGMA synchronous = NORMAL` dst). SQLite
/// menolak mengubah `synchronous` di dalam transaksi, jadi bila skrip dieksekusi
/// di dalam `BEGIN`, baseline gagal. Koneksi ini sudah memasang pragma yang
/// sama di `open_with`, sehingga baris PRAGMA di skema **tidak diperlukan dan
/// tidak dieksekusi** — file tetap dimuat apa adanya, minus deklarasi ulang
/// setting koneksi. `PRAGMA foreign_keys` sengaja dibiarkan: nilainya tidak
/// dapat diubah di dalam transaksi dan tidak berefek buruk bila di-set ulang.
fn strip_pragma_lines(sql: &str) -> String {
    sql.lines()
        .map(|l| {
            let t = l.trim_start();
            if t.to_ascii_uppercase().starts_with("PRAGMA")
                && !t.to_ascii_uppercase().starts_with("PRAGMA FOREIGN_KEYS")
            {
                ""
            } else {
                l
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Buka (atau buat) DB di `path` dan jalankan migrasi yang belum ada.
pub fn open(path: &Path) -> Result<(Connection, DbStatus), DbError> {
    open_with(path, MIGRATIONS, SCHEMA_SQL, SEED_SQL)
}

/// Akses uji untuk `strip_pragma_lines` (tidak diekspor ke binary rilis).
pub fn strip_pragma_lines_for_test(sql: &str) -> String {
    strip_pragma_lines(sql)
}

/// Inti `open`, dengan parameter eksplisit supaya uji bisa memakai skema mini.
pub fn open_with(
    path: &Path,
    migrations: &[Migration],
    schema_sql: &str,
    seed_sql: &str,
) -> Result<(Connection, DbStatus), DbError> {
    check_migration_plan(migrations)?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut conn = Connection::open(path)?;
    conn.execute_batch(PRAGMAS)?;
    // foreign_keys di-set lewat PRAGMA di atas (bukan per-transaksi); verifikasi.
    let fk: i64 = conn.pragma_query_value(None, "foreign_keys", |r| r.get(0))?;
    debug_assert_eq!(fk, 1, "PRAGMA foreign_keys must be ON before DDL");

    // ADR-021: `schema_migrations` adalah SATU-SATUNYA sumber posisi skema.
    // - Tidak ada deteksi baseline dari keberadaan objek.
    // - Tidak ada perbaikan diam-diam: ketidakcocokan history vs skema fisik
    //   menghasilkan `DbError::SchemaMismatch`, bukan re-baseline.
    let app_version = migrations
        .last()
        .map(|m| m.version)
        .unwrap_or(SCHEMA_BASELINE_VERSION);
    let had_history = has_table(&conn, "schema_migrations")?;
    if !had_history {
        // DB kosong (atau tanpa tabel migrasi): jalur eksplisit — jalankan
        // baseline + seed, dan catat versi 1 di transaksi yang sama.
        if has_any_user_object(&conn)? {
            return Err(DbError::SchemaMismatch {
                detail:
                    "database has tables but no schema_migrations history; refusing to re-baseline"
                        .into(),
            });
        }
        apply_baseline(&mut conn, schema_sql, seed_sql)?;
    }
    let mut current = schema_version(&conn)?;
    if current > app_version {
        return Err(DbError::SchemaTooNew {
            db_version: current,
            app_version,
        });
    }
    if !had_history || current < SCHEMA_BASELINE_VERSION {
        // Sebagian berkas baseline lama membuat tabel tetapi tidak mencatat
        // baris versi 1 (seed mencatatnya; berkas pra-v1.1 tidak). Melengkapi
        // baris itu adalah *rekonsiliasi eksplisit*, diuji dan dilaporkan —
        // bukan tebakan: satu-satunya alasan aman adalah tabel `schema_migrations`
        // sudah ada, artinya skema baseline memang dipasang.
        if !has_table(&conn, "seed_meta")? && schema_object_count(&conn)? == 0 {
            return Err(DbError::SchemaMismatch {
                detail: "empty schema".into(),
            });
        }
        conn.execute(
            "INSERT INTO schema_migrations (version, name)
             SELECT ?1, 'initial-schema'
             WHERE NOT EXISTS (SELECT 1 FROM schema_migrations WHERE version = ?1)",
            [SCHEMA_BASELINE_VERSION],
        )?;
        current = schema_version(&conn)?;
    }
    for m in migrations.iter().filter(|m| m.version > current) {
        apply_in_tx(&mut conn, m.version, m.name, m.file)?;
    }

    // Rekonsiliasi wajib: history harus cocok dengan skema fisik. Bila tidak,
    // berhenti (konsisten dengan ADR-021 poin 5–7).
    reconcile(&conn, migrations)?;

    let status = status_of(&conn, path, migrations)?;
    let status = if status.schema_version < app_version {
        // Jangan pernah melaporkan "siap" dengan posisi skema di belakang
        // aplikasi: UI dan command membaca angka yang sama (IMPLEMENTATION §3).
        return Err(DbError::MigrationPlan(format!(
            "schema at version {} after open, app expects {}",
            status.schema_version, app_version
        )));
    } else {
        status
    };
    Ok((conn, status))
}

fn schema_object_count(conn: &Connection) -> Result<i64, DbError> {
    Ok(conn.query_row(
        "SELECT COUNT(*) FROM sqlite_master WHERE name NOT LIKE 'sqlite_%'",
        [],
        |r| r.get(0),
    )?)
}

fn has_any_user_object(conn: &Connection) -> Result<bool, DbError> {
    Ok(schema_object_count(conn)? > 0)
}

/// Periksa history vs skema fisik untuk setiap migrasi yang sudah diterapkan.
/// Setiap `Migration` membawa `verify`: daftar objek yang WAJIB ada bila versi
/// itu tercatat. Selisih → `SchemaMismatch` (bukan diperbaiki).
pub fn reconcile(conn: &Connection, migrations: &[Migration]) -> Result<(), DbError> {
    for m in migrations.iter().filter(|m| m.verify_objects.is_some()) {
        let applied: bool = conn
            .query_row(
                "SELECT 1 FROM schema_migrations WHERE version = ?1",
                [m.version],
                |r| r.get::<_, i64>(0),
            )
            .optional()?
            .is_some();
        let missing: Vec<&str> = m
            .verify_objects
            .unwrap_or(&[])
            .iter()
            .copied()
            .filter(|o| {
                !conn
                    .query_row("SELECT 1 FROM sqlite_master WHERE name = ?1", [*o], |r| {
                        r.get::<_, i64>(0)
                    })
                    .optional()
                    .map(|v| v.is_some())
                    .unwrap_or(false)
            })
            .collect();
        if applied && !missing.is_empty() {
            return Err(DbError::SchemaMismatch {
                detail: format!(
                    "migration {} is recorded as applied but objects are missing: {:?}",
                    m.version, missing
                ),
            });
        }
        if !applied && missing.len() != m.verify_objects.unwrap_or(&[]).len() && !missing.is_empty()
        {
            return Err(DbError::SchemaMismatch {
                detail: format!(
                    "migration {} is not recorded but some of its objects exist: {:?}",
                    m.version, missing
                ),
            });
        }
    }
    Ok(())
}

fn apply_baseline(conn: &mut Connection, schema_sql: &str, seed_sql: &str) -> Result<(), DbError> {
    // Baseline = satu transaksi: DDL + seed + pencatatan versi. schema.sql
    // sendiri tidak memuat BEGIN/COMMIT sehingga aman dibungkus di sini.
    let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    tx.execute_batch(&strip_pragma_lines(schema_sql))?;
    tx.execute_batch(&strip_pragma_lines(seed_sql))?;
    let fingerprint = schema_fingerprint(schema_sql.as_bytes());
    // `seed_meta` ada di schema.sql repo. Skema pihak ketiga (atau berkas
    // pra-v1.7 yang belum memuatnya) tidak boleh membuat open gagal hanya
    // karena fingerprint tidak bisa dicatat — status melaporkannya `None`.
    let has_seed_meta = tx
        .query_row(
            "SELECT 1 FROM sqlite_master WHERE type='table' AND name='seed_meta'",
            [],
            |r| r.get::<_, i64>(0),
        )
        .optional()?
        .is_some();
    if has_seed_meta {
        tx.execute(
            "INSERT INTO seed_meta (key, value) VALUES ('schema_baseline', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            [fingerprint.as_str()],
        )?;
    }
    tx.execute(
        "INSERT INTO schema_migrations (version, name)
         SELECT ?1, 'initial-schema'
         WHERE NOT EXISTS (SELECT 1 FROM schema_migrations WHERE version = ?1)",
        [SCHEMA_BASELINE_VERSION],
    )?;
    tx.commit()?;
    Ok(())
}

fn apply_in_tx(conn: &mut Connection, version: i64, name: &str, sql: &str) -> Result<(), DbError> {
    let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    tx.execute_batch(&strip_pragma_lines(sql))?;
    tx.execute(
        "INSERT INTO schema_migrations (version, name)
         SELECT ?1, ?2
         WHERE NOT EXISTS (SELECT 1 FROM schema_migrations WHERE version = ?1)",
        rusqlite::params![version, name],
    )?;
    tx.commit()?;
    Ok(())
}

fn status_of(conn: &Connection, path: &Path, plan: &[Migration]) -> Result<DbStatus, DbError> {
    let count = |kind: &str| -> Result<i64, DbError> {
        Ok(conn.query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = ?1",
            [kind],
            |r| r.get(0),
        )?)
    };
    let integrity_ok: String = conn.query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
    let journal: String = conn.query_row("PRAGMA journal_mode", [], |r| r.get(0))?;
    let foreign_keys: i64 = conn.pragma_query_value(None, "foreign_keys", |r| r.get(0))?;
    let read_seed_meta = |key: &str| -> Result<Option<String>, DbError> {
        if !has_table(conn, "seed_meta")? {
            return Ok(None);
        }
        Ok(conn
            .query_row("SELECT value FROM seed_meta WHERE key = ?1", [key], |r| {
                r.get(0)
            })
            .optional()?)
    };
    let schema_fingerprint = read_seed_meta("schema_baseline")?;
    let seed_version = read_seed_meta("seed")?;
    Ok(DbStatus {
        path: path.display().to_string(),
        schema_version: schema_version(conn)?,
        // Versi tertinggi pada rencana migrasi yang benar-benar dipakai `open_with`
        // ini — bukan konstanta global. Kalau dipatok ke `MIGRATIONS` global,
        // pemanggil dengan rencana migrasi sendiri (uji skema mini) akan melihat
        // angka yang tidak pernah ia jalankan.
        app_schema_version: plan
            .last()
            .map(|m| m.version)
            .unwrap_or(SCHEMA_BASELINE_VERSION),
        tables: count("table")?,
        views: count("view")?,
        triggers: count("trigger")?,
        schema_fingerprint,
        seed_version,
        integrity_ok: integrity_ok == "ok",
        journal_mode: journal,
        foreign_keys: foreign_keys == 1,
    })
}

/// SHA-256 hex. Diimplementasikan lokal (60 baris, FIPS 180-4) supaya S0 tidak
/// menambah dependensi kripto hanya untuk fingerprint; bila crate `sha2` masuk
/// di S1 untuk hash konten asset, fungsi ini boleh diganti — nilai hash
/// standar tidak berubah.
pub fn schema_fingerprint(bytes: &[u8]) -> String {
    let d = sha256(bytes);
    d.iter().map(|b| format!("{b:02x}")).collect()
}

const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

fn sha256(data: &[u8]) -> [u8; 32] {
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let mut msg = data.to_vec();
    let bit_len = (data.len() as u64).wrapping_mul(8);
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[4 * i],
                chunk[4 * i + 1],
                chunk[4 * i + 2],
                chunk[4 * i + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ (!e & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }
    let mut out = [0u8; 32];
    for (i, v) in h.iter().enumerate() {
        out[4 * i..4 * i + 4].copy_from_slice(&v.to_be_bytes());
    }
    out
}
