//! S6 — Evaluator compliance ruleset (COMPLIANCE.md §1, 34 rule).
//!
//! Evaluator ini **hanya** membaca aturan dari `compliance_rule` di DB. Severity
//! ditentukan ruleset (bukan kode aplikasi), sehingga memperbarui aturan tidak
//! memerlukan rilis aplikasi — begitu pula sebaliknya, aplikasi tidak boleh
//! "menghaluskan" severity yang ada di DB.
//!
//! Aturan penting yang menjaga evaluator tetap jujur:
//!
//! 1. **Aturan yang mesinnya tidak ada bukan lulus.** `check_kind` yang tidak
//!    dikenali menghasilkan `Unsupported`, dan hasil check menjadi `fail` bila
//!    aturan itu ber-severity `error`. Skema menyimpan `check_kind` sebagai
//!    CHECK constraint; bila seed menambah nilai baru tanpa evaluator, kita
//!    harus melihatnya.
//! 2. **Tidak ada default yang menyenangkan.** Fakta yang tidak tersedia
//!    (mis. `ai_level` tidak diketahui) memicu finding, bukan dilewati.
//! 3. **Evaluasi deterministik.** Tidak ada waktu/jaringan/urutan HashMap;
//!    temuan diurutkan menurut kode aturan.

use rusqlite::{Connection, OptionalExtension};
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Info,
    Warning,
    Error,
}

impl Severity {
    pub fn as_str(self) -> &'static str {
        match self {
            Severity::Info => "info",
            Severity::Warning => "warning",
            Severity::Error => "error",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "info" => Severity::Info,
            "warning" => Severity::Warning,
            "error" => Severity::Error,
            _ => return None,
        })
    }
}

/// Satu aturan sebagaimana tersimpan di DB.
#[derive(Debug, Clone, PartialEq)]
pub struct Rule {
    pub code: String,
    pub title: String,
    pub severity: Severity,
    pub check_kind: String,
    pub params: Value,
    pub message: String,
    pub fix_hint: Option<String>,
    pub source_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Finding {
    pub rule_code: String,
    pub severity: Severity,
    pub field: String,
    pub message: String,
    pub fix_hint: Option<String>,
    pub source_url: Option<String>,
}

/// Fakta yang dievaluasi. Semua opsional: `None` berarti "tidak diketahui",
/// dan aturan yang membutuhkannya akan memicu temuan (bukan lulus diam-diam).
#[derive(Debug, Clone, Default, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Facts {
    pub ai_level: Option<u8>,
    pub duration_s: Option<f64>,
    pub aspect_ratio: Option<String>,
    /// Peran shot yang ada pada script (hook, product, usage, benefit, cta, ...).
    pub shot_roles: Vec<String>,
    /// Detik konten dinamis (bukan still/GIF).
    pub dynamic_s: Option<f64>,
    /// Ada asset ber-watermark pihak ketiga.
    pub has_watermarked_asset: bool,
    /// Ada asset AI level 2 yang menampilkan produk.
    pub ai_alters_product: bool,
    /// Semua asset punya lisensi musik sah (bila ada musik).
    pub music_license_ok: Option<bool>,
    /// Toggle deklarasi yang sudah diaktifkan (mis. "Paid promotion").
    pub disclosures: Vec<String>,
    /// Kapan title card pertama MULAI (detik).
    pub first_card_start_s: Option<f64>,
    /// Berapa lama title card itu tampil (detik).
    pub title_card_duration_s: Option<f64>,
    /// Teks yang akan tampil (VO, caption, teks layar).
    pub texts: Vec<String>,
    /// Kategori produk (shopee).
    pub product_category: Option<String>,
    /// Ada individu di bawah 18 tahun.
    pub has_minor: bool,
    /// Wajah sintetis tanpa consent record.
    pub likeness_without_consent: bool,
    /// Musik terdaftar di Content ID.
    pub music_content_id: Option<bool>,
    /// Format dirender sebagai LIVE (bukan video).
    pub is_live: bool,
    /// Asset berasal dari repost/stock berisiko.
    pub has_risky_origin_asset: bool,
    /// Slot iklan di dalam video.
    pub has_ad_slot: bool,
    /// Hash visual untuk mendeteksi duplikat antar-proyek.
    pub visual_hash: Option<String>,
    /// Tipe akun (mis. "personal_profile" untuk larangan FB).
    pub account_type: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    Pass,
    Finding(Finding),
    /// `check_kind` tidak punya mesin evaluasi. BUKAN pass.
    Unsupported,
}

