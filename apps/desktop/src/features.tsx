/**
 * Fitur S7: kanban + wizard alur proyek.
 *
 * Prinsip yang dijaga:
 * - **Tidak ada guard di UI.** Tombol "maju" menampilkan alasan dari server
 *   (`project_next_step`), bukan menebak sendiri. Dua UI (kanban & wizard) tidak
 *   bisa berbeda pendapat karena keduanya memanggil command yang sama.
 * - **Tidak ada path di UI.** Impor asset memakai dialog OS; root library
 *   diputuskan server.
 * - Error ditampilkan apa adanya (kode `E_...` dari media-core).
 */
import { useCallback, useEffect, useState } from 'react'
import { invoke } from '@tauri-apps/api/core'

export type KanbanCard = {
  projectId: string
  title: string
  stage: string
  categoryId: string
  updatedAt: string
}

export type NextStep = { done: boolean; to?: string; blockedBy?: string }

export type GenerateResult = {
  text: string
  modelId: string
  modelDisplayName: string
  latencyMs: number
  usage: unknown
}

/**
 * Ambil `topic` dari draf brief hasil AI. Draf bisa dua bentuk: JSON skema
 * (topic/audience/tone/keyPoints) seperti yang diminta prompt, atau teks bebas
 * bila model menjawab di luar skema. Keduanya diterima — pengguna tetap bisa
 * mengedit, dan yang disimpan hanya yang benar-benar terbaca.
 */
function briefTopic(draft: string): string {
  return briefField(draft, 'topic') ?? draft.trim().split('\n')[0]?.trim() ?? ''
}

function briefField(draft: string, key: string): string | null {
  try {
    const parsed: unknown = JSON.parse(draft.replace(/^```(?:json)?|```$/gm, '').trim())
    if (parsed && typeof parsed === 'object') {
      const v = (parsed as Record<string, unknown>)[key]
      if (typeof v === 'string') return v
    }
  } catch {
    /* bukan JSON: jatuh ke teks bebas */
  }
  return null
}

export type BriefView = {
  id: string
  projectId: string
  topic: string
  audience: string | null
  tone: string | null
  language: string
  keyPointsJson: string
}

/** `key_points_json` dari DB: array string, atau [] bila rusak. */
function briefKeyPoints(json: string): string[] {
  try {
    const v: unknown = JSON.parse(json)
    return Array.isArray(v) ? v.filter((x): x is string => typeof x === 'string') : []
  } catch {
    return []
  }
}

/**
 * Ubah draf naskah (JSON skema atau teks bebas) menjadi `content_json` yang
 * diterima server. Teks bebas jatuh ke bentuk `{hook, shots:[{vo}], cta}` supaya
 * pengguna yang menulis manual tidak kehilangan isinya — server tetap
 * memvalidasi bentuknya, jadi ini tidak melemahkan apa pun.
 */
function parseScriptDraft(draft: string): unknown {
  try {
    const parsed: unknown = JSON.parse(draft.replace(/^```(?:json)?|```$/gm, '').trim())
    if (parsed && typeof parsed === 'object' && !Array.isArray(parsed)) return parsed
  } catch {
    /* bukan JSON: diperlakukan sebagai teks */
  }
  const lines = draft
    .split('\n')
    .map((l) => l.trim())
    .filter(Boolean)
  const hook = lines[0] ?? ''
  const cta = lines.length > 1 ? (lines[lines.length - 1] ?? '') : ''
  const body = lines.slice(1, -1)
  return {
    hook,
    shots: body.length > 0 ? body.map((vo) => ({ vo })) : [{ vo: hook }],
    cta,
  }
}

export type ScriptView = {
  id: string
  version: number
  status: string
  contentJson: string
  approvedHash: string | null
}

const COLUMNS: { id: string; label: string }[] = [
  { id: 'idea', label: 'Ide' },
  { id: 'script', label: 'Script' },
  { id: 'assets', label: 'Asset' },
  { id: 'template', label: 'Template' },
  { id: 'review', label: 'Review' },
  { id: 'render', label: 'Render' },
  { id: 'done', label: 'Selesai' },
]

const STAGE_LABEL: Record<string, string> = Object.fromEntries(COLUMNS.map((c) => [c.id, c.label]))

