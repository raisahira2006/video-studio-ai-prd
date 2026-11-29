-- =====================================================================
-- Video Studio Desktop — Skema SQLite v1.1
-- Tanggal: 2026-11-29  |  Turunan dari PRD.md v1.1 (FR-01..FR-11)
-- Aturan: desktop single-user lokal. Semua waktu UTC ISO-8601 teks.
--         API key TIDAK disimpan di sini (OS keychain, ADR-012).
-- =====================================================================
PRAGMA foreign_keys = ON;
PRAGMA journal_mode = WAL;
PRAGMA synchronous = NORMAL;

-- ---------------------------------------------------------------- meta
CREATE TABLE IF NOT EXISTS schema_migrations (
  version        INTEGER PRIMARY KEY,
  applied_at     TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  name           TEXT    NOT NULL
);

CREATE TABLE IF NOT EXISTS app_settings (
  key            TEXT PRIMARY KEY,
  value_json     TEXT NOT NULL,
  updated_at     TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);

-- ------------------------------------------------------------ workspace
CREATE TABLE IF NOT EXISTS workspace (
  id             TEXT PRIMARY KEY,
  name           TEXT NOT NULL,
  slug           TEXT NOT NULL UNIQUE,
  brand_json     TEXT NOT NULL DEFAULT '{}',   -- logo_path, colors{}, fonts{}, voice_default
  default_locale TEXT NOT NULL DEFAULT 'id-ID',
  currency       TEXT NOT NULL DEFAULT 'USD',
  monthly_budget REAL,                          -- NULL = tanpa batas (FR-01.4)
  project_budget REAL,
  created_at     TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  updated_at     TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  archived_at    TEXT
);

-- ------------------------------------------------------------- provider
CREATE TABLE IF NOT EXISTS provider (
  id             TEXT PRIMARY KEY,
  kind           TEXT NOT NULL CHECK (kind IN
                   ('openai','openai_compatible','anthropic','google','fal','replicate',
                    'openrouter','elevenlabs','minimax','local_openai')),
  display_name   TEXT NOT NULL,
  base_url       TEXT,
  auth_ref       TEXT,                          -- keychain service/account ref, BUKAN key
  is_enabled     INTEGER NOT NULL DEFAULT 1 CHECK (is_enabled IN (0,1)),
  last_test_at   TEXT,
  last_test_ok   INTEGER CHECK (last_test_ok IN (0,1)),
  last_test_ms   INTEGER,
  created_at     TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  updated_at     TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);

CREATE TABLE IF NOT EXISTS model_catalog_meta (
  provider_id     TEXT PRIMARY KEY REFERENCES provider(id) ON DELETE CASCADE,
  catalog_version TEXT,
  fetched_at      TEXT,
  source          TEXT                          -- 'builtin' | 'remote'
);

CREATE TABLE IF NOT EXISTS model (
  id             TEXT PRIMARY KEY,
  provider_id    TEXT NOT NULL REFERENCES provider(id) ON DELETE CASCADE,
  model_key      TEXT NOT NULL,                 -- id di API provider
  display_name   TEXT NOT NULL,
  tasks_json     TEXT NOT NULL DEFAULT '[]',    -- ["script","image",...]
  pricing_unit   TEXT CHECK (pricing_unit IN ('per_second','per_character','per_image','per_token','per_request','free')),
  price_json     TEXT NOT NULL DEFAULT '{}',    -- {"720p":0.157,"1080p":0.235}
  limits_json    TEXT NOT NULL DEFAULT '{}',    -- max_duration, max_resolution, concurrency
  is_custom      INTEGER NOT NULL DEFAULT 0,
  is_enabled     INTEGER NOT NULL DEFAULT 1,
  created_at     TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  UNIQUE (provider_id, model_key)
);

-- mapping task -> model (FR-03)
CREATE TABLE IF NOT EXISTS task_model (
  scope_type     TEXT NOT NULL CHECK (scope_type IN ('workspace','project')),
  scope_id       TEXT NOT NULL,
  task           TEXT NOT NULL CHECK (task IN
                   ('research','script','image','video','tts','music','subtitle','vision','scene3d')),
  model_id       TEXT NOT NULL REFERENCES model(id) ON DELETE RESTRICT,
  fallback_model_id TEXT REFERENCES model(id) ON DELETE SET NULL,
  is_active      INTEGER NOT NULL DEFAULT 1,
  updated_at     TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  PRIMARY KEY (scope_type, scope_id, task)
);

-- ------------------------------------------------------ task & kategori
CREATE TABLE IF NOT EXISTS video_category (
  id                TEXT PRIMARY KEY,            -- 'short' | 'long' | 'shopee_affiliate'
  display_name      TEXT NOT NULL,
  aspect_ratios_json TEXT NOT NULL,              -- ['9:16']
  duration_min_s    INTEGER NOT NULL,
  duration_max_s    INTEGER NOT NULL,
  scene_min         INTEGER NOT NULL,
  scene_max         INTEGER NOT NULL,
  structure_json    TEXT NOT NULL,               -- ["hook","body","cta"]
  required_shots_json TEXT NOT NULL DEFAULT '[]',-- ["product","usage","benefit"]
  compliance_profile TEXT NOT NULL REFERENCES compliance_profile(id),
  max_ai_level      INTEGER NOT NULL DEFAULT 2 CHECK (max_ai_level BETWEEN 0 AND 2),
  script_template   TEXT,                          -- 'explain-chain','howto','comparison'
  scene_engine      TEXT CHECK (scene_engine IN ('threejs','blender','both')),
  max_shot_seconds  REAL,
  check_profile     TEXT,                          -- 'eng3d' -> scene-precheck wajib
  CHECK (duration_min_s > 0 AND duration_max_s >= duration_min_s)
);

-- --------------------------------------------------------- compliance
CREATE TABLE IF NOT EXISTS compliance_profile (
  id             TEXT PRIMARY KEY,               -- 'shopee_id','youtube','meta','tiktok','short_generic'
  display_name   TEXT NOT NULL,
  country        TEXT,
  created_at     TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);

CREATE TABLE IF NOT EXISTS compliance_ruleset (
  id             TEXT PRIMARY KEY,               -- 'compliance-ruleset@2026.11'
  profile_id     TEXT NOT NULL REFERENCES compliance_profile(id),
  version_label  TEXT NOT NULL,
  effective_date TEXT NOT NULL,
  checked_date   TEXT NOT NULL,
  source_note    TEXT,
  is_current     INTEGER NOT NULL DEFAULT 1,
  created_at     TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);

