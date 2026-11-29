//! Uji unduhan media provider: skema, ukuran, tipe, checksum, redirect.

use media_core::db;
use media_core::media_download::{
    self, DownloadStream, DownloadTransport, MediaError, StreamMeta, MAX_MEDIA_BYTES,
};
use std::path::PathBuf;

/// Stream dari byte di memori.
struct MemStream {
    meta: StreamMeta,
    data: Vec<u8>,
    pos: usize,
}

impl DownloadStream for MemStream {
    fn meta(&self) -> &StreamMeta {
        &self.meta
    }
    fn read(&mut self, buf: &mut [u8]) -> Result<usize, String> {
        let n = (self.data.len() - self.pos).min(buf.len());
        buf[..n].copy_from_slice(&self.data[self.pos..self.pos + n]);
        self.pos += n;
        Ok(n)
    }
}

struct MemTransport {
    meta: StreamMeta,
    data: Vec<u8>,
}

impl DownloadTransport for MemTransport {
    fn get(&self, _url: &str) -> Result<Box<dyn DownloadStream>, String> {
        Ok(Box::new(MemStream {
            meta: self.meta.clone(),
            data: self.data.clone(),
            pos: 0,
        }))
    }
}

fn ok_meta(ct: &str, len: Option<u64>) -> StreamMeta {
    StreamMeta {
        status: 200,
        content_type: Some(ct.into()),
        content_length: len,
        location: None,
    }
}

