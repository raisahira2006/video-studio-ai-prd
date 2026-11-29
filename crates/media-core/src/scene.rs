//! S9 — Animasi 3D: cue berbasis kata, rantai keputusan, angka bersumber, dan
//! pemeriksaan scene tanpa render (precheck).
//!
//! Modul ini **tidak menjalankan** Three.js atau Blender. Ia menjaga aturan yang
//! bisa membuat render 3D mahal salah total, dan itu aturan yang bisa diuji
//! tanpa GPU:
//!
//! - **Cue berbasis kata, bukan detik absolut** (FR-15.3 / E3D-03). Bila script
//!   berubah, render tidak perlu ditulis ulang. Karena itu sumber scene harus
//!   bebas dari timestamp absolut — pemeriksa ini mencari pola seperti
//!   `t=1.5`, `at(2.3)`, `0:03`, `seconds: 4`.
//! - **Rantai keputusan utuh** (FR-15.1 / E3D-01): setiap beat `decision` wajib
//!   punya `newProblem`.
//! - **Angka di layar hanya dari `fact_claim` checked + bersumber** (FR-15.2).
//!   Angka `doubtful`/`rejected`/tanpa sumber **tidak boleh** dipakai, dan angka
//!   yang muncul di scene tetapi tidak ada di tabel fakta adalah error.
//! - **Token berisiko** (angka & akronim) ditandai `lowConfidence` untuk
//!   koreksi manual (FR-15.4).
//! - **Precheck**: penilaian dari data animasi (`Keyframe`/objek) yang diberikan
//!   pemanggil — deteksi lompatan kamera, objek muncul kembali, kilatan satu
//!   frame, angka tanpa fakta (FR-15.6).
//!
//! Blender bersifat opsional: `needsRealMesh` tanpa Blender → `E_BLENDER_MISSING`
//! (FR-15.8), bukan kegagalan senyap.

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum SceneError {
    #[error("E_CHAIN_BROKEN: beat '{beat}' keputusan tanpa masalah baru")]
    ChainBroken { beat: String },
    #[error("E_NUMBER_NO_FACT: angka {value} tanpa fact_claim bersumber")]
    NumberNoFact { value: String },
    #[error("E_FACT_UNUSABLE: fact '{id}' berstatus {status} atau tanpa sumber")]
    FactUnusable { id: String, status: String },
    #[error("E_CUE_WORD_NOT_FOUND: kata '{word}' tidak ada di baris '{sentence}'")]
    CueWordNotFound { word: String, sentence: String },
    #[error("E_ABSOLUTE_TIME: scene memakai waktu absolut '{found}' (wajib cue berbasis kata)")]
    AbsoluteTime { found: String },
    #[error("E_BLENDER_MISSING: scene butuh mesh nyata tetapi Blender tidak tersedia")]
    BlenderMissing,
    #[error("E_SCENE_PRECHECK_FAILED: {0}")]
    PrecheckFailed(String),
    #[error("sqlite: {0}")]
    Sqlite(String),
}

impl From<rusqlite::Error> for SceneError {
    fn from(e: rusqlite::Error) -> Self {
        SceneError::Sqlite(e.to_string())
    }
}

// ------------------------------------------------------- rantai keputusan

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct Beat {
    pub id: String,
    pub kind: String,
    #[serde(default)]
    pub title: String,
    /// Wajib ada untuk beat `decision` (beat harus membuka masalah baru).
    #[serde(default)]
    pub new_problem: Option<String>,
}

/// FR-15.1: setiap `decision` wajib punya `newProblem` tidak kosong.
pub fn validate_chain(beats: &[Beat]) -> Result<(), SceneError> {
    for b in beats {
        if b.kind == "decision" {
            let ok = b
                .new_problem
                .as_deref()
                .map(|s| !s.trim().is_empty())
                .unwrap_or(false);
            if !ok {
                return Err(SceneError::ChainBroken { beat: b.id.clone() });
            }
        }
    }
    Ok(())
}

// ------------------------------------------------------------ tabel fakta

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct FactRow {
    pub id: String,
    pub claim: String,
    pub value: String,
    pub unit: Option<String>,
    pub source_url: Option<String>,
    pub status: String,
}

impl FactRow {
    /// Hanya `checked` + `source_url` non-kosong yang boleh tampil di layar.
    pub fn usable(&self) -> bool {
        self.status == "checked"
            && self
                .source_url
                .as_deref()
                .map(|s| !s.trim().is_empty())
                .unwrap_or(false)
    }
}

