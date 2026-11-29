# DATABASE.md — Skema Database
**Versi:** 1.7 · **Tanggal:** 2026-11-29 · **Turunan dari:** [PRD.md](PRD.md) v1.1 · [DECISIONS.md](DECISIONS.md)
**Kebenaran eksekusi:** [`db/schema.sql`](../db/schema.sql) (DDL, 57 tabel + 6 view + 8 trigger) dan [`db/seed.sql`](../db/seed.sql)

> Dokumen ini menjelaskan **mengapa** skema berbentuk demikian. Bila dokumen dan `schema.sql` berbeda, `schema.sql` yang menang dan dokumen wajib diperbaiki.

## 1. Status verifikasi

**Diperbarui v1.7.** Angka lama di blok di bawah (16 rule, 5/5 & 6/6 uji manual)
tidak lagi menjadi sumber kebenaran: seluruhnya digantikan oleh
`python3 db/tests/conformance.py` (dapat dijalankan siapa pun, keluar dengan
kode 1 bila gagal). Blok lama dipertahankan sebagai catatan riwayat.

Dijalankan pada SQLite 3.53.1 (host dev), hari ini:

```
SCHEMA OK — 58 objek (56 tabel + 2 view)          ← kondisi v1.6, lihat §1 untuk v1.7
SEED OK  — 7 provider, 12 model, 16 rule kepatuhan, 3 kategori, 4 template, 3 track musik
9/9 constraint test lulus:
  PASS shopee max_ai_level=1      PASS reject bad provider kind
  PASS reject ai_level 3          PASS reject orphan unit
  PASS price snapshot stored      PASS unique variant
  PASS view readiness sees fail   PASS v_project_cost sums
  PASS unique shot order
7/7 uji library (v1.2): recipe insert · unique name · version unique ·
  recipe delete → project.recipe_id NULL · script delete cascades versions ·
  usage insert · status enum
11/11 uji paket (v1.3): dua versi · versi unik · kind enum · klaim komunitas ·
  install pinned · project lock menahan versi lama · revoke tak menghapus proyek ·
  log update · fork lokal · cascade pack_version · lock proyek tetap
5/5 uji adaptif (v1.4): metrik unavailable tercatat · α parsial saat n<k ·
  enum variabel eksperimen · revisi berstatus proposed · hapus proyek tidak menghapus eksperimen
7/7 uji kategori 3D (v1.5): fact_claim · cue berbasis kata · scene pending/pass ·
  fps & biaya terukur · enum engine · rantai keputusan · cascade fact_claim
6/6 uji installer (v1.6): menolak → tanpa fase copy_app · penolakan tercatat ·
  semua wajib ok baru boleh lanjut · enum check_kind · approved hanya 0/1 ·
  PK komposit (id, platform)
```

*Catatan jujur:* ini verifikasi di **SQLite host Linux**, bukan di dalam build Tauri. Paritas SQLite desktop (bundled `rusqlite`) wajib diuji ulang di CI per OS (lihat QA.md).

## 2. Prinsip desain

1. **Satu database per instalasi, banyak workspace.** Semua tabel inti memakai `workspace_id` (langsung atau lewat proyek) agar ekspor/impor per brand mungkin.
2. **Key tidak pernah di DB.** Kolom `provider.auth_ref` hanya menunjuk ke entri OS keychain (ADR-012).
3. **Harga di-snapshot.** `render_unit.price_snapshot_json` dan `cost_ledger.price_snapshot` menyimpan harga saat eksekusi (FR-09.2).
4. **Kepatuhan ber-versi.** Ruleset & rule adalah data, bukan kode (ADR-011), agar bisa diperbarui tanpa rilis app.
5. **Asset content-addressed.** `asset.sha256` + `rel_path` unik; dedupe otomatis.
6. **Waktu sebagai teks UTC ISO-8601** (`strftime('%Y-%m-%dT%H:%M:%fZ','now')`) — sorting leksikografis = kronologis, portabel.
7. **Enum dijaga CHECK**, bukan tabel lookup terpisah, kecuali yang benar-benar berubah runtime (`compliance_profile`, `video_category`).

## 3. Peta tabel

### 3.1 Konfigurasi & entitas organisasi

