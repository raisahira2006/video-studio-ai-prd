/**
 * Pengaturan provider & model (BYOK).
 *
 * Kenapa ada: tanpa layar ini aplikasi tidak punya cara memasang API key atau
 * memilih model, sehingga AI tidak mungkin dipakai. Alurnya:
 *
 * 1. Pilih provider → tempel API key → Uji → tersimpan di keychain OS.
 * 2. Tambah model yang akan dipakai (atau pakai yang sudah ada di katalog).
 * 3. Tetapkan model per task (script, image, tts, …).
 *
 * Aturan yang dijaga:
 * - **Kunci tidak pernah ditampilkan kembali.** Setelah disimpan, UI hanya
 *   menunjukkan "tersimpan" — server tidak mengirim nilainya.
 * - **Kunci tidak disimpan di state React lebih lama dari satu klik.** Setelah
 *   simpan berhasil, field dikosongkan.
 * - Galat server (`E_KEY_MISSING`, dst.) ditampilkan apa adanya.
 */
import { useCallback, useEffect, useState } from 'react'
import { invoke } from '@tauri-apps/api/core'

export type ProviderView = {
  id: string
  kind: string
  displayName: string
  baseUrl: string | null
  isEnabled: boolean
  secretConfigured: boolean
  lastTestOk: boolean | null
  lastTestMs: number | null
}

export type ModelView = {
  id: string
  providerId: string
  providerName: string
  modelKey: string
  displayName: string
  tasks: string[]
  isEnabled: boolean
}

export type TaskBinding = {
  task: string
  modelId: string | null
  modelDisplayName: string | null
}

export type TestResult = { ok: boolean; status: number; latencyMs: number; detail: string }

const TASK_LABEL: Record<string, string> = {
  research: 'Riset & brief',
  script: 'Naskah',
  image: 'Gambar',
  video: 'Video',
  tts: 'Suara',
  subtitle: 'Subtitle',
}

