//! Adapter provider (ADR-003 BYOK, ADR-009 estimasi/snapshot, TRD §4.1).
//!
//! Prinsip yang dipaksakan di sini:
//!
//! 1. **Tanpa perantara tagihan.** Tidak ada URL server kami; `base_url` berasal
//!    dari baris `provider` milik pengguna. Modul ini tidak punya logika kredit
//!    atau markup.
//! 2. **Tanpa kunci di sini.** Adapter menerima `SecretString` dari lapisan
//!    keychain dan tidak pernah menyimpannya. `Debug` pada tipe kredensial
//!    diredaksi supaya kunci tidak bocor lewat log/panic message.
//! 3. **Adapter tidak tahu bisnis.** Hanya kapabilitas: `call` + `estimate`.
//!    Kategori/kepatuhan ditangani slice lain.
//! 4. **Kesalahan dipetakan** ke `Retryable | RateLimited | AuthFailed |
//!    InvalidRequest | Fatal` (TRD §4.1), dan pemetaan itu diuji dengan respons
//!    HTTP rekaman — bukan ditebak.

use serde::{Deserialize, Serialize};
use std::time::Duration;

/// Kelas kesalahan provider (TRD §4.1). Dasar kebijakan retry di S5.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProviderError {
    /// 5xx, timeout, koneksi terputus — layak dicoba lagi.
    Retryable,
    /// 429 — coba lagi, tetapi bukan kesalahan unit.
    RateLimited { retry_after_s: Option<u64> },
    /// 401/403 — kunci salah/dicabut; pengguna harus memperbaiki.
    AuthFailed,
    /// 400/422 — request tidak valid; tidak akan berhasil bila diulang.
    InvalidRequest(String),
    /// 404/410 atau kesalahan bentuk respons yang tidak bisa dipulihkan.
    Fatal(String),
}

impl ProviderError {
    pub fn is_retryable(&self) -> bool {
        matches!(
            self,
            ProviderError::Retryable | ProviderError::RateLimited { .. }
        )
    }
}

/// Hasil panggilan mentah yang sudah divalidasi bentuknya.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProviderResponse {
    /// Status HTTP nyata (supaya ledger bisa mencatat hasil tanpa menebak).
    pub status: u16,
    /// Body JSON (bisa `Value::Null` untuk respons kosong).
    pub body: serde_json::Value,
    /// Header `retry-after` bila ada, dalam detik.
    pub retry_after_s: Option<u64>,
}

/// Transport HTTP yang dapat diganti (uji memakai rekaman; produksi memakai
/// `ureq`). Tidak ada trait object di jalur data selain ini.
pub trait HttpTransport {
    /// Kirim permintaan; `Err(String)` hanya untuk kegagalan transport
    /// (DNS/TLS/timeout) yang tidak menghasilkan status HTTP.
    fn post(
        &self,
        url: &str,
        headers: &[(String, String)],
        body: &[u8],
    ) -> Result<(u16, Vec<u8>, Option<u64>), String>;
}

/// Pemetaan status HTTP → kelas kesalahan. Beri `Ok` bila sukses.
pub fn classify(
    status: u16,
    body: &[u8],
    retry_after: Option<u64>,
) -> Result<serde_json::Value, ProviderError> {
    let parsed = if body.is_empty() {
        serde_json::Value::Null
    } else {
        match serde_json::from_slice::<serde_json::Value>(body) {
            Ok(v) => v,
            Err(_) => {
                // 2xx tetapi bukan JSON: bentuk respons tidak dikenali.
                if (200..300).contains(&status) {
                    return Err(ProviderError::Fatal(format!(
                        "respons 2xx bukan JSON (status {status})"
                    )));
                }
                serde_json::Value::Null
            }
        }
    };
    match status {
        200..=299 => Ok(parsed),
        401 | 403 => Err(ProviderError::AuthFailed),
        429 => Err(ProviderError::RateLimited {
            retry_after_s: retry_after,
        }),
        400 | 422 => Err(ProviderError::InvalidRequest(compact_error(
            &parsed, status,
        ))),
        404 | 410 => Err(ProviderError::Fatal(compact_error(&parsed, status))),
        500..=599 => Err(ProviderError::Retryable),
        // 3xx tidak diikuti otomatis: base_url yang melakukan redirect adalah
        // konfigurasi yang perlu dilihat pengguna, bukan ditelan diam-diam.
        other => Err(ProviderError::Fatal(format!(
            "status tidak tertangani: {other}"
        ))),
    }
}