| Tabel | Kunci | Kolom penting | Aturan |
|---|---|---|---|
| `schema_migrations` | `version` | `applied_at`, `name` | 1 baris per migrasi; migrasi hanya maju |
| `app_settings` | `key` | `value_json` | setting global (theme, bahasa, telemetri opt-in) |
| `workspace` | `id` | `slug` UNIQUE, `brand_json`, `monthly_budget`, `project_budget`, `archived_at` | batas biaya menggerakkan FR-01.4 |
| `provider` | `id` | `kind` (CHECK 10 nilai), `base_url`, `auth_ref`, `is_enabled`, `last_test_ok` | `auth_ref` = referensi keychain |
| `model` | `id`, UNIQUE(`provider_id`,`model_key`) | `tasks_json`, `pricing_unit`, `price_json`, `limits_json`, `is_custom` | `pricing_unit` ∈ per_second/per_character/per_image/per_token/per_request/free |
| `model_catalog_meta` | `provider_id` | `catalog_version`, `fetched_at` | kapan katalog terakhir disinkronkan |
| `task_model` | PK(`scope_type`,`scope_id`,`task`) | `model_id`, `fallback_model_id`, `is_active` | mapping model per task di workspace atau proyek (FR-03.1/03.2) |

### 3.2 Kategori & kepatuhan

| Tabel | Kunci | Kolom penting | Aturan |
|---|---|---|---|
| `video_category` | `id` | `aspect_ratios_json`, `duration_min_s/max_s`, `scene_min/max`, `required_shots_json`, `compliance_profile`, **`max_ai_level`** | `shopee_affiliate` = `max_ai_level 1` (D12) |
| `compliance_profile` | `id` | `country` | `shopee_id`, `youtube`, `meta`, `tiktok`, … |
| `compliance_ruleset` | `id` | `profile_id`, `version_label`, `effective_date`, `checked_date`, `is_current` | satu ruleset aktif per profil |
| `compliance_rule` | id + UNIQUE(`ruleset_id`,`code`) | `severity`, `check_kind`, `params_json`, `source_url`, `source_date`, `deprecated_on` | 16 rule seed untuk Shopee/YouTube/Meta/TikTok |
| `compliance_check` | `id` | `project_id`, `variant_id`, `ruleset_id`, `status` | satu baris per evaluasi |
| `compliance_finding` | autoincrement | `check_id`, `rule_code`, `severity`, `field`, `message`, `fix_hint`, `source_url` | bukti temuan; disimpan agar audit |
| `post_checklist` | `id` | `variant_id`, `items_json`, `completed_at` | bukti centang toggle/label (FR-08.8) |

### 3.3 Asset & produk

| Tabel | Kunci | Kolom penting | Aturan |
|---|---|---|---|
| `asset` | `id` | `sha256`, `rel_path`, `kind`, `source_kind`, `license_json`, **`ai_level`**, **`has_watermark`**, `consent_json`, `provider_id`, `model_id`, `meta_json` | `ai_level` 0–2; watermark & L2 memblokir target Shopee (C-03/C-04) |
| `asset_tag` | PK(`asset_id`,`tag`) | — | tag bebas untuk filter |
| `asset_usage` | PK(`asset_id`,`ref_type`,`ref_id`) | — | GC tidak boleh menghapus asset yang masih dipakai |
| `product` | `id` | `workspace_id`, `platform='shopee'`, `name`, `price_amount`, `facts_json` | `facts_json` = satu-satunya sumber klaim script |
| `product_asset` | PK(`product_id`,`asset_id`,`role`) | `role` ∈ hero/usage/benefit/packaging/listing_photo | menautkan shot wajib Shopee |

### 3.4 Produksi

| Tabel | Kunci | Kolom penting | Aturan |
|---|---|---|---|
| `brief` | `id` | `project_id`, `topic`, `audience`, `tone`, `language`, `key_points_json` | input generator script |
| `template` | `id` | `category_id`, `aspect_ratio`, `engine` ∈ html_react/remotion/threejs/mixed, `manifest_json`, `required_slots_json` | manifest HTML template hanya dapat `title_card_after_s ≥ 3` untuk shopee/meta |
| `project` | `id` | `workspace_id`, `category_id`, `product_id`, `template_id`, `pipeline_stage`, `ai_level`, `budget_limit` | `pipeline_stage` 8 nilai (ADR-013) |
| `project_variant` | UNIQUE(`project_id`,`platform`,`aspect_ratio`) | `platform`, `compliance_profile_id`, `ai_disclosure_json`, `music_license`, `account_type`, `disclosure_text`, `final_asset_id` | satu varian = satu target publikasi |
| `script` | UNIQUE(`project_id`,`version`) | `status`, `content_md`, `content_json`, **`approved_hash`**, `approved_at`, `prompt_version`, `cost_usd` | approval gate (D8) |
| `shot` | UNIQUE(`project_id`,`order_index`) | `role`, `vo_text`, `visual_prompt`, `target_duration_ms`, `asset_kind`, `ai_level`, `is_real_product`, `status` | `role` ∈ product, usage, benefit untuk Shopee |
| `render_job` | `id` | `variant_id`, **`script_hash`**, `state`, `progress_pct`, `estimate_usd`, `estimate_confidence`, `actual_usd` | `script_hash` harus = `script.approved_hash` |
| `render_unit` | `id` | `job_id`, `shot_id`, `kind`, `state`, `attempts`, **`price_snapshot_json`**, `cost_usd`, `request_hash` | resume & idempotensi |

