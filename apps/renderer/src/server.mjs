/**
 * server.mjs — sidecar renderer (ADR-001/002: dijalankan Rust sebagai proses anak).
 *
 * Protokol: JSON per baris di stdin, JSON per baris di stdout. **Bukan** HTTP:
 * port di loopback tetap bisa diakses proses lain, sedangkan pipe hanya milik
 * induk. Semua path masukan divalidasi (tidak boleh keluar dari root template).
 *
 * Perintah:
 *   {"id":1,"cmd":"ping"}
 *   {"id":2,"cmd":"render","template":"test-template","fps":30,"frames":60,
 *    "outDir":"/tmp/x","swiftshader":true}
 *   {"id":3,"cmd":"shutdown"}
 *
 * Balasan selalu memuat `id` yang sama, plus `ok` dan salah satu `result`/`error`.
 */
import { createInterface } from 'node:readline'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import { renderTemplate } from './capture.mjs'

const here = path.dirname(fileURLToPath(import.meta.url))
const TEMPLATES_ROOT = path.resolve(here, '..', 'templates')
export const MAX_FRAMES = 30 * 60 * 5 // 5 menit @30fps — batas keras memori/disk

/** Validasi id template: hanya [a-z0-9-], tidak boleh traversal. */
export function resolveTemplate(templateId) {
  if (!/^[a-z0-9][a-z0-9-]{0,63}$/.test(String(templateId))) {
    throw new Error(`template id tidak valid: ${templateId}`)
  }
  const dir = path.resolve(TEMPLATES_ROOT, templateId)
  if (!dir.startsWith(TEMPLATES_ROOT + path.sep)) {
    throw new Error(`template di luar root: ${templateId}`)
  }
  return dir
}

export function validateRequest(req) {
  if (!req || typeof req !== 'object') throw new Error('request bukan objek')
  if (typeof req.id !== 'number') throw new Error('id wajib angka')
  switch (req.cmd) {
    case 'ping':
    case 'shutdown':
      return req
    case 'render': {
      resolveTemplate(req.template)
      const fps = Number(req.fps ?? 30)
      const frames = Number(req.frames ?? fps * 2)
      if (!Number.isInteger(fps) || fps < 1 || fps > 240) throw new Error(`fps tidak valid: ${req.fps}`)
      if (!Number.isInteger(frames) || frames < 1 || frames > MAX_FRAMES) {
        throw new Error(`frames tidak valid: ${req.frames}`)
      }
      if (typeof req.outDir !== 'string' || !path.isAbsolute(req.outDir)) {
        throw new Error('outDir wajib absolute path')
      }
      return { ...req, fps, frames }
    }
    default:
      throw new Error(`perintah tidak dikenal: ${req.cmd}`)
  }
}

export async function handle(req) {
  const r = validateRequest(req)
  if (r.cmd === 'ping') return { protocol: 1, node: process.version }
  if (r.cmd === 'render') {
    const res = await renderTemplate({
      templateDir: resolveTemplate(r.template),
      outDir: r.outDir,
      fps: r.fps,
      frames: r.frames,
    })
    return { frames: res.frames, fps: res.fps, backend: res.backend, hashes: res.hashes }
  }
  return null
}

async function main() {
  const rl = createInterface({ input: process.stdin, terminal: false })
  let queue = Promise.resolve()
  for await (const line of rl) {
    if (!line.trim()) continue
    queue = queue.then(async () => {
      let msg
      try {
        msg = JSON.parse(line)
      } catch {
        process.stdout.write(JSON.stringify({ id: null, ok: false, error: 'JSON tidak valid' }) + '\n')
        return
      }
      const id = typeof msg?.id === 'number' ? msg.id : null
      try {
        if (msg.cmd === 'shutdown') {
          process.stdout.write(JSON.stringify({ id, ok: true, result: { bye: true } }) + '\n')
          process.exit(0)
        }
        const result = await handle(msg)
        process.stdout.write(JSON.stringify({ id, ok: true, result }) + '\n')
      } catch (e) {
        process.stdout.write(JSON.stringify({ id, ok: false, error: String(e?.message ?? e) }) + '\n')
      }
    })
  }
  await queue
}

if (process.argv[1] && fileURLToPath(import.meta.url) === path.resolve(process.argv[1])) {
  await main()
}