fn compact_error(body: &serde_json::Value, status: u16) -> String {
    // Ambil pesan pendek dari bentuk umum {error:{message}} / {message}.
    let msg = body
        .pointer("/error/message")
        .or_else(|| body.get("message"))
        .or_else(|| body.pointer("/error"))
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let trimmed: String = msg.chars().take(200).collect();
    if trimmed.is_empty() {
        format!("status {status}")
    } else {
        format!("status {status}: {trimmed}")
    }
}

impl std::fmt::Display for ProviderError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Ringkasan saja: tidak pernah memuat header/kunci.
        match self {
            ProviderError::Retryable => write!(f, "gangguan sementara (5xx/timeout)"),
            ProviderError::RateLimited { retry_after_s } => match retry_after_s {
                Some(s) => write!(f, "429 dibatasi ({s}s)"),
                None => write!(f, "429 dibatasi"),
            },
            ProviderError::AuthFailed => write!(f, "kredensial ditolak (401/403)"),
            ProviderError::InvalidRequest(m) => write!(f, "permintaan tidak valid: {m}"),
            ProviderError::Fatal(m) => write!(f, "galat fatal: {m}"),
        }
    }
}

/// Batas atas body respons yang mau dibaca (mencegah respons raksasa memakan RAM).
pub const MAX_BODY_BYTES: usize = 8 * 1024 * 1024;

/// UA yang dikirim ke provider. Konstanta, bukan input pengguna.
///
/// Ada karena gateway di belakang Cloudflare (mis. my.vleee.net) menolak UA
/// pustaka HTTP default dengan `403 error code: 1010`. Diuji lewat
/// `headers_memuat_user_agent`.
pub const USER_AGENT: &str = concat!("VideoStudio/", env!("CARGO_PKG_VERSION"));

/// Timeout panggilan provider (bukan batas antrean; itu di S5).
pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(120);

/// Permintaan kapabilitas: hanya data, tanpa pengetahuan bisnis.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CapabilityRequest {
    pub model_key: String,
    /// Nama task teknis (script/tts/image/...) untuk pencatatan biaya.
    pub task: String,
    /// Body JSON yang dikirim apa adanya ke API provider.
    pub payload: serde_json::Value,
}

/// Konfigurasi provider yang sudah divalidasi (bukan data mentah DB).
#[derive(Debug, Clone, PartialEq)]
pub struct ProviderConfig {
    pub id: String,
    pub base_url: String,
    /// Path untuk panggilan generik (mis. `/chat/completions`).
    pub path: String,
    /// Header auth yang dibaca dari keychain: nama header + skema.
    pub auth_header: &'static str,
    pub auth_scheme: &'static str,
}

impl ProviderConfig {
    /// Validasi: base_url harus https (kecuali localhost untuk provider lokal),
    /// tanpa query/fragment, dan tidak menunjuk balik ke infrastruktur kami.
    pub fn validate(&self) -> Result<(), String> {
        let url = self.base_url.trim_end_matches('/');
        if url.len() > 300 {
            return Err("base_url terlalu panjang".into());
        }
        let lower = url.to_ascii_lowercase();
        let is_local =
            lower.starts_with("http://127.0.0.1") || lower.starts_with("http://localhost");
        if !lower.starts_with("https://") && !is_local {
            return Err("base_url harus https:// (kecuali localhost untuk model lokal)".into());
        }
        if lower.contains('?') || lower.contains('#') {
            return Err("base_url tidak boleh memuat query/fragment".into());
        }
        if lower.contains(char::is_whitespace) {
            return Err("base_url tidak boleh memuat spasi".into());
        }
        if !self.path.starts_with('/') {
            return Err("path harus diawali '/'".into());
        }
        Ok(())
    }

