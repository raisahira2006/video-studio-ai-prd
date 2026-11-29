//! S11 — Adaptif: impor metrik, eksperimen, bobot kerangka dengan α = n/(n+k).
//!
//! Aturan dokumen (ADAPTIVE.md §, QA AD-01..AD-10) dijalankan apa adanya:
//!
//! - **Metrik kosong tidak pernah diisi estimasi** (AD-03). Kolom yang tidak
//!   dilaporkan menjadi `NULL` **dan** dicatat di `unavailable_json`. Ini aturan
//!   integritas data: angka karangan akan merusak seluruh analisis berikutnya.
//! - **CSV rusak dicatat, tidak crash** (AD-02): `rows_skipped` dilaporkan per
//!   impor, baris valid tetap masuk.
//! - **Dua variabel = ditolak** (AD-04): eksperimen hanya boleh satu variabel.
//!   Hipotesis wajib diisi sebelum arm dibuat.
//! - **n < ambang → `insufficient_data`**, bobot TIDAK berubah (AD-05).
//! - **α = n/(n+k)**, `effective = prior×(1−α) + observed×α` (AD-06).
//! - **Revisi hasil analisis selalu `proposed`** (AD-07): tidak ada jalur kode
//!   yang membuat revisi `approved` secara otomatis.
//! - **Perbandingan wajib jendela waktu sama** (AD-10): 7v7, bukan 7v30.

use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum AdaptiveError {
    #[error("E_EXP_MULTI_VARIABLE: eksperimen hanya boleh satu variabel (ditemukan: {0})")]
    MultiVariable(String),
    #[error("E_EXP_HYPOTHESIS_REQUIRED: hipotesis wajib diisi sebelum arm dibuat")]
    HypothesisRequired,
    #[error("sqlite: {0}")]
    Sqlite(String),
}

impl From<rusqlite::Error> for AdaptiveError {
    fn from(e: rusqlite::Error) -> Self {
        AdaptiveError::Sqlite(e.to_string())
    }
}

// ------------------------------------------------------------ impor metrik

/// Kolom metrik yang dikenal, sejajar dengan `video_metric`.
pub const METRIC_FIELDS: &[&str] = &[
    "views",
    "view_3s_rate",
    "avg_pct_viewed",
    "avg_watch_s",
    "likes",
    "comments",
    "shares",
    "saves",
    "ctr",
    "clicks",
    "conversions",
];

/// Satu baris CSV yang sudah diparse (nilai berupa teks mentah).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ParsedRow {
    pub external_video_id: Option<String>,
    pub measured_at: String,
    /// Hanya kolom yang muncul **dengan nilai** di CSV.
    pub values: Vec<(String, String)>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportReport {
    pub rows_imported: u32,
    pub rows_skipped: u32,
    /// Alasan per baris yang dilewati (untuk audit, bukan untuk crash).
    pub skip_reasons: Vec<String>,
}

fn split_csv_line(line: &str) -> Vec<String> {
    // Cukup untuk CSV metrik (tanpa newline di dalam kutip). Kutip ganda
    // di-escape dengan `""` sesuai RFC 4180.
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if in_quotes && chars.peek() == Some(&'"') => {
                cur.push('"');
                chars.next();
            }
            '"' => in_quotes = !in_quotes,
            ',' if !in_quotes => out.push(std::mem::take(&mut cur)),
            _ => cur.push(c),
        }
    }
    out.push(cur);
    out
}