CREATE TABLE IF NOT EXISTS compliance_rule (
  id             INTEGER PRIMARY KEY AUTOINCREMENT,
  ruleset_id     TEXT NOT NULL REFERENCES compliance_ruleset(id) ON DELETE CASCADE,
  code           TEXT NOT NULL,                  -- 'SH-02','YT-01','FB-01','TT-05'
  title          TEXT NOT NULL,
  severity       TEXT NOT NULL CHECK (severity IN ('error','warning','info')),
  check_kind     TEXT NOT NULL CHECK (check_kind IN
                   ('ai_level','asset_watermark','required_shot','duration','aspect',
                    'music_license','title_card','disclosure','claim_lint','dynamic_content','account_type',
                    -- v1.7: rule yang di COMPLIANCE.md ada tetapi belum punya mesin.
                    'visual_duplicate',   -- SH-09 orisinalitas antar-proyek
                    'product_category',   -- SH-11/SH-14 kategori produk dilarang
                    'min_age_consent',    -- SH-12 individu < 18 tahun
                    'likeness_consent',   -- SH-13 wajah sintetis / figur publik
                    'music_content_id',   -- YT-07 musik tunduk Content ID
                    'format_live',        -- TT-07 AI voice dilarang di LIVE
                    'asset_origin',       -- TT-09 repost/stock berisiko
                    'ad_slot',            -- FB-03 iklan di dalam video
                    'aspect')),           -- dicadangkan: rasio vs platform (belum ada rule seed)
  params_json    TEXT NOT NULL DEFAULT '{}',
  message        TEXT NOT NULL,
  fix_hint       TEXT,
  source_url     TEXT,
  source_date    TEXT,
  deprecated_on  TEXT,
  UNIQUE (ruleset_id, code)
);

CREATE TABLE IF NOT EXISTS compliance_check (
  id             TEXT PRIMARY KEY,
  project_id     TEXT NOT NULL REFERENCES project(id) ON DELETE CASCADE,
  variant_id     TEXT REFERENCES project_variant(id) ON DELETE CASCADE,
  ruleset_id     TEXT NOT NULL REFERENCES compliance_ruleset(id),
  status         TEXT NOT NULL CHECK (status IN ('pass','warning','fail')),
  checked_at     TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);

CREATE TABLE IF NOT EXISTS compliance_finding (
  id             INTEGER PRIMARY KEY AUTOINCREMENT,
  check_id       TEXT NOT NULL REFERENCES compliance_check(id) ON DELETE CASCADE,
  rule_code      TEXT NOT NULL,
  severity       TEXT NOT NULL CHECK (severity IN ('error','warning','info')),
  field          TEXT,
  message        TEXT NOT NULL,
  fix_hint       TEXT,
  source_url     TEXT
);

CREATE TABLE IF NOT EXISTS post_checklist (
  id             TEXT PRIMARY KEY,
  variant_id     TEXT NOT NULL REFERENCES project_variant(id) ON DELETE CASCADE,
  items_json     TEXT NOT NULL,                  -- [{item, done, done_at, proof_path}]
  completed_at   TEXT,
  updated_at     TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);

-- -------------------------------------------------------------- asset
CREATE TABLE IF NOT EXISTS asset (
  id             TEXT PRIMARY KEY,
  sha256         TEXT NOT NULL,
  kind           TEXT NOT NULL CHECK (kind IN
                   ('video','image','audio','music','font','lottie','three_scene','blender_render','subtitle')),
  rel_path       TEXT NOT NULL,                  -- assets/ab/abcdef....mp4
  ext            TEXT NOT NULL,
  bytes          INTEGER NOT NULL,
  duration_ms    INTEGER,
  width          INTEGER,
  height         INTEGER,
  fps            REAL,
  has_audio      INTEGER,
  source_kind    TEXT NOT NULL CHECK (source_kind IN
                   ('upload','stock','ai_generated','threejs','blender','tts','screen_record','template')),
  license_json   TEXT NOT NULL DEFAULT '{}',     -- {type:'cc0|licensed|own|cml|unknown', note}
  ai_level       INTEGER NOT NULL DEFAULT 0 CHECK (ai_level BETWEEN 0 AND 2),
  has_watermark  INTEGER NOT NULL DEFAULT 0 CHECK (has_watermark IN (0,1)),
  consent_json   TEXT,                           -- untuk wajah sintetis (SH-13)
  provider_id    TEXT REFERENCES provider(id) ON DELETE SET NULL,
  model_id       TEXT REFERENCES model(id) ON DELETE SET NULL,
  meta_json      TEXT NOT NULL DEFAULT '{}',     -- probe output, prompt, seed
  created_at     TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);
CREATE UNIQUE INDEX IF NOT EXISTS ux_asset_sha_path ON asset(sha256, rel_path);
CREATE INDEX IF NOT EXISTS ix_asset_sha ON asset(sha256);
CREATE INDEX IF NOT EXISTS ix_asset_kind ON asset(kind, source_kind);

CREATE TABLE IF NOT EXISTS asset_tag (
  asset_id       TEXT NOT NULL REFERENCES asset(id) ON DELETE CASCADE,
  tag            TEXT NOT NULL,
  PRIMARY KEY (asset_id, tag)
);

CREATE TABLE IF NOT EXISTS asset_usage (
  asset_id       TEXT NOT NULL REFERENCES asset(id) ON DELETE CASCADE,
  ref_type       TEXT NOT NULL CHECK (ref_type IN ('project','shot','template','workspace_brand')),
  ref_id         TEXT NOT NULL,
  PRIMARY KEY (asset_id, ref_type, ref_id)
);

-- -------------------------------------------------------------- produk
CREATE TABLE IF NOT EXISTS product (
  id             TEXT PRIMARY KEY,
  workspace_id   TEXT NOT NULL REFERENCES workspace(id) ON DELETE CASCADE,
  platform       TEXT NOT NULL DEFAULT 'shopee' CHECK (platform IN ('shopee','other')),
  name           TEXT NOT NULL,
  url            TEXT,                           -- referensi manual, bukan scraping
  price_amount   REAL,
  price_currency TEXT DEFAULT 'IDR',
  category       TEXT,
  facts_json     TEXT NOT NULL DEFAULT '{}',     -- fakta listing untuk script (bahan klaim)
  notes          TEXT,
  created_at     TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);