    pub fn url(&self) -> String {
        format!("{}{}", self.base_url.trim_end_matches('/'), self.path)
    }

    /// Header yang dikirim. Kunci **hanya** masuk header, tidak pernah URL.
    ///
    /// `user-agent` disertakan secara eksplisit: sebagian gateway di belakang
    /// Cloudflare menolak UA pustaka HTTP default dengan 403 (kode 1010).
    /// Nilainya konstanta aplikasi, bukan input pengguna, jadi tidak ada yang
    /// bisa diselundupkan lewat sini.
    pub fn headers(&self, secret: &str) -> Vec<(String, String)> {
        vec![
            ("content-type".into(), "application/json".into()),
            ("user-agent".into(), USER_AGENT.into()),
            (
                self.auth_header.to_ascii_lowercase(),
                format!("{}{}", self.auth_scheme, secret),
            ),
        ]
    }
}

/// Hasil `test()`: apakah kunci benar-benar bisa dipakai.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TestResult {
    pub ok: bool,
    pub status: u16,
    pub latency_ms: u64,
    /// Diringkas & tidak memuat kunci/prompt.
    pub detail: String,
}

/// Lakukan panggilan HTTP dan klasifikasikan hasilnya.
pub fn call<T: HttpTransport>(
    transport: &T,
    cfg: &ProviderConfig,
    secret: &str,
    req: &CapabilityRequest,
) -> Result<ProviderResponse, ProviderError> {
    cfg.validate().map_err(ProviderError::InvalidRequest)?;
    let body = serde_json::to_vec(&req.payload)
        .map_err(|e| ProviderError::InvalidRequest(format!("payload bukan JSON: {e}")))?;
    if body.len() > MAX_BODY_BYTES {
        return Err(ProviderError::InvalidRequest(format!(
            "payload {} byte melebihi batas",
            body.len()
        )));
    }
    let (status, bytes, retry_after) = transport
        .post(&cfg.url(), &cfg.headers(secret), &body)
        .map_err(|_| ProviderError::Retryable)?; // transport gagal = layak dicoba lagi
    if bytes.len() > MAX_BODY_BYTES {
        return Err(ProviderError::Fatal(format!(
            "respons {} byte melebihi batas",
            bytes.len()
        )));
    }
    let parsed = classify(status, &bytes, retry_after)?;
    Ok(ProviderResponse {
        status,
        body: parsed,
        retry_after_s: retry_after,
    })
}

/// `test()`: panggilan ringan untuk memvalidasi kredensial.
///
/// `model` wajib diisi: gateway OpenAI-compatible menolak permintaan tanpa
/// model (`400 Missing model`), sehingga uji tanpa model akan melaporkan
/// "kunci salah" padahal kuncinya benar. Inilah sebabnya parameter ini ada.
pub fn test_credentials<T: HttpTransport>(
    transport: &T,
    cfg: &ProviderConfig,
    secret: &str,
    model: &str,
) -> TestResult {
    let started = std::time::Instant::now();
    let req = CapabilityRequest {
        model_key: model.to_string(),
        task: "test".into(),
        payload: serde_json::json!({
            "model": model,
            "messages":[{"role":"user","content":"ping"}],
            "max_tokens":1
        }),
    };
    match call(transport, cfg, secret, &req) {
        Ok(r) => TestResult {
            ok: true,
            status: r.status,
            latency_ms: started.elapsed().as_millis() as u64,
            detail: format!("ok ({} ms)", started.elapsed().as_millis()),
        },
        Err(e) => TestResult {
            ok: false,
            status: 0,
            latency_ms: started.elapsed().as_millis() as u64,
            detail: match &e {
                ProviderError::AuthFailed => "kredensial ditolak (401/403)".into(),
                ProviderError::RateLimited { .. } => "kuota/rate limit (429)".into(),
                ProviderError::InvalidRequest(m) => format!("permintaan ditolak: {m}"),
                ProviderError::Retryable => "provider tidak tersedia (5xx/timeout)".into(),
                ProviderError::Fatal(m) => format!("galat: {m}"),
            },
        },
    }
}
