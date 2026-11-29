# TRD.md — Technical Requirements & Design
**Versi:** 1.2 · Turunan dari [PRD.md](PRD.md) v1.2 · ADR-001..020 · DDL: `db/schema.sql`

## 1. Arsitektur

```mermaid
flowchart TB
    subgraph UI["Frontend — React 19 + TypeScript (WebView)"]
        W[Wizard] --- K[Kanban] --- ED[Script Editor] --- TL[Timeline/Preview] --- CP[Compliance Panel] --- ST[Settings: Provider & Model]
        PL["@remotion/player + WebCodecs (preview)"]
    end

    subgraph IPC["Tauri IPC (commands + events)"]
        CMD[commands] --- EVT[event stream: progress, logs]
    end

    subgraph RUST["Rust — media-core crate"]
        PROBE[ffprobe / symphonia probe]
        DEC[decode + frame pipe]
        ENC["encode: OpenH264 / VideoToolbox / MF / VAAPI"]
        MUX[ffmpeg LGPL mux + subtitle burn]
        Q["job queue + resume + rate limit"]
        SEC[keychain access + log redaction]
    end

    subgraph RENDER["Renderer headless (sidecar Node)"]
        PW["Playwright/Chromium (WebGL2, SwiftShader fallback)"]
        REM[Remotion compositions]
        TH[Three.js scene runtime]
    end

    subgraph MCP["MCP layer"]
        MB[Blender addon MCP server]
        TM[three.js tools]
        OURS["our MCP server (expose)"]
    end

    subgraph EXT["Provider APIs (BYOK, langsung)"]
        LLM[LLM: OpenAI/Anthropic/Google/OpenRouter]
        VID[Video/Image: fal/Replicate]
        TTS[TTS: ElevenLabs/MiniMax/lokal]
    end

    DB[(SQLite WAL)] --- ASSETS[(Content-addressed assets)]
    UI --> IPC --> RUST
    RUST --> DB
    RUST --> ASSETS
    RUST --> RENDER
    RENDER --> RUST
    UI -->|preview| PL
    RUST --> MCP
    UI -->|HTTPS langsung, key dari keychain| EXT
```

## 2. Pembagian tanggung jawab

| Lapisan | Tanggung jawab | Tidak boleh |
|---|---|---|
| Frontend | state UI, validasi form, pratinjau, editor script | memegang API key di localStorage; memanggil ffmpeg langsung |
| Tauri commands | orkestrasi, validasi server-side, akses DB | menyimpan state bisnis di memori global |
| media-core (Rust) | probe, decode, encode, mux, queue, resume, keychain | memanggil LLM sendiri (kecuali TTS lokal) |
| renderer (Node) | render deterministik frame | menulis DB; akses jaringan bebas |
| MCP | tools untuk Blender/three.js | menyentuh path di luar proyek |

**Kenapa renderer terpisah (Node):** Chromium + Playwright sudah menyediakan WebGL2/SwiftShader dan API frame capture yang stabil; menulis renderer WebGL di Rust (wgpu) berarti menulis ulang seluruh shader pipeline template. Renderer dijalankan sebagai **sidecar** Tauri (ADR-001/002), di-supervisi Rust.

## 3. Alur data render

```mermaid
sequenceDiagram
    participant U as UI
    participant R as Rust job queue
    participant P as Provider API
    participant N as Node renderer
    participant F as FFmpeg (LGPL)
    U->>R: render.start(project, variant, confirmedEstimate)
    R->>R: cek script_hash == approved_hash; preflight error == 0; batas biaya
    R->>R: cek scene.check_status == pass untuk shot 3D (FR-15.5)
    R->>R: buat render_job + price_snapshot per unit
    loop setiap shot × kind
        R->>P: request (dengan key dari keychain, retry+backoff)
        P-->>R: artefak / error
        R->>R: simpan asset + cost_ledger
    end
    R->>N: render frames (scene/shot) bila shot berbasis komposisi
    N-->>R: PNG sequence
    R->>F: concat + audio mix + subtitle burn (H.264/AAC)
    F-->>R: final.mp4
    R->>U: event progress + selesai
```

## 4. Keputusan teknis per area

### 4.1 Provider abstraction
```ts
interface ProviderAdapter {
  id: string;
  kind: ProviderKind;
  test(cred: Credential): Promise<TestResult>;
  catalog?(): Promise<ModelSpec[]>;
  call<T>(req: CapabilityRequest): Promise<CapabilityResult<T>>;
  estimate(req: CapabilityRequest): CostEstimate;
}
```
- Adapter per `kind`; model spesifik hanya data (`model_key`, `params`).
- **Tidak ada adapter yang tahu tentang bisnis** (kategori, kepatuhan) — hanya kapabilitas.
- Kesalahan dipetakan ke `Retryable | RateLimited | AuthFailed | InvalidRequest | Fatal`.