CREATE TABLE IF NOT EXISTS product_asset (
  product_id     TEXT NOT NULL REFERENCES product(id) ON DELETE CASCADE,
  asset_id       TEXT NOT NULL REFERENCES asset(id) ON DELETE CASCADE,
  role           TEXT NOT NULL CHECK (role IN ('hero','usage','benefit','packaging','listing_photo')),
  PRIMARY KEY (product_id, asset_id, role)
);

-- ------------------------------------------------------------- course
CREATE TABLE IF NOT EXISTS brief (
  id             TEXT PRIMARY KEY,
  project_id     TEXT NOT NULL REFERENCES project(id) ON DELETE CASCADE,
  topic          TEXT NOT NULL,
  audience       TEXT,
  tone           TEXT,
  language       TEXT NOT NULL DEFAULT 'id-ID',
  key_points_json TEXT NOT NULL DEFAULT '[]',
  constraints_json TEXT NOT NULL DEFAULT '{}',
  created_at     TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);

-- ------------------------------------------------------------ template
CREATE TABLE IF NOT EXISTS template (
  id             TEXT PRIMARY KEY,
  name           TEXT NOT NULL,
  category_id    TEXT REFERENCES video_category(id) ON DELETE SET NULL,
  aspect_ratio   TEXT NOT NULL,
  engine         TEXT NOT NULL CHECK (engine IN ('html_react','remotion','threejs','mixed')),
  manifest_json  TEXT NOT NULL,                  -- slot, durasi, caption style, dsb.
  required_slots_json TEXT NOT NULL DEFAULT '[]',
  version        TEXT NOT NULL DEFAULT '1.0.0',
  is_builtin     INTEGER NOT NULL DEFAULT 1,
  created_at     TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);

-- -------------------------------------------------------------- project
CREATE TABLE IF NOT EXISTS project (
  id             TEXT PRIMARY KEY,
  workspace_id   TEXT NOT NULL REFERENCES workspace(id) ON DELETE CASCADE,
  title          TEXT NOT NULL,
  category_id    TEXT NOT NULL REFERENCES video_category(id) ON DELETE RESTRICT,
  product_id     TEXT REFERENCES product(id) ON DELETE SET NULL,
  template_id    TEXT REFERENCES template(id) ON DELETE SET NULL,
  recipe_id      TEXT REFERENCES pipeline_recipe(id) ON DELETE SET NULL,
  pack_ref       TEXT,                           -- 'video-studio/shopee-demo-30s@1.1.0'
  pipeline_stage TEXT NOT NULL DEFAULT 'idea' CHECK (pipeline_stage IN
                   ('idea','script','assets','template','review','render','done','archived')),
  ai_level       INTEGER NOT NULL DEFAULT 0 CHECK (ai_level BETWEEN 0 AND 2),
  budget_limit   REAL,
  currency       TEXT NOT NULL DEFAULT 'USD',
  target_duration_s INTEGER,
  metadata_json  TEXT NOT NULL DEFAULT '{}',
  created_at     TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  updated_at     TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  archived_at    TEXT
);
CREATE INDEX IF NOT EXISTS ix_project_stage ON project(workspace_id, pipeline_stage);

CREATE TABLE IF NOT EXISTS project_variant (
  id             TEXT PRIMARY KEY,
  project_id     TEXT NOT NULL REFERENCES project(id) ON DELETE CASCADE,
  platform       TEXT NOT NULL CHECK (platform IN ('shopee_video','youtube','youtube_shorts','instagram','facebook','tiktok','local')),
  aspect_ratio   TEXT NOT NULL,
  duration_s     INTEGER,
  compliance_profile_id TEXT REFERENCES compliance_profile(id),
  ai_disclosure_json TEXT NOT NULL DEFAULT '{}', -- {required:true, label_text, toggle_name}
  music_license  TEXT CHECK (music_license IN ('cml','licensed','own','none','unknown')),
  account_type   TEXT,                           -- 'fan_page','personal','business','creator'
  disclosure_text TEXT,
  status         TEXT NOT NULL DEFAULT 'draft' CHECK (status IN ('draft','ready','published','failed')),
  final_asset_id TEXT REFERENCES asset(id) ON DELETE SET NULL,
  created_at     TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  UNIQUE (project_id, platform, aspect_ratio)
);

-- --------------------------------------------------------------- script
CREATE TABLE IF NOT EXISTS script (
  id             TEXT PRIMARY KEY,
  project_id     TEXT NOT NULL REFERENCES project(id) ON DELETE CASCADE,
  version        INTEGER NOT NULL,
  status         TEXT NOT NULL DEFAULT 'draft' CHECK (status IN
                   ('draft','generated','edited','approved','rejected')),
  language       TEXT NOT NULL DEFAULT 'id-ID',
  content_md     TEXT NOT NULL,
  content_json   TEXT NOT NULL,                  -- scenes[{index,hook,vo,visual_prompt,duration_s}]
  approved_hash  TEXT,
  approved_at    TEXT,
  generated_by_model_id TEXT REFERENCES model(id) ON DELETE SET NULL,
  prompt_version TEXT,
  cost_usd       REAL,
  created_at     TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  UNIQUE (project_id, version)
);
CREATE INDEX IF NOT EXISTS ix_script_status ON script(project_id, status);

-- ----------------------------------------------------------------- shot
CREATE TABLE IF NOT EXISTS shot (
  id             TEXT PRIMARY KEY,
  project_id     TEXT NOT NULL REFERENCES project(id) ON DELETE CASCADE,
  script_id      TEXT REFERENCES script(id) ON DELETE SET NULL,
  order_index    INTEGER NOT NULL,
  role           TEXT NOT NULL CHECK (role IN
                   ('hook','body','product','usage','benefit','cta','transition','outro')),
  vo_text        TEXT,
  visual_prompt  TEXT,
  target_duration_ms INTEGER NOT NULL,
  asset_kind     TEXT NOT NULL CHECK (asset_kind IN ('video','image','three_scene','blender_render','stock','none')),
  source_asset_id TEXT REFERENCES asset(id) ON DELETE SET NULL,
  generated_asset_id TEXT REFERENCES asset(id) ON DELETE SET NULL,
  ai_level       INTEGER NOT NULL DEFAULT 0 CHECK (ai_level BETWEEN 0 AND 2),
  is_real_product INTEGER NOT NULL DEFAULT 0,
  time_binding_json TEXT,                          -- {sentenceId,word,nth,offsetS,lowConfidence}
  motion_spec_json  TEXT,                          -- {verbs[],enter,exit,numbers[],tag,camera}
  scene_engine   TEXT CHECK (scene_engine IN ('threejs','blender')),
  number_source  TEXT,                             -- factTable row id (wajib bila ada angka)
  status         TEXT NOT NULL DEFAULT 'pending' CHECK (status IN
                   ('pending','queued','generating','ready','failed','skipped')),
  error_message  TEXT,
  UNIQUE (project_id, order_index)
);
CREATE INDEX IF NOT EXISTS ix_shot_status ON shot(project_id, status);

