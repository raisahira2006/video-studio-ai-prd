import { StrictMode, useEffect, useState } from 'react'
import { createRoot } from 'react-dom/client'
import { invoke } from '@tauri-apps/api/core'
import type { AppInfo as AppInfoT, DbStatusPayload } from '@videostudio/contracts'
import { appInfo, dbStatus, isTauri } from './ipc'
import './styles.css'
import { Kanban, NewProject } from './features'
import { ProviderSettings } from './settings'

/**
 * S0 juga menampilkan **status fondasi**: DB terbuka, versi skema, integrity.
 * Bukan fitur produk (slice S7 yang punya UI inti) — ini bukti bahwa shell,
 * IPC, dan SQLite bekerja di mesin pengguna, dan banner kesalahan yang
 * terlihat bila skema DB lebih baru dari aplikasi.
 */
function Foundation() {
  const [db, setDb] = useState<DbStatusPayload | null>(null)
  const [info, setInfo] = useState<AppInfoT | null>(null)
  const [error, setError] = useState<string | null>(null)

  useEffect(() => {
    if (!isTauri()) {
      setError('Berjalan di browser (vite dev). Jalankan lewat `npm run tauri dev` untuk melihat status database.')
      return
    }
    let alive = true
    Promise.all([dbStatus(), appInfo()])
      .then(([d, i]) => {
        if (!alive) return
        setDb(d)
        setInfo(i)
        // Penanda untuk smoke test proses: hanya ditulis setelah IPC
        // `app_db_status` + `app_info` benar-benar menjawab, sehingga keberadaan
        // berkas ini = bukti IPC end-to-end pada proses nyata (lihat
        // scripts/smoke-desktop.sh). Tidak ada data sensitif di dalamnya.
        if (isTauri()) {
          // `catch` sengaja menulis error ke konsol (bukan ditelan) agar smoke
          // test bisa membuktikan sebab kegagalan, bukan hanya ketiadaan marker.
          invoke('smoke_marker', {
            dbOk: d.ok,
            schemaVersion: d.ok ? d.status.schemaVersion : null,
            appVersion: i.version,
          }).catch((e: unknown) => console.error('smoke_marker failed:', String(e)))
        }
      })
      .catch((e: unknown) => alive && setError(e instanceof Error ? e.message : String(e)))
    return () => {
      alive = false
    }
  }, [])

  return (
    <main className="shell">
      <header>
        <h1>Video Studio</h1>
        <p className="muted">Fondasi · slice S0 · window kosong + SQLite siap</p>
      </header>

      {error && (
        <section className="card warn" role="alert">
          <strong>Jembatan tidak aktif</strong>
          <p>{error}</p>
        </section>
      )}

      {db && !db.ok && (
        <section className="card warn" role="alert">
          <strong>Database tidak bisa dibuka</strong>
          <p>{db.error}</p>
        </section>
      )}

      {db && db.ok && (
        <section className="card" aria-labelledby="db-h">
          <h2 id="db-h">Database</h2>
          <dl>
            <dt>Versi skema</dt>
            <dd>{db.status.schemaVersion} (aplikasi {db.status.appSchemaVersion})</dd>
            <dt>Tabel / view / trigger</dt>
            <dd>
              {db.status.tables} / {db.status.views} / {db.status.triggers}
            </dd>
            <dt>Integritas</dt>
            <dd>{db.status.integrityOk ? 'lulus' : 'GAGAL'}</dd>
            <dt>Journal</dt>
            <dd>{db.status.journalMode}</dd>
            <dt>Foreign keys</dt>
            <dd>{db.status.foreignKeys ? 'aktif' : 'MATI'}</dd>
            <dt>Fingerprint skema</dt>
            <dd className="mono">{db.status.schemaFingerprint ?? '(belum tercatat)'}</dd>
          </dl>
        </section>
      )}

      {db && db.ok && <Studio />}

      {info && (
        <footer className="muted mono">
          {info.name} {info.version} · Tauri {info.tauriVersion} · {info.platform}/{info.arch}
        </footer>
      )}
    </main>
  )
}

/**
 * Bagian produk (S7): workspace → papan proyek + proyek baru.
 *
 * Sengaja tidak menyimpan state bisnis di sini: semua guard & transisi ada di
 * server (`project_next_step` / `project_set_stage`). UI hanya menampilkan
 * alasan blokir yang dikirim server.
 */
function Studio() {
  // Tab utama. Pengaturan ada di sini karena tanpa key & model, tombol
  // generate di wizard hanya akan gagal dengan E_MODEL_NOT_SET.
  const [tab, setTab] = useState<'studio' | 'settings'>('studio')
  const [workspaces, setWorkspaces] = useState<{ id: string; name: string }[] | null>(null)
  const [error, setError] = useState<string | null>(null)
  const [ws, setWs] = useState<string | null>(null)
  const [tick, setTick] = useState(0)

  useEffect(() => {
    if (!isTauri()) return
    invoke<{ id: string; name: string }[]>('workspace_list')
      .then((rows) => {
        setWorkspaces(rows)
        // `noUncheckedIndexedAccess` aktif: elemen ke-0 bertipe mungkin-undefined.
        const first = rows[0]
        if (first && !ws) setWs(first.id)
      })
      .catch((e: unknown) => setError(String(e)))
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [tick])

  if (error) {
    return (
      <section className="card warn" role="alert">
        <strong>Fitur tidak dapat dimuat</strong>
        <p>{error}</p>
      </section>
    )
  }
  if (!workspaces) return <section className="card">Memuat workspace…</section>
  if (!ws) return <section className="card">Belum ada workspace.</section>

  return (
    <>
      <nav className="tabs" aria-label="Bagian aplikasi">
        <button
          type="button"
          className={tab === 'studio' ? 'tab on' : 'tab'}
          onClick={() => setTab('studio')}
        >
          Studio
        </button>
        <button
          type="button"
          className={tab === 'settings' ? 'tab on' : 'tab'}
          onClick={() => setTab('settings')}
        >
          Pengaturan
        </button>
      </nav>

      {tab === 'settings' ? (
        <ProviderSettings workspaceId={ws} />
      ) : (
        <section className="studio">
          <NewProject workspaceId={ws} onCreated={() => setTick((t) => t + 1)} />
          {/* key agar kanban memuat ulang saat proyek baru dibuat */}
          <Kanban key={`${ws}-${tick}`} workspaceId={ws} />
        </section>
      )}
    </>
  )
}

const root = document.getElementById('root')
if (!root) throw new Error('#root missing in index.html')
createRoot(root).render(
  <StrictMode>
    <Foundation />
  </StrictMode>,
)
