//! Estimasi biaya & snapshot harga (ADR-009, FR-03.4/03.5, FR-09.2).
//!
//! Aturan yang ditegakkan:
//!
//! 1. Estimasi dihitung dari tabel harga **saat ini** dan **disalin** ke
//!    struktur `PriceSnapshot`. Snapshot itu yang dipakai saat job dibuat,
//!    sehingga perubahan harga katalog tidak mengubah job lama (FR-09.2).
//! 2. Tidak ada tebakan diam-diam: unit harga yang tidak dikenali menghasilkan
//!    `EstimateError::UnsupportedUnit`, bukan 0.
//! 3. Model tanpa harga untuk kunci yang diminta → error, bukan nol.
//! 4. `cheapest_capable` hanya mempertimbangkan model yang benar-benar punya
//!    task yang diminta (FR-03.4: "termurah" tidak memilih model tidak kapabel).
//! 5. `estimate_confidence` menandai apakah harga berasal dari tabel lengkap
//!    (`High`) atau hanya harga default/kasar (`Low`).

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum EstimateError {
    #[error("unit harga tidak didukung: {0}")]
    UnsupportedUnit(String),
    #[error("model tidak punya harga untuk kunci '{key}' (unit {unit})")]
    MissingPriceKey { key: String, unit: String },
    #[error("kuantitas tidak valid: {0}")]
    InvalidQuantity(String),
    #[error("tidak ada model yang mampu untuk task '{0}'")]
    NoCapableModel(String),
}

/// Pembulatan harga ke 6 desimal (mikro-USD), cukup untuk semua tarif nyata.
pub fn round6(v: f64) -> f64 {
    (v * 1e6).round() / 1e6
}

/// Harga satu model, siap disalin ke snapshot.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PriceEntry {
    pub model_id: String,
    pub unit: String,
    /// Peta dimensi harga (mis. `{"720p":0.05}` atau `{"per_1m":40}`).
    pub prices: BTreeMap<String, f64>,
}

impl PriceEntry {
    /// Parse `pricing_unit` + `price_json` dari tabel `model`.
    pub fn from_row(model_id: &str, unit: &str, price_json: &str) -> Result<Self, EstimateError> {
        let prices: BTreeMap<String, f64> = serde_json::from_str(price_json).map_err(|e| {
            EstimateError::UnsupportedUnit(format!("price_json tidak valid untuk {model_id}: {e}"))
        })?;
        Ok(Self {
            model_id: model_id.to_string(),
            unit: unit.to_string(),
            prices,
        })
    }

    /// Harga per satuan untuk `key`.
    ///
    /// Normalisasi yang disengaja:
    /// - `per_character` + `{"per_1m":N}` → N/1_000_000 per karakter;
    /// - `per_token` + `{"in":N,"out":M}` → dipilih oleh `key` ("in"/"out");
    /// - `per_request`/`per_image`/`free` memakai kunci `"default"` atau `"cost"`.
    pub fn unit_price(&self, key: &str) -> Result<f64, EstimateError> {
        if self.unit == "free" {
            return Ok(0.0);
        }
        let get = |k: &str| self.prices.get(k).copied();
        let v = match self.unit.as_str() {
            // `per_1m` berarti per satu juta unit — SATU-SATUNYA bentuk yang
            // dikenali untuk tts/token. Kunci `key` tidak boleh dipakai langsung
            // bila key itu "per_1m" (dulu membuat 500 karakter dihitung 20.000).
            "per_character" | "per_token" => {
                let flat = if key == "per_1m" { None } else { get(key) };
                match (flat, get("per_1m")) {
                    (Some(v), _) => v,
                    (None, Some(per_1m)) => per_1m / 1_000_000.0,
                    (None, None) => {
                        return Err(EstimateError::MissingPriceKey {
                            key: key.to_string(),
                            unit: self.unit.clone(),
                        })
                    }
                }
            }
            "per_second" | "per_image" | "per_request" => get(key)
                .or_else(|| get("default"))
                .ok_or_else(|| EstimateError::MissingPriceKey {
                    key: key.to_string(),
                    unit: self.unit.clone(),
                })?,
            other => return Err(EstimateError::UnsupportedUnit(other.to_string())),
        };
        if !v.is_finite() || v < 0.0 {
            return Err(EstimateError::UnsupportedUnit(format!(
                "harga negatif/tidak hingga untuk {}",
                self.model_id
            )));
        }
        Ok(v)
    }