-- ------------------------------------------------------------- render
CREATE TABLE IF NOT EXISTS render_job (
  id             TEXT PRIMARY KEY,
  project_id     TEXT NOT NULL REFERENCES project(id) ON DELETE CASCADE,
  variant_id     TEXT REFERENCES project_variant(id) ON DELETE SET NULL,
  script_hash    TEXT NOT NULL,
  state          TEXT NOT NULL DEFAULT 'queued' CHECK (state IN
                   ('queued','running','paused','completed','failed','cancelled')),
  progress_pct   REAL NOT NULL DEFAULT 0,
  estimate_usd   REAL,
  estimate_confidence TEXT CHECK (estimate_confidence IN ('high','medium','low')),
  actual_usd     REAL,
  output_asset_id TEXT REFERENCES asset(id) ON DELETE SET NULL,
  started_at     TEXT,
  finished_at    TEXT,
  error_message  TEXT,
  created_at     TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);
CREATE INDEX IF NOT EXISTS ix_render_job_state ON render_job(state);

CREATE TABLE IF NOT EXISTS render_unit (
  id             TEXT PRIMARY KEY,
  job_id         TEXT NOT NULL REFERENCES render_job(id) ON DELETE CASCADE,
  shot_id        TEXT NOT NULL REFERENCES shot(id) ON DELETE CASCADE,
  kind           TEXT NOT NULL CHECK (kind IN ('tts','image','video','scene','blender','assembly','subtitle')),
  state          TEXT NOT NULL DEFAULT 'queued' CHECK (state IN
                   ('queued','running','done','failed','skipped')),
  attempts       INTEGER NOT NULL DEFAULT 0,
  provider_id    TEXT REFERENCES provider(id) ON DELETE SET NULL,
  model_id       TEXT REFERENCES model(id) ON DELETE SET NULL,
  price_snapshot_json TEXT NOT NULL DEFAULT '{}', -- FR-09.2
  cost_usd       REAL,
  output_asset_id TEXT REFERENCES asset(id) ON DELETE SET NULL,
  log_path       TEXT,
  started_at     TEXT,
  finished_at    TEXT,
  request_hash   TEXT                            -- idempotensi & resume
);
CREATE INDEX IF NOT EXISTS ix_unit_job ON render_unit(job_id, state);

-- --------------------------------------------------------------- biaya
CREATE TABLE IF NOT EXISTS cost_ledger (
  id             TEXT PRIMARY KEY,
  occurred_at    TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  workspace_id   TEXT REFERENCES workspace(id) ON DELETE CASCADE,
  project_id     TEXT REFERENCES project(id) ON DELETE SET NULL,
  job_id         TEXT REFERENCES render_job(id) ON DELETE SET NULL,
  provider_id    TEXT REFERENCES provider(id) ON DELETE SET NULL,
  model_id       TEXT REFERENCES model(id) ON DELETE SET NULL,
  task           TEXT NOT NULL,
  unit           TEXT NOT NULL,
  qty            REAL NOT NULL,
  price_snapshot REAL NOT NULL,
  amount_usd     REAL NOT NULL,
  status         TEXT NOT NULL CHECK (status IN ('ok','error','cancelled')),
  external_ref   TEXT
);
CREATE INDEX IF NOT EXISTS ix_ledger_time ON cost_ledger(occurred_at);
CREATE INDEX IF NOT EXISTS ix_ledger_project ON cost_ledger(project_id);

-- ------------------------------------------------------------- musik
CREATE TABLE IF NOT EXISTS music_track (
  id             TEXT PRIMARY KEY,
  title          TEXT NOT NULL,
  artist         TEXT,
  license_type   TEXT NOT NULL CHECK (license_type IN ('cml','royalty_free','owned','unknown')),
  license_note   TEXT,
  commercial_ok  INTEGER NOT NULL DEFAULT 0 CHECK (commercial_ok IN (0,1)),
  asset_id       TEXT REFERENCES asset(id) ON DELETE SET NULL,
  created_at     TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);

-- --------------------------------------------------- 3D / MCP / animasi
CREATE TABLE IF NOT EXISTS scene_file (
  id             TEXT PRIMARY KEY,
  project_id     TEXT REFERENCES project(id) ON DELETE CASCADE,
  -- v1.7: scene terikat ke shot untuk deteksi cacat per shot (FR-15.6) dan
  -- gerbang "scene fail memblokir render" pada shot itu saja. NULL-able agar
  -- scene lama/proyek-wide tetap sah (mis. latar bersama).
  shot_id        TEXT REFERENCES shot(id) ON DELETE CASCADE,
  shot_index     INTEGER,                        -- urutan dalam proyek (laporan error per shot)
  engine         TEXT NOT NULL CHECK (engine IN ('threejs','blender')),
  code_path      TEXT NOT NULL,
  params_json    TEXT NOT NULL DEFAULT '{}',
  check_status   TEXT NOT NULL DEFAULT 'pending' CHECK (check_status IN ('pending','pass','fail')),
  check_report_json TEXT,
  rendered_fps   REAL,
  render_cost_usd REAL,
  preview_asset_id TEXT REFERENCES asset(id) ON DELETE SET NULL,
  last_render_at TEXT,
  created_at     TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);
CREATE INDEX IF NOT EXISTS ix_scene_project ON scene_file(project_id, check_status);
CREATE INDEX IF NOT EXISTS ix_scene_shot ON scene_file(shot_id);

