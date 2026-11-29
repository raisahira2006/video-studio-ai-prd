//! Logika keychain yang **dapat diuji** tanpa menyentuh OS keychain.
//!
//! Lapisan ini hanya memutuskan: kunci apa yang dipakai, validasi bentuk, dan
//! redaksi. Akses keychain nyata (`keyring` crate) ada di `keychain_os.rs` yang
//! hanya dijalankan di aplikasi — uji di sini memakai `MemoryStore` dan
//! memastikan **tidak ada jalur** yang menulis kunci ke DB/log.
//!
//! Aturan (TRD §4.5, ADR-012):
//! - DB hanya menyimpan `provider.auth_ref` = `keychain:<service>/<account>`.
//! - Kunci tidak pernah masuk URL, query string, atau pesan error.
//! - `Debug` untuk tipe yang menyentuh kunci diredaksi.

use serde::Serialize;

/// Nama service keychain aplikasi (satu, dipakai semua provider).
pub const SERVICE: &str = "video-studio";

/// Kesalahan validasi/penyimpanan.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum KeychainError {
    #[error("format auth_ref tidak valid: {0}")]
    InvalidRef(String),
    #[error("kunci kosong atau terlalu pendek (min {min})")]
    TooShort { min: usize },
    #[error("kunci memuat karakter kontrol/spasi")]
    InvalidChars,
    #[error("kunci tidak ditemukan untuk {0}")]
    NotFound(String),
    #[error("penyimpanan keychain gagal: {0}")]
    Backend(String),
}

/// Panjang minimum kunci API yang masuk akal (menolak string kosong/placeholder).
pub const MIN_KEY_LEN: usize = 12;

/// Bentuk `auth_ref` yang diterima. Tidak menerima kunci itu sendiri.
pub fn parse_auth_ref(r: &str) -> Result<(String, String), KeychainError> {
    let rest = r
        .strip_prefix("keychain:")
        .ok_or_else(|| KeychainError::InvalidRef(r.chars().take(40).collect()))?;
    let (svc, acc) = rest
        .split_once('/')
        .ok_or_else(|| KeychainError::InvalidRef(r.chars().take(40).collect()))?;
    if svc.is_empty()
        || acc.is_empty()
        || svc.contains(char::is_whitespace)
        || acc.contains(char::is_whitespace)
    {
        return Err(KeychainError::InvalidRef(r.chars().take(40).collect()));
    }
    Ok((svc.to_string(), acc.to_string()))
}

/// Bangun `auth_ref` dari id provider; satu tempat saja supaya format seragam.
pub fn auth_ref_for(provider_id: &str) -> String {
    let account: String = provider_id
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '-'
            }
        })
        .collect();
    format!("keychain:{SERVICE}/{account}")
}

/// Validasi bentuk kunci. Sengaja **tidak** memeriksa prefiks vendor
/// (format kunci berubah); yang penting bukan kosong, tanpa spasi/kontrol.
pub fn validate_secret(secret: &str) -> Result<(), KeychainError> {
    if secret.chars().count() < MIN_KEY_LEN {
        return Err(KeychainError::TooShort { min: MIN_KEY_LEN });
    }
    if secret.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err(KeychainError::InvalidChars);
    }
    Ok(())
}

/// Abstraksi store agar logika bisa diuji; implementasi OS ada di aplikasi.
pub trait SecretStore {
    fn put(&mut self, service: &str, account: &str, secret: &str) -> Result<(), KeychainError>;
    fn get(&self, service: &str, account: &str) -> Result<String, KeychainError>;
    fn delete(&mut self, service: &str, account: &str) -> Result<(), KeychainError>;
}

/// Store in-memory untuk uji. **Bukan** untuk produksi (kunci hilang saat proses
/// berhenti) — dipakai supaya jalur logika bisa diuji tanpa libsecret.
#[derive(Default)]
pub struct MemoryStore {
    items: std::collections::BTreeMap<(String, String), String>,
}