    /// Kunci harga baku, **hanya** bila tabel harga menyediakan kunci netral
    /// (`default`/`cost`). Selain itu pemanggil WAJIB menyebut kunci eksplisit:
    /// memilih kunci pertama menurut abjad adalah tebakan yang bisa memakai
    /// tarif resolusi/kualitas yang salah (ADR-009: harga harus eksplisit dan
    /// bisa diaudit). `None` = kunci harus diberikan pemanggil.
    pub fn default_key(&self) -> Option<&str> {
        match self.unit.as_str() {
            "per_token" if self.prices.contains_key("in") => Some("in"),
            _ => ["default", "cost", "per_1m"]
                .into_iter()
                .find(|k| self.prices.contains_key(*k)),
        }
    }
}

/// Satu baris estimasi: satu model, satu task, satu kuantitas.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EstimateLine {
    pub task: String,
    pub model_id: String,
    pub unit: String,
    pub price_key: String,
    pub unit_price: f64,
    pub qty: f64,
    pub amount_usd: f64,
}

/// Estimasi lengkap yang bisa ditampilkan sebelum konfirmasi (FR-03.5) dan
/// disalin ke job (ADR-009).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Estimate {
    pub lines: Vec<EstimateLine>,
    pub total_usd: f64,
    /// `High` bila semua baris memakai kunci harga eksplisit; `Low` bila ada
    /// yang memakai `default`.
    pub confidence: Confidence,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Confidence {
    High,
    Low,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EstimateItem {
    pub task: String,
    pub qty: f64,
    /// Kunci harga; `None` = pakai `default_key()` model.
    pub price_key: Option<String>,
}

/// Estimasi satu item terhadap tabel harga.
pub fn estimate_line(
    item: &EstimateItem,
    entry: &PriceEntry,
) -> Result<(EstimateLine, bool), EstimateError> {
    if !item.qty.is_finite() || item.qty <= 0.0 {
        return Err(EstimateError::InvalidQuantity(item.qty.to_string()));
    }
    let (key, explicit) = match &item.price_key {
        Some(k) => (k.clone(), true),
        None => match entry.default_key() {
            Some(k) => (k.to_string(), false),
            None => {
                return Err(EstimateError::MissingPriceKey {
                    key: "<tidak ada kunci default>".into(),
                    unit: entry.unit.clone(),
                })
            }
        },
    };
    let unit_price = entry.unit_price(&key)?;
    Ok((
        EstimateLine {
            task: item.task.clone(),
            model_id: entry.model_id.clone(),
            unit: entry.unit.clone(),
            price_key: key,
            unit_price: round6(unit_price),
            qty: item.qty,
            amount_usd: round6(unit_price * item.qty),
        },
        explicit,
    ))
}

/// Estimasi kumpulan item. Semua harus milik model yang punya harga valid.
pub fn estimate(items: &[(EstimateItem, PriceEntry)]) -> Result<Estimate, EstimateError> {
    let mut lines = Vec::with_capacity(items.len());
    let mut all_explicit = true;
    for (item, entry) in items {
        let (line, explicit) = estimate_line(item, entry)?;
        all_explicit &= explicit;
        lines.push(line);
    }
    let total = round6(lines.iter().map(|l| l.amount_usd).sum());
    Ok(Estimate {
        lines,
        total_usd: total,
        confidence: if all_explicit {
            Confidence::High
        } else {
            Confidence::Low
        },
    })
}

/// Kandidat model + task yang didukung, untuk memilih yang termurah.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelCandidate {
    pub entry: PriceEntry,
    pub tasks: Vec<String>,
}

