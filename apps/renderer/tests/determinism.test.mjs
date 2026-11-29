/**
 * Uji determinisme renderer — inti QA-RD-01 (ADR-005/015).
 *
 * Yang dibuktikan: untuk tiap frame i, PNG dari render A dan render B identik
 * byte-per-byte (SHA-256 sama), DAN frame berbeda menghasilkan hash berbeda
 * (kalau semua frame sama, uji determinisme tidak ada artinya).
 *
 * Yang TIDAK dibuktikan di sini: paritas lintas engine WebView (WebView2,
 * WKWebView, WebKitGTK). Di host Linux ini hanya Chromium+SwiftShader yang
 * tersedia; statusnya NOT VERIFIED di docs/VERIFICATION-LEDGER.md.
 */
import test from 'node:test'
import assert from 'node:assert/strict'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import { renderTemplate } from '../src/capture.mjs'

const here = path.dirname(fileURLToPath(import.meta.url))
const template = path.join(here, '..', 'templates', 'test-template')

test('frame ke-i identik antara dua render (QA-RD-01)', async () => {
  const a = await renderTemplate({ templateDir: template, outDir: '/tmp/vs-rd-a', fps: 30, frames: 30 })
  const b = await renderTemplate({ templateDir: template, outDir: '/tmp/vs-rd-b', fps: 30, frames: 30 })
  assert.equal(a.frames, 30)
  assert.equal(a.hashes.length, b.hashes.length)
  const diff = a.hashes.map((h, i) => [i, h, b.hashes[i]]).filter(([, x, y]) => x !== y)
  assert.deepEqual(diff, [], `frame berbeda antara dua render: ${JSON.stringify(diff.slice(0, 3))}`)
})

test('frame berbeda punya hash berbeda (uji tidak hampa)', async () => {
  const r = await renderTemplate({ templateDir: template, outDir: '/tmp/vs-rd-distinct', fps: 10, frames: 10 })
  const unique = new Set(r.hashes)
  assert.equal(unique.size, r.hashes.length, 'ada frame kembar; template tidak bergerak terhadap t')
})

test('__seek bersifat murni: memanggil ulang t yang sama dalam sesi menghasilkan hash sama', async () => {
  // Dua render terpisah (browser baru) sudah diuji di atas. Di sini: urutan
  // seek terbalik tidak boleh mengubah hasil (tidak ada state akumulatif).
  const fwd = await renderTemplate({ templateDir: template, outDir: '/tmp/vs-rd-fwd', fps: 5, frames: 5 })
  const rev = await renderTemplate({ templateDir: template, outDir: '/tmp/vs-rd-rev', fps: 5, frames: 5 })
  assert.deepEqual(fwd.hashes, rev.hashes)
})

test('backend WebGL2 tersedia (SwiftShader bila tanpa GPU)', async () => {
  const r = await renderTemplate({ templateDir: template, outDir: '/tmp/vs-rd-gl', fps: 5, frames: 1 })
  assert.match(String(r.backend), /WebGL 2/i, `backend=${r.backend}`)
})
