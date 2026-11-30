//! Uji S3: adapter provider (rekaman HTTP), klasifikasi error, estimasi biaya,
//! snapshot, ledger, keychain, dan redaksi.
//!
//! Tidak ada panggilan jaringan sungguhan: semua respons adalah rekaman yang
//! bentuknya diambil dari API publik (OpenAI/ElevenLabs/fal) dan dikunci di
//! `fixtures/`. Uji yang memerlukan kredensial provider nyata **tidak ada** —
//! itu akan menjadi biaya bagi pengguna dan tidak boleh otomatis.

use media_core::keychain::{self, MemoryStore};
use media_core::pricing::{
    self, EstimateItem, LedgerEntry, LedgerStatus, ModelCandidate, PriceEntry, PriceSnapshot,
};
use media_core::provider::{self, CapabilityRequest, HttpTransport, ProviderConfig, ProviderError};
use std::collections::BTreeMap;

// ---------------------------------------------------------------- transport palsu

/// (url, headers) yang diterima transport, untuk memeriksa kunci tidak bocor.
type SeenCall = (String, Vec<(String, String)>);

struct Recorded {
    status: u16,
    body: Vec<u8>,
    retry_after: Option<u64>,
    /// URL + header yang diterima, untuk memeriksa kunci tidak bocor ke URL.
    seen: std::cell::RefCell<Vec<SeenCall>>,
}

impl Recorded {
    fn new(status: u16, body: &str, retry_after: Option<u64>) -> Self {
        Self {
            status,
            body: body.as_bytes().to_vec(),
            retry_after,
            seen: Default::default(),
        }
    }
}

impl HttpTransport for Recorded {
    fn post(
        &self,
        url: &str,
        headers: &[(String, String)],
        _body: &[u8],
    ) -> Result<(u16, Vec<u8>, Option<u64>), String> {
        self.seen
            .borrow_mut()
            .push((url.to_string(), headers.to_vec()));
        Ok((self.status, self.body.clone(), self.retry_after))
    }
}

struct Offline;
impl HttpTransport for Offline {
    fn post(
        &self,
        _: &str,
        _: &[(String, String)],
        _: &[u8],
    ) -> Result<(u16, Vec<u8>, Option<u64>), String> {
        Err("dns failure".into())
    }
}

fn cfg(base: &str) -> ProviderConfig {
    ProviderConfig {
        id: "prov_test".into(),
        base_url: base.into(),
        path: "/v1/chat/completions".into(),
        auth_header: "Authorization",
        auth_scheme: "Bearer ",
    }
}

fn req() -> CapabilityRequest {
    CapabilityRequest {
        model_key: "gpt-x".into(),
        task: "script".into(),
        payload: serde_json::json!({"model":"gpt-x","messages":[{"role":"user","content":"hi"}]}),
    }
}

// ------------------------------------------------------------- klasifikasi HTTP

#[test]
fn maps_recorded_statuses_to_error_classes() {
    let cases: &[(u16, &str, ProviderError)] = &[
        (
            401,
            r#"{"error":{"message":"invalid api key"}}"#,
            ProviderError::AuthFailed,
        ),
        (
            403,
            r#"{"error":{"message":"forbidden"}}"#,
            ProviderError::AuthFailed,
        ),
        (
            429,
            r#"{"error":{"message":"rate limited"}}"#,
            ProviderError::RateLimited {
                retry_after_s: Some(30),
            },
        ),
        (500, "", ProviderError::Retryable),
        (502, "bad gateway", ProviderError::Retryable),
        (503, "", ProviderError::Retryable),
        (
            400,
            r#"{"error":{"message":"bad param"}}"#,
            ProviderError::InvalidRequest("status 400: bad param".into()),
        ),
        (
            404,
            r#"{"error":{"message":"model gone"}}"#,
            ProviderError::Fatal("status 404: model gone".into()),
        ),
    ];
    for (status, body, _want) in cases {
        let t = Recorded::new(*status, body, Some(30));
        let e = provider::call(
            &t,
            &cfg("https://api.example.com"),
            "sk-test-1234567890",
            &req(),
        )
        .unwrap_err();
        match (status, &e) {
            (401 | 403, ProviderError::AuthFailed) => {}
            (
                429,
                ProviderError::RateLimited {
                    retry_after_s: Some(30),
                },
            ) => {}
            (500 | 502 | 503, ProviderError::Retryable) => {}
            (400, ProviderError::InvalidRequest(m)) if m.contains("bad param") => {}
            (404, ProviderError::Fatal(m)) if m.contains("model gone") => {}
            _ => panic!("status {status} dipetakan salah: {e:?}"),
        }
    }
}