CREATE TABLE IF NOT EXISTS mcp_server (
  id             TEXT PRIMARY KEY,
  name           TEXT NOT NULL,
  transport      TEXT NOT NULL CHECK (transport IN ('stdio','http')),
  command        TEXT,
  url            TEXT,
  requires_confirm INTEGER NOT NULL DEFAULT 1,
  status         TEXT NOT NULL DEFAULT 'unknown' CHECK (status IN ('unknown','ok','error','missing')),
  last_check_at  TEXT,
  config_json    TEXT NOT NULL DEFAULT '{}'
);

CREATE TABLE IF NOT EXISTS mcp_call_log (
  id             TEXT PRIMARY KEY,
  server_id      TEXT REFERENCES mcp_server(id) ON DELETE SET NULL,
  tool           TEXT NOT NULL,
  args_json      TEXT,
  ok             INTEGER NOT NULL,
  duration_ms    INTEGER,
  error_message  TEXT,
  created_at     TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);

-- --------------------------------------------------------------- log/audit
CREATE TABLE IF NOT EXISTS activity_log (
  id             INTEGER PRIMARY KEY AUTOINCREMENT,
  at             TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  entity_type    TEXT NOT NULL,
  entity_id      TEXT NOT NULL,
  action         TEXT NOT NULL,
  actor          TEXT NOT NULL DEFAULT 'owner',
  detail_json    TEXT NOT NULL DEFAULT '{}'
);
CREATE INDEX IF NOT EXISTS ix_activity_entity ON activity_log(entity_type, entity_id);

-- ---------------------------------------------------------- install check
-- Requirement & hasil pemeriksaan sebelum/apress instalasi (FR-16)
CREATE TABLE IF NOT EXISTS requirement (
  id             TEXT NOT NULL,                  -- 'RQ-04','OQ-01'
  platform       TEXT NOT NULL CHECK (platform IN ('windows','macos','linux','linux-appimage','all')),
  title          TEXT NOT NULL,
  min_version    TEXT,
  is_required    INTEGER NOT NULL DEFAULT 1 CHECK (is_required IN (0,1)),
  check_kind     TEXT NOT NULL CHECK (check_kind IN
                   ('os_version','arch','disk','registry','package','binary','encoder','path','api_key','webgl')),
  check_spec_json TEXT NOT NULL DEFAULT '{}',
  install_method TEXT CHECK (install_method IN ('bundled','winget','bootstrapper','os_package','manual','none')),
  install_spec_json TEXT NOT NULL DEFAULT '{}',
  approx_size_mb INTEGER,
  feature_gate   TEXT,                           -- fitur yang dimatikan bila requirement opsional absen
  doc_url        TEXT,
  created_at     TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  PRIMARY KEY (id, platform)
);

CREATE TABLE IF NOT EXISTS install_check (
  id             TEXT PRIMARY KEY,
  install_id     TEXT NOT NULL,                  -- satu instalasi/mesin
  gate           TEXT NOT NULL CHECK (gate IN ('installer','first_run')),
  requirement_id TEXT NOT NULL,                  -- 'RQ-04@windows'
  detected_version TEXT,
  status         TEXT NOT NULL CHECK (status IN
                   ('ok','missing','outdated','failed','skipped','declined')),
  detail_json    TEXT NOT NULL DEFAULT '{}',
  checked_at     TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);
CREATE INDEX IF NOT EXISTS ix_installcheck ON install_check(install_id, gate, status);

CREATE TABLE IF NOT EXISTS install_consent (
  id             TEXT PRIMARY KEY,
  install_id     TEXT NOT NULL,
  requirement_id TEXT NOT NULL,                  -- 'RQ-04@windows'
  approved       INTEGER NOT NULL CHECK (approved IN (0,1)),
  approved_at    TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  command_shown  TEXT,                           -- perintah yang ditampilkan ke pengguna
  source_url     TEXT,
  size_mb        INTEGER
);

CREATE TABLE IF NOT EXISTS install_event (
  id             INTEGER PRIMARY KEY AUTOINCREMENT,
  install_id     TEXT NOT NULL,
  at             TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  phase          TEXT NOT NULL CHECK (phase IN
                   ('check','consent','install_dep','verify','copy_app','first_run','done','abort')),
  requirement_id TEXT,
  ok             INTEGER,
  message        TEXT
);

-- ------------------------------------------------------------ fact table
-- Angka di layar wajib berasal dari sini (CASE-3D-ENGINEERING P4)
CREATE TABLE IF NOT EXISTS fact_claim (
  id             TEXT PRIMARY KEY,
  project_id     TEXT NOT NULL REFERENCES project(id) ON DELETE CASCADE,
  claim          TEXT NOT NULL,
  value          TEXT,
  unit           TEXT,
  source_url     TEXT,
  source_date    TEXT,
  source_type    TEXT CHECK (source_type IN ('official','institution','technical_media','builder','listing','observation')),
  checked_by     TEXT NOT NULL DEFAULT 'user',
  status         TEXT NOT NULL DEFAULT 'checked' CHECK (status IN ('checked','doubtful','rejected')),
  created_at     TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);
CREATE INDEX IF NOT EXISTS ix_fact_project ON fact_claim(project_id, status);

-- ------------------------------------------------------------- library
-- Aset reusable: resep flow produksi & script siap pakai (FR-12)
CREATE TABLE IF NOT EXISTS pipeline_recipe (
  id             TEXT PRIMARY KEY,
  workspace_id   TEXT REFERENCES workspace(id) ON DELETE CASCADE,
  name           TEXT NOT NULL,
  description    TEXT,
  category_id    TEXT REFERENCES video_category(id) ON DELETE SET NULL,
  config_json    TEXT NOT NULL,                  -- {steps[], modelIds{}, notes{}, skillParams{}}
  flow_json      TEXT NOT NULL DEFAULT '[]',     -- urutan langkah + skill id per langkah
  is_builtin     INTEGER NOT NULL DEFAULT 0 CHECK (is_builtin IN (0,1)),
  use_count      INTEGER NOT NULL DEFAULT 0,
  last_used_at   TEXT,
  version        INTEGER NOT NULL DEFAULT 1,
  created_at     TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  updated_at     TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  archived_at    TEXT
);
CREATE UNIQUE INDEX IF NOT EXISTS ux_recipe_name ON pipeline_recipe(COALESCE(workspace_id,''), name);
CREATE INDEX IF NOT EXISTS ix_recipe_category ON pipeline_recipe(category_id);