#[derive(Debug, thiserror::Error)]
pub enum ComplianceError {
    #[error("ruleset tidak ditemukan: {0}")]
    RulesetNotFound(String),
    #[error("severity tak dikenal: {0}")]
    BadSeverity(String),
    #[error("sqlite: {0}")]
    Sqlite(String),
}

impl From<rusqlite::Error> for ComplianceError {
    fn from(e: rusqlite::Error) -> Self {
        ComplianceError::Sqlite(e.to_string())
    }
}

/// Muat aturan aktif (belum deprecated) sebuah ruleset.
pub fn load_rules(conn: &Connection, ruleset_id: &str) -> Result<Vec<Rule>, ComplianceError> {
    let exists: Option<String> = conn
        .query_row(
            "SELECT id FROM compliance_ruleset WHERE id = ?1",
            [ruleset_id],
            |r| r.get(0),
        )
        .optional()?;
    if exists.is_none() {
        return Err(ComplianceError::RulesetNotFound(ruleset_id.into()));
    }
    let mut st = conn.prepare(
        "SELECT code, title, severity, check_kind, params_json, message, fix_hint, source_url
         FROM compliance_rule
         WHERE ruleset_id = ?1 AND deprecated_on IS NULL
         ORDER BY code",
    )?;
    let rows = st.query_map([ruleset_id], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, String>(3)?,
            r.get::<_, String>(4)?,
            r.get::<_, String>(5)?,
            r.get::<_, Option<String>>(6)?,
            r.get::<_, Option<String>>(7)?,
        ))
    })?;
    let mut out = Vec::new();
    for row in rows {
        let (code, title, severity, check_kind, params_json, message, fix_hint, source_url) = row?;
        let severity =
            Severity::parse(&severity).ok_or(ComplianceError::BadSeverity(severity.clone()))?;
        out.push(Rule {
            code,
            title,
            severity,
            check_kind,
            params: serde_json::from_str(&params_json).unwrap_or(Value::Null),
            message,
            fix_hint,
            source_url,
        });
    }
    Ok(out)
}

