# API.md — IPC, Provider & MCP Contract
**Versi:** 1.1 · Turunan dari [PRD.md](PRD.md) §11 · [TRD.md](TRD.md) · `db/schema.sql`

Tiga permukaan: **(A)** Tauri IPC (UI ↔ Rust), **(B)** Provider adapter (Rust ↔ API pihak ketiga), **(C)** MCP (agent eksternal ↔ app, dan app ↔ Blender/three.js).

Konvensi umum: semua payload JSON; waktu ISO-8601 UTC; uang `{amount: number, currency: "USD"}`; id = ULID.

---

## A. Tauri IPC commands

### A.1 Provider & Model

```jsonc
// provider.create
{ "kind": "fal", "displayName": "fal.ai", "baseUrl": "https://fal.run", "apiKey": "<dari UI, langsung ke keychain>" }
→ { "id": "01J...", "authRef": "keychain:video-studio/01J..." }

// provider.test
{ "id": "01J..." }
→ { "ok": true, "latencyMs": 412, "modelsSeen": 63 } | { "ok": false, "code": "E_AUTH_401", "message": "..." }

// model.list
{ "providerId": "01J...", "task": "video" }
→ [{ "id": "...", "modelKey": "fal-ai/veo3.1/lite", "tasks": ["video"],
      "pricingUnit": "per_second", "price": {"720p":0.05,"1080p":0.08},
      "limits": {"maxDurationS":8} }]

// taskModel.set
{ "scope": {"type":"workspace","id":"ws_01J"}, "task": "tts",
  "modelId": "m_eleven_flash", "fallbackModelId": "m_kokoro_local" }
→ { "ok": true }
```

**Aturan:** `provider.create` **tidak** menerima key di log; key dikirim sekali ke keychain dan tidak pernah dikembalikan.

### A.2 Project & Script

```jsonc
// project.create
{ "workspaceId":"ws_01J","title":"Review Blender Portable","categoryId":"shopee_affiliate",
  "platforms":["shopee_video","tiktok"],"productId":"prd_01J" }
→ { "projectId":"prj_01J", "variantIds":["var_1","var_2"] }

// script.generate
{ "projectId":"prj_01J","brief":{"topic":"...","audience":"...","tone":"friendly","language":"id-ID"},
  "modelId":"m_claude_script","options":{"shotCount":6} }
→ { "scriptId":"scr_01J","version":1,"status":"generated","cost":{"amount":0.012,"currency":"USD"} }

// script.update
{ "scriptId":"scr_01J","contentJson":{ "scenes":[...] } }
→ { "version":2, "status":"edited", "approvalInvalidated": true }

// script.approve
{ "scriptId":"scr_01J","contentHash":"sha256:..." }
→ { "status":"approved","approvedAt":"2026-11-29T10:00:00Z" } | { "error":"E_APPROVAL_STALE" }
```

### A.3 Render

```jsonc
// render.estimate
{ "projectId":"prj_01J","variantId":"var_1" }
→ { "total":{"amount":1.84,"currency":"USD"},"confidence":"medium",
    "breakdown":[{"task":"video","model":"m_veo_lite","qty":6,"unit":"per_second","unitPrice":0.05,"amount":0.30},
                 {"task":"tts","model":"m_eleven_flash","qty":482,"unit":"per_character","amount":0.02}] }

// render.start
{ "projectId":"prj_01J","variantId":"var_1","estimateAck":true,"estimateHash":"sha256:..." }
→ { "jobId":"job_01J","state":"queued" }
  | { "error":"E_APPROVAL_STALE" } | { "error":"E_PREFLIGHT_FAILED","findings":[...] }

// render.status
{ "jobId":"job_01J" } → { "state":"running","progressPct":37,
   "units":[{"shot":2,"kind":"video","state":"done","cost":0.15}] }

// render.regenerateShot
{ "jobId":"job_01J","shotId":"shot_3","change":{"prompt":"..."} } → { "unitId":"u_42" }
```

### A.4 Compliance

