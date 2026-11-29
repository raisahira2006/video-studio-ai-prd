//! Transport HTTP produksi (ureq) untuk provider & unduhan media.
//!
//! Kenapa dibatasi tegas:
//!
//! - **Hanya metode yang dibutuhkan** (POST JSON untuk panggilan provider, GET
//!   untuk media). Transport tidak mengekspos API HTTP umum ke modul lain.
//! - **Timeout wajib**, sehingga proses render tidak bisa menggantung selamanya.
//! - **Batas body** (provider 8 MiB, media 512 MiB) ditegakkan saat membaca,
//!   bukan setelahnya.
//! - **Tidak mengikuti redirect** untuk unduhan media: redirect dinilai dapat
//!   menurunkan skema/berpindah host, dan itu harus terlihat oleh pemanggil
//!   (`location` dikembalikan, bukan diikuti).
//! - **Tidak mencetak header** ke log: kunci hanya hidup di request.
//!
//! Modul ini satu-satunya tempat `ureq` dipakai; sisa aplikasi tetap bergantung
//! pada trait sehingga uji tidak menyentuh jaringan.

use crate::media_download::{DownloadStream, DownloadTransport, StreamMeta};
use crate::provider::{HttpTransport, MAX_BODY_BYTES};
use std::io::Read;
use std::time::Duration;

/// Timeout koneksi & baca.
pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
pub const IO_TIMEOUT: Duration = Duration::from_secs(120);

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(CONNECT_TIMEOUT)
        .timeout_read(IO_TIMEOUT)
        .timeout_write(IO_TIMEOUT)
        // Redirect TIDAK diikuti: kebijakan keamanan ada di pemanggil.
        .redirects(0)
        .build()
}

/// Transport POST untuk panggilan kapabilitas provider.
pub struct UreqPost;

impl HttpTransport for UreqPost {
    fn post(
        &self,
        url: &str,
        headers: &[(String, String)],
        body: &[u8],
    ) -> Result<(u16, Vec<u8>, Option<u64>), String> {
        let mut req = agent().post(url);
        for (k, v) in headers {
            req = req.set(k, v);
        }
        let resp = match req.send_bytes(body) {
            Ok(r) => r,
            // ureq mengembalikan Err untuk status 4xx/5xx; itu jawaban HTTP yang
            // sah dan harus dinilai `provider::classify`, bukan dianggap gagal
            // transport.
            Err(ureq::Error::Status(_, r)) => r,
            Err(ureq::Error::Transport(t)) => return Err(t.to_string()),
        };
        let status = resp.status();
        let retry_after = resp
            .header("retry-after")
            .and_then(|v| v.trim().parse::<u64>().ok());
        let mut out = Vec::new();
        // `take` membatasi pembacaan: respons raksasa tidak memakan RAM.
        resp.into_reader()
            .take(MAX_BODY_BYTES as u64)
            .read_to_end(&mut out)
            .map_err(|e| e.to_string())?;
        Ok((status, out, retry_after))
    }
}

/// Transport GET untuk media.
pub struct UreqGet;

struct UreqStream {
    meta: StreamMeta,
    reader: Box<dyn Read + Send + Sync>,
}

impl DownloadStream for UreqStream {
    fn meta(&self) -> &StreamMeta {
        &self.meta
    }
    fn read(&mut self, buf: &mut [u8]) -> Result<usize, String> {
        self.reader.read(buf).map_err(|e| e.to_string())
    }
}

impl DownloadTransport for UreqGet {
    fn get(&self, url: &str) -> Result<Box<dyn DownloadStream>, String> {
        let resp = match agent().get(url).call() {
            Ok(r) => r,
            Err(ureq::Error::Status(_, r)) => r,
            Err(ureq::Error::Transport(t)) => return Err(t.to_string()),
        };
        let meta = StreamMeta {
            status: resp.status(),
            content_type: resp.header("content-type").map(|s| s.to_string()),
            content_length: resp
                .header("content-length")
                .and_then(|v| v.trim().parse::<u64>().ok()),
            location: resp.header("location").map(|s| s.to_string()),
        };
        Ok(Box::new(UreqStream {
            meta,
            reader: Box::new(resp.into_reader()),
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn download_transport_rejects_non_http_scheme_urls() {
        // Tidak menyentuh jaringan: ureq sendiri menolak skema asing.
        let e = UreqGet.get("file:///etc/passwd");
        assert!(e.is_err(), "skema file harus ditolak transport");
    }
}