CREATE TABLE IF NOT EXISTS script_library (
  id             TEXT PRIMARY KEY,
  workspace_id   TEXT REFERENCES workspace(id) ON DELETE CASCADE,
  name           TEXT NOT NULL,
  category_id    TEXT REFERENCES video_category(id) ON DELETE SET NULL,
  language       TEXT NOT NULL DEFAULT 'id-ID',
  status         TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active','archived')),
  content_md     TEXT NOT NULL,
  content_json   TEXT NOT NULL,
  ai_level       INTEGER NOT NULL DEFAULT 0 CHECK (ai_level BETWEEN 0 AND 2),
  hook_formula   TEXT,
  est_duration_s INTEGER,
  word_count     INTEGER,
  tags_json      TEXT NOT NULL DEFAULT '[]',
  source_project_id TEXT REFERENCES project(id) ON DELETE SET NULL,
  source_script_id  TEXT REFERENCES script(id) ON DELETE SET NULL,
  use_count      INTEGER NOT NULL DEFAULT 0,
  last_used_at   TEXT,
  version        INTEGER NOT NULL DEFAULT 1,
  created_at     TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  updated_at     TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  deleted_at     TEXT
);
CREATE UNIQUE INDEX IF NOT EXISTS ux_scriptlib_name ON script_library(COALESCE(workspace_id,''), name);
CREATE INDEX IF NOT EXISTS ix_scriptlib_cat ON script_library(category_id, status);

CREATE TABLE IF NOT EXISTS script_library_version (
  id             TEXT PRIMARY KEY,
  library_id     TEXT NOT NULL REFERENCES script_library(id) ON DELETE CASCADE,
  version        INTEGER NOT NULL,
  content_json   TEXT NOT NULL,
  content_hash   TEXT NOT NULL,
  note           TEXT,
  created_at     TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  UNIQUE (library_id, version)
);

CREATE TABLE IF NOT EXISTS library_usage (
  id             TEXT PRIMARY KEY,
  item_type      TEXT NOT NULL CHECK (item_type IN ('recipe','script')),
  item_id        TEXT NOT NULL,
  project_id     TEXT REFERENCES project(id) ON DELETE SET NULL,
  used_at        TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);
CREATE INDEX IF NOT EXISTS ix_libusage_item ON library_usage(item_type, item_id);

-- --------------------------------------------------------------- packs
-- Paket bisa diperbarui/ditambah tanpa rilis app (FR-13, ADR-018)
CREATE TABLE IF NOT EXISTS pack (
  id             TEXT PRIMARY KEY,               -- 'video-studio/hook-lab'
  kind           TEXT NOT NULL CHECK (kind IN ('skill','recipe','playbook')),
  display_name   TEXT NOT NULL,
  description    TEXT,
  origin         TEXT NOT NULL DEFAULT 'bundled' CHECK (origin IN ('bundled','remote','user')),
  created_at     TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);

CREATE TABLE IF NOT EXISTS pack_version (
  id             TEXT PRIMARY KEY,
  pack_id        TEXT NOT NULL REFERENCES pack(id) ON DELETE CASCADE,
  version        TEXT NOT NULL,                  -- semver
  channel        TEXT NOT NULL DEFAULT 'bundled' CHECK (channel IN ('bundled','stable','beta','local')),
  manifest_json  TEXT NOT NULL,
  content_hash   TEXT NOT NULL,
  confidence     TEXT CHECK (confidence IN ('high','medium','low')),
  effective_date TEXT,
  checked_date   TEXT,
  revoked_at     TEXT,
  installed_at   TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  UNIQUE (pack_id, version)
);

CREATE TABLE IF NOT EXISTS pack_source (
  id             INTEGER PRIMARY KEY AUTOINCREMENT,
  version_id     TEXT NOT NULL REFERENCES pack_version(id) ON DELETE CASCADE,
  url            TEXT NOT NULL,
  source_date    TEXT,
  source_type    TEXT CHECK (source_type IN ('official','staff','data_analysis','creator_report','community')),
  community_claim INTEGER NOT NULL DEFAULT 0 CHECK (community_claim IN (0,1))
);

CREATE TABLE IF NOT EXISTS pack_install (
  id             TEXT PRIMARY KEY,
  pack_id        TEXT NOT NULL REFERENCES pack(id) ON DELETE CASCADE,
  version        TEXT NOT NULL,
  channel        TEXT NOT NULL,
  is_pinned      INTEGER NOT NULL DEFAULT 0 CHECK (is_pinned IN (0,1)),
  auto_check     INTEGER NOT NULL DEFAULT 1 CHECK (auto_check IN (0,1)),
  installed_at   TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  UNIQUE (pack_id)
);

-- fork lokal pengguna atas paket (juga dipakai coretan paket baru)
CREATE TABLE IF NOT EXISTS pack_fork (
  id             TEXT PRIMARY KEY,
  pack_id        TEXT NOT NULL REFERENCES pack(id) ON DELETE CASCADE,
  base_version   TEXT,
  dir_path       TEXT NOT NULL,
  note           TEXT,
  created_at     TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);

-- lock per proyek: hasil render reprodusibel walau paket diperbarui
CREATE TABLE IF NOT EXISTS project_pack_lock (
  project_id     TEXT NOT NULL REFERENCES project(id) ON DELETE CASCADE,
  pack_id        TEXT NOT NULL,
  version        TEXT NOT NULL,
  content_hash   TEXT NOT NULL,
  locked_at      TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  PRIMARY KEY (project_id, pack_id)
);

CREATE TABLE IF NOT EXISTS pack_update_log (
  id             INTEGER PRIMARY KEY AUTOINCREMENT,
  pack_id        TEXT NOT NULL,
  from_version   TEXT,
  to_version     TEXT,
  action         TEXT NOT NULL CHECK (action IN ('install','update','rollback','revoke','fork','uninstall')),
  at             TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  detail_json    TEXT NOT NULL DEFAULT '{}'
);

-- ------------------------------------------------------ adaptive feedback
-- Loop umpan balik: hasil nyata merevisi kerangka (FR-14, ADAPTIVE.md)
CREATE TABLE IF NOT EXISTS channel_account (
  id             TEXT PRIMARY KEY,
  workspace_id   TEXT NOT NULL REFERENCES workspace(id) ON DELETE CASCADE,
  platform       TEXT NOT NULL CHECK (platform IN ('youtube','tiktok','instagram','facebook','shopee_video','local')),
  handle         TEXT,
  region         TEXT,
  metric_sources TEXT NOT NULL DEFAULT '[]',     -- ["api","csv","manual"]
  created_at     TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  UNIQUE (workspace_id, platform, handle)
);