/// Angka yang muncul di scene tetapi tidak punya fakta bersumber.
///
/// `numbers` = angka persis seperti yang akan tampil (mis. `"1.038"`, `"32%"`).
/// Pencocokan memakai nilai numerik ternormalisasi agar `1.038` dan `1038`
/// dianggap sama; tanda baca ribuan tidak boleh menjadi celah.
pub fn validate_numbers(numbers: &[String], facts: &[FactRow]) -> Result<(), SceneError> {
    for n in numbers {
        let want = normalize_number(n);
        let hit = facts.iter().find(|f| normalize_number(&f.value) == want);
        match hit {
            None => return Err(SceneError::NumberNoFact { value: n.clone() }),
            Some(f) if !f.usable() => {
                return Err(SceneError::FactUnusable {
                    id: f.id.clone(),
                    status: f.status.clone(),
                })
            }
            Some(_) => {}
        }
    }
    Ok(())
}

/// Ambil angka dari teks bebas agar bisa dibandingkan dengan teks scene.
pub fn normalize_number(s: &str) -> String {
    let cleaned: String = s
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == '.' || *c == ',')
        .collect();
    // Buang pemisah ribuan, samakan desimal.
    let no_thousand = cleaned.replace(',', ".");
    // "1.038" (ribuan) vs "1,038" tidak bisa dibedakan tanpa konteks; gunakan
    // bentuk digit-saja supaya keduanya cocok, dan desimal dibandingkan bila
    // ada titik desimal yang jelas (<= 2 digit di belakang).
    match no_thousand.rsplit_once('.') {
        Some((int_part, frac)) if frac.len() <= 2 && !frac.is_empty() => {
            format!("{int_part}.{frac}")
        }
        _ => no_thousand.replace('.', ""),
    }
}

/// Ekstrak angka dari teks tampilan (untuk cek silang scene ↔ fakta).
pub fn extract_numbers(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut has_digit = false;
    for ch in text.chars() {
        if ch.is_ascii_digit() || ch == '.' || ch == ',' {
            cur.push(ch);
            if ch.is_ascii_digit() {
                has_digit = true;
            }
        } else if ch == '%' {
            if has_digit {
                cur.push('%');
                out.push(std::mem::take(&mut cur));
                has_digit = false;
            }
        } else if !cur.is_empty() {
            if has_digit {
                out.push(std::mem::take(&mut cur));
            } else {
                cur.clear();
            }
            has_digit = false;
        }
    }
    if has_digit {
        out.push(cur);
    }
    out
}

// ------------------------------------------------------------- cue timing

/// FR-15.3: scene tidak boleh memakai waktu absolut.
///
/// Pola yang ditolak (contoh dari dokumen: `T('S05','bar') + 0.12` dibolehkan,
/// `t = 1.5` tidak): `t=`, `time=`, `at(`, `seconds:`, `ms:`, dan literal `0:03`.
pub fn absolute_time_hits(source: &str) -> Vec<String> {
    let mut hits = Vec::new();
    let lower = source.to_lowercase();
    for needle in [
        "t =", "t=", "time =", "time=", "at(", "seconds:", "second:", "ms:", "abs(",
    ] {
        let mut start = 0;
        while let Some(pos) = lower[start..].find(needle) {
            let abs = start + pos;
            let snippet: String = source[abs..].chars().take(24).collect();
            // `at(` pada API vektor (`.at(0)`, `.at(2.4)`) bukan waktu. Yang
            // dianggap cue absolut hanya `at(...)` yang BUKAN method call.
            let preceded_by_dot = abs > 0 && source.as_bytes()[abs - 1] == b'.';
            // `const t = '9:16'` adalah rasio/string, bukan detik: assignment ke
            // variabel waktu harus berupa ANGKA.
            let is_string_assignment = (needle.starts_with("t "))
                && snippet
                    .chars()
                    .skip(needle.len())
                    .find(|c| !c.is_whitespace())
                    .map(|c| c == '\'' || c == '"')
                    .unwrap_or(false);
            // Assignment berbasis kata (`t = T('S05','bar')`) sah — itu inti
            // desain cue. Hanya literal angka yang dianggap waktu absolut.
            let rhs: String = snippet.chars().skip(needle.len()).collect();
            let is_word_cue = rhs.trim_start().starts_with("T(");
            if is_string_assignment || is_word_cue {
                start = abs + needle.len();
                continue;
            }
            let is_vector_at = needle == "at(" && preceded_by_dot;
            if !is_vector_at {
                hits.push(snippet.trim().to_string());
            }
            start = abs + needle.len();
        }
    }
    // Literal mm:ss (mis. 0:03) — tapi hindari rasio seperti '9:16'.
    for (i, _) in source.match_indices(':') {
        let before: String = source[..i].chars().rev().take(2).collect();
        let after: String = source[i + 1..].chars().take(2).collect();
        if before.chars().all(|c| c.is_ascii_digit())
            && before.len() == 1
            && after.len() == 2
            && after.chars().all(|c| c.is_ascii_digit())
        {
            let ctx: String = source[..i]
                .chars()
                .rev()
                .take(6)
                .collect::<String>()
                .chars()
                .rev()
                .collect();
            // rasio seperti 9:16 punya dua digit di depan setelah dikembalikan
            let two_before: String = source[..i]
                .chars()
                .rev()
                .take(2)
                .collect::<String>()
                .chars()
                .rev()
                .collect();
            if !two_before.chars().all(|c| c.is_ascii_digit()) || !ctx.contains(' ') {
                hits.push(format!("{before}:{after}"));
            }
        }
    }
    hits
}