### 3.5 Library reusable (FR-12)

| Tabel | Kunci | Kolom penting | Aturan |
|---|---|---|---|
| `pipeline_recipe` | `id` | `workspace_id`, `name`, `category_id`, `config_json` (model per task, parameter skill), `flow_json` (urutan langkah + skill), `is_builtin`, `use_count`, `last_used_at`, `version` | nama unik per workspace; **tanpa** key/media; arsip lewat `archived_at` |
| `script_library` | `id` | `workspace_id`, `name`, `category_id`, `language`, `status` ∈ active/archived, `content_md`, `content_json`, `ai_level`, `hook_formula`, `est_duration_s`, `word_count`, `tags_json`, `source_project_id`, `source_script_id`, `use_count`, `version`, `deleted_at` | nama unik per workspace; soft delete lalu purge |
| `script_library_version` | id + UNIQUE(`library_id`,`version`) | `content_json`, `content_hash`, `note` | riwayat; cascade saat item dihapus |
| `library_usage` | `id` | `item_type` ∈ recipe/script, `item_id`, `project_id`, `used_at` | jejak pemakaian untuk hitungan & audit |

Tautan: `project.recipe_id` → `pipeline_recipe(id) ON DELETE SET NULL` — menghapus resep **tidak** menghapus proyek yang pernah memakainya.

### 3.6 Paket berversi (FR-13)

| Tabel | Kunci | Kolom penting | Aturan |
|---|---|---|---|
| `pack` | `id` (`vendor/name`) | `kind` ∈ skill/recipe/playbook, `origin` ∈ bundled/remote/user | identitas paket lintas versi |
| `pack_version` | id + UNIQUE(`pack_id`,`version`) | `version` (semver), `channel`, `manifest_json`, `content_hash`, `confidence`, `effective_date`, `checked_date`, `revoked_at` | immutable setelah terpasang; revokasi ditandai |
| `pack_source` | autoincrement | `version_id`, `url`, `source_date`, `source_type`, `community_claim` | setiap klaim algoritma wajib punya sumber |
| `pack_install` | UNIQUE(`pack_id`) | `version`, `channel`, `is_pinned`, `auto_check` | satu versi aktif per paket per instalasi |
| `pack_fork` | `id` | `pack_id`, `base_version`, `dir_path` | fork lokal pengguna |
| `project_pack_lock` | PK(`project_id`,`pack_id`) | `version`, `content_hash` | menjaga hasil render reprodusibel |
| `pack_update_log` | autoincrement | `action` ∈ install/update/rollback/revoke/fork/uninstall | audit |

Catatan: `project_pack_lock.pack_id` **bukan** FK ke `pack`, supaya menghapus paket tidak menghapus catatan lock proyek (terbukti pada uji).

### 3.7 Loop adaptif (FR-14)

| Tabel | Kunci | Kolom penting | Aturan |
|---|---|---|---|
| `channel_account` | UNIQUE(`workspace_id`,`platform`,`handle`) | `metric_sources` (`api`/`csv`/`manual`) | akun per workspace |
| `experiment` | `id` | `variable`, `hypothesis`, `primary_metric`, `min_sample`, `status` (planned/running/insufficient_data/decided/abandoned), `decision_json` | satu variabel per eksperimen |
| `experiment_arm` | UNIQUE(`experiment_id`,`arm_key`) | `variant_id`, `pack_ref` | kontrol + 2–3 varian |
| `metric_import` | `id` | `source` ∈ api/csv/manual, `rows_imported`, `rows_skipped` | jejak impor, termasuk baris gagal |
| `video_metric` | `id` | `views`, `view_3s_rate`, `avg_pct_viewed`, `avg_watch_s`, `ctr`, `clicks`, `conversions`, **`unavailable_json`**, `source` | metrik tak dilaporkan dibiarkan NULL, tidak ditebak |
| `framework_evidence` | `id` | `scope_type` workspace/account, `signal`, `sample_n`, `alpha`, `confidence` | input bobot adaptif |
| `framework_revision` | `id` | `pack_id`, `from_version`, `to_version`, `change_json`, `evidence_json`, `status` proposed/approved/rejected/rolled_back | hanya usulan sampai disetujui |