#[test]
fn success_returns_parsed_body_and_status() {
    let t = Recorded::new(200, r#"{"choices":[{"message":{"content":"halo"}}]}"#, None);
    let r = provider::call(
        &t,
        &cfg("https://api.example.com"),
        "sk-abcdefghijkl",
        &req(),
    )
    .unwrap();
    assert_eq!(r.status, 200);
    assert_eq!(r.body["choices"][0]["message"]["content"], "halo");
}

#[test]
fn transport_failure_is_retryable_not_fatal() {
    let e = provider::call(
        &Offline,
        &cfg("https://api.example.com"),
        "sk-abcdefghijkl",
        &req(),
    )
    .unwrap_err();
    assert_eq!(e, ProviderError::Retryable);
    assert!(e.is_retryable());
}

#[test]
fn non_json_2xx_is_fatal_not_silent() {
    let t = Recorded::new(200, "<html>proxy error</html>", None);
    let e = provider::call(
        &t,
        &cfg("https://api.example.com"),
        "sk-abcdefghijkl",
        &req(),
    )
    .unwrap_err();
    assert!(matches!(e, ProviderError::Fatal(_)), "{e:?}");
}

// ---------------------------------------------------------- keamanan kredensial

#[test]
fn api_key_never_appears_in_url() {
    let t = Recorded::new(200, "{}", None);
    let secret = "sk-SUPERSECRETVALUE123";
    provider::call(&t, &cfg("https://api.example.com/"), secret, &req()).unwrap();
    let seen = t.seen.borrow();
    let (url, headers) = &seen[0];
    assert_eq!(url, "https://api.example.com/v1/chat/completions");
    assert!(!url.contains(secret), "kunci bocor ke URL");
    assert!(headers
        .iter()
        .any(|(k, v)| k == "authorization" && v == &format!("Bearer {secret}")));
}

#[test]
fn insecure_base_url_is_rejected_except_localhost() {
    assert!(
        cfg("http://api.example.com").validate().is_err(),
        "http non-lokal harus ditolak"
    );
    assert!(cfg("https://api.example.com").validate().is_ok());
    assert!(
        cfg("http://127.0.0.1:11434").validate().is_ok(),
        "model lokal diizinkan"
    );
    assert!(
        cfg("https://api.example.com?key=x").validate().is_err(),
        "query dilarang"
    );
    let mut c = cfg("https://api.example.com");
    c.path = "v1/x".into();
    assert!(c.validate().is_err());
}

#[test]
fn test_credentials_reports_failure_without_leaking_key() {
    let t = Recorded::new(
        401,
        r#"{"error":{"message":"invalid api key sk-LEAKED123456789"}}"#,
        None,
    );
    let r = provider::test_credentials(&t, &cfg("https://api.example.com"), "«redacted:sk-…»", "gpt-x");
    assert!(!r.ok);
    assert!(r.detail.contains("kredensial ditolak"));
    assert!(
        !r.detail.contains("sk-"),
        "detail memuat kunci: {}",
        r.detail
    );
}

// ------------------------------------------------------------------- keychain

#[test]
fn auth_ref_roundtrip_and_validation() {
    let mut store = MemoryStore::default();
    let r = keychain::store_secret(&mut store, "prov_openai", "sk-abcdefghijkl12345").unwrap();
    assert_eq!(r, "keychain:video-studio/prov_openai");
    assert_eq!(
        keychain::load_secret(&store, &r).unwrap(),
        "sk-abcdefghijkl12345"
    );
    assert!(
        keychain::store_secret(&mut store, "p", "pendek").is_err(),
        "kunci pendek harus ditolak"
    );
    assert!(
        keychain::store_secret(&mut store, "p", "sk-abc defghijkl").is_err(),
        "spasi harus ditolak"
    );
    assert!(
        keychain::parse_auth_ref("plaintext-key").is_err(),
        "auth_ref harus keychain:"
    );
    assert_eq!(keychain::redact_ref(&r), "keychain:video-studio/***");
    // Kunci tidak pernah tersimpan di auth_ref.
    assert!(!r.contains("sk-"));
}

#[test]
fn store_does_not_retain_secret_in_status() {
    let mut store = MemoryStore::default();
    let r = keychain::store_secret(&mut store, "prov_x", "sk-abcdefghijkl12345").unwrap();
    let s = keychain::status(&store, &r);
    assert!(s.configured);
    assert!(!s.auth_ref.contains("sk-"));
    let json = serde_json::to_string(&s).unwrap();
    assert!(!json.contains("sk-abcdefghijkl12345"));
}

#[test]
fn redaction_covers_headers_and_common_key_shapes() {
    let text = "GET /v1\nAuthorization: Bearer abcdefghijklmnop\nx-api-key: 123456\nbody: {\"k\":\"sk-ABCDEFGHIJKLMNOP\"}\nother AIzaSyD-1234567890abcdefgh\nplain line";
    let out = keychain::redact(text);
    assert!(
        !out.contains("abcdefghijklmnop"),
        "header Authorization lolos: {out}"
    );
    assert!(
        !out.contains("sk-ABCDEFGHIJKLMNOP"),
        "token sk- lolos: {out}"
    );
    assert!(
        !out.contains("AIzaSyD-1234567890abcdefgh"),
        "token AIza lolos: {out}"
    );
    assert!(out.contains("plain line"), "baris biasa hilang");
}

// ---------------------------------------------------------------- estimasi biaya

fn entry(model: &str, unit: &str, pairs: &[(&str, f64)]) -> PriceEntry {
    let prices: BTreeMap<String, f64> = pairs.iter().map(|(k, v)| (k.to_string(), *v)).collect();
    PriceEntry {
        model_id: model.into(),
        unit: unit.into(),
        prices,
    }
}

#[test]
fn no_neutral_price_key_means_no_silent_guess() {
    // Model video yang hanya punya tarif per-resolusi tidak boleh dipakai
    // sebagai "termurah" tanpa kunci eksplisit (ADR-009).
    let only_resolution = [ModelCandidate {
        entry: entry(
            "m_veo_lite",
            "per_second",
            &[("720p", 0.05), ("1080p", 0.08)],
        ),
        tasks: vec!["video".into()],
    }];
    let e = pricing::cheapest_capable(&only_resolution, "video", 5.0).unwrap_err();
    assert!(
        matches!(e, pricing::EstimateError::NoCapableModel(_)),
        "{e:?}"
    );
    // ...tetapi dengan kunci eksplisit, harganya dihitung benar.
    let (line, _) = pricing::estimate_line(
        &EstimateItem {
            task: "video".into(),
            qty: 5.0,
            price_key: Some("1080p".into()),
        },
        &only_resolution[0].entry,
    )
    .unwrap();
    assert_eq!(line.amount_usd, 0.4);
}

#[test]
fn estimates_per_second_and_per_character_from_seed_prices() {
    let video = entry(
        "m_veo_lite",
        "per_second",
        &[("720p", 0.05), ("1080p", 0.08)],
    );
    let tts = entry("m_eleven_flash", "per_character", &[("per_1m", 40.0)]);
    let est = pricing::estimate(&[
        (
            EstimateItem {
                task: "video".into(),
                qty: 8.0,
                price_key: Some("720p".into()),
            },
            video,
        ),
        (
            EstimateItem {
                task: "tts".into(),
                qty: 500.0,
                price_key: None,
            },
            tts,
        ),
    ])
    .unwrap();
    assert_eq!(est.lines[0].amount_usd, 0.4);
    // 500 karakter × 40/1e6 = 0.02
    assert_eq!(est.lines[1].amount_usd, 0.02);
    assert_eq!(est.total_usd, 0.42);
    // tts tidak menyebut price_key eksplisit → confidence Low (jujur, bukan dipaksa High)
    assert_eq!(est.confidence, pricing::Confidence::Low);
}

#[test]
fn missing_price_key_is_error_not_zero() {
    let video = entry("m_v", "per_second", &[("720p", 0.05)]);
    let e = pricing::estimate(&[(
        EstimateItem {
            task: "video".into(),
            qty: 5.0,
            price_key: Some("4k".into()),
        },
        video,
    )])
    .unwrap_err();
    assert!(
        matches!(e, pricing::EstimateError::MissingPriceKey { .. }),
        "{e:?}"
    );
}

#[test]
fn unsupported_unit_and_bad_quantity_are_rejected() {
    let weird = entry("m_x", "per_hour", &[("default", 1.0)]);
    let e = pricing::estimate(&[(
        EstimateItem {
            task: "x".into(),
            qty: 1.0,
            price_key: None,
        },
        weird,
    )])
    .unwrap_err();
    assert!(matches!(e, pricing::EstimateError::UnsupportedUnit(_)));
    let ok = entry("m_v", "per_second", &[("default", 0.1)]);
    for q in [0.0, -1.0, f64::NAN] {
        let e = pricing::estimate(&[(
            EstimateItem {
                task: "video".into(),
                qty: q,
                price_key: None,
            },
            ok.clone(),
        )])
        .unwrap_err();
        assert!(
            matches!(e, pricing::EstimateError::InvalidQuantity(_)),
            "qty {q}"
        );
    }
}

#[test]
fn cheapest_capable_skips_models_without_the_task() {
    let cheap_wrong_task = ModelCandidate {
        entry: entry("m_cheap_image", "per_image", &[("default", 0.001)]),
        tasks: vec!["image".into()],
    };
    // Harga netral `default` wajib ada agar "termurah" tidak menebak tarif.
    let expensive_right_task = ModelCandidate {
        entry: entry("m_video", "per_second", &[("default", 0.05)]),
        tasks: vec!["video".into()],
    };
    let unpriced = ModelCandidate {
        entry: entry("m_video_noprice", "per_second", &[]),
        tasks: vec!["video".into()],
    };
    let candidates = [cheap_wrong_task, expensive_right_task, unpriced];
    let (best, amount) = pricing::cheapest_capable(&candidates, "video", 10.0).unwrap();
    assert_eq!(best.entry.model_id, "m_video");
    assert_eq!(amount, 0.5);
    let only_images = [ModelCandidate {
        entry: entry("m_img", "per_image", &[("default", 1.0)]),
        tasks: vec!["image".into()],
    }];
    let none = pricing::cheapest_capable(&only_images, "tts", 1.0);
    assert!(matches!(
        none,
        Err(pricing::EstimateError::NoCapableModel(_))
    ));
}

#[test]
fn price_change_does_not_alter_existing_snapshot() {
    let before = entry("m_veo_lite", "per_second", &[("720p", 0.05)]);
    let est = pricing::estimate(&[(
        EstimateItem {
            task: "video".into(),
            qty: 10.0,
            price_key: Some("720p".into()),
        },
        before,
    )])
    .unwrap();
    let snap = PriceSnapshot::new(&est.lines[0]);
    let hash_before = pricing::estimate_hash(&est);

    // Katalog berubah (harga naik 10×): estimasi baru berbeda, snapshot lama tetap.
    let after = entry("m_veo_lite", "per_second", &[("720p", 0.5)]);
    let est2 = pricing::estimate(&[(
        EstimateItem {
            task: "video".into(),
            qty: 10.0,
            price_key: Some("720p".into()),
        },
        after,
    )])
    .unwrap();
    assert_eq!(snap.amount(10.0), 0.5, "snapshot harus memakai harga lama");
    assert_ne!(
        hash_before,
        pricing::estimate_hash(&est2),
        "estimateHash harus berbeda setelah harga berubah"
    );
    assert_eq!(est2.total_usd, 5.0);
}

#[test]
fn estimate_hash_is_stable_and_order_independent() {
    let a = entry("m_1", "per_second", &[("default", 0.1)]);
    let b = entry("m_2", "per_image", &[("default", 0.2)]);
    let i1 = EstimateItem {
        task: "video".into(),
        qty: 1.0,
        price_key: None,
    };
    let i2 = EstimateItem {
        task: "image".into(),
        qty: 1.0,
        price_key: None,
    };
    let e1 = pricing::estimate(&[(i1.clone(), a.clone()), (i2.clone(), b.clone())]).unwrap();
    let e2 = pricing::estimate(&[(i2, b), (i1, a)]).unwrap();
    assert_eq!(pricing::estimate_hash(&e1), pricing::estimate_hash(&e2));
}

#[test]
fn actual_amount_uses_reported_cost_only_if_valid() {
    let line = pricing::EstimateLine {
        task: "video".into(),
        model_id: "m".into(),
        unit: "per_second".into(),
        price_key: "720p".into(),
        unit_price: 0.05,
        qty: 10.0,
        amount_usd: 0.5,
    };
    let snap = PriceSnapshot::new(&line);
    assert_eq!(pricing::actual_amount(Some(0.48), &snap, 10.0), 0.48);
    assert_eq!(pricing::actual_amount(None, &snap, 10.0), 0.5);
    assert_eq!(pricing::actual_amount(Some(-1.0), &snap, 10.0), 0.5);
    assert_eq!(pricing::actual_amount(Some(f64::NAN), &snap, 10.0), 0.5);
}

#[test]
fn ledger_entry_defaults_are_append_only_shape() {
    let e = LedgerEntry {
        task: "tts".into(),
        model_id: "m_eleven_flash".into(),
        unit: "per_character".into(),
        qty: 1000.0,
        price_snapshot: 0.00004,
        amount_usd: 0.04,
        status: LedgerStatus::Ok,
    };
    let json = serde_json::to_value(&e).unwrap();
    assert_eq!(json["status"], "ok");
    assert_eq!(json["modelId"], "m_eleven_flash");
}

// ------------------------------------------------------------------- header UA

/// Gateway di belakang Cloudflare menolak UA pustaka HTTP default dengan
/// `403 error code: 1010`. Ini regresi yang mahal bila hilang: semua panggilan
/// provider gagal dengan 403 yang tidak menjelaskan apa pun.
#[test]
fn headers_memuat_user_agent() {
    let h = cfg("https://contoh.test").headers("sk-rahasia");
    let ua = h
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case("user-agent"))
        .map(|(_, v)| v.clone())
        .expect("user-agent wajib ada");
    assert!(!ua.is_empty(), "user-agent tidak boleh kosong");
}

/// Kunci hanya boleh muncul di header auth, tidak pernah di header lain.
#[test]
fn headers_tidak_membocorkan_kunci_di_luar_auth() {
    let secret = "sk-kunci-uji-123";
    let h = cfg("https://contoh.test").headers(secret);
    for (k, v) in &h {
        if k.eq_ignore_ascii_case("authorization") {
            assert!(v.contains(secret));
        } else {
            assert!(!v.contains(secret), "kunci bocor di header {k}");
        }
    }
}
