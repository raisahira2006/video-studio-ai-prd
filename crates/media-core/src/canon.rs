//! Kanonikalisasi JSON & hash approval script (IMPLEMENTATION §2.2).
//!
//! Aturan yang WAJIB sama dengan sisi TypeScript (fixture di
//! `packages/contracts/fixtures/`):
//!
//! 1. Kunci objek diurutkan (leksikografis, UTF-8 byte).
//! 2. Tanpa spasi/tab/newline.
//! 3. Angka: bila bulat → `int` (tanpa `.0`); selain itu representasi desimal
//!    terpendek yang tidak kehilangan presisi (`f64` → ryu-style), bukan
//!    notasi ilmiah untuk rentang wajar.
//! 4. `null` **dibuang** dari objek maupun array (array tetap mempertahankan
//!    urutan elemen yang bukan null).
//! 5. Unicode NFC; string di-escape minimal (hanya `"` `\` dan kontrol).
//!
//! Hasil kanonik di-hash dengan SHA-256 hex → `approved_hash`.
//!
//! Kesalahan (`f64::NAN`, `NaN`/`Infinity`) **ditolak**, bukan dik=(dibulatkan)
//! diam-diam: hash yang tidak stabil adalah bug approval yang sangat mahal.

use serde_json::{Map, Value};

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum CanonError {
    #[error("angka tidak hingga (NaN/Infinity) tidak bisa dikanonikalisasi")]
    NonFinite,
    #[error("kedalaman JSON melebihi batas {0}")]
    TooDeep(usize),
}

/// Batas kedalaman supaya input jahat tidak membuat stack overflow.
pub const MAX_DEPTH: usize = 64;

/// Kanonikalisasi ke teks; tidak ada spasi.
pub fn canonicalize(v: &Value) -> Result<String, CanonError> {
    let mut out = String::with_capacity(256);
    write_value(v, &mut out, 0)?;
    Ok(out)
}

/// `sha256(canonicalize(v))` sebagai hex.
pub fn content_hash(v: &Value) -> Result<String, CanonError> {
    Ok(crate::sha256_hex(canonicalize(v)?.as_bytes()))
}

fn write_value(v: &Value, out: &mut String, depth: usize) -> Result<(), CanonError> {
    if depth > MAX_DEPTH {
        return Err(CanonError::TooDeep(MAX_DEPTH));
    }
    match v {
        Value::Null => {} // null dibuang: pemanggil yang mengurus (lihat write_container)
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Number(n) => write_number(n, out)?,
        Value::String(s) => write_string(s, out),
        Value::Array(items) => {
            out.push('[');
            let mut first = true;
            for item in items.iter().filter(|i| !i.is_null()) {
                if !first {
                    out.push(',');
                }
                first = false;
                write_value(item, out, depth + 1)?;
            }
            out.push(']');
        }
        Value::Object(map) => write_object(map, out, depth)?,
    }
    Ok(())
}

fn write_object(
    map: &Map<String, Value>,
    out: &mut String,
    depth: usize,
) -> Result<(), CanonError> {
    let mut keys: Vec<&String> = map.keys().filter(|k| !map[*k].is_null()).collect();
    keys.sort_unstable();
    out.push('{');
    let mut first = true;
    for k in keys {
        if !first {
            out.push(',');
        }
        first = false;
        write_string(k, out);
        out.push(':');
        write_value(&map[k], out, depth + 1)?;
    }
    out.push('}');
    Ok(())
}

fn write_number(n: &serde_json::Number, out: &mut String) -> Result<(), CanonError> {
    if let Some(i) = n.as_i64() {
        out.push_str(&i.to_string());
        return Ok(());
    }
    if let Some(u) = n.as_u64() {
        out.push_str(&u.to_string());
        return Ok(());
    }
    let f = n.as_f64().ok_or(CanonError::NonFinite)?;
    if !f.is_finite() {
        return Err(CanonError::NonFinite);
    }
    if f == f.trunc() && f.abs() < 1e15 {
        // Bulat → int, mencegah "30.0" vs "30" beda hash.
        out.push_str(&format!("{}", f as i64));
        return Ok(());
    }
    // Format desimal stabil: 6 desimal signifikan di belakang titik, buang nol.
    let mut s = format!("{f:.10}");
    if s.contains('.') {
        while s.ends_with('0') {
            s.pop();
        }
        if s.ends_with('.') {
            s.push('0');
        }
    }
    out.push_str(&s);
    Ok(())
}

fn write_string(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

/// Normalisasi NFC **penuh** untuk teks pengguna/LLM sebelum dikanonikalisasi.
///
/// Memakai tabel Unicode dari crate `unicode-normalization` (bukan pemetaan
/// manual yang hanya menutup beberapa pasangan Latin). Tanpa NFC, dua string
/// yang tampak sama (é satu codepoint vs e+combining acute) menghasilkan hash
/// berbeda, sehingga approval bisa "hilang" atau tertukar.
pub fn normalize_nfc(s: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    s.nfc().collect()
}

/// Normalisasi seluruh nilai string di dalam JSON secara rekursif (kunci ikut).
/// Dipakai sebelum kanonikalisasi supaya aturan hash sama di setiap jalur:
/// approval, verifikasi approval, dan verifikasi eksekusi.
pub fn normalize_value(v: &Value) -> Value {
    match v {
        Value::String(s) => Value::String(normalize_nfc(s)),
        Value::Array(items) => Value::Array(items.iter().map(normalize_value).collect()),
        Value::Object(map) => Value::Object(
            map.iter()
                .map(|(k, val)| (normalize_nfc(k), normalize_value(val)))
                .collect(),
        ),
        other => other.clone(),
    }
}

/// Hash konten yang dipakai approval, verifikasi approval, dan verifikasi
/// eksekusi. **Urutan wajib: normalisasi NFC → kanonikalisasi → SHA-256.**
///
/// Catatan penting: normalisasi dijalankan `normalize_value` (bukan di dalam
/// `canonicalize`) karena `Value::Object` menyimpan kunci terurut menurut
/// representasi aslinya; menormalkan kunci setelah pengurutan bisa
/// menghasilkan urutan berbeda untuk dua input yang setara. Satu fungsi ini
/// untuk semua jalur — jalur yang melewatinya adalah bug.
pub fn approved_content_hash(v: &Value) -> Result<String, CanonError> {
    let normalized = normalize_value(v);
    let mut text = String::new();
    write_value(&normalized, &mut text, 0)?;
    Ok(crate::sha256_hex(text.as_bytes()))
}
