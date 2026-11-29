# ERD.md — Entity Relationship Diagram
**Versi:** 1.2 · Turunan dari [DATABASE.md](DATABASE.md) (DDL: `db/schema.sql`)

## 1. ERD inti (konfigurasi → produksi)

```mermaid
erDiagram
    WORKSPACE ||--o{ PROJECT : "memiliki"
    WORKSPACE ||--o{ PRODUCT : "katalog"
    WORKSPACE ||--o{ TASK_MODEL : "default model"
    WORKSPACE ||--o{ COST_LEDGER : "mencatat"

    PROVIDER ||--o{ MODEL : "menyediakan"
    PROVIDER ||--o| MODEL_CATALOG_META : "katalog"
    MODEL ||--o{ TASK_MODEL : "dipetakan"
    MODEL ||--o{ ASSET : "menghasilkan"
    MODEL ||--o{ RENDER_UNIT : "dipakai"

    VIDEO_CATEGORY ||--o{ PROJECT : "mengkategorikan"
    COMPLIANCE_PROFILE ||--o{ VIDEO_CATEGORY : "profil"
    COMPLIANCE_PROFILE ||--o{ COMPLIANCE_RULESET : "versi"
    COMPLIANCE_RULESET ||--o{ COMPLIANCE_RULE : "aturan"
    COMPLIANCE_RULESET ||--o{ COMPLIANCE_CHECK : "dipakai"

    PROJECT ||--o{ PROJECT_VARIANT : "varian platform"
    PROJECT ||--o{ BRIEF : "brief"
    PROJECT ||--o{ SCRIPT : "versi script"
    PROJECT ||--o{ SHOT : "shot list"
    PROJECT ||--o{ RENDER_JOB : "job render"
    PROJECT ||--o{ SCENE_FILE : "scene 3D"
    PROJECT ||--o{ COMPLIANCE_CHECK : "diperiksa"
    PROJECT }o--|| TEMPLATE : "memakai"
    PROJECT }o--o| PRODUCT : "affiliate"

    SCRIPT ||--o{ SHOT : "melahirkan"
    SHOT ||--o{ RENDER_UNIT : "unit"
    RENDER_JOB ||--o{ RENDER_UNIT : "terdiri"
    RENDER_JOB ||--o| ASSET : "output"

    PROJECT_VARIANT ||--o{ COMPLIANCE_CHECK : "evaluasi"
    PROJECT_VARIANT ||--o| POST_CHECKLIST : "checklist"
    PROJECT_VARIANT ||--o| ASSET : "final"

    COMPLIANCE_CHECK ||--o{ COMPLIANCE_FINDING : "temuan"

    ASSET ||--o{ ASSET_TAG : "tag"
    ASSET ||--o{ ASSET_USAGE : "dipakai"
    ASSET ||--o{ PRODUCT_ASSET : "foto produk"
    PRODUCT ||--o{ PRODUCT_ASSET : "aset produk"

    TEMPLATE ||--o{ PROJECT : "dipilih"
    MUSIC_TRACK }o--o| ASSET : "berkas"
    MCP_SERVER ||--o{ MCP_CALL_LOG : "log"
```

## 2. Kardinalitas penting & aturan penegakan

| Relasi | Kardinalitas | Ditegakkan | Catatan |
|---|---|---|---|
| workspace → project | 1:N | FK | hapus workspace = cascade proyek |
| provider → model | 1:N | FK + UNIQUE(provider, model_key) | model custom ikut provider |
| task_model → model | N:1 | FK RESTRICT | model tidak bisa dihapus bila masih dipetakan |
| project → script | 1:N (berversi) | UNIQUE(project, version) + view `v_project_script_gate` | hanya satu `approved` berlaku; view menyatukan hash & status |
| project → variant | 1:N | UNIQUE(project, platform, aspect) | satu varian per target |
| variant → compliance_check | 1:N | FK + view `v_variant_readiness` | evaluasi berulang, terbaru yang berlaku |
| project → scene_file | 1:N | FK | scene terikat ke proyek (bukan shot); `v_scene_blockers` menandai yang gagal |
| job → unit | 1:N | FK | unit per shot & jenis |
| asset → usage | 1:N polimorfik | FK + PK komposit | GC membaca tabel ini |
| project → product | N:1 opsional | FK SET NULL | hanya kategori affiliate wajib (aplikasi) |

## 3. Invariant yang tidak tampak di diagram

- `project.ai_level = max(shot.ai_level)` (INV-02) — dijaga command saat `shot` berubah; tidak ada view (agregasi lintas baris).
- `render_job.script_hash = script.approved_hash` (INV-01) — **dibaca lewat `v_project_script_gate`**, dipaksa `render.start`.
- Varian siap publikasi ⇔ `fail_count = 0` **dan** checklist selesai (INV-07) — `v_variant_readiness`.
- Boleh render ⇔ `v_project_render_gate.can_render = 1` (skrip + scene + kepatuhan dalam satu baris).
- Ruleset > 180 hari ⇒ `v_ruleset_freshness.stale = 1` (FR-08.1).

Ini perubahan penting: tiga invariant yang dulu hanya tersirat di dokumen kini
memiliki satu query yang bisa dipakai UI, command, dan uji — sehingga tidak bisa
berbeda pendapat.
- Kategori `shopee_affiliate` ⇒ `max_ai_level = 1` dan `required_shots ⊇ {product, usage, benefit}`.

## 4. Diagram state proyek & render

```mermaid
stateDiagram-v2
    [*] --> idea
    idea --> script: brief dibuat
    script --> assets: script approved
    script --> script: edit (approval batal)
    assets --> template: asset cukup + required shots
    template --> review: template diterapkan
    review --> render: preflight lolos (0 error)
    review --> script: revisi script
    render --> done: semua unit selesai
    render --> render: retry / resume
    render --> review: gagal permanen
    done --> archived
```

```mermaid
stateDiagram-v2
    state "script.status" as S {
      [*] --> draft
      draft --> generated: generate
      generated --> edited: edit manual
      edited --> approved: approve (hash)
      approved --> edited: perubahan konten
      edited --> rejected: reject
      rejected --> draft: regenerate
    }
    state "render_job.state" as R {
      [*] --> queued
      queued --> running
      running --> paused: pause / app ditutup
      paused --> running: resume
      running --> completed
      running --> failed: error permanen
      running --> cancelled
    }
    S: approved --> R: guard (approved_hash)
```