/// Parse CSV metrik. Mengembalikan baris valid dan laporan baris yang dilewati.
///
/// Aturan penting: **kolom kosong tidak diisi nilai default**. Kolom kosong tidak
/// masuk `values` sama sekali, sehingga saat insert menjadi `NULL` dan dicatat di
/// `unavailable_json`.
pub fn parse_metrics_csv(csv: &str) -> (Vec<ParsedRow>, ImportReport) {
    let mut rows = Vec::new();
    let mut report = ImportReport {
        rows_imported: 0,
        rows_skipped: 0,
        skip_reasons: Vec::new(),
    };
    let mut lines = csv.lines().filter(|l| !l.trim().is_empty());
    let Some(header_line) = lines.next() else {
        return (rows, report);
    };
    let header: Vec<String> = split_csv_line(header_line)
        .into_iter()
        .map(|h| h.trim().to_lowercase())
        .collect();
    let has_date = header.iter().any(|h| h == "measured_at" || h == "date");
    if !has_date {
        report
            .skip_reasons
            .push("header tanpa kolom measured_at/date".into());
        return (rows, report);
    }
    let date_idx = header
        .iter()
        .position(|h| h == "measured_at" || h == "date")
        .unwrap();
    let id_idx = header
        .iter()
        .position(|h| h == "external_video_id" || h == "video_id");

    for (line_no, line) in lines.enumerate() {
        let cells = split_csv_line(line);
        if cells.len() != header.len() {
            report.rows_skipped += 1;
            report.skip_reasons.push(format!(
                "baris {}: jumlah kolom {} ≠ header {}",
                line_no + 2,
                cells.len(),
                header.len()
            ));
            continue;
        }
        let measured_at = cells[date_idx].trim().to_string();
        if measured_at.is_empty() {
            report.rows_skipped += 1;
            report
                .skip_reasons
                .push(format!("baris {}: measured_at kosong", line_no + 2));
            continue;
        }
        let mut values = Vec::new();
        for (i, h) in header.iter().enumerate() {
            if !METRIC_FIELDS.contains(&h.as_str()) {
                continue;
            }
            let v = cells[i].trim();
            if v.is_empty() {
                // JANGAN diisi 0/estimasi (AD-03): dibiarkan absen.
                continue;
            }
            // Nilai non-numerik = baris rusak, bukan angka 0.
            if v.parse::<f64>().is_err() {
                report.rows_skipped += 1;
                report.skip_reasons.push(format!(
                    "baris {}: kolom {h} bukan angka ('{v}')",
                    line_no + 2
                ));
                values.clear();
                break;
            }
            values.push((h.clone(), v.to_string()));
        }
        if values.is_empty()
            && report
                .skip_reasons
                .last()
                .map(|r| r.contains(&format!("baris {}", line_no + 2)))
                .unwrap_or(false)
        {
            continue; // sudah dicatat sebagai skip
        }
        rows.push(ParsedRow {
            external_video_id: id_idx
                .map(|i| cells[i].trim().to_string())
                .filter(|s| !s.is_empty()),
            measured_at,
            values,
        });
    }
    report.rows_imported = rows.len() as u32;
    (rows, report)
}

/// Simpan baris terparse. `NULL` untuk kolom yang tidak ada + catat di
/// `unavailable_json`.
pub fn import_rows(
    conn: &Connection,
    account_id: &str,
    rows: &[ParsedRow],
    report: &ImportReport,
    platform: &str,
) -> Result<String, AdaptiveError> {
    let import_id = format!(
        "mi_{}",
        &crate::sha256_hex(
            format!("{account_id}|{}|{}", rows.len(), report.rows_skipped).as_bytes()
        )[..16]
    );
    conn.execute(
        "INSERT INTO metric_import (id, account_id, platform, source, rows_imported, rows_skipped, notes)
         VALUES (?1,?2,?3,'csv',?4,?5,?6)",
        params![
            import_id,
            account_id,
            platform,
            report.rows_imported as i64,
            report.rows_skipped as i64,
            report.skip_reasons.join("; ")
        ],
    )?;
    for (i, r) in rows.iter().enumerate() {
        let mut cols: Vec<String> = vec![
            "id".into(),
            "account_id".into(),
            "measured_at".into(),
            "source".into(),
            "unavailable_json".into(),
            "external_video_id".into(),
        ];
        let mut vals: Vec<Box<dyn rusqlite::ToSql>> = vec![
            Box::new(format!("{import_id}_{i}")),
            Box::new(account_id.to_string()),
            Box::new(r.measured_at.clone()),
            Box::new("csv".to_string()),
            Box::new(
                serde_json::to_string(&missing_fields(&r.values)).unwrap_or_else(|_| "[]".into()),
            ),
            Box::new(r.external_video_id.clone()),
        ];
        for (k, v) in &r.values {
            cols.push(k.clone());
            vals.push(Box::new(v.parse::<f64>().unwrap_or(0.0)));
        }
        let placeholders: Vec<String> = (1..=cols.len()).map(|n| format!("?{n}")).collect();
        let sql = format!(
            "INSERT INTO video_metric ({}) VALUES ({})",
            cols.join(", "),
            placeholders.join(", ")
        );
        let refs: Vec<&dyn rusqlite::ToSql> = vals.iter().map(|b| b.as_ref()).collect();
        conn.execute(&sql, refs.as_slice())?;
    }
    Ok(import_id)
}

