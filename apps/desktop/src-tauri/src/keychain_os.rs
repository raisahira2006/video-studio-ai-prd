//! Implementasi `SecretStore` untuk keychain OS.
//!
//! Logika (validasi bentuk `auth_ref`, validasi kunci, redaksi) hidup di
//! `media_core::keychain` dan sudah diuji tanpa libsecret. Berkas ini hanya
//! menjembatani trait itu ke `keyring` crate.
//!
//! Aturan yang dipegang:
//! - DB tidak pernah menyimpan kunci; hanya `provider.auth_ref`.
//! - Kunci tidak pernah dicetak ke log atau pesan error.
//! - Bila backend keychain tidak tersedia (mis. Linux tanpa Secret Service),
//!   galatnya jujur: pengguna melihat "keychain tidak tersedia", bukan
//!   "kunci salah".

use media_core::keychain::{KeychainError, SecretStore};

/// Store yang menulis ke Secret Service / macOS Keychain / Windows Credential
/// Manager lewat `keyring`.
pub struct OsStore;

fn entry(service: &str, account: &str) -> Result<keyring::Entry, KeychainError> {
    keyring::Entry::new(service, account)
        .map_err(|e| KeychainError::Backend(format!("entri keychain: {e}")))
}

impl SecretStore for OsStore {
    fn put(&mut self, service: &str, account: &str, secret: &str) -> Result<(), KeychainError> {
        entry(service, account)?
            .set_password(secret)
            .map_err(|e| KeychainError::Backend(format!("tulis keychain: {e}")))
    }

    fn get(&self, service: &str, account: &str) -> Result<String, KeychainError> {
        entry(service, account)?
            .get_password()
            .map_err(|e| match e {
                keyring::Error::NoEntry => KeychainError::NotFound(account.into()),
                other => KeychainError::Backend(format!("baca keychain: {other}")),
            })
    }

    fn delete(&mut self, service: &str, account: &str) -> Result<(), KeychainError> {
        match entry(service, account)?.delete_credential() {
            Ok(()) => Ok(()),
            Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(KeychainError::Backend(format!("hapus keychain: {e}"))),
        }
    }
}