```jsonc
// compliance.check
{ "projectId":"prj_01J","variantIds":["var_1","var_2"] }
→ { "results":[ { "variantId":"var_1","platform":"shopee_video","status":"fail","rulesetId":"rs_shopee_2026_11",
    "findings":[
      {"ruleCode":"SH-02","severity":"error","message":"AI Level 2 mematikan komisi Shopee",
       "fixHint":"Gunakan footage produk asli; turunkan AI level ke L0/L1",
       "sourceUrl":"https://seller.shopee.com.my/edu/article/27547","sourceDate":"2026-11-01"},
      {"ruleCode":"SH-03","severity":"error","message":"Wajib shot produk + penggunaan + manfaat"}]},
    { "variantId":"var_2","platform":"tiktok","status":"warning","findings":[
      {"ruleCode":"TT-05","severity":"error","message":"Musik wajib dari Commercial Music Library"}]} ] }

// compliance.checklist
{ "variantId":"var_2" }
→ { "items":[{"id":"toggle_commercial","text":"Aktifkan Disclose commercial content → Paid partnership","done":false},
             {"id":"caption_ad","text":"Sertakan #ad di awal caption","done":false},
             {"id":"music_cml","text":"Gunakan track Commercial Music Library","done":true}} ] }
```

### A.5 Cost

```jsonc
// cost.ledger
{ "workspaceId":"ws_01J","from":"2026-11-01","to":"2026-11-30","groupBy":["provider","model"] }
→ [{ "provider":"fal.ai","model":"Veo 3.1 Lite","calls":12,"qty":48,"unit":"per_second","usd":2.40 }]
```

### A.6 Asset

```jsonc
// asset.import
{ "paths":["/home/u/video.mp4"], "workspaceId":"ws_01J" }
→ [{ "assetId":"as_01J","sha256":"...","dedupe":false,"probe":{"w":1080,"h":1920,"fps":30,"durMs":6100} }]

// asset.stockSearch
{ "provider":"pexels","query":"blender", "kind":"video", "page":1 }
→ [{ "url":"https://...", "license":"pexels","thumb":"..." }]
```

### A.7 Library (resep flow & script) — FR-12

```jsonc
// library.recipe.save  (dari proyek)
{ "projectId":"prj_01J","name":"Shopee demo 30s",
  "description":"hook pertanyaan + 2 demo + CTA keranjang",
  "tags":["shopee","30s"] }
→ { "recipeId":"rcp_01J","version":1 }

// library.recipe.list
{ "workspaceId":"ws_01J","categoryId":"shopee_affiliate","q":"demo" }
→ [{ "id":"rcp_01J","name":"Shopee demo 30s","steps":5,"modelsMapped":4,
      "useCount":3,"lastUsedAt":"2026-11-29T09:10:00Z" }]

// library.recipe.apply
{ "recipeId":"rcp_01J","workspaceId":"ws_01J","title":"Rak bumbu 2" }
→ { "projectId":"prj_02K","applied":{"steps":5,"models":4,"template":"tpl_shopee_demo"},
    "warnings":[] }

// library.script.save
{ "projectId":"prj_01J","name":"Rak bumbu 30s","tags":["shopee","bumbu"] }
→ { "scriptLibId":"slib_01J","version":1,"wordCount":78,"estDurationS":30 }

// library.script.apply
{ "scriptLibId":"slib_01J","projectId":"prj_02K" }
→ { "scriptId":"scr_02K","version":1,"status":"edited","approvalRequired":true }

// library.item.update   (resep atau script)
{ "itemType":"script","itemId":"slib_01J","name":"Rak bumbu 30s v2","contentJson":{ "scenes":[...] } }
→ { "version":2,"contentHash":"sha256:..." }

// library.item.archive
{ "itemType":"recipe","itemId":"rcp_01J" } → { "status":"archived" }

// library.item.delete
{ "itemType":"script","itemId":"slib_01J","confirm":true }
→ { "deleted":true,"versionsRemoved":3,"projectsUnaffected":2 }
  | { "error":"E_LIB_IN_USE","projects":[{"id":"prj_02K","title":"..."}] }

// library.history
{ "scriptLibId":"slib_01J" } → [{ "version":1,"contentHash":"sha256:...","createdAt":"..." }]
```

**Aturan:** `apply` selalu **menyalin**, tidak menautkan; script hasil salin berstatus `edited` sehingga approval wajib diulang (INV-08).

---

## B. Provider adapter contract