fn missing_fields(present: &[(String, String)]) -> Vec<String> {
    METRIC_FIELDS
        .iter()
        .filter(|f| !present.iter().any(|(k, _)| k == *f))
        .map(|f| (*f).to_string())
        .collect()
}

// -------------------------------------------------------------- eksperimen

#[derive(Debug, Clone, PartialEq)]
pub struct NewExperiment<'a> {
    pub id: &'a str,
    pub workspace_id: &'a str,
    pub variable: &'a str,
    pub hypothesis: &'a str,
    pub primary_metric: &'a str,
}

/// Buat eksperimen. `configured_variables` = variabel yang benar-benar berbeda
/// antar arm; lebih dari satu → `E_EXP_MULTI_VARIABLE`.
pub fn create_experiment(
    conn: &Connection,
    exp: &NewExperiment,
    configured_variables: &[&str],
) -> Result<(), AdaptiveError> {
    if configured_variables.len() > 1 {
        return Err(AdaptiveError::MultiVariable(
            configured_variables.join(", "),
        ));
    }
    if exp.hypothesis.trim().is_empty() {
        return Err(AdaptiveError::HypothesisRequired);
    }
    conn.execute(
        "INSERT INTO experiment (id, workspace_id, variable, hypothesis, primary_metric, status)
         VALUES (?1,?2,?3,?4,?5,'running')",
        params![
            exp.id,
            exp.workspace_id,
            exp.variable,
            exp.hypothesis,
            exp.primary_metric
        ],
    )?;
    Ok(())
}

/// Tambah arm; tolak bila hipotesis eksperimen kosong (bisa terjadi bila baris
/// dibuat lewat jalur lain).
pub fn add_arm(conn: &Connection, experiment_id: &str, arm_key: &str) -> Result<(), AdaptiveError> {
    let hyp: Option<String> = conn
        .query_row(
            "SELECT hypothesis FROM experiment WHERE id = ?1",
            [experiment_id],
            |r| r.get(0),
        )
        .optional()?;
    let hyp = hyp.ok_or(AdaptiveError::HypothesisRequired)?;
    if hyp.trim().is_empty() {
        return Err(AdaptiveError::HypothesisRequired);
    }
    conn.execute(
        "INSERT INTO experiment_arm (id, experiment_id, arm_key) VALUES (?1, ?2, ?3)",
        params![format!("{experiment_id}-{arm_key}"), experiment_id, arm_key],
    )?;
    Ok(())
}

// -------------------------------------------------------------- statistik

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WeightResult {
    pub prior: f64,
    pub observed: f64,
    pub alpha: f64,
    pub effective: f64,
    pub sufficient: bool,
}

/// Ambang sampel bawaan (ADAPTIVE.md: 30 video/varian per format).
pub const DEFAULT_K: f64 = 30.0;
/// Ambang minimum sampel sebelum bobot boleh berubah (AD-05: n=9 tidak, n=10 ya).
pub const MIN_SAMPLES: u32 = 10;

/// α = n/(n+k).
pub fn alpha(n: u32, k: f64) -> f64 {
    if k <= 0.0 {
        return if n > 0 { 1.0 } else { 0.0 };
    }
    n as f64 / (n as f64 + k)
}

/// Bobot efektif: `prior×(1−α) + observed×α`, dengan `α` nol bila sampel kurang.
pub fn effective_weight(prior: f64, observed: f64, n: u32, k: f64) -> WeightResult {
    let sufficient = n >= MIN_SAMPLES;
    let a = if sufficient { alpha(n, k) } else { 0.0 };
    WeightResult {
        prior,
        observed,
        alpha: a,
        // Tanpa sampel cukup → bobot tidak berubah sama sekali.
        effective: if sufficient {
            prior * (1.0 - a) + observed * a
        } else {
            prior
        },
        sufficient,
    }
}

/// Hasil perbandingan dua jendela dengan jumlah sampelnya.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowComparison {
    pub baseline: f64,
    pub current: f64,
    pub n_current: u32,
    pub n_baseline: u32,
}

