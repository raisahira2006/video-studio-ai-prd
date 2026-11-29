# SLICE-S2 — Renderer deterministik

**Status:** COMPLETE (linux) · **Tanggal:** 2026-11-29 · **Slice:** S2 (IMPLEMENTATION.md §1)
**ADR:** ADR-005 (frame = f(t)) · ADR-015 (WebGL2 baseline, WebGPU opt-in) · ADR-001/002 (sidecar)

## 1. Bukti yang diminta vs hasil

| Bukti S2 | Status |
|---|---|
| sidecar Node + Playwright | **PASS** — `apps/renderer/src/server.mjs` (JSON-per-baris via stdio, bukan HTTP) |
| kontrak `__seek(t)` | **PASS** — template uji mengekspos `__seek`, `__ready`, `__meta`; renderer memaksa kontrak |
| 1 template uji | **PASS** — `apps/renderer/templates/test-template/` + manifest |
| frame ke-`i` dua kali → hash PNG identik (QA-RD-01) | **PASS** — 30/30 frame identik, dua render terpisah |
| …di 3 WebView + SwiftShader | **PARTIAL** — Chromium+SwiftShader (Linux) **VERIFIED**; WebView2 / WKWebView / WebKitGTK **NOT VERIFIED** |

## 2. Implementasi

| Berkas | Isi |
|---|---|
| `apps/renderer/src/capture.mjs` | launch Chromium (`--disable-gpu` → SwiftShader), paksa viewport/scale/warna, `__ready()` lalu loop `__seek(i/fps)` → screenshot PNG, SHA-256 per frame |
| `apps/renderer/src/server.mjs` | protokol sidecar stdio; validasi ketat (id template `[a-z0-9-]`, `outDir` absolute, fps 1..240, frames ≤ 9000); penolakan traversal sebelum menyentuh fs |
| `apps/renderer/templates/test-template/` | template HTML+WebGL2, semua animasi fungsi dari `t`, tanpa CSS transition/`rAF` |
| `crates/media-core/src/renderer.rs` | `RendererClient`: spawn Node, `ping`, `render`, `render_twice_deterministic`, `Drop` membunuh anak, error bertipe |

## 3. Uji (dijalankan)

| Uji | Hasil |
|---|---|
| `npm test -w @videostudio/renderer` | **6/6 lulus** |
| `cargo test -p media-core --test renderer_s2` | **7/7 lulus** |

**Negative control (wajib, dan memang dijalankan):**
- template dengan `Date.now()` → 0/10 frame identik → terdeteksi (uji permanen).
- template dengan `Math.random()` tanpa seed → terdeteksi (uji permanen).
- `../etc` sebagai id template → ditolak `Invalid`, tidak ada berkas tertulis.
- `outDir` relatif → ditolak; `frames: u32::MAX` → ditolak.
- `Drop` klien → proses sidecar mati (diperiksa `/proc/<pid>`).

## 4. Cacat yang ditemukan & diperbaiki

| Tingkat | Cacat | Perbaikan |
|---|---|---|
| Medium | Renderer awal mengambil screenshot tanpa memaksa `deviceScaleFactor`/profil warna → hash bisa berbeda antar mesin dengan pengaturan berbeda | viewport, scale 1, `--force-color-profile=srgb`, `reducedMotion` dipatok di `newContext` |
| Medium | Sidecar lewat HTTP akan membuka port ke proses lain | dipakai pipe stdio; tidak ada port |

## 5. Keterbatasan (jujur)

- **Hanya Chromium** (yang dibundel Playwright) yang diuji. Tauri memakai WebView2/WKWebView/WebKitGTK untuk **preview**; paritas rendering antar engine itu bukti yang diminta S2 dan **belum ada**.
- Uji waktu render ~8 detik untuk 60 frame 320×320 (host CPU-only) — bukan angka produksi.
- WebGPU belum diimplementasikan (ADR-015 menyebut opt-in; tidak ada di S2).

## 6. Penilaian

S2 **COMPLETE untuk lingkup yang bisa dibuktikan di Linux**, dengan satu kriteria yang secara eksplisit **DEFERRED**: paritas 3 WebView. Tercatat di `docs/VERIFICATION-LEDGER.md`.
