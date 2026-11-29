# ADR-014 — Multi-brand, multi-proyek, multi-platform target
**Status:** diterima · **Tanggal:** 2026-11-29 · **Terkait:** D14

## Konteks
Pengguna menyatakan "Multy" — banyak brand/klien dan banyak platform. Aturan musik, disclosure, dan format berbeda per platform.

## Keputusan
- Entitas `workspace` (brand/klien) berisi brand kit (logo, warna, font, voice default), provider default, dan batas biaya.
- Satu proyek dapat memiliki beberapa **variant delivery** per platform (rasio, caption, disclosure, musik) dari satu timeline.
- Compliance Checker berjalan **per variant × platform**.

## Konsekuensi
- (+) Satu produksi → beberapa publikasi yang patuh.
- (−) Render bertambah (per variant); butuh estimasi biaya per variant.