/// FR-15.4: angka & akronim ditandai `lowConfidence`.
pub fn is_low_confidence_token(tok: &str) -> bool {
    let t = tok.trim();
    if t.is_empty() {
        return false;
    }
    let has_digit = t.chars().any(|c| c.is_ascii_digit());
    let is_acronym = t.len() >= 2
        && t.chars().any(|c| c.is_ascii_uppercase())
        && t.chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '-');
    has_digit || is_acronym
}

/// Cue shot → kata dalam kalimat.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct Cue {
    pub sentence_id: String,
    pub word: String,
    pub nth: u32,
    #[serde(default)]
    pub offset_s: f64,
}

/// Kata `word` ke-`nth` dalam kalimat; error bila tidak ada (E_CUE_WORD_NOT_FOUND).
pub fn resolve_cue(cue: &Cue, sentences: &[(String, String)]) -> Result<f64, SceneError> {
    let text = sentences
        .iter()
        .find(|(id, _)| id == &cue.sentence_id)
        .map(|(_, t)| t.as_str())
        .ok_or_else(|| SceneError::CueWordNotFound {
            word: format!("kalimat {}", cue.sentence_id),
            sentence: cue.sentence_id.clone(),
        })?;
    let target = cue.word.to_lowercase();
    let positions: Vec<usize> = text
        .to_lowercase()
        .match_indices(&target)
        .filter(|(i, _)| {
            // Harus batas kata: karakter sebelum/sesudah bukan alfanumerik.
            let before = text[..*i]
                .chars()
                .last()
                .map(|c| !c.is_alphanumeric())
                .unwrap_or(true);
            let after = text[i + target.len()..]
                .chars()
                .next()
                .map(|c| !c.is_alphanumeric())
                .unwrap_or(true);
            before && after
        })
        .map(|(i, _)| i)
        .collect();
    let idx = cue.nth as usize;
    if positions.is_empty() || idx >= positions.len() {
        return Err(SceneError::CueWordNotFound {
            word: cue.word.clone(),
            sentence: text.to_string(),
        });
    }
    // Posisi kata di dalam kalimat tidak sama dengan waktu absolut; pemanggil
    // memetakan indeks → detik dari timestamp kata TTS. Yang dikembalikan di
    // sini adalah indeks kata (dasar pemetaan), bukan detik.
    Ok(positions[idx] as f64 + cue.offset_s)
}

// ------------------------------------------------------------- precheck