impl MemoryStore {
    pub fn len(&self) -> usize {
        self.items.len()
    }
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}

impl SecretStore for MemoryStore {
    fn put(&mut self, service: &str, account: &str, secret: &str) -> Result<(), KeychainError> {
        self.items
            .insert((service.into(), account.into()), secret.to_string());
        Ok(())
    }
    fn get(&self, service: &str, account: &str) -> Result<String, KeychainError> {
        self.items
            .get(&(service.into(), account.into()))
            .cloned()
            .ok_or_else(|| KeychainError::NotFound(account.into()))
    }
    fn delete(&mut self, service: &str, account: &str) -> Result<(), KeychainError> {
        self.items.remove(&(service.into(), account.into()));
        Ok(())
    }
}

/// Simpan kunci untuk provider: validasi → simpan → kembalikan `auth_ref`.
pub fn store_secret<S: SecretStore>(
    store: &mut S,
    provider_id: &str,
    secret: &str,
) -> Result<String, KeychainError> {
    validate_secret(secret)?;
    let r = auth_ref_for(provider_id);
    let (svc, acc) = parse_auth_ref(&r)?;
    store.put(&svc, &acc, secret)?;
    Ok(r)
}

/// Ambil kunci berdasarkan `auth_ref` (dari DB).
pub fn load_secret<S: SecretStore>(store: &S, auth_ref: &str) -> Result<String, KeychainError> {
    let (svc, acc) = parse_auth_ref(auth_ref)?;
    store.get(&svc, &acc)
}

/// Nilai yang siap ditampilkan: hanya penanda, tidak pernah kunci.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SecretStatus {
    pub configured: bool,
    pub auth_ref: String,
}

pub fn status<S: SecretStore>(store: &S, auth_ref: &str) -> SecretStatus {
    SecretStatus {
        configured: load_secret(store, auth_ref).is_ok(),
        auth_ref: redact_ref(auth_ref),
    }
}

/// `auth_ref` tidak rahasia, tetapi diperlakukan konservatif di log.
pub fn redact_ref(r: &str) -> String {
    match parse_auth_ref(r) {
        Ok((svc, _acc)) => format!("keychain:{svc}/***"),
        Err(_) => "keychain:***".into(),
    }
}

/// Redaksi teks untuk log: buang nilai header Authorization/API key apa pun.
/// Diuji dengan string yang mirip kunci agar tidak ada yang lolos.
pub fn redact(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for line in text.lines() {
        let lower = line.to_ascii_lowercase();
        let is_secret_line = ["authorization:", "x-api-key:", "api-key:", "apikey:"]
            .iter()
            .any(|h| lower.contains(h));
        if is_secret_line {
            let prefix = line.split(':').next().unwrap_or("");
            out.push_str(&format!("{prefix}: ***\n"));
            continue;
        }
        // Token berbentuk umum: sk-..., AIza..., gho_...
        let mut rest = line;
        while let Some(pos) = find_token(rest) {
            out.push_str(&rest[..pos.0]);
            out.push_str("***");
            rest = &rest[pos.1..];
        }
        out.push_str(rest);
        out.push('\n');
    }
    out.trim_end_matches('\n').to_string()
}

/// Cari token mirip kunci: (start, end) di `s`.
fn find_token(s: &str) -> Option<(usize, usize)> {
    const PATTERNS: [&str; 4] = ["sk-", "AIza", "gho_", "Bearer "];
    for pat in PATTERNS {
        if let Some(i) = s.find(pat) {
            let start_tok = if pat == "Bearer " { i + pat.len() } else { i };
            let end = s[i..]
                .char_indices()
                .take_while(|(_, c)| {
                    c.is_ascii_alphanumeric() || *c == '-' || *c == '_' || *c == '.'
                })
                .last()
                .map(|(k, c)| i + k + c.len_utf8())
                .unwrap_or(start_tok);
            return Some((start_tok, end.max(start_tok)));
        }
    }
    None
}