function useAsync<T>(fn: () => Promise<T>, deps: unknown[]) {
  const [value, setValue] = useState<T | null>(null)
  const [error, setError] = useState<string | null>(null)
  const reload = useCallback(() => {
    setError(null)
    fn()
      .then(setValue)
      .catch((e: unknown) => setError(String(e)))
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, deps)
  useEffect(reload, [reload])
  return { value, error, reload }
}

export function Kanban({ workspaceId }: { workspaceId: string }) {
  const board = useAsync(() => invoke<KanbanCard[]>('project_board', { workspaceId }), [workspaceId])
  const [selected, setSelected] = useState<string | null>(null)
  const [busy, setBusy] = useState(false)

  const cards = board.value ?? []
  const byStage = (stage: string) => cards.filter((c) => c.stage === stage)

  async function advance(projectId: string) {
    setBusy(true)
    try {
      const next = await invoke<NextStep>('project_next_step', { projectId })
      if (next.done) return
      if (next.blockedBy) {
        // Alasan dari server ditampilkan; UI tidak menyimpulkan sendiri.
        window.alert(next.blockedBy)
        return
      }
      await invoke<string>('project_set_stage', { projectId, to: next.to })
      board.reload()
    } catch (e) {
      window.alert(String(e))
    } finally {
      setBusy(false)
    }
  }

  return (
    <section aria-labelledby="kanban-h">
      <h2 id="kanban-h">Papan proyek</h2>
      {board.error && (
        <p className="card warn" role="alert">
          {board.error}
        </p>
      )}
      <div className="board">
        {COLUMNS.map((col) => (
          <div key={col.id} className="column">
            <h3>
              {col.label} <span className="muted">({byStage(col.id).length})</span>
            </h3>
            {byStage(col.id).map((card) => (
              <article key={card.projectId} className="card project" onClick={() => setSelected(card.projectId)}>
                <strong>{card.title}</strong>
                <div className="muted small">
                  {card.categoryId} · {STAGE_LABEL[card.stage] ?? card.stage}
                </div>
                <button
                  type="button"
                  disabled={busy}
                  onClick={(e) => {
                    e.stopPropagation()
                    void advance(card.projectId)
                  }}
                >
                  Maju →
                </button>
              </article>
            ))}
          </div>
        ))}
      </div>
      {selected && (
        <Wizard projectId={selected} workspaceId={workspaceId} onChanged={board.reload} />
      )}
    </section>
  )
}

/** Wizard: mengikuti alur stage yang sama dengan kanban. */
export function Wizard({
  projectId,
  workspaceId,
  onChanged,
}: {
  projectId: string
  workspaceId: string
  onChanged: () => void
}) {
  const stage = useAsync(() => invoke<string>('project_stage', { projectId }), [projectId])
  const next = useAsync(() => invoke<NextStep>('project_next_step', { projectId }), [projectId])
  const script = useAsync(() => invoke<ScriptView | null>('script_latest', { projectId }), [projectId])
  const queueRows = useAsync(
    () => invoke<{ jobId: string; state: string; progressPct: number }[]>('render_queue_rows', { projectId }),
    [projectId],
  )
  const [topic, setTopic] = useState('')
  const [hook, setHook] = useState('')
  const [cta, setCta] = useState('')
  const [msg, setMsg] = useState<string | null>(null)

  // Alur Ide → generate → tinjau → edit → simpan.
  const [idea, setIdea] = useState('')
  const [category, setCategory] = useState('short')
  const [briefDraft, setBriefDraft] = useState('')
  const [genMeta, setGenMeta] = useState('')
  const [busy, setBusy] = useState(false)

  // Script: AI menyusun dari brief tersimpan, lalu pengguna meninjau.
  const [scriptDraft, setScriptDraft] = useState('')
  const [scriptMeta, setScriptMeta] = useState('')

  // Brief yang benar-benar ada di DB. Dimuat ulang server: sumber kebenaran
  // apakah tombol "susun naskah" boleh aktif.
  const brief = useAsync(
    () => invoke<BriefView | null>('brief_get', { projectId }),
    [projectId],
  )
  const briefSaved = brief.value ?? null

  const reloadAll = () => {
    stage.reload()
    next.reload()
    script.reload()
    queueRows.reload()
    brief.reload()
    onChanged()
  }

  async function run(fn: () => Promise<unknown>) {
    try {
      setMsg(null)
      await fn()
      reloadAll()
    } catch (e) {
      setMsg(String(e))
    }
  }

  /** Sama seperti `run`, tetapi menandai tombol sedang bekerja. */
  async function act(fn: () => Promise<void>, okMsg?: string) {
    setBusy(true)
    setMsg(null)
    try {
      await fn()
      if (okMsg) setMsg(okMsg)
      reloadAll()
    } catch (e) {
      setMsg(String(e))
    } finally {
      setBusy(false)
    }
  }

  return (
    <aside className="card wizard" aria-labelledby="wizard-h">
      <h2 id="wizard-h">Wizard · {projectId}</h2>
      <p>
        Tahap sekarang: <strong>{STAGE_LABEL[stage.value ?? ''] ?? stage.value}</strong>
      </p>
      {msg && (
        <p className="warn small" role="alert">
          {msg}
        </p>
      )}
      {next.value && !next.value.done && (
        <p className="small">
          Langkah berikutnya: <strong>{STAGE_LABEL[next.value.to ?? ''] ?? next.value.to}</strong>
          {next.value.blockedBy ? <span className="warn"> — {next.value.blockedBy}</span> : <span> — siap</span>}
        </p>
      )}

      <fieldset>
        <legend>Ide &amp; Brief</legend>
        {/*
          Alur yang dimaksud produk: tulis ide + jenis → AI menyusun brief →
          pengguna meninjau & mengedit → baru boleh lanjut. Sebelum ini, UI
          meminta topik yang sudah jadi, sehingga guard E_BRIEF_MISSING terasa
          seperti salah aplikasi padahal hanya urutannya yang terbalik.
        */}
        <textarea
          placeholder="Tulis ide videonya, mis. review sepatu lari lokal untuk pemula"
          rows={3}
          value={idea}
          onChange={(e) => setIdea(e.target.value)}
        />
        <div className="row">
          <select value={category} onChange={(e) => setCategory(e.target.value)}>
            <option value="short">Short (vertikal)</option>
            <option value="long">Long (horizontal)</option>
            <option value="shopee_affiliate">Affiliate produk</option>
          </select>
          <button
            type="button"
            disabled={busy || idea.trim().length < 8}
            onClick={() =>
              act(async () => {
                const r = await invoke<GenerateResult>('brief_generate', {
                  workspaceId,
                  idea: idea.trim(),
                  category,
                })
                setBriefDraft(r.text)
                setGenMeta(`Brief disusun ${r.modelDisplayName} · ${r.latencyMs} ms — tinjau sebelum simpan`)
              })
            }
          >
            {busy ? 'Menyusun…' : 'Susun brief dengan AI'}
          </button>
        </div>

        {briefDraft && (
          <>
            <p className="small muted">{genMeta}</p>
            <textarea
              rows={10}
              className="mono"
              value={briefDraft}
              onChange={(e) => setBriefDraft(e.target.value)}
              aria-label="Draf brief hasil AI — bisa diedit"
            />
            <div className="row">
              <button
                type="button"
                disabled={busy || !briefTopic(briefDraft)}
                onClick={() =>
                  act(
                    async () => {
                        await invoke('brief_save', {
                          input: {
                            id: `b-${projectId}`,
                            projectId,
                            topic: briefTopic(briefDraft),
                            audience: briefField(briefDraft, 'audience'),
                            tone: briefField(briefDraft, 'tone'),
                            language: 'id-ID',
                          },
                        })
                      },
                    'Brief disimpan. Sekarang bisa lanjut ke Script.',
                  )
                }
              >
                Simpan brief
              </button>
            </div>
          </>
        )}

        {briefSaved && !briefDraft && (
          <p className="small ok">
            Brief tersimpan: <strong>{briefSaved.topic}</strong>
            {briefSaved.audience && <span className="muted"> · {briefSaved.audience}</span>}
            {briefSaved.tone && <span className="muted"> · {briefSaved.tone}</span>}
          </p>
        )}

        {!briefDraft && (
          <p className="muted small">
            Belum ada draf baru. Susun dengan AI, atau tulis topik manual:
            <input
              placeholder="Topik ringkas"
              value={topic}
              onChange={(e) => setTopic(e.target.value)}
            />
            <button
              type="button"
              disabled={busy || !topic.trim()}
              onClick={() =>
                act(
                  async () => {
                    await invoke('brief_save', {
                      input: { id: `b-${projectId}`, projectId, topic },
                    })
                  },
                  'Brief disimpan.',
                )
              }
            >
              Simpan topik
            </button>
          </p>
        )}
      </fieldset>

      <fieldset>
        <legend>Script</legend>
        {/*
          Alur sama seperti brief: AI menyusun dari brief yang sudah disimpan,
          pengguna meninjau & mengedit, baru disimpan sebagai versi. Menyimpan
          konten baru selalu membuat versi baru (script_insert), sedangkan
          menyunting versi yang sama memakai script_update — keduanya dari
          server, UI tidak menebak nomor versi.
        */}
        {script.value ? (
          <p className="small">
            v{script.value.version} · {script.value.status}
            {script.value.approvedHash && <span className="muted mono"> · {script.value.approvedHash.slice(0, 12)}…</span>}
          </p>
        ) : (
          <p className="muted small">Belum ada script.</p>
        )}

        <div className="row">
          <button
            type="button"
            disabled={busy || !briefSaved}
            onClick={() =>
              act(async () => {
                if (!briefSaved) return
                const r = await invoke<GenerateResult>('script_generate', {
                  workspaceId,
                  topic: briefSaved.topic,
                  audience: briefSaved.audience,
                  tone: briefSaved.tone,
                  keyPoints: briefKeyPoints(briefSaved.keyPointsJson),
                })
                setScriptDraft(r.text)
                setScriptMeta(
                  `Naskah disusun ${r.modelDisplayName} · ${r.latencyMs} ms — tinjau sebelum simpan`,
                )
              })
            }
          >
            {busy ? 'Menyusun…' : 'Susun naskah dengan AI'}
          </button>
          {!briefSaved && <span className="muted small">Simpan brief dulu.</span>}
        </div>

        {scriptDraft ? (
          <>
            <p className="small muted">{scriptMeta}</p>
            <textarea
              rows={12}
              className="mono"
              value={scriptDraft}
              onChange={(e) => setScriptDraft(e.target.value)}
              aria-label="Draf naskah hasil AI — bisa diedit"
            />
            <div className="row">
              <button
                type="button"
                disabled={busy || !scriptDraft.trim()}
                onClick={() =>
                  act(
                    async () => {
                      // Simpan sebagai versi baru bila belum ada script, atau
                      // sebagai revisi versi terakhir bila sudah ada. Konten yang
                      // berubah otomatis menurunkan status approval (server yang
                      // memutuskan) — itu sebabnya tombol setujui harus ditekan
                      // lagi setelah edit.
                      const content = parseScriptDraft(scriptDraft)
                      if (script.value) {
                        await invoke('script_update', { projectId, content })
                      } else {
                        await invoke('script_insert', { projectId, content })
                      }
                    },
                    'Naskah tersimpan. Periksa, lalu setujui bila sudah pas.',
                  )
                }
              >
                Simpan naskah
              </button>
              <button
                type="button"
                disabled={busy || !scriptDraft.trim()}
                onClick={() => setScriptDraft('')}
              >
                Buang draf
              </button>
            </div>
          </>
        ) : (
          <>
            <input placeholder="Hook" value={hook} onChange={(e) => setHook(e.target.value)} />
            <input placeholder="CTA" value={cta} onChange={(e) => setCta(e.target.value)} />
            <button
              type="button"
              disabled={!hook.trim() || !cta.trim()}
              onClick={() =>
                run(() =>
                  invoke('script_insert', {
                    projectId,
                    content: { hook, shots: [{ vo: hook }], cta },
                  }),
                )
              }
            >
              Simpan script manual
            </button>
          </>
        )}

        <button type="button" disabled={busy} onClick={() => run(() => invoke('script_approve', { projectId }))}>
          Setujui script
        </button>
      </fieldset>

      <fieldset>
        <legend>Antrean render</legend>
        {(queueRows.value ?? []).length === 0 ? (
          <p className="muted small">Belum ada job.</p>
        ) : (
          <ul className="small">
            {queueRows.value!.map((r) => (
              <li key={r.jobId}>
                <span className="mono">{r.jobId.slice(0, 10)}</span> · {r.state} · {r.progressPct}%
              </li>
            ))}
          </ul>
        )}
      </fieldset>

      <LibraryPanel projectId={projectId} onApplied={reloadAll} />
      <ExportPanel projectId={projectId} />

      <button type="button" onClick={reloadAll}>
        Muat ulang
      </button>
    </aside>
  )
}

export function NewProject({ workspaceId, onCreated }: { workspaceId: string; onCreated: () => void }) {
  const [title, setTitle] = useState('')
  const [category, setCategory] = useState('short')
  const [err, setErr] = useState<string | null>(null)
  return (
    <form
      className="card"
      onSubmit={(e) => {
        e.preventDefault()
        const id = `p_${Date.now().toString(36)}`
        invoke('project_create', { input: { id, workspaceId, title, categoryId: category } })
          .then(() => {
            setTitle('')
            setErr(null)
            onCreated()
          })
          .catch((x: unknown) => setErr(String(x)))
      }}
    >
      <h2>Proyek baru</h2>
      <input placeholder="Judul" value={title} onChange={(e) => setTitle(e.target.value)} />
      <select value={category} onChange={(e) => setCategory(e.target.value)}>
        <option value="short">Short</option>
        <option value="shopee_affiliate">Shopee Affiliate</option>
        <option value="explainer3d">3D Explainer</option>
      </select>
      <button type="submit" disabled={!title.trim()}>
        Buat
      </button>
      {err && <p className="warn small">{err}</p>}
    </form>
  )
}

/** Library (LIB-08/09): cari & terapkan script dari library ke proyek. */
export function LibraryPanel({ projectId, onApplied }: { projectId: string; onApplied: () => void }) {
  const [q, setQ] = useState('')
  const [err, setErr] = useState<string | null>(null)
  const items = useAsync(
    () => invoke<{ id: string; name: string; wordCount: number; estDurationS: number; useCount: number }[]>(
      'library_scripts_search',
      { query: q || null, limit: 50 },
    ),
    [q],
  )

  return (
    <fieldset>
      <legend>Library script</legend>
      <input placeholder="Cari isi script…" value={q} onChange={(e) => setQ(e.target.value)} />
      {err && <p className="warn small">{err}</p>}
      <ul className="small">
        {(items.value ?? []).map((it) => (
          <li key={it.id}>
            <strong>{it.name}</strong>{' '}
            <span className="muted">
              {it.wordCount} kata · ~{it.estDurationS}s · dipakai {it.useCount}×
            </span>{' '}
            <button
              type="button"
              onClick={() =>
                invoke('library_apply_script', { libraryId: it.id, projectId })
                  .then(() => {
                    setErr(null)
                    onApplied()
                  })
                  .catch((e: unknown) => setErr(String(e)))
              }
            >
              Pakai
            </button>
          </li>
        ))}
      </ul>
      {(items.value ?? []).length === 0 && <p className="muted small">Belum ada script di library.</p>}
    </fieldset>
  )
}

/** Ekspor varian (EXP-01..04): rasio + disclosure; server memverifikasi hasil. */
export function ExportPanel({ projectId }: { projectId: string }) {
  const [ratios, setRatios] = useState<string[]>(['9:16'])
  const [platform, setPlatform] = useState('tiktok')
  const [disclosure, setDisclosure] = useState('')
  const [aiLevel, setAiLevel] = useState(0)
  const [out, setOut] = useState<string[] | null>(null)
  const [err, setErr] = useState<string | null>(null)

  const toggle = (r: string) =>
    setRatios((cur) => (cur.includes(r) ? cur.filter((x) => x !== r) : [...cur, r]))

  return (
    <fieldset>
      <legend>Ekspor varian</legend>
      <select value={platform} onChange={(e) => setPlatform(e.target.value)}>
        <option value="tiktok">TikTok</option>
        <option value="youtube_shorts">YouTube Shorts</option>
        <option value="instagram">Instagram</option>
        <option value="shopee_video">Shopee Video</option>
      </select>
      {['9:16', '1:1', '16:9'].map((r) => (
        <label key={r} className="small">
          <input type="checkbox" checked={ratios.includes(r)} onChange={() => toggle(r)} /> {r}
        </label>
      ))}
      <label className="small">
        AI Level{' '}
        <select value={aiLevel} onChange={(e) => setAiLevel(Number(e.target.value))}>
          <option value={0}>0 (tanpa AI)</option>
          <option value={1}>1</option>
          <option value={2}>2 (butuh label)</option>
        </select>
      </label>
      {aiLevel === 2 && (
        // Server menolak ekspor L2 tanpa disclosure; UI hanya meneruskan.
        <input placeholder="Teks label AI (wajib untuk L2)" value={disclosure} onChange={(e) => setDisclosure(e.target.value)} />
      )}
      <button
        type="button"
        disabled={ratios.length === 0}
        onClick={() =>
          invoke<string[]>('export_variants', {
            input: { projectId, platform, ratios, disclosure: disclosure || null, aiLevel },
          })
            .then((files) => {
              setErr(null)
              setOut(files)
            })
            .catch((e: unknown) => {
              setOut(null)
              setErr(String(e))
            })
        }
      >
        Ekspor
      </button>
      {err && <p className="warn small">{err}</p>}
      {out && (
        <ul className="small mono">
          {out.map((f) => (
            <li key={f}>{f}</li>
          ))}
        </ul>
      )}
    </fieldset>
  )
}