/// Eksperimen baca metrik dengan jendela waktu sama (AD-10).
pub fn compare_windows(
    conn: &Connection,
    arm_id: &str,
    metric: &str,
    start: &str,
    end: &str,
    baseline_start: &str,
    baseline_end: &str,
) -> Result<WindowComparison, AdaptiveError> {
    // Nama kolom diinterpolasi ke SQL, jadi HARUS dari daftar putih. Tanpa ini
    // `metric` dari pemanggil luar (IPC/UI) menjadi celah SQL injection.
    if !METRIC_FIELDS.contains(&metric) {
        return Err(AdaptiveError::Sqlite(format!("E_METRIC_UNKNOWN: {metric}")));
    }
    let avg = |s: &str, e: &str| -> Result<(f64, u32), AdaptiveError> {
        let sql = format!(
            "SELECT AVG({metric}), COUNT({metric}) FROM video_metric
             WHERE arm_id = ?1 AND measured_at >= ?2 AND measured_at < ?3 AND {metric} IS NOT NULL"
        );
        let (a, c): (Option<f64>, i64) =
            conn.query_row(&sql, params![arm_id, s, e], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok((a.unwrap_or(0.0), c as u32))
    };
    let (cur, n_cur) = avg(start, end)?;
    let (base, n_base) = avg(baseline_start, baseline_end)?;
    // Jumlah sampel WAJIB ikut dilaporkan: perbandingan tanpa n mudah
    // disalahartikan sebagai bukti (dan AD-05 bergantung pada n).
    Ok(WindowComparison {
        baseline: base,
        current: cur,
        n_current: n_cur,
        n_baseline: n_base,
    })
}

/// Bukti kerangka untuk sebuah sinyal.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EvidenceInput<'a> {
    pub scope_type: &'a str,
    pub scope_id: &'a str,
    pub signal: &'a str,
    pub sample_n: u32,
    pub observed_value: f64,
    pub k: f64,
    pub experiment_id: Option<&'a str>,
    /// Bobot prior yang berlaku sebelum bukti ini.
    pub prior: f64,
}

/// Catat bukti kerangka (evidence) untuk sebuah sinyal.
pub fn record_evidence(
    conn: &Connection,
    input: &EvidenceInput,
) -> Result<WeightResult, AdaptiveError> {
    let EvidenceInput {
        scope_type,
        scope_id,
        signal,
        sample_n,
        observed_value,
        k,
        experiment_id,
        prior,
    } = *input;
    let w = effective_weight(prior, observed_value, sample_n, k);
    let confidence = if !w.sufficient {
        "low"
    } else if w.alpha >= 0.6 {
        "high"
    } else if w.alpha >= 0.3 {
        "medium"
    } else {
        "low"
    };
    conn.execute(
        "INSERT INTO framework_evidence (id, scope_type, scope_id, signal, sample_n, observed_value, alpha, confidence, experiment_id)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9)",
        params![
            format!("ev_{}", &crate::sha256_hex(format!("{scope_id}|{signal}|{sample_n}").as_bytes())[..16]),
            scope_type,
            scope_id,
            signal,
            sample_n as i64,
            observed_value,
            w.alpha,
            confidence,
            experiment_id
        ],
    )?;
    Ok(w)
}

/// Ajukan revisi kerangka — **selalu** berstatus `proposed` (AD-07).
pub fn propose_revision(
    conn: &Connection,
    workspace_id: &str,
    pack_id: &str,
    from_version: &str,
    to_version: &str,
    change_json: &str,
    evidence_json: &str,
) -> Result<String, AdaptiveError> {
    let id = format!(
        "rev_{}",
        &crate::sha256_hex(format!("{workspace_id}|{pack_id}|{to_version}").as_bytes())[..16]
    );
    // Status TIDAK dapat dipilih pemanggil: satu-satunya jalur ini menulis
    // 'proposed'. Approve dilakukan fungsi terpisah dengan bukti.
    conn.execute(
        "INSERT INTO framework_revision (id, workspace_id, pack_id, from_version, to_version, change_json, evidence_json, status)
         VALUES (?1,?2,?3,?4,?5,?6,?7,'proposed')",
        params![id, workspace_id, pack_id, from_version, to_version, change_json, evidence_json],
    )?;
    Ok(id)
}

