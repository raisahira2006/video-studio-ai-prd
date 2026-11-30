//! Uji command provider tanpa jaringan dan tanpa runtime Tauri.
//!
//! Yang diuji adalah bagian yang mudah salah dan mahal bila salah:
//! - pemetaan `kind` provider → base URL + header auth (kalau tertukar, kunci
//!   terkirim ke header yang salah dan pengguna hanya melihat 401 misterius);
//! - bentuk payload per vendor (OpenAI/Anthropic/Google tidak sama);
//! - ekstraksi teks dari respons tiap vendor.
//!
//! Pemanggilan HTTP nyata **tidak** diuji di sini — `provider::call` sudah
//! diuji dengan respons rekaman di `media-core`, dan uji jaringan di CI
//! membuat build rapuh.

use video_studio_lib::commands::provider_cmd::{

    build_payload_for_test, default_endpoint_for_test, extract_text_for_test, header_for_test,
};

#[test]
fn endpoint_default_per_jenis_provider() {
    assert_eq!(
        default_endpoint_for_test("anthropic"),
        ("https://api.anthropic.com", "/v1/messages")
    );
    assert_eq!(
        default_endpoint_for_test("openai"),
        ("https://api.openai.com", "/v1/chat/completions")
    );
    assert_eq!(
        default_endpoint_for_test("google"),
        (
            "https://generativelanguage.googleapis.com",
            "/v1beta/models"
        )
    );
    // Provider lokal/kompatibel tidak punya default: base URL wajib dari pengguna.
    assert_eq!(
        default_endpoint_for_test("local_openai"),
        ("", "/v1/chat/completions")
    );
    assert_eq!(
        default_endpoint_for_test("openai_compatible"),
        ("", "/v1/chat/completions")
    );
}

#[test]
fn header_auth_per_jenis_provider() {
    assert_eq!(header_for_test("anthropic"), ("x-api-key", ""));
    assert_eq!(header_for_test("google"), ("x-goog-api-key", ""));
    assert_eq!(header_for_test("openai"), ("authorization", "Bearer "));
    assert_eq!(header_for_test("openrouter"), ("authorization", "Bearer "));
}

#[test]
fn payload_openai_memakai_messages_dan_model() {
    let p = build_payload_for_test("openai", "gpt-4o-mini", "SYS", "USER", 500);
    assert_eq!(p["model"], "gpt-4o-mini");
    assert_eq!(p["max_tokens"], 500);
    assert_eq!(p["messages"][0]["role"], "system");
    assert_eq!(p["messages"][1]["role"], "user");
    assert_eq!(p["messages"][1]["content"], "USER");
}

#[test]
fn payload_anthropic_memakai_system_terpisah() {
    let p = build_payload_for_test("anthropic", "claude-3-5-sonnet", "SYS", "USER", 500);
    assert_eq!(p["model"], "claude-3-5-sonnet");
    // Anthropic: system di luar messages, dan messages hanya berisi user.
    assert_eq!(p["system"], "SYS");
    assert_eq!(p["messages"].as_array().map(|a| a.len()), Some(1));
    assert_eq!(p["messages"][0]["content"], "USER");
}

#[test]
fn payload_google_memakai_contents() {
    let p = build_payload_for_test("google", "gemini-2.0-flash", "SYS", "USER", 500);
    assert!(p.get("model").is_none());
    let text = p["contents"][0]["parts"][0]["text"]
        .as_str()
        .expect("teks gabungan");
    assert!(text.contains("SYS"));
    assert!(text.contains("USER"));
    assert_eq!(p["generationConfig"]["maxOutputTokens"], 500);
}

#[test]
fn ekstrak_teks_openai() {
    let body = serde_json::json!({
        "choices": [{"message": {"role": "assistant", "content": "halo dunia"}}]
    });
    assert_eq!(
        extract_text_for_test("openai", &body).as_deref(),
        Some("halo dunia")
    );
}

#[test]
fn ekstrak_teks_anthropic_menggabung_blok() {
    let body = serde_json::json!({
        "content": [{"type": "text", "text": "bagian satu "}, {"type": "text", "text": "dua"}]
    });
    assert_eq!(
        extract_text_for_test("anthropic", &body).as_deref(),
        Some("bagian satu dua")
    );
}

#[test]
fn ekstrak_teks_google() {
    let body = serde_json::json!({
        "candidates": [{"content": {"parts": [{"text": "a"}, {"text": "b"}]}}]
    });
    assert_eq!(extract_text_for_test("google", &body).as_deref(), Some("ab"));
}

#[test]
fn respons_tanpa_teks_mengembalikan_none() {
    // Bentuk yang tidak dikenali harus None, bukan string kosong: pemanggil
    // membedakan "provider diam" dari "provider menjawab kosong".
    let body = serde_json::json!({"error": {"message": "nope"}});
    assert!(extract_text_for_test("openai", &body).is_none());
    assert!(extract_text_for_test("anthropic", &body).is_none());
}
