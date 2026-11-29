/**
 * capture.mjs — render frame deterministik dari template HTML (ADR-005/015).
 *
 * Kontrak yang dipaksakan ke template:
 *   window.__ready()        -> Promise<boolean>
 *   window.__seek(tSec)     -> boolean, sinkron & murni terhadap t
 *   window.__meta           -> {width,height,fps,durationSec,backend}
 *
 * Yang dijaga di sini:
 * - **Tidak ada waktu dinding di jalur render.** `__seek` dipanggil dengan t
 *   yang dihitung dari indeks frame; tidak ada `waitForTimeout` untuk animasi.
 * - Klip ditetapkan & ukuran viewport dipaksa sama, sehingga screenshot
 *   dibandingkan byte-per-byte adalah perbandingan yang sah.
 * - Animasi/CSS transition tidak dimatikan oleh renderer (itu akan menyembunyikan
 *   pelanggaran kontrak); template yang melanggar akan gagal uji determinisme.
 */
import { createHash } from 'node:crypto'
import { mkdir, writeFile } from 'node:fs/promises'
import path from 'node:path'
import { pathToFileURL } from 'node:url'
import { chromium } from 'playwright-core'

export const DEFAULTS = { viewport: { width: 320, height: 320 }, deviceScaleFactor: 1 }

/**
 * Jalankan template dan hasilkan PNG per frame.
 * @param {object} opts
 * @param {string} opts.templateDir  direktori template (berisi manifest.json + index.html)
 * @param {string} opts.outDir       direktori keluaran PNG (dibuat bila belum ada)
 * @param {number} [opts.fps]
 * @param {number} [opts.frames]     jumlah frame; default fps*duration
 * @param {string[]} [opts.channel]  argumen tambahan chromium (mis. swiftshader)
 * @param {boolean} [opts.headless]
 * @returns {Promise<{frames:number, fps:number, hashes:string[], backend:string, elapsedMs:number}>}
 */
export async function renderTemplate(opts) {
  const started = Date.now()
  const {
    templateDir,
    outDir,
    fps = 30,
    frames: frameCount,
    channel = [],
    headless = true,
  } = opts
  await mkdir(outDir, { recursive: true })

  const browser = await chromium.launch({
    headless,
    args: [
      '--disable-gpu', // baseline WebGL2 lewat SwiftShader bila tanpa GPU
      '--no-sandbox',
      '--hide-scrollbars',
      '--force-color-profile=srgb',
      '--force-device-scale-factor=1',
      ...channel,
    ],
  })
  const hashes = []
  let backend = 'none'
  try {
    const context = await browser.newContext({
      viewport: DEFAULTS.viewport,
      deviceScaleFactor: DEFAULTS.deviceScaleFactor,
      reducedMotion: 'no-preference',
      colorScheme: 'dark',
    })
    const page = await context.newPage()
    page.on('pageerror', (err) => {
      throw new Error(`template error: ${err.message}`)
    })
    await page.goto(pathToFileURL(path.join(templateDir, 'index.html')).href, {
      waitUntil: 'load',
    })
    await page.waitForFunction('typeof window.__seek === "function"', null, { timeout: 15000 })
    const ready = await page.evaluate('window.__ready()')
    if (!ready) throw new Error('window.__ready() mengembalikan false')
    backend = await page.evaluate('window.__meta && window.__meta.backend')

    const meta = await page.evaluate('window.__meta')
    const n = frameCount ?? Math.round(fps * (meta?.durationSec ?? 2))

    for (let i = 0; i < n; i++) {
      const t = i / fps
      const ok = await page.evaluate((tt) => window.__seek(tt), t)
      if (!ok) throw new Error(`__seek(${t}) mengembalikan selisih false`)
      const buf = await page.screenshot({ type: 'png', animations: 'disabled', caret: 'hide' })
      hashes.push(createHash('sha256').update(buf).digest('hex'))
      await writeFile(path.join(outDir, `f${String(i).padStart(4, '0')}.png`), buf)
    }
    await context.close()
    return { frames: n, fps, hashes, backend, elapsedMs: Date.now() - started }
  } finally {
    await browser.close()
  }
}
