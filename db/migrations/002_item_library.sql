-- =====================================================================
-- 002_item_library.sql — riwayat perpustakaan umum (log perubahan item)
-- Tanggal: 2026-11-29  |  Slice S0
--
-- Kenapa ada padahal S0 hanya fondasi: DATABASE.md §7 dan IMPLEMENTATION §5.4
-- mewajibkan setiap migrasi punya uji "migrasi dari DB versi sebelumnya".
-- Tanpa satu migrasi nyata, jalur "DB baseline → versi N" belum pernah
-- dieksekusi sebelum slice berikutnya bergantung padanya.
--
-- Sifat: ADDITIVE murni — dua tabel baru + dua indeks. Tidak ada kolom lama
-- yang diubah, tidak ada data disentuh, tidak ada view dibentuk ulang.
-- Rollback aplikasi: versi lama tidak menyebut tabel ini, jadi aman
-- dibiarkan (DATABASE.md §7). Backward compatible: ya.
--
-- IDEMPOTEN: setiap CREATE memakai IF NOT EXISTS supaya migrasi yang gagal
-- sebelum baris versinya tercatat (mis. proses dimatikan) tidak merusak
-- percobaan berikutnya. Idempotensi diuji di tests/bootstrap.rs.
--
-- Pemakaian (slice S10): catat perubahan status item library — dibuat,
-- diubah, dipakai, diarsipkan — sebagai jejak audit, terpisah dari
-- `library_usage` yang mencatat pemakaian di proyek (FR-12).
-- =====================================================================
CREATE TABLE IF NOT EXISTS item_library_event (
  id           INTEGER PRIMARY KEY AUTOINCREMENT,
  item_type    TEXT    NOT NULL CHECK (item_type IN ('recipe', 'script')),
  item_id      TEXT    NOT NULL,
  action       TEXT    NOT NULL CHECK (action IN ('create', 'update', 'use', 'archive', 'restore', 'delete')),
  actor        TEXT    NOT NULL DEFAULT 'local',
  detail_json  TEXT    NOT NULL DEFAULT '{}',
  occurred_at  TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);

CREATE INDEX IF NOT EXISTS ix_ilb_item ON item_library_event(item_type, item_id);
CREATE INDEX IF NOT EXISTS ix_ilb_time ON item_library_event(occurred_at);

-- `schema_migrations` resmi untuk migrasi yang diterapkan aplikasi. Baris versi
-- ditulis oleh media-core di dalam transaksi yang sama; tabel ini tidak
-- menduplikasi penulisan itu (lihat ADR-021).
CREATE TABLE IF NOT EXISTS item_library_state (
  item_type   TEXT NOT NULL CHECK (item_type IN ('recipe', 'script')),
  item_id     TEXT NOT NULL,
  last_action TEXT NOT NULL,
  updated_at  TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  PRIMARY KEY (item_type, item_id)
);