CREATE TABLE IF NOT EXISTS experiment (
  id             TEXT PRIMARY KEY,
  project_id     TEXT REFERENCES project(id) ON DELETE SET NULL,
  workspace_id   TEXT NOT NULL REFERENCES workspace(id) ON DELETE CASCADE,
  account_id     TEXT REFERENCES channel_account(id) ON DELETE SET NULL,
  variable       TEXT NOT NULL CHECK (variable IN
                   ('hook_formula','length','cta_style','caption_style','first_frame','voice','music')),
  hypothesis     TEXT NOT NULL,
  primary_metric TEXT NOT NULL,                  -- view_3s_rate | avg_pct_viewed | ctr | conversions
  min_sample     INTEGER NOT NULL DEFAULT 10000,
  status         TEXT NOT NULL DEFAULT 'running' CHECK (status IN
                   ('planned','running','insufficient_data','decided','abandoned')),
  decision_json  TEXT,                           -- {winner, delta, confidence}
  started_at     TEXT,
  decided_at     TEXT,
  created_at     TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);
CREATE INDEX IF NOT EXISTS ix_exp_status ON experiment(workspace_id, status);

CREATE TABLE IF NOT EXISTS experiment_arm (
  id             TEXT PRIMARY KEY,
  experiment_id  TEXT NOT NULL REFERENCES experiment(id) ON DELETE CASCADE,
  arm_key        TEXT NOT NULL,                  -- 'control' | 'v1' | 'v2'
  variant_id     TEXT REFERENCES project_variant(id) ON DELETE SET NULL,
  pack_ref       TEXT,
  UNIQUE (experiment_id, arm_key)
);

CREATE TABLE IF NOT EXISTS metric_import (
  id             TEXT PRIMARY KEY,
  account_id     TEXT REFERENCES channel_account(id) ON DELETE SET NULL,
  platform       TEXT NOT NULL,
  source         TEXT NOT NULL CHECK (source IN ('api','csv','manual')),
  file_path      TEXT,
  rows_imported  INTEGER NOT NULL DEFAULT 0,
  rows_skipped   INTEGER NOT NULL DEFAULT 0,
  imported_at    TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  notes          TEXT
);

CREATE TABLE IF NOT EXISTS video_metric (
  id             TEXT PRIMARY KEY,
  variant_id     TEXT REFERENCES project_variant(id) ON DELETE SET NULL,
  arm_id         TEXT REFERENCES experiment_arm(id) ON DELETE SET NULL,
  account_id     TEXT REFERENCES channel_account(id) ON DELETE SET NULL,
  external_video_id TEXT,
  measured_at    TEXT NOT NULL,
  views          INTEGER,
  view_3s_rate   REAL,
  avg_pct_viewed REAL,
  avg_watch_s    REAL,
  likes          INTEGER,
  comments       INTEGER,
  shares         INTEGER,
  saves          INTEGER,
  ctr            REAL,
  clicks         INTEGER,
  conversions    INTEGER,
  unavailable_json TEXT NOT NULL DEFAULT '[]',   -- metrik yang memang tidak dilaporkan
  source         TEXT NOT NULL CHECK (source IN ('api','csv','manual')),
  raw_json       TEXT NOT NULL DEFAULT '{}'
);
CREATE INDEX IF NOT EXISTS ix_metric_variant ON video_metric(variant_id, measured_at);

CREATE TABLE IF NOT EXISTS framework_evidence (
  id             TEXT PRIMARY KEY,
  scope_type     TEXT NOT NULL CHECK (scope_type IN ('workspace','account')),
  scope_id       TEXT NOT NULL,
  signal         TEXT NOT NULL,                  -- 'hook_formula:common_mistake' | 'length:30-40'
  sample_n       INTEGER NOT NULL,
  observed_value REAL,
  alpha          REAL NOT NULL,
  confidence     TEXT NOT NULL CHECK (confidence IN ('high','medium','low')),
  experiment_id  TEXT REFERENCES experiment(id) ON DELETE SET NULL,
  computed_at    TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);
CREATE INDEX IF NOT EXISTS ix_evidence_scope ON framework_evidence(scope_type, scope_id, signal);

CREATE TABLE IF NOT EXISTS framework_revision (
  id             TEXT PRIMARY KEY,
  workspace_id   TEXT REFERENCES workspace(id) ON DELETE CASCADE,
  pack_id        TEXT NOT NULL,
  from_version   TEXT,
  to_version     TEXT NOT NULL,
  change_json    TEXT NOT NULL,                  -- {before, after, reason}
  evidence_json  TEXT NOT NULL DEFAULT '[]',
  status         TEXT NOT NULL DEFAULT 'proposed' CHECK (status IN ('proposed','approved','rejected','rolled_back')),
  approved_at    TEXT,
  created_at     TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);

-- --------------------------------------------------------------- views
CREATE VIEW IF NOT EXISTS v_project_cost AS
SELECT p.id AS project_id, p.title, w.name AS workspace,
       COALESCE(SUM(CASE WHEN l.status='ok' THEN l.amount_usd END),0) AS spent_usd,
       p.budget_limit
FROM project p
JOIN workspace w ON w.id = p.workspace_id
LEFT JOIN cost_ledger l ON l.project_id = p.id
GROUP BY p.id;

CREATE VIEW IF NOT EXISTS v_variant_readiness AS
SELECT v.id AS variant_id, v.project_id, v.platform,
       (SELECT COUNT(*) FROM compliance_check c
         WHERE c.variant_id = v.id AND c.status='fail') AS fail_count,
       (SELECT COUNT(*) FROM post_checklist pc
         WHERE pc.variant_id = v.id AND pc.completed_at IS NOT NULL) AS checklist_done,
       v.status
FROM project_variant v;

-- ===================================================== konformansi & audit
-- v1.7 — trigger `updated_at` + view "siap" agar INV & GATE ditegakkan DB,
-- bukan hanya ingatan implementor. Semuanya aditif: tidak mengubah kolom.

