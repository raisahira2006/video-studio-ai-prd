# ADR-013 — Wizard dan Kanban di atas satu model data
**Status:** diterima · **Tanggal:** 2026-11-29 · **Terkait:** D13, FR-07

## Konteks
Pengguna pemula butuh alur linear; pengguna volume butuh papan produksi. Membuat dua aplikasi berarti dua model data.

## Keputusan
- Satu entitas `project` + `pipeline_stage` (ide → script → assets → template → review → render → publish).
- **Wizard** = stepper yang memaksa urutan untuk proyek baru.
- **Kanban** = papan kolom berdasarkan `pipeline_stage`, drag-and-drop mengubah stage dengan validasi yang sama.
- Keduanya memakai guard (ADR-008) dan checker (ADR-011) yang sama.

## Konsekuensi
- (+) Tidak ada jalur pintas yang melanggar guard.
- (−) UI ganda perlu desain bersama; state machine harus dijaga di satu tempat.