/// Satu sampel objek pada frame tertentu (dari renderer/trace).
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct ObjectSample {
    pub frame: u32,
    pub visible: bool,
    /// Posisi kamera (x,y,z) pada frame itu; `None` bila tidak dilacak.
    pub camera: Option<[f64; 3]>,
    /// Skala visual objek (untuk deteksi kilatan).
    pub brightness: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PrecheckReport {
    pub status: String,
    pub camera_jumps: Vec<u32>,
    pub reappeared_objects: Vec<String>,
    pub one_frame_flashes: Vec<u32>,
    /// Angka tidak bersumber yang ditemukan di teks scene.
    pub unsourced_numbers: Vec<String>,
    /// Hal yang TIDAK diperiksa (kejujuran laporan, FR-15.9).
    pub not_checked: Vec<String>,
}

/// Pemeriksaan tanpa render (target < 60 s → di sini praktis instan karena
/// hanya membaca data yang sudah dikumpulkan).
pub fn precheck(
    samples: &[(String, Vec<ObjectSample>)],
    scene_numbers: &[String],
    facts: &[FactRow],
    camera_jump_threshold: f64,
    brightness_flash_delta: f64,
) -> PrecheckReport {
    let mut camera_jumps = Vec::new();
    let mut reappeared = Vec::new();
    let mut flashes = Vec::new();

    for (name, series) in samples {
        // Lompatan kamera antar frame berurutan.
        for w in series.windows(2) {
            if let (Some(a), Some(b)) = (w[0].camera, w[1].camera) {
                let d =
                    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt();
                if d > camera_jump_threshold {
                    camera_jumps.push(w[1].frame);
                }
            }
        }
        // Objek hilang lalu muncul kembali.
        let mut seen_visible = false;
        let mut seen_hidden_after_visible = false;
        for s in series {
            if s.visible {
                if seen_hidden_after_visible {
                    reappeared.push(name.clone());
                    break;
                }
                seen_visible = true;
            } else if seen_visible {
                seen_hidden_after_visible = true;
            }
        }
        // Kilatan satu frame: lonjakan kecerahan yang langsung kembali.
        let visible_series: Vec<&ObjectSample> = series.iter().filter(|s| s.visible).collect();
        for w in visible_series.windows(3) {
            if let (Some(a), Some(b), Some(c)) = (w[0].brightness, w[1].brightness, w[2].brightness)
            {
                if (b - a).abs() > brightness_flash_delta
                    && (b - c).abs() > brightness_flash_delta
                    && (a - c).abs() <= brightness_flash_delta
                {
                    flashes.push(w[1].frame);
                }
            }
        }
    }

    let mut unsourced = Vec::new();
    for n in scene_numbers {
        if validate_numbers(std::slice::from_ref(n), facts).is_err() {
            unsourced.push(n.clone());
        }
    }
    camera_jumps.sort_unstable();
    camera_jumps.dedup();
    flashes.sort_unstable();
    reappeared.sort();
    reappeared.dedup();

    let status = if camera_jumps.is_empty()
        && reappeared.is_empty()
        && flashes.is_empty()
        && unsourced.is_empty()
    {
        "pass"
    } else {
        "fail"
    };
    PrecheckReport {
        status: status.into(),
        camera_jumps,
        reappeared_objects: reappeared,
        one_frame_flashes: flashes,
        unsourced_numbers: unsourced,
        not_checked: vec![
            "audio sync".into(),
            "tontonan/estetika".into(),
            "tabrakan (butuh constraints)".into(),
        ],
    }
}

// ---------------------------------------------------------------- render

/// Jalur render: Three.js (data) atau Blender (mesh nyata).
pub fn render_path(
    needs_real_mesh: bool,
    blender_available: bool,
) -> Result<&'static str, SceneError> {
    if needs_real_mesh {
        if blender_available {
            Ok("blender")
        } else {
            Err(SceneError::BlenderMissing)
        }
    } else {
        Ok("threejs")
    }
}

/// Simpan hasil precheck ke `scene_file` (dan blokir render bila fail).
pub fn persist_check(
    conn: &Connection,
    scene_id: &str,
    report: &PrecheckReport,
) -> Result<(), SceneError> {
    let json = serde_json::to_string(report).unwrap_or_else(|_| "{}".into());
    conn.execute(
        "UPDATE scene_file SET check_status = ?2, check_report_json = ?3 WHERE id = ?1",
        params![scene_id, report.status, json],
    )?;
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SceneRow {
    pub id: String,
    pub engine: String,
    pub check_status: String,
    pub shot_index: Option<i64>,
}

/// Boleh render? Dipakai sebelum `render.start` (E3D-05).
pub fn render_gate(conn: &Connection, project_id: &str) -> Result<(), SceneError> {
    let mut st = conn.prepare(
        "SELECT id, engine, check_status, shot_index FROM scene_file
         WHERE project_id = ?1 AND check_status <> 'pass'
         ORDER BY shot_index, id",
    )?;
    let rows = st.query_map([project_id], |r| {
        Ok(SceneRow {
            id: r.get(0)?,
            engine: r.get(1)?,
            check_status: r.get(2)?,
            shot_index: r.get(3)?,
        })
    })?;
    // Laporkan scene PERTAMA yang belum pass (urutan shot). UI memperbaiki satu
    // scene per aksi, dan pesan berantai lebih sulit dibaca.
    if let Some(first) = rows.into_iter().next() {
        let r = first?;
        return Err(SceneError::PrecheckFailed(format!(
            "scene {} (shot {}) berstatus {}",
            r.id,
            r.shot_index
                .map(|v| v.to_string())
                .unwrap_or_else(|| "-".into()),
            r.check_status
        )));
    }
    Ok(())
}

/// Simpan cue shot (time_binding) — dibatasi pada data yang valid.
pub fn save_time_binding(conn: &Connection, shot_id: &str, cue: &Cue) -> Result<(), SceneError> {
    let json = serde_json::to_string(cue).unwrap_or_else(|_| "{}".into());
    conn.execute(
        "UPDATE shot SET time_binding_json = ?2 WHERE id = ?1",
        params![shot_id, json],
    )?;
    Ok(())
}

pub fn time_binding(conn: &Connection, shot_id: &str) -> Result<Option<Cue>, SceneError> {
    let raw: Option<Option<String>> = conn
        .query_row(
            "SELECT time_binding_json FROM shot WHERE id = ?1",
            [shot_id],
            |r| r.get(0),
        )
        .optional()?;
    match raw {
        Some(Some(s)) if !s.trim().is_empty() => Ok(serde_json::from_str(&s).ok()),
        _ => Ok(None),
    }
}
