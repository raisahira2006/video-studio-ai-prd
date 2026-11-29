# ADR-002 — Monorepo dengan workspace terpisah
**Status:** diterima · **Tanggal:** 2026-11-29 · **Terkait:** D1

## Konteks
Produk memuat UI (TS), media core (Rust), renderer headless (Node/Playwright dan/atau Remotion), template, serta server MCP. Semua harus dirilis bersamaan.

## Keputusan
Satu monorepo:
```
apps/desktop        Tauri shell + React UI
apps/renderer       headless renderer (Playwright/Cadra-style) + Remotion compositions
crates/media-core   Rust: probe, decode, frame, mux, encode, hardware accel
crates/mcp-server   MCP server (tool: scene, render, asset) — untuk agent
packages/contracts  tipe & skema bersama (TS + JSON Schema, dibangkitkan ke Rust)
packages/templates  template video (HTML/React) + manifest
```
`packages/contracts` adalah sumber tunggal untuk enum & payload IPC.

## Konsekuensi
- (+) IPC tidak melenceng dari skema; satu versi rilis.
- (−) Build matrix lebih berat; cache CI wajib.