function useLoad<T>(fn: () => Promise<T>, deps: unknown[]) {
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

export function ProviderSettings({ workspaceId }: { workspaceId: string }) {
  const providers = useLoad(() => invoke<ProviderView[]>('provider_list'), [])
  const models = useLoad(() => invoke<ModelView[]>('model_list', { task: null }), [])
  const bindings = useLoad(
    () => invoke<TaskBinding[]>('task_model_list', { workspaceId }),
    [workspaceId],
  )

  const [picked, setPicked] = useState<string | null>(null)
  const [keyDraft, setKeyDraft] = useState('')
  const [msg, setMsg] = useState<string | null>(null)
  const [busy, setBusy] = useState(false)

  // Form model kustom
  const [newModelKey, setNewModelKey] = useState('')
  const [newModelName, setNewModelName] = useState('')

  const reloadAll = () => {
    providers.reload()
    models.reload()
    bindings.reload()
  }

  async function act(fn: () => Promise<unknown>, okMsg?: string) {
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

  if (providers.error) {
    return (
      <section className="card warn" role="alert">
        <strong>Pengaturan tidak dapat dimuat</strong>
        <p>{providers.error}</p>
      </section>
    )
  }
  if (!providers.value) return <section className="card">Memuat provider…</section>

  const active = providers.value.find((p) => p.id === picked) ?? null

  return (
    <section className="settings">
      <h2>Pengaturan · Provider &amp; Model</h2>
      <p className="muted small">
        Kunci API disimpan di keychain sistem, bukan di database. Kunci tidak pernah dikirim balik
        ke layar ini setelah tersimpan.
      </p>

      {msg && (
        <p className="warn small" role="alert">
          {msg}
        </p>
      )}

      <div className="settings-grid">
        <div className="card">
          <h3>Provider</h3>
          <ul className="plain">
            {providers.value.map((p) => (
              <li key={p.id}>
                <button
                  type="button"
                  className={p.id === picked ? 'chip on' : 'chip'}
                  onClick={() => {
                    setPicked(p.id)
                    setKeyDraft('')
                    setMsg(null)
                  }}
                >
                  {p.displayName}
                </button>{' '}
                <span className={p.secretConfigured ? 'small ok' : 'small muted'}>
                  {p.secretConfigured ? 'kunci tersimpan' : 'belum ada kunci'}
                </span>
                {p.lastTestOk === true && <span className="small ok"> · uji lolos</span>}
                {p.lastTestOk === false && <span className="small warn"> · uji gagal</span>}
              </li>
            ))}
          </ul>

          {active && (
            <div className="provider-form">
              <p className="small">
                <strong>{active.displayName}</strong> · jenis <span className="mono">{active.kind}</span>
              </p>
              <p className="small muted mono">{active.baseUrl ?? '(base URL bawaan)'}</p>
              <label className="small">
                API key
                <input
                  type="password"
                  autoComplete="off"
                  placeholder={active.secretConfigured ? 'tersimpan — isi untuk mengganti' : 'tempel kunci di sini'}
                  value={keyDraft}
                  onChange={(e) => setKeyDraft(e.target.value)}
                />
              </label>
              <div className="row">
                <button
                  type="button"
                  disabled={busy || keyDraft.trim().length < 8}
                  onClick={() =>
                    act(async () => {
                      await invoke('provider_set_key', {
                        providerId: active.id,
                        apiKey: keyDraft.trim(),
                      })
                      // Kunci tidak disimpan di state setelah berhasil.
                      setKeyDraft('')
                    }, 'Kunci tersimpan di keychain.')
                  }
                >
                  Simpan kunci
                </button>
                <button
                  type="button"
                  disabled={busy || !active.secretConfigured}
                  onClick={() =>
                    act(async () => {
                      const r = await invoke<TestResult>('provider_test', {
                        providerId: active.id,
                      })
                      setMsg(
                        r.ok
                          ? `Uji berhasil · ${r.latencyMs} ms`
                          : `Uji gagal · ${r.detail} (status ${r.status})`,
                      )
                    })
                  }
                >
                  Uji kunci
                </button>
                <button
                  type="button"
                  disabled={busy || !active.secretConfigured}
                  onClick={() =>
                    act(
                      () => invoke('provider_clear_key', { providerId: active.id }),
                      'Kunci dihapus.',
                    )
                  }
                >
                  Hapus kunci
                </button>
              </div>
            </div>
          )}
        </div>

        <div className="card">
          <h3>Model</h3>
          {!models.value ? (
            <p className="muted small">Memuat model…</p>
          ) : models.value.length === 0 ? (
            <p className="muted small">Belum ada model. Tambahkan di bawah.</p>
          ) : (
            <ul className="plain">
              {models.value.map((m) => (
                <li key={m.id} className="small">
                  <span className="mono">{m.modelKey}</span> · {m.providerName} ·{' '}
                  <span className="muted">{m.tasks.join(', ') || 'tanpa task'}</span>
                </li>
              ))}
            </ul>
          )}

          <fieldset>
            <legend>Tambah model</legend>
            <select value={picked ?? ''} onChange={(e) => setPicked(e.target.value)}>
              <option value="">— pilih provider —</option>
              {providers.value.map((p) => (
                <option key={p.id} value={p.id}>
                  {p.displayName}
                </option>
              ))}
            </select>
            <input
              placeholder="model key, mis. gpt-4o-mini"
              value={newModelKey}
              onChange={(e) => setNewModelKey(e.target.value)}
            />
            <input
              placeholder="nama tampilan"
              value={newModelName}
              onChange={(e) => setNewModelName(e.target.value)}
            />
            <button
              type="button"
              disabled={busy || !picked || !newModelKey.trim() || !newModelName.trim()}
              onClick={() =>
                act(async () => {
                  await invoke('model_add', {
                    providerId: picked,
                    modelKey: newModelKey.trim(),
                    displayName: newModelName.trim(),
                    tasks: ['script'],
                  })
                  setNewModelKey('')
                  setNewModelName('')
                }, 'Model ditambahkan.')
              }
            >
              Tambah
            </button>
          </fieldset>
        </div>

        <div className="card">
          <h3>Model per task</h3>
          <p className="muted small">
            Task yang belum punya model akan menolak generate dengan{' '}
            <span className="mono">E_MODEL_NOT_SET</span>.
          </p>
          <ul className="plain">
            {(bindings.value ?? []).map((b) => (
              <li key={b.task} className="small">
                <label>
                  {TASK_LABEL[b.task] ?? b.task}
                  <select
                    value={b.modelId ?? ''}
                    onChange={(e) =>
                      act(
                        () =>
                          invoke('task_model_set', {
                            workspaceId,
                            task: b.task,
                            modelId: e.target.value,
                          }),
                        'Model task disimpan.',
                      )
                    }
                  >
                    <option value="">— belum diatur —</option>
                    {(models.value ?? []).map((m) => (
                      <option key={m.id} value={m.id}>
                        {m.displayName} · {m.providerName}
                      </option>
                    ))}
                  </select>
                </label>
              </li>
            ))}
          </ul>
        </div>
      </div>
    </section>
  )
}