### 3.8 Kategori 3D Explainer (FR-15)

| Perubahan | Kolom | Aturan |
|---|---|---|
| `video_category` | `script_template`, `scene_engine` (threejs/blender/both), `max_shot_seconds`, `check_profile` | `explainer3d` → `script_template='explain-chain'`, `check_profile='eng3d'`, `max_ai_level=1` |
| `fact_claim` (baru) | `claim`, `value`, `unit`, `source_url`, `source_date`, `source_type`, `status` (checked/doubtful/rejected) | satu-satunya izin angka di layar |
| `shot` | `time_binding_json` `{sentenceId,word,nth,offsetS,lowConfidence}`, `motion_spec_json`, `scene_engine`, `number_source` | larangan detik absolut (aplikasi) |
| `scene_file` | `check_status` (pending/pass/fail), `check_report_json`, `rendered_fps`, `render_cost_usd` | `fail` memblokir render |

### 3.9 Pemeriksaan requirement & persetujuan instalasi (FR-16)

| Tabel | Kunci | Kolom penting | Aturan |
|---|---|---|---|
| `requirement` | **PK(`id`,`platform`)** | `is_required`, `check_kind`, `check_spec_json`, `install_method`, `approx_size_mb`, `feature_gate` | satu ID bisa punya beberapa baris (RQ-01 per OS) |
| `install_check` | `id` | `install_id`, `gate` (installer/first_run), `requirement_id` (`'RQ-04@windows'`), `status` (ok/missing/outdated/failed/skipped/declined) | satu baris per pemeriksaan |
| `install_consent` | `id` | `requirement_id`, **`approved`** (0/1), `command_shown`, `source_url`, `size_mb` | bukti persetujuan; `install` menolak tanpa baris ini |
| `install_event` | autoincrement | `phase` (check/consent/install_dep/verify/copy_app/first_run/done/abort), `ok`, `message` | `copy_app` hanya muncul bila semua wajib `ok` |

Catatan desain: `requirement_id` disimpan sebagai string `'ID@platform'` agar tidak butuh FK komposit lintas dua kolom; integritas dijaga aplikasi + uji INS.

### 3.10 Biaya, musik, 3D/MCP, audit

| Tabel | Kunci | Kolom penting | Aturan |
|---|---|---|---|
| `cost_ledger` | `id` | `provider_id`, `model_id`, `task`, `unit`, `qty`, `price_snapshot`, `amount_usd`, `status` | append-only |
| `music_track` | `id` | `license_type` ∈ cml/royalty_free/owned/unknown, `commercial_ok` | `commercial_ok=0` memblokir TikTok (TT-05) |
| `scene_file` | `id` | **`shot_id`** (FK shot, NULL = scene bersama), `shot_index`, `engine` ∈ threejs/blender, `code_path`, `params_json` | scene = kode + parameter; `shot_id` memungkinkan laporan cacat per shot (FR-15.6) dan gerbang render per shot |
| `mcp_server` | `id` | `transport`, `command/url`, `requires_confirm`, `status` | health-check |
| `mcp_call_log` | `id` | `tool`, `args_json`, `ok`, `duration_ms` | jejak otomasi |
| `activity_log` | autoincrement | `entity_type`, `entity_id`, `action`, `actor`, `detail_json` | audit perubahan penting |

## 4. View

| View | Guna |
|---|---|
| `v_project_cost` | biaya terpakai vs `budget_limit` per proyek |
| `v_variant_readiness` | jumlah temuan `fail` + status checklist per varian |
| `v_project_script_gate` | skrip `approved` terakhir per proyek + `script_ok` (INV-01, dipakai UI & command) |
| `v_scene_blockers` | scene ber-`check_status != 'pass'` yang memblokir render (FR-15.5) |
| `v_project_render_gate` | **satu baris per proyek**: `script_ok`, `scene_blockers`, `compliance_fail_variants`, `can_render`. Gerbang render tunggal — UI dan command membaca baris yang sama |
| `v_ruleset_freshness` | umur ruleset per profil (`age_days`), `stale` bila > 180 hari (FR-08.1), jumlah rule aktif |