fn setup(tag: &str) -> (rusqlite::Connection, PathBuf) {
    let d = std::env::temp_dir().join(format!("vs-dl-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let (conn, _) = db::open(&d.join("app.db")).unwrap();
    (conn, d)
}

const URL: &str = "https://cdn.example.test/media/clip.mp4?token=rahasia123";

// ------------------------------------------------------------- skema

#[test]
fn only_https_or_localhost_is_allowed() {
    media_download::validate_url("https://cdn.example.test/a.mp4").unwrap();
    media_download::validate_url("http://127.0.0.1:8080/a.mp4").unwrap();
    media_download::validate_url("http://localhost/a.mp4").unwrap();
    for bad in [
        "http://evil.test/a.mp4",
        "ftp://x/a.mp4",
        "file:///etc/passwd",
        "https://x.test/a b.mp4",
    ] {
        assert!(
            matches!(
                media_download::validate_url(bad),
                Err(MediaError::UnsafeUrl(_))
            ),
            "{bad}"
        );
    }
    let long = format!("https://x.test/{}", "a".repeat(3000));
    assert!(matches!(
        media_download::validate_url(&long),
        Err(MediaError::UnsafeUrl(_))
    ));
}

#[test]
fn content_type_maps_to_whitelisted_extension() {
    assert_eq!(
        media_download::ext_for_content_type("video/mp4"),
        Some("mp4")
    );
    assert_eq!(
        media_download::ext_for_content_type("video/mp4; charset=binary"),
        Some("mp4")
    );
    assert_eq!(
        media_download::ext_for_content_type("audio/mpeg"),
        Some("mp3")
    );
    assert_eq!(
        media_download::ext_for_content_type("application/x-elf"),
        None
    );
    assert_eq!(media_download::ext_for_content_type("text/html"), None);
}

#[test]
fn host_only_strips_query_tokens() {
    let h = media_download::host_only(URL);
    assert_eq!(h, "https://cdn.example.test");
    assert!(
        !h.contains("rahasia"),
        "token tidak boleh masuk metadata: {h}"
    );
}

// ------------------------------------------------------------- unduh

#[test]
fn successful_download_imports_asset_with_metadata_host_only() {
    let (conn, d) = setup("ok");
    let data = b"konten-media-uji".to_vec();
    let t = MemTransport {
        meta: ok_meta("video/mp4", Some(data.len() as u64)),
        data: data.clone(),
    };
    let got = media_download::download_to_asset(
        &t,
        &conn,
        &d.join("library"),
        &d.join("staging"),
        URL,
        None,
        "ai_generated",
    )
    .unwrap();
    assert_eq!(got.bytes, data.len());
    assert_eq!(got.ext, "mp4");
    let (src, meta, bytes): (String, String, i64) = conn
        .query_row(
            "SELECT source_kind, meta_json, bytes FROM asset WHERE id=?1",
            [&got.asset_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap();
    assert_eq!(src, "ai_generated");
    assert!(meta.contains("cdn.example.test"));
    assert!(
        !meta.contains("rahasia"),
        "token tidak boleh tersimpan: {meta}"
    );
    assert_eq!(bytes as usize, data.len());

    // Staging bersih setelah impor.
    let leftovers: Vec<_> = std::fs::read_dir(d.join("staging"))
        .unwrap()
        .filter_map(|e| e.ok())
        .collect();
    assert!(
        leftovers.is_empty(),
        "file staging tertinggal: {leftovers:?}"
    );
}

#[test]
fn content_length_over_limit_is_refused_before_reading() {
    let (conn, d) = setup("big");
    let t = MemTransport {
        meta: ok_meta("video/mp4", Some(MAX_MEDIA_BYTES as u64 + 1)),
        data: b"x".to_vec(),
    };
    let e = media_download::download_to_asset(
        &t,
        &conn,
        &d.join("lib"),
        &d.join("st"),
        URL,
        None,
        "upload",
    )
    .unwrap_err();
    assert!(matches!(e, MediaError::TooLarge(_)), "{e:?}");
}

#[test]
fn lying_content_length_still_enforces_hard_limit() {
    // Content-Length kecil tetapi data melebihi batas → tetap ditolak.
    let (conn, d) = setup("lie");
    let t = MemTransport {
        meta: ok_meta("video/mp4", Some(10)),
        data: vec![0u8; MAX_MEDIA_BYTES + 1],
    };
    let e = media_download::download_to_asset(
        &t,
        &conn,
        &d.join("lib"),
        &d.join("st"),
        URL,
        None,
        "upload",
    )
    .unwrap_err();
    assert!(matches!(e, MediaError::TooLarge(_)), "{e:?}");
    assert_eq!(
        std::fs::read_dir(d.join("st")).unwrap().count(),
        0,
        "file sementara harus dihapus"
    );
}

#[test]
fn unsupported_content_type_is_refused() {
    let (conn, d) = setup("type");
    for ct in ["text/html", "application/x-msdownload", ""] {
        let t = MemTransport {
            meta: ok_meta(ct, Some(4)),
            data: b"data".to_vec(),
        };
        let e = media_download::download_to_asset(
            &t,
            &conn,
            &d.join("lib"),
            &d.join("st"),
            URL,
            None,
            "upload",
        )
        .unwrap_err();
        assert!(matches!(e, MediaError::BadType(_)), "ct={ct}: {e:?}");
    }
}

#[test]
fn checksum_mismatch_fails_and_leaves_nothing() {
    let (conn, d) = setup("sha");
    let t = MemTransport {
        meta: ok_meta("image/png", None),
        data: b"png".to_vec(),
    };
    let e = media_download::download_to_asset(
        &t,
        &conn,
        &d.join("lib"),
        &d.join("st"),
        URL,
        Some(&"0".repeat(64)),
        "upload",
    )
    .unwrap_err();
    assert!(matches!(e, MediaError::Checksum { .. }), "{e:?}");
    let n: i64 = conn
        .query_row("SELECT COUNT(*) FROM asset", [], |r| r.get(0))
        .unwrap();
    assert_eq!(n, 0, "tidak boleh ada asset saat checksum gagal");
}

#[test]
fn matching_checksum_succeeds() {
    let (conn, d) = setup("sha-ok");
    let data = b"pixels".to_vec();
    let sha = media_core::sha256_hex(&data);
    let t = MemTransport {
        meta: ok_meta("image/jpeg", None),
        data: data.clone(),
    };
    let got = media_download::download_to_asset(
        &t,
        &conn,
        &d.join("lib"),
        &d.join("st"),
        URL,
        Some(&sha),
        "upload",
    )
    .unwrap();
    assert_eq!(got.sha256, sha);
    assert_eq!(got.ext, "jpg");
}

#[test]
fn empty_download_is_refused() {
    let (conn, d) = setup("empty");
    let t = MemTransport {
        meta: ok_meta("video/mp4", Some(0)),
        data: Vec::new(),
    };
    let e = media_download::download_to_asset(
        &t,
        &conn,
        &d.join("lib"),
        &d.join("st"),
        URL,
        None,
        "upload",
    )
    .unwrap_err();
    assert!(matches!(e, MediaError::Empty), "{e:?}");
}

#[test]
fn redirect_and_error_statuses_are_reported_not_followed() {
    let (conn, d) = setup("redir");
    let t = MemTransport {
        meta: StreamMeta {
            status: 302,
            content_type: Some("video/mp4".into()),
            content_length: None,
            location: Some("http://evil.test/x.mp4".into()),
        },
        data: b"x".to_vec(),
    };
    let e = media_download::download_to_asset(
        &t,
        &conn,
        &d.join("lib"),
        &d.join("st"),
        URL,
        None,
        "upload",
    )
    .unwrap_err();
    assert!(e.to_string().contains("redirect"), "{e}");
    assert!(
        e.to_string().contains("evil.test"),
        "lokasi harus dilaporkan untuk audit: {e}"
    );

    let t500 = MemTransport {
        meta: StreamMeta {
            status: 500,
            ..ok_meta("video/mp4", None)
        },
        data: b"x".to_vec(),
    };
    let e2 = media_download::download_to_asset(
        &t500,
        &conn,
        &d.join("lib"),
        &d.join("st"),
        URL,
        None,
        "upload",
    )
    .unwrap_err();
    assert!(e2.to_string().contains("500"), "{e2}");
}