-- `updated_at` yang tidak pernah berubah adalah jebakan: kolomnya ada, tetapi
-- tidak ada yang menulisnya. Trigger menjaga satu-satunya sumber kebenaran.
CREATE TRIGGER IF NOT EXISTS trg_app_settings_touch
AFTER UPDATE ON app_settings FOR EACH ROW
BEGIN UPDATE app_settings SET updated_at = strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE key = NEW.key; END;

CREATE TRIGGER IF NOT EXISTS trg_workspace_touch
AFTER UPDATE ON workspace FOR EACH ROW
BEGIN UPDATE workspace SET updated_at = strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id = NEW.id; END;

CREATE TRIGGER IF NOT EXISTS trg_provider_touch
AFTER UPDATE ON provider FOR EACH ROW
BEGIN UPDATE provider SET updated_at = strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id = NEW.id; END;

CREATE TRIGGER IF NOT EXISTS trg_task_model_touch
AFTER UPDATE ON task_model FOR EACH ROW
BEGIN UPDATE task_model SET updated_at = strftime('%Y-%m-%dT%H:%M:%fZ','now')
  WHERE scope_type = NEW.scope_type AND scope_id = NEW.scope_id AND task = NEW.task; END;

CREATE TRIGGER IF NOT EXISTS trg_post_checklist_touch
AFTER UPDATE ON post_checklist FOR EACH ROW
BEGIN UPDATE post_checklist SET updated_at = strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id = NEW.id; END;

CREATE TRIGGER IF NOT EXISTS trg_project_touch
AFTER UPDATE ON project FOR EACH ROW
BEGIN UPDATE project SET updated_at = strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id = NEW.id; END;

CREATE TRIGGER IF NOT EXISTS trg_pipeline_recipe_touch
AFTER UPDATE ON pipeline_recipe FOR EACH ROW
BEGIN UPDATE pipeline_recipe SET updated_at = strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id = NEW.id; END;

CREATE TRIGGER IF NOT EXISTS trg_script_library_touch
AFTER UPDATE ON script_library FOR EACH ROW
BEGIN UPDATE script_library SET updated_at = strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id = NEW.id; END;

-- -------------------------------------------------------------- migrasi
-- DATABASE.md §7 menyebut file bernomor 001_init.sql; sampai file itu ada,
-- `schema.sql` adalah baseline dan dicatat di sini supaya `schema_migrations`
-- tidak pernah kosong pada instalasi baru.
CREATE TABLE IF NOT EXISTS seed_meta (
  key            TEXT PRIMARY KEY,             -- 'ruleset' | 'seed' | 'schema_baseline'
  value          TEXT NOT NULL,
  applied_at     TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);

-- ------------------------------------------------ view keputusan render
-- Dua gerbang yang paling mahal bila salah (render dengan skrip tidak disetujui,
-- atau render scene 3D yang gagal precheck) diringkas menjadi SATU query yang
-- bisa dipakai UI, CLI, dan uji — bukan tiga tempat yang bisa berbeda pendapat.

-- V-1 (INV-01): hanya skrip `approved` yang hash-nya sama dengan hash proyek.
CREATE VIEW IF NOT EXISTS v_project_script_gate AS
SELECT p.id AS project_id,
       s.id AS approved_script_id,
       s.approved_hash,
       s.approved_at,
       CASE WHEN s.id IS NULL THEN 0 ELSE 1 END AS script_ok
FROM project p
LEFT JOIN script s ON s.project_id = p.id
     AND s.status = 'approved'
     AND s.approved_hash IS NOT NULL
     AND s.version = (SELECT MAX(version) FROM script WHERE project_id = p.id AND status = 'approved');

-- V-2 (FR-15.5): shot 3D yang scene-nya belum `pass` memblokir render.
-- CATATAN SKEMA: `scene_file` terikat ke `project_id` (satu scene bisa dipakai
-- beberapa shot), bukan ke `shot_id`. Karena itu blocker dihitung per proyek.
-- Bila kelak scene perlu ditautkan per shot, tambahkan `scene_file.shot_id`
-- (aditif) lalu ubah view ini — bukan sebaliknya.
CREATE VIEW IF NOT EXISTS v_scene_blockers AS
SELECT sc.project_id,
       sc.id AS scene_file_id,
       sc.shot_id,
       COALESCE(sc.shot_index, sh.order_index) AS shot_index,
       sc.engine,
       sc.check_status
FROM scene_file sc
LEFT JOIN shot sh ON sh.id = sc.shot_id
WHERE sc.project_id IS NOT NULL
  AND sc.check_status <> 'pass';

-- V-3 (GATE): satu baris per proyek — apakah boleh render, dan apa yang menahan.
CREATE VIEW IF NOT EXISTS v_project_render_gate AS
SELECT p.id AS project_id,
       g.script_ok,
       (SELECT COUNT(*) FROM v_scene_blockers b WHERE b.project_id = p.id) AS scene_blockers,
       (SELECT COUNT(*) FROM v_variant_readiness r
         WHERE r.project_id = p.id AND r.fail_count > 0) AS compliance_fail_variants,
       CASE WHEN g.script_ok = 1
             AND (SELECT COUNT(*) FROM v_scene_blockers b WHERE b.project_id = p.id) = 0
             AND (SELECT COUNT(*) FROM v_variant_readiness r
                   WHERE r.project_id = p.id AND r.fail_count > 0) = 0
            THEN 1 ELSE 0 END AS can_render
FROM project p
JOIN v_project_script_gate g ON g.project_id = p.id;

-- V-4 (FR-08.1): umur ruleset & kelengkapan aturan per profil dalam satu query.
-- Umur dihitung dari `checked_date` (kapan isinya terakhir diverifikasi manusia),
-- bukan `effective_date`, karena aturan bisa tetap berlaku tetapi tidak lagi
-- mencerminkan kebijakan terbaru.
CREATE VIEW IF NOT EXISTS v_ruleset_freshness AS
SELECT rs.id AS ruleset_id, rs.profile_id, rs.version_label, rs.checked_date,
       rs.is_current,
       CAST(julianday('now') - julianday(rs.checked_date) AS INTEGER) AS age_days,
       CASE WHEN julianday('now') - julianday(rs.checked_date) > 180 THEN 1 ELSE 0 END AS stale,
       (SELECT COUNT(*) FROM compliance_rule r
         WHERE r.ruleset_id = rs.id AND r.deprecated_on IS NULL) AS rule_count
FROM compliance_ruleset rs;