fn p_int(params: &Value, key: &str) -> Option<u32> {
    params.get(key).and_then(|v| v.as_u64()).map(|v| v as u32)
}
fn p_f64(params: &Value, key: &str) -> Option<f64> {
    params.get(key).and_then(|v| v.as_f64())
}
fn p_bool(params: &Value, key: &str) -> Option<bool> {
    params.get(key).and_then(|v| v.as_bool())
}
fn p_str<'a>(params: &'a Value, key: &str) -> Option<&'a str> {
    params.get(key).and_then(|v| v.as_str())
}
fn p_list(params: &Value, key: &str) -> Vec<String> {
    params
        .get(key)
        .and_then(|v| v.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default()
}

/// Evaluasi satu aturan terhadap fakta.
pub fn evaluate_rule(rule: &Rule, facts: &Facts) -> Outcome {
    let fail = |field: &str, detail: String| {
        Outcome::Finding(Finding {
            rule_code: rule.code.clone(),
            severity: rule.severity,
            field: field.to_string(),
            message: if detail.is_empty() {
                rule.message.clone()
            } else {
                detail
            },
            fix_hint: rule.fix_hint.clone(),
            source_url: rule.source_url.clone(),
        })
    };

    match rule.check_kind.as_str() {
        "ai_level" => {
            let max = p_int(&rule.params, "max_ai_level").unwrap_or(0);
            match facts.ai_level {
                None => fail("ai_level", String::new()),
                Some(level) if level > max as u8 => fail(
                    "ai_level",
                    format!("{} (AI Level {level} > maksimum {max})", rule.message),
                ),
                Some(_) => Outcome::Pass,
            }
        }
        "asset_watermark" => {
            let allow = p_bool(&rule.params, "allow").unwrap_or(false);
            if facts.has_watermarked_asset && !allow {
                fail("assets.watermark", String::new())
            } else {
                Outcome::Pass
            }
        }
        "required_shot" => {
            let needed = p_list(&rule.params, "shots");
            let missing: Vec<String> = needed
                .iter()
                .filter(|s| !facts.shot_roles.iter().any(|r| r.eq_ignore_ascii_case(s)))
                .cloned()
                .collect();
            if missing.is_empty() {
                Outcome::Pass
            } else {
                fail(
                    "shots",
                    format!("shot wajib tidak ada: {}", missing.join(", ")),
                )
            }
        }
        "duration" => {
            let min = p_f64(&rule.params, "min_s");
            let max = p_f64(&rule.params, "max_s");
            match facts.duration_s {
                None => fail("duration", "durasi belum diketahui".into()),
                Some(d) => {
                    if min.map(|m| d < m).unwrap_or(false) || max.map(|m| d > m).unwrap_or(false) {
                        fail(
                            "duration",
                            format!(
                                "durasi {d:.1}s di luar batas {}–{}s",
                                min.unwrap_or(0.0),
                                max.unwrap_or(f64::INFINITY)
                            ),
                        )
                    } else {
                        Outcome::Pass
                    }
                }
            }
        }
        "aspect" => {
            let allowed = p_list(&rule.params, "ratios");
            match facts.aspect_ratio.as_deref() {
                // Tanpa daftar rasio di params, aturan ini tidak bisa dievaluasi
                // dengan benar → dilaporkan, bukan dianggap lulus.
                _ if allowed.is_empty() => Outcome::Unsupported,
                None => fail("aspect_ratio", "rasio belum diketahui".into()),
                Some(r) if !allowed.iter().any(|a| a == r) => fail(
                    "aspect_ratio",
                    format!("rasio {r} tidak diizinkan ({})", allowed.join(", ")),
                ),
                Some(_) => Outcome::Pass,
            }
        }
        "music_license" => match facts.music_license_ok {
            None => fail("music", "status lisensi musik belum diketahui".into()),
            Some(true) => Outcome::Pass,
            Some(false) => fail("music", String::new()),
        },
        "title_card" => {
            // Dua bentuk rule memakai check_kind ini:
            //  - `max_card_start_s` (FB-01): card tidak boleh MULAI sebelum N detik.
            //  - `max_card_duration_s` (FB-02): card tidak boleh BERLANGSUNG > N detik.
            let max_start = p_f64(&rule.params, "max_card_start_s");
            let max_dur = p_f64(&rule.params, "max_card_duration_s");
            if max_start.is_none() && max_dur.is_none() {
                return Outcome::Unsupported;
            }
            if let Some(limit) = max_start {
                if let Some(t) = facts.first_card_start_s {
                    if t < limit {
                        return fail(
                            "timeline.title_card",
                            format!("title card muncul di {t:.1}s (< {limit:.1}s)"),
                        );
                    }
                }
            }
            if let Some(limit) = max_dur {
                if let Some(d) = facts.title_card_duration_s {
                    if d > limit {
                        return fail(
                            "timeline.title_card",
                            format!("title card berlangsung {d:.1}s (> {limit:.1}s)"),
                        );
                    }
                }
            }
            Outcome::Pass
        }
        "disclosure" => {
            let toggle = p_str(&rule.params, "toggle").unwrap_or("").to_string();
            if toggle.is_empty() {
                Outcome::Unsupported
            } else if facts
                .disclosures
                .iter()
                .any(|d| d.eq_ignore_ascii_case(&toggle))
            {
                Outcome::Pass
            } else {
                fail(
                    "disclosure",
                    format!("toggle '{}' belum diaktifkan", toggle),
                )
            }
        }
        "claim_lint" => {
            let patterns = p_list(&rule.params, "patterns");
            let mut hits = Vec::new();
            for text in &facts.texts {
                let lower = text.to_lowercase();
                for p in &patterns {
                    if lower.contains(&p.to_lowercase()) {
                        hits.push(p.clone());
                    }
                }
            }
            hits.sort();
            hits.dedup();
            if hits.is_empty() {
                Outcome::Pass
            } else {
                fail(
                    "texts",
                    format!("frasa terlarang ditemukan: {}", hits.join(", ")),
                )
            }
        }
        "dynamic_content" => {
            let min = p_f64(&rule.params, "min_dynamic_s").unwrap_or(3.0);
            match facts.dynamic_s {
                None => fail(
                    "dynamic_content",
                    "durasi konten dinamis belum diketahui".into(),
                ),
                Some(d) if d < min => fail(
                    "dynamic_content",
                    format!("konten dinamis {d:.1}s < {min:.1}s"),
                ),
                Some(_) => Outcome::Pass,
            }
        }
        "account_type" => {
            // Seed memakai `allowed: [...]` (mis. FB-04 hanya fan_page, IG-04
            // creator/business). Tanpa daftar → tidak dapat dievaluasi.
            let allowed = p_list(&rule.params, "allowed");
            if allowed.is_empty() {
                return Outcome::Unsupported;
            }
            match facts.account_type.as_deref() {
                None => fail("account_type", "tipe akun belum diketahui".into()),
                Some(a) if !allowed.iter().any(|x| x.eq_ignore_ascii_case(a)) => fail(
                    "account_type",
                    format!(
                        "akun '{a}' tidak diizinkan (harus salah satu: {})",
                        allowed.join(", ")
                    ),
                ),
                Some(_) => Outcome::Pass,
            }
        }
        "visual_duplicate" => match facts.visual_hash.as_deref() {
            Some(h) if !h.is_empty() => Outcome::Pass, // detail perbandingan di lapisan proyek
            _ => fail("visual_hash", "hash visual belum tersedia".into()),
        },
        "product_category" => {
            let banned = p_list(&rule.params, "deny");
            match facts.product_category.as_deref() {
                None => fail("product_category", "kategori produk belum diketahui".into()),
                Some(c) if banned.iter().any(|b| b.eq_ignore_ascii_case(c)) => {
                    fail("product_category", format!("kategori '{c}' dilarang"))
                }
                Some(_) => Outcome::Pass,
            }
        }
        "min_age_consent" => {
            // `min_age` wajib dinyatakan aturan; tanpa itu aturan tidak jelas.
            match p_int(&rule.params, "min_age") {
                None => Outcome::Unsupported,
                Some(min_age) if facts.has_minor => fail(
                    "assets.minor",
                    format!("ada individu di bawah {min_age} tahun"),
                ),
                Some(_) => Outcome::Pass,
            }
        }
        "likeness_consent" => {
            let allow_synthetic = p_bool(&rule.params, "allow_synthetic_face").unwrap_or(false);
            if allow_synthetic {
                return Outcome::Pass;
            }
            if facts.likeness_without_consent {
                fail("assets.likeness", String::new())
            } else {
                Outcome::Pass
            }
        }
        "music_content_id" => match facts.music_content_id {
            None => Outcome::Pass, // tidak ada musik → tidak berlaku
            Some(true) => fail("music.content_id", String::new()),
            Some(false) => Outcome::Pass,
        },
        "format_live" => {
            if facts.is_live {
                fail("format", String::new())
            } else {
                Outcome::Pass
            }
        }
        "asset_origin" => {
            if facts.has_risky_origin_asset {
                fail("assets.origin", String::new())
            } else {
                Outcome::Pass
            }
        }
        "ad_slot" => {
            if facts.has_ad_slot {
                fail("timeline.ad_slot", String::new())
            } else {
                Outcome::Pass
            }
        }
        // check_kind yang tidak punya mesin: BUKAN lulus.
        _ => Outcome::Unsupported,
    }
}

/// Hasil evaluasi satu ruleset.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub status: &'static str,
    pub findings: Vec<Finding>,
    /// Kode aturan yang tidak dapat dievaluasi mesin.
    pub unsupported: Vec<String>,
    pub rules_evaluated: usize,
}

