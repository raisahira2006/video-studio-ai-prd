//! Klien sidecar renderer (ADR-001/002, ADR-005).
//!
//! Rust **tidak** merender frame sendiri: ia men-spawn proses Node, mengirim
//! perintah JSON per baris, dan membaca balasan. Kesepakatan yang dijaga:
//!
//! - **Lifecycle:** proses anak selalu dibunuh saat `Drop` (tidak ada zombie
//!   renderer bila render dibatalkan/panik).
//! - **Tanpa state global:** satu `RendererClient` = satu proses; id request
//!   dimiliki klien, bukan modul.
//! - **Fail closed:** balasan tanpa `id` yang cocok, `ok:false`, atau bukan JSON
//!   adalah error; tidak ada retry diam-diam yang menyembunyikan kegagalan.
//! - **Determinisme diperiksa di sini**, bukan di template: hash per frame dari
//!   dua render dibandingkan; selisih dikembalikan sebagai `Nondeterministic`.

use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

#[derive(Debug, thiserror::Error)]
pub enum RendererError {
    #[error("node tidak ditemukan (atur PATH atau VS_NODE)")]
    NodeMissing,
    #[error("script renderer tidak ada: {0}")]
    ScriptMissing(String),
    #[error("gagal menjalankan sidecar: {0}")]
    Spawn(String),
    #[error("protokol sidecar rusak: {0}")]
    Protocol(String),
    #[error("renderer menolak perintah: {0}")]
    Rejected(String),
    #[error("sidecar berhenti sebelum menjawab")]
    Closed,
    #[error("render tidak deterministik: frame {frame} berbeda ({a} vs {b})")]
    Nondeterministic { frame: usize, a: String, b: String },
    #[error("parameter render tidak valid: {0}")]
    Invalid(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderRequest {
    pub template: String,
    pub fps: u32,
    pub frames: u32,
    pub out_dir: PathBuf,
}

#[derive(Debug, Clone, Deserialize)]
struct Reply {
    id: Option<u64>,
    ok: bool,
    #[serde(default)]
    error: Option<String>,
    #[serde(default)]
    result: Option<serde_json::Value>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RenderOutcome {
    pub frames: u32,
    pub fps: u32,
    pub backend: String,
    pub hashes: Vec<String>,
}

/// Batas jumlah frame yang sama dengan sisi Node (5 menit @30fps).
pub const MAX_FRAMES: u32 = 30 * 60 * 5;

pub struct RendererClient {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
}

impl RendererClient {
    /// Spawn `node <script>`. `script` harus `apps/renderer/src/server.mjs`.
    pub fn spawn(script: &Path) -> Result<Self, RendererError> {
        if !script.is_file() {
            return Err(RendererError::ScriptMissing(script.display().to_string()));
        }
        let node = std::env::var("VS_NODE").unwrap_or_else(|_| "node".into());
        let mut child = Command::new(&node)
            .arg(script)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .map_err(|e| {
                if e.kind() == std::io::ErrorKind::NotFound {
                    RendererError::NodeMissing
                } else {
                    RendererError::Spawn(e.to_string())
                }
            })?;
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| RendererError::Spawn("stdin".into()))?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| RendererError::Spawn("stdout".into()))?;
        Ok(Self {
            child,
            stdin,
            stdout: BufReader::new(stdout),
        })
    }

    fn call(
        &mut self,
        id: u64,
        cmd: serde_json::Value,
    ) -> Result<serde_json::Value, RendererError> {
        let line = cmd.to_string();
        writeln!(self.stdin, "{line}").map_err(|e| RendererError::Spawn(e.to_string()))?;
        self.stdin
            .flush()
            .map_err(|e| RendererError::Spawn(e.to_string()))?;
        let mut buf = String::new();
        let n = self
            .stdout
            .read_line(&mut buf)
            .map_err(|e| RendererError::Protocol(e.to_string()))?;
        if n == 0 {
            return Err(RendererError::Closed);
        }
        let reply: Reply =
            serde_json::from_str(buf.trim()).map_err(|e| RendererError::Protocol(e.to_string()))?;
        if reply.id != Some(id) {
            return Err(RendererError::Protocol(format!(
                "id balasan {:?} tidak cocok dengan {id}",
                reply.id
            )));
        }
        if !reply.ok {
            return Err(RendererError::Rejected(reply.error.unwrap_or_default()));
        }
        Ok(reply.result.unwrap_or(serde_json::Value::Null))
    }

    /// PID proses anak (dipakai uji lifecycle).
    pub fn pid_for_test(&self) -> u32 {
        self.child.id()
    }

    pub fn ping(&mut self) -> Result<String, RendererError> {
        let v = self.call(1, serde_json::json!({"id": 1, "cmd": "ping"}))?;
        v.get("protocol")
            .and_then(|p| p.as_u64())
            .map(|p| p.to_string())
            .ok_or_else(|| RendererError::Protocol("balasan ping tanpa protocol".into()))
    }

    pub fn render(&mut self, id: u64, req: &RenderRequest) -> Result<RenderOutcome, RendererError> {
        validate(req)?;
        let v = self.call(
            id,
            serde_json::json!({
                "id": id,
                "cmd": "render",
                "template": req.template,
                "fps": req.fps,
                "frames": req.frames,
                "outDir": req.out_dir,
            }),
        )?;
        let outcome: RenderOutcome = serde_json::from_value(v)
            .map_err(|e| RendererError::Protocol(format!("payload hasil render: {e}")))?;
        if outcome.hashes.len() != req.frames as usize {
            return Err(RendererError::Protocol(format!(
                "{} hash untuk {} frame",
                outcome.hashes.len(),
                req.frames
            )));
        }
        Ok(outcome)
    }

    /// Render dua kali ke direktori berbeda dan bandingkan hash per frame
    /// (QA-RD-01). Mengembalikan hasil render pertama bila deterministik.
    pub fn render_twice_deterministic(
        &mut self,
        req: &RenderRequest,
        second_out_dir: &Path,
    ) -> Result<RenderOutcome, RendererError> {
        let a = self.render(10, req)?;
        let b = self.render(
            20,
            &RenderRequest {
                out_dir: second_out_dir.to_path_buf(),
                ..req.clone()
            },
        )?;
        if a.hashes.len() != b.hashes.len() {
            return Err(RendererError::Protocol("panjang hash berbeda".into()));
        }
        for (i, (x, y)) in a.hashes.iter().zip(b.hashes.iter()).enumerate() {
            if x != y {
                return Err(RendererError::Nondeterministic {
                    frame: i,
                    a: x.clone(),
                    b: y.clone(),
                });
            }
        }
        Ok(a)
    }
}

fn validate(req: &RenderRequest) -> Result<(), RendererError> {
    if !req
        .template
        .chars()
        .next()
        .is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        || !req
            .template
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    {
        return Err(RendererError::Invalid(format!(
            "template id: {}",
            req.template
        )));
    }
    if req.fps == 0 || req.fps > 240 {
        return Err(RendererError::Invalid(format!("fps {}", req.fps)));
    }
    if req.frames == 0 || req.frames > MAX_FRAMES {
        return Err(RendererError::Invalid(format!("frames {}", req.frames)));
    }
    if !req.out_dir.is_absolute() {
        return Err(RendererError::Invalid("outDir harus absolute".into()));
    }
    Ok(())
}

impl Drop for RendererClient {
    fn drop(&mut self) {
        // Tutup stdin agar sidecar keluar sendiri, lalu pastikan mati.
        let _ = writeln!(
            self.stdin,
            "{}",
            serde_json::json!({"id": 0, "cmd": "shutdown"})
        );
        let _ = self.stdin.flush();
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