Mengapa `v_project_render_gate` ada: sebelumnya "boleh render atau tidak" harus
dihitung ulang di UI, di command, dan di uji — tiga tempat yang bisa berbeda.
Sekarang satu query; `render.start` menolak bila `can_render = 0`.

## 4.1 Trigger & objek pendukung

| Objek | Guna | Catatan |
|---|---|---|
| `trg_<tabel>_touch` (8 tabel) | menjaga `updated_at` saat UPDATE | tanpa ini kolom `updated_at` hanya hiasan |
| `seed_meta` | mencatat versi seed/ruleset/schema baseline | `schema_migrations` tetap untuk migrasi berurutan (DATABASE §7) |

Uji otomatis untuk semua objek di atas: `python3 db/tests/conformance.py`
(57 tabel, 6 view, trigger, view gate, cascade library, kelengkapan ruleset).

## 5. Invariant aplikasi (tidak bisa ditegakkan DB → wajib uji)

| ID | Invariant | Mengapa tidak di DB | Uji |
|---|---|---|---|
| INV-01 | `render_job.script_hash = script.approved_hash` saat job dimulai | butuh baca tabel lain + state | unit test guard |
| INV-02 | `project.ai_level = max(shot.ai_level)` dalam proyek | agregasi lintas baris | trigger aplikasi + test |
| INV-03 | Target Shopee ⇒ tidak ada `shot.ai_level=2` & tidak ada asset `has_watermark=1` | multi-tabel | test compliance |
| INV-04 | `render_unit.request_hash` unik per (job, shot, kind) untuk idempotensi | UNIQUE parsial tak cukup | unique index aplikasi |
| INV-05 | Script `approved` otomatis jadi `edited` saat `content_json` berubah | butuh hook aplikasi | test |
| INV-06 | Asset tidak dihapus bila ada `asset_usage` | FK hanya satu arah | test GC |
| INV-07 | `project_variant` wajib punya `compliance_check` status ≠ fail sebelum `status='ready'` | state machine | test |
| INV-08 | Script yang dipakai dari library selalu masuk proyek sebagai `status='edited'` (approval tidak diwarisi) | lintas tabel + aturan bisnis | test FR-12.4 |
| INV-09 | `script_library.content_json` = sumber kebenaran; `content_md` hanya turunan | tidak dapat ditegakkan DB | test sinkronisasi |
| INV-10 | Item library terhapus tidak muncul di pemilih, tetapi `library_usage` tetap ada sebagai jejak | soft delete | test FR-12.6 |

## 6. Indeks & performa

- `ix_project_stage`, `ix_shot_status`, `ix_render_job_state`, `ix_unit_job` → query papan & progress.
- `ix_asset_sha` + UNIQUE(`sha256`,`rel_path`) → dedupe O(log n).
- `ix_ledger_time`, `ix_ledger_project` → dashboard biaya.
- WAL + `synchronous=NORMAL`; besar DB diharapkan < 50 MB (aset di disk), sehingga tidak butuh sharding.

## 7. Migrasi

- File bernomor `001_init.sql`, `002_*.sql`; tabel `schema_migrations` mencatat.
- Aturan: **additive first** (kolom `NULL`-able, tabel baru), lalu backfill, baru `NOT NULL`.
- Rollback aplikasi tidak menghapus kolom; data lama disimpan sebagai `legacy_json`.
- Setiap migrasi wajib menyertakan uji di QA.md (migrasi dari DB versi sebelumnya).

## 8. Contoh query operasional

```sql
-- Proyek yang siap render (script approved, kepatuhan lolos)
SELECT p.id, p.title
FROM project p
JOIN script s ON s.project_id = p.id AND s.status = 'approved'
LEFT JOIN v_variant_readiness r ON r.project_id = p.id
WHERE p.pipeline_stage IN ('review','render')
  AND COALESCE(r.fail_count,0) = 0;

-- Biaya per model bulan ini
SELECT m.display_name, ROUND(SUM(l.amount_usd),4) AS usd, COUNT(*) AS calls
FROM cost_ledger l JOIN model m ON m.id = l.model_id
WHERE l.occurred_at >= strftime('%Y-%m-01T00:00:00Z','now') AND l.status='ok'
GROUP BY m.id ORDER BY usd DESC;

-- Temuan error terakhir per varian
SELECT f.rule_code, f.message, f.source_url
FROM compliance_finding f
JOIN compliance_check c ON c.id = f.check_id
WHERE c.variant_id = ? AND c.id = (SELECT id FROM compliance_check WHERE variant_id=? ORDER BY checked_at DESC LIMIT 1)
  AND f.severity='error';
```
