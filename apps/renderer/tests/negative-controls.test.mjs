/**
 * Negative control QA-RD-01: template yang melanggar kontrak (memakai
 * wall-clock) HARUS terdeteksi tidak deterministik. Tanpa uji ini, uji
 * determinisme bisa "lulus" hanya karena template memang statis.
 *
 * Fixture dibuat saat uji berjalan dari template asli, dengan satu substitusi
 * eksplisit — bukan berkas tersembunyi yang bisa tergerus.
 */
import test from 'node:test'
import assert from 'node:assert/strict'
import { mkdtemp, readFile, writeFile } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import { renderTemplate } from '../src/capture.mjs'

const here = path.dirname(fileURLToPath(import.meta.url))
const good = path.join(here, '..', 'templates', 'test-template', 'index.html')

async function fixture(mutate) {
  const dir = await mkdtemp(path.join(tmpdir(), 'vs-neg-'))
  const src = await readFile(good, 'utf8')
  const out = mutate(src)
  assert.notEqual(out, src, 'mutasi fixture tidak mengubah apa pun — uji jadi kosong')
  await writeFile(path.join(dir, 'index.html'), out)
  return dir
}

test('template memakai Date.now() terdeteksi tidak deterministik', async () => {
  const tpl = await fixture((s) =>
    s.replace('label.textContent = `t=${t.toFixed(3)}s`;', 'label.textContent = `t=${Date.now() % 1000}`;'),
  )
  const a = await renderTemplate({ templateDir: tpl, outDir: path.join(tpl, 'a'), fps: 10, frames: 10 })
  const b = await renderTemplate({ templateDir: tpl, outDir: path.join(tpl, 'b'), fps: 10, frames: 10 })
  const same = a.hashes.filter((h, i) => h === b.hashes[i]).length
  assert.ok(same < a.hashes.length, 'wall-clock tidak terdeteksi — uji determinisme tidak sah')
})

test('template dengan Math.random() tanpa seed terdeteksi', async () => {
  const tpl = await fixture((s) =>
    s.replace(
      'bar.style.width = (u * 100).toFixed(4) + \'%\';',
      'bar.style.width = (Math.random() * 100).toFixed(4) + \'%\';',
    ),
  )
  const a = await renderTemplate({ templateDir: tpl, outDir: path.join(tpl, 'a'), fps: 10, frames: 10 })
  const b = await renderTemplate({ templateDir: tpl, outDir: path.join(tpl, 'b'), fps: 10, frames: 10 })
  const same = a.hashes.filter((h, i) => h === b.hashes[i]).length
  assert.ok(same < a.hashes.length, 'RNG tanpa seed tidak terdeteksi')
})