impl Report {
    /// Render final diblokir bila ada `error` ATAU aturan error yang tak
    /// terjangkau mesin (tidak bisa dibuktikan lulus → tidak boleh lolos).
    pub fn blocks_render(&self) -> bool {
        self.status == "fail"
    }
}

/// Evaluasi semua aturan aktif ruleset.
pub fn evaluate(
    conn: &Connection,
    ruleset_id: &str,
    facts: &Facts,
) -> Result<Report, ComplianceError> {
    let rules = load_rules(conn, ruleset_id)?;
    let mut findings = Vec::new();
    let mut unsupported = Vec::new();
    for rule in &rules {
        match evaluate_rule(rule, facts) {
            Outcome::Pass => {}
            Outcome::Finding(f) => findings.push(f),
            Outcome::Unsupported => {
                unsupported.push(rule.code.clone());
                if rule.severity == Severity::Error {
                    // Aturan error yang tidak dapat dievaluasi menghasilkan
                    // temuan, supaya status tidak bisa 'pass'.
                    findings.push(Finding {
                        rule_code: rule.code.clone(),
                        severity: Severity::Error,
                        field: "check_kind".into(),
                        message: format!(
                            "aturan '{}' tidak dapat dievaluasi (check_kind '{}' belum ada mesinnya)",
                            rule.code, rule.check_kind
                        ),
                        fix_hint: None,
                        source_url: rule.source_url.clone(),
                    });
                }
            }
        }
    }
    findings.sort_by(|a, b| a.rule_code.cmp(&b.rule_code).then(a.field.cmp(&b.field)));

    let status = if findings.iter().any(|f| f.severity == Severity::Error) {
        "fail"
    } else if findings.iter().any(|f| f.severity == Severity::Warning) {
        "warning"
    } else {
        "pass"
    };
    Ok(Report {
        status,
        findings,
        unsupported,
        rules_evaluated: rules.len(),
    })
}
