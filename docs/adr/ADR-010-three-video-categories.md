# ADR-010 — Tiga kategori video sebagai kelas satu: Short, Long, Shopee Affiliate
**Status:** diterima · **Tanggal:** 2026-11-29 · **Terkait:** D10, FR-04

## Konteks
Kategori menentukan rasio, durasi, struktur script, template, dan aturan kepatuhan. Affiliate (Shopee) punya aturan platform yang berbeda tajam.

## Keputusan
Kategori bukan label bebas, tetapi objek berisi:
`aspect_ratio`, `duration_target`, `scene_count`, `script_structure` (hook/body/CTA), `allowed_templates`, `allowed_asset_kinds`, `compliance_profile`, `required_shots` (mis. demo produk untuk Shopee).
Affiliate dikhususkan **Shopee Indonesia** dengan `compliance_profile = 'shopee_id'`.

## Konsekuensi
- (+) Validator dan UI konsisten; tidak mungkin memilih template 16:9 untuk Short.
- (−) Menambah kategori butuh definisi lengkap (bukan sekadar enumerasi).