### 4.2 Queue & resume
- Tabel `render_unit` = sumber kebenaran antrean (bukan memori).
- `request_hash = sha256(job + shot + kind + prompt + model + price_snapshot)` → idempoten; unit yang `done` tidak diulang.
- Backoff: `min(60s, 1s * 2^attempts) + jitter(0..500ms)`; batas 5.
- Rate limit per provider: token bucket, batas dari `model.limits_json.concurrency`.

### 4.3 Renderer determinisme
- Kontrak scene: `window.__seek(tSeconds)` → render satu frame sinkron.
- Uji determinisme: render frame ke-`i` dua kali, hash PNG harus sama (QA-RD-01).
- Larangan: `Date.now()`, `Math.random()` tanpa seed, `requestAnimationFrame` di jalur render.

### 4.4 Encoder & lisensi
- FFmpeg build LGPL; gate build menolak `--enable-gpl`.
- Software H.264: OpenH264. Hardware: auto-detect, fallback software bila gagal.
- Capability probe saat start: `{h264_sw, h264_hw, aac, subtitle_ass}`; UI menampilkan.

### 4.5 Keychain
- Rust: `keyring` crate (Windows Credential Manager / Keychain / libsecret).
- DB hanya menyimpan `auth_ref`. Log memakai filter yang mengganti header.
- Tidak ada telemetri yang memuat prompt/URL ber-query.

### 4.6 MCP
- Klien: `rmcp`/stdio + HTTP; supervise proses anak (Blender addon).
- Server eksposur: tools `project.list`, `project.create`, `script.generate`, `render.start`, `asset.import`, `scene.apply`.
- Setiap tool punya scope path allowlist; operasi destruktif `requires_confirm`.

## 5. Non-fungsional → implementasi

| NFR | Implementasi |
|---|---|
| NFR-01 UI < 100 ms | render berjalan di proses terpisah; UI hanya mendengar event |
| NFR-02 cold start ≤ 4 s | lazy-load katalog & thumbnail; renderer hanya dijalankan saat render |
| NFR-03 memori ≤ 1.5 GB | streaming decode; frame pipe, tidak menampung video di RAM |
| NFR-04 keandalan | WAL, antrean di DB, resume |
| NFR-05 cross-platform | matriks build x86_64/arm64 |
| NFR-06 keamanan | keychain, CSP ketat, tanpa `nodeIntegration` setara |
| NFR-07 privasi | tidak ada endpoint kami; telemetri opt-in lokal file |
| NFR-08 lisensi | gate build + notis |

## 6. Struktur kode

```
apps/desktop/src-tauri/       main.rs, commands/*.rs, capabilities/
apps/desktop/src/             routes, components, stores (zustand), features/*
apps/renderer/src/            server.ts (HTTP/stdio), capture.ts, compositions/
crates/media-core/src/        probe.rs, decode.rs, encode.rs, mux.rs, queue.rs, keychain.rs
crates/mcp-server/src/        tools/*.rs
packages/contracts/           schema.ts (zod) -> JSON Schema -> generated Rust types
packages/templates/           <template-id>/manifest.json + index.tsx
db/                           schema.sql, seed.sql, migrations/
```

## 7. Ancaman & mitigasi (ringkas; detail SECURITY.md)

| Ancaman | Mitigasi |
|---|---|
| Key tercatat di log/crash dump | redaksi, tidak menulis header, disable core dump di rilis |
| Template/scene berbahaya (kode) | sandbox, tanpa fs/network, review template built-in |
| MCP server jahat | allowlist server, konfirmasi, batas path |
| Path traversal pada asset | path dibangun dari hash, bukan input |
| Prompt injection dari halaman produk | fakta produk disimpan sebagai data terstruktur, bukan instruksi |
| Supply chain | lockfile, audit dependensi, tanda tangan rilis |

## 8. Kapasitas & batas yang diakui

- Render 30 detik 720p, 6 shot, 1 provider video: ~3–8 menit tergantung provider.
- Render Long 10 menit: 20–80 shot; waktu didominasi provider, bukan lokal.
- Blender headless belum diverifikasi untuk semua operator (RISET §9) → fitur ditandai eksperimental sampai spike selesai.
- WebGPU opt-in; baseline WebGL2.