/// Pilih model termurah yang **mampu** menjalankan `task` (FR-03.4).
/// Model tanpa harga valid untuk task itu dilewati — bukan dianggap gratis.
pub fn cheapest_capable<'a>(
    candidates: &'a [ModelCandidate],
    task: &str,
    qty: f64,
) -> Result<(&'a ModelCandidate, f64), EstimateError> {
    let mut best: Option<(&ModelCandidate, f64)> = None;
    for c in candidates
        .iter()
        .filter(|c| c.tasks.iter().any(|t| t == task))
    {
        // Bandingkan dengan kunci default model bila ada; bila tabel harga
        // model hanya berisi tarif spesifik (mis. per resolusi), model itu
        // TIDAK bisa dipakai untuk "termurah" tanpa pilihan eksplisit.
        let item = EstimateItem {
            task: task.to_string(),
            qty,
            price_key: None,
        };
        match estimate_line(&item, &c.entry) {
            Ok((line, _)) => {
                if best.as_ref().map_or(true, |(_, b)| line.amount_usd < *b) {
                    best = Some((c, line.amount_usd));
                }
            }
            Err(_) => continue,
        }
    }
    best.ok_or_else(|| EstimateError::NoCapableModel(task.to_string()))
}

// -------------------------------------------------------------- snapshot & ledger

/// Snapshot harga yang dibekukan saat job dibuat (FR-09.2).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PriceSnapshot {
    pub model_id: String,
    pub unit: String,
    pub price_key: String,
    pub unit_price: f64,
    /// Hash dari isi snapshot: mengikat estimasi yang ditampilkan ke yang
    /// dieksekusi (dipakai `estimateHash` di IMPLEMENTATION §4).
    pub snapshot_hash: String,
}

impl PriceSnapshot {
    pub fn new(line: &EstimateLine) -> Self {
        let hash = snapshot_hash(&line.model_id, &line.unit, &line.price_key, line.unit_price);
        Self {
            model_id: line.model_id.clone(),
            unit: line.unit.clone(),
            price_key: line.price_key.clone(),
            unit_price: line.unit_price,
            snapshot_hash: hash,
        }
    }

    pub fn amount(&self, qty: f64) -> f64 {
        round6(self.unit_price * qty)
    }
}

/// `sha256(model|unit|key|price)` — stabil dan tidak bergantung pada urutan map.
pub fn snapshot_hash(model: &str, unit: &str, key: &str, price: f64) -> String {
    let canonical = format!("{model}|{unit}|{key}|{:.6}", price);
    crate::sha256_hex(canonical.as_bytes())
}

/// Hash estimasi keseluruhan (IMPLEMENTATION §4 `estimateHash`): job menolak
/// bila harga berubah antara tampil dan konfirmasi.
pub fn estimate_hash(est: &Estimate) -> String {
    let mut parts: Vec<String> = est
        .lines
        .iter()
        .map(|l| {
            format!(
                "{}|{}|{}|{}|{:.6}",
                l.task, l.model_id, l.unit, l.price_key, l.unit_price
            )
        })
        .collect();
    parts.sort();
    crate::sha256_hex(parts.join("\n").as_bytes())
}

/// Satu baris ledger (append-only, FR-09.3). Tidak pernah diperbarui.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LedgerEntry {
    pub task: String,
    pub model_id: String,
    pub unit: String,
    pub qty: f64,
    pub price_snapshot: f64,
    pub amount_usd: f64,
    pub status: LedgerStatus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LedgerStatus {
    Ok,
    Error,
    Cancelled,
}

/// Biaya aktual dari respons provider bila dilaporkan; kalau tidak, pakai
/// snapshot. `None` dari provider bukan alasan untuk mencatat 0.
pub fn actual_amount(reported: Option<f64>, snapshot: &PriceSnapshot, qty: f64) -> f64 {
    match reported {
        Some(v) if v.is_finite() && v >= 0.0 => round6(v),
        _ => snapshot.amount(qty),
    }
}