/// Setujui/tolak revisi. Revisi ditolak tidak mengubah perilaku (AD-08).
pub fn decide_revision(
    conn: &Connection,
    revision_id: &str,
    approved: bool,
    note: &str,
) -> Result<(), AdaptiveError> {
    let status = if approved { "approved" } else { "rejected" };
    conn.execute(
        "UPDATE framework_revision SET status = ?2, change_json = json_patch(change_json, ?3) WHERE id = ?1",
        params![revision_id, status, format!("{{\"decided\":\"{note}\"}}")],
    )?;
    Ok(())
}

/// Bobot aktif untuk sebuah sinyal — hanya dari revisi `approved` terakhir.
pub fn active_weight(
    conn: &Connection,
    pack_id: &str,
    signal: &str,
) -> Result<Option<f64>, AdaptiveError> {
    // `status` disaring di SQL, jadi tidak perlu dibaca sebagai kolom kedua
    // (sebelumnya salah tipe: TEXT dibaca sebagai i64).
    let json: Option<String> = conn
        .query_row(
            "SELECT change_json FROM framework_revision
             WHERE pack_id = ?1 AND status = 'approved'
             ORDER BY to_version DESC, created_at DESC LIMIT 1",
            [pack_id],
            |r| r.get(0),
        )
        .optional()?;
    let Some(json) = json else { return Ok(None) };
    let v: serde_json::Value = serde_json::from_str(&json).unwrap_or(Default::default());
    Ok(v.get("after")
        .and_then(|a| a.get(signal))
        .and_then(|x| x.as_f64()))
}

/// AD-09: rollback kerangka — bobot kembali ke revisi `approved` sebelumnya.
///
/// Data metrik lama **tidak** disentuh: rollback hanya mengubah revisi yang
/// berlaku. Bila tidak ada revisi lebih awal, kembali ke kondisi awal
/// (tidak ada bobot aktif) dan itu dilaporkan, bukan silently no-op.
pub fn rollback_revision(
    conn: &Connection,
    pack_id: &str,
    reason: &str,
) -> Result<Option<String>, AdaptiveError> {
    let mut st = conn.prepare(
        "SELECT id, to_version FROM framework_revision
         WHERE pack_id = ?1 AND status = 'approved'
         ORDER BY to_version DESC, created_at DESC LIMIT 2",
    )?;
    let rows: Vec<(String, String)> = st
        .query_map([pack_id], |r| Ok((r.get(0)?, r.get(1)?)))?
        .filter_map(|r| r.ok())
        .collect();
    let Some((current_id, _)) = rows.first() else {
        return Ok(None);
    };
    // Revisi yang sedang berlaku ditandai rolled_back (bukan dihapus: jejak audit).
    conn.execute(
        "UPDATE framework_revision
         SET status = 'rolled_back',
             change_json = json_patch(change_json, ?2)
         WHERE id = ?1",
        params![current_id, format!("{{\"rolledBackReason\":\"{reason}\"}}")],
    )?;
    // Sebelumnya tidak ada revisi approved → bobot kembali ke kondisi awal.
    Ok(rows.get(1).map(|(id, _)| id.clone()))
}

/// Bobot yang benar-benar berlaku: revisi `approved` terbaru, mengabaikan
/// `rolled_back` dan `rejected`.
pub fn active_weight_list(
    conn: &Connection,
    pack_id: &str,
) -> Result<Vec<(String, f64)>, AdaptiveError> {
    let json: Option<String> = conn
        .query_row(
            "SELECT change_json FROM framework_revision
             WHERE pack_id = ?1 AND status = 'approved'
             ORDER BY to_version DESC, created_at DESC LIMIT 1",
            [pack_id],
            |r| r.get(0),
        )
        .optional()?;
    let Some(json) = json else {
        return Ok(Vec::new());
    };
    let v: serde_json::Value = serde_json::from_str(&json).unwrap_or(Default::default());
    let mut out = Vec::new();
    if let Some(map) = v.get("after").and_then(|a| a.as_object()) {
        for (k, val) in map {
            if let Some(f) = val.as_f64() {
                out.push((k.clone(), f));
            }
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(out)
}
