# ADR-016 — Aplikasi menyediakan klien MCP sendiri
**Status:** diterima · **Tanggal:** 2026-11-29 · **Terkait:** D16, FR-10

## Konteks
Blender MCP tumbuh di ekosistem Claude/Codex. Mengandalkan agent pihak ketiga membuat fitur tidak mandiri.

## Keputusan
- Aplikasi mengimplementasikan klien MCP (stdio + HTTP) dan **mengelola lifecycle** server yang ia pakai (Blender addon, three.js tools, renderer).
- Aplikasi juga **mengekspos** MCP server sendiri (`crates/mcp-server`) agar agent eksternal bisa mengotomasi pembuatan video.
- Tool MCP dikelompokkan: `scene.*`, `asset.*`, `render.*`, `project.*`; operasi destruktif butuh konfirmasi.

## Konsekuensi
- (+) Fitur mandiri & bisa diotomasi dari luar.
- (−) Permukaan keamanan bertambah: tool MCP harus punya allowlist & batas path.