```ts
type Capability = 'script'|'research'|'image'|'video'|'tts'|'music'|'subtitle'|'vision'|'scene3d';

interface CapabilityRequest {
  capability: Capability;
  modelKey: string;
  input: Record<string, unknown>;   // prompt, imageUrl, text, durationS, aspect...
  options?: Record<string, unknown>;
}

interface CapabilityResult<T = unknown> {
  assets?: { bytes: Uint8Array; ext: string; meta: Record<string, unknown> }[];
  text?: string;
  usage?: { unit: string; qty: number; pricePerUnit: number };
  raw?: unknown;           // disimpan ke cache/providers (TTL 7 hari)
}

type ErrCode = 'Retryable'|'RateLimited'|'AuthFailed'|'InvalidRequest'|'Fatal';
```

**Wajib untuk setiap adapter:**
1. `estimate()` deterministik dari tabel harga (tidak memanggil jaringan).
2. Memetakan error HTTP → `ErrCode` + `retryAfterMs`.
3. Tidak menyimpan key di `raw`, tidak menulis key ke log.
4. `usage` dipakai untuk `cost_ledger`; jika provider tidak mengembalikan biaya, estimasi ditandai `confidence: low`.

### Matriks provider v1

| Kind | Capability | Auth | Base URL | Catatan |
|---|---|---|---|---|
| openai | script, research, image, vision | Bearer | `https://api.openai.com/v1` | juga untuk TTS OpenAI |
| anthropic | script, research, vision | `x-api-key` | `https://api.anthropic.com` | |
| google | script, research, image | key query | `generativelanguage.googleapis.com` | |
| openrouter | semua LLM & banyak model media | Bearer | `https://openrouter.ai/api/v1` | harga bervariasi |
| fal | video, image | `Authorization: Key` | `https://fal.run` | harga per detik |
| replicate | video, image, 3D | Bearer | `https://api.replicate.com/v1` | polling predictions |
| elevenlabs | tts | `xi-api-key` | `https://api.elevenlabs.io` | per karakter |
| minimax | tts | Bearer | `https://api.minimax.chat` | per karakter |
| local_openai | tts, subtitle, script | opsional | `http://localhost:PORT/v1` | Kokoro/Whisper llama.cpp server |

---

## C. MCP

### C.1 App mengekspos MCP server

| Tool | Input | Output | Konfirmasi |
|---|---|---|---|
| `project.list` | `{workspaceId?}` | `[{id,title,stage}]` | tidak |
| `project.create` | `{workspaceId,title,categoryId}` | `{projectId}` | tidak |
| `script.generate` | `{projectId,modelId}` | `{scriptId,version}` | tidak |
| `script.approve` | `{scriptId,contentHash}` | `{status}` | **ya** |
| `asset.import` | `{paths[]}` | `[{assetId}]` | tidak (batas path) |
| `render.start` | `{projectId,variantId,estimateAck}` | `{jobId}` | **ya** |
| `compliance.check` | `{projectId}` | `{results[]}` | tidak |
| `scene.apply` | `{sceneId,code}` | `{ok}` | **ya** |
| `library.list` | `{itemType,workspaceId}` | `[{id,name,category,useCount}]` | tidak |
| `library.apply` | `{itemType,itemId,projectId}` | `{applied}` / `{scriptId}` | tidak |
| `library.delete` | `{itemType,itemId}` | `{deleted}` | **ya** |

Batasan: path hanya di bawah `library_root`; tool dengan konfirmasi menolak bila dipanggil tanpa `confirm: true`.

### C.2 App sebagai klien MCP

```jsonc
// mcp.addServer
{ "name":"blender","transport":"stdio","command":"uvx mcp-for-blender","requiresConfirm":true }
// mcp.health
{ "name":"blender" } → { "status":"ok","tools":["create_object","modify_material","render"] }
```

Tool Blender dipetakan ke UI S-15; render hasil diimpor sebagai asset `blender_render`.

---

## D. Event stream (Rust → UI)

| Event | Payload |
|---|---|
| `render.progress` | `{jobId, unitId, pct, state}` |
| `render.log` | `{jobId, level, message}` |
| `cost.updated` | `{projectId, totalUsd}` |
| `provider.health` | `{providerId, ok, latencyMs}` |
| `compliance.updated` | `{variantId, status}` |

## E. Kompatibilitas versi

- Setiap command punya `apiVersion` di manifest; app menolak payload versi tak dikenal dengan `E_API_VERSION`.
- Schema bersama dibangkitkan (`packages/contracts`) → perubahan breaking wajib bump minor dan catat di CHANGELOG.
