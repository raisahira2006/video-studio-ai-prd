// Uji DOM di webview sungguhan lewat protokol WebDriver (W3C).
//
// Dipakai oleh scripts/ui-webview.sh. Tidak memakai Chromium/CDP: ini
// WebKitWebDriver, yaitu engine yang sama dengan Tauri di Linux.
//
// Yang diperiksa (dan mengapa):
//  1. Halaman dirender dan **bukan** layar error. Mode non-Tauri harus
//     menghasilkan pesan yang jelas ("Jalankan lewat tauri dev"), bukan
//     halaman kosong atau promise menggantung.
//  2. Tidak ada exception JS yang tak tertangani selama pemuatan.
//  3. Konten S0 (status database) ada di DOM — bukti React benar-benar
//     memasang komponen.
//  4. Struktur fitur (studio/kanban) tidak dirender di luar Tauri, karena
//     datanya butuh IPC. Ini mengunci perilaku "fail closed" UI.
//
// Argumen: <webdriver-url> <app-url>

const [, , driverBase, appUrl] = process.argv
if (!driverBase || !appUrl) {
  console.error('usage: ui-webview-check.mjs <webdriver-url> <app-url>')
  process.exit(2)
}

async function post(path, body) {
  const r = await fetch(driverBase + path, {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify(body),
  })
  const text = await r.text()
  let json = null
  try {
    json = JSON.parse(text)
  } catch {
    /* non-JSON dianggap gagal di pemanggil */
  }
  return { status: r.status, json, text }
}

async function del(path) {
  await fetch(driverBase + path, { method: 'DELETE' }).catch(() => {})
}

const fail = []
const okMsg = []
const check = (cond, msg) => (cond ? okMsg.push(msg) : fail.push(msg))

let sessionId = null
try {
  // 1. Sesi baru. WebKitWebDriver memakai browserName "MiniBrowser".
  const created = await post('/session', {
    capabilities: {
      alwaysMatch: {
        browserName: 'MiniBrowser',
        'webkit:browserOptions': {
          args: ['--automation', '--headless'],
        },
        'webkit:webkitOptions': { environment: { DISPLAY: process.env.DISPLAY || '' } },
      },
    },
  })
  if (!created.json || !created.json.value || !created.json.value.sessionId) {
    console.error('gagal membuat sesi WebDriver:', created.status, created.text.slice(0, 400))
    process.exit(1)
  }
  sessionId = created.json.value.sessionId

  const nav = await post(`/session/${sessionId}/url`, { url: appUrl })
  check(!nav.json?.value?.error, 'navigasi ke aplikasi berhasil')

  // 2. Tunggu DOM siap (React memasang root).
  let rootHtml = ''
  for (let i = 0; i < 60; i++) {
    const r = await post(`/session/${sessionId}/execute/sync`, {
      script: 'return document.getElementById("root") ? document.getElementById("root").innerHTML : ""',
      args: [],
    })
    rootHtml = r.json?.value ?? ''
    if (rootHtml.length > 50) break
    await new Promise((res) => setTimeout(res, 250))
  }
  check(rootHtml.length > 50, 'React memasang konten ke #root')

  // 3. Bukan halaman error: layar harus menyebut Video Studio.
  check(/Video Studio/i.test(rootHtml), 'judul aplikasi tampil')

  // 4. Di luar Tauri, UI harus memberi pesan jelas, bukan diam.
  const bodyText = await post(`/session/${sessionId}/execute/sync`, {
    script: 'return document.body.innerText',
    args: [],
  })
  const text = bodyText.json?.value ?? ''
  check(!/Uncaught|TypeError|is not a function/i.test(text), 'tidak ada pesan exception di DOM')
  // Di mode browser, UI harus menjelaskan keadaan (fail-closed). Pesan asli
  // memakai backtick di dalamnya (lihat main.tsx) — dicek longgar, bukan regex
  // yang menyalin teks persis, supaya perubahan kalimat tidak merusak uji.
  check(
    /tauri dev|Jembatan tidak aktif|browser/i.test(text),
    'mode non-Tauri menjelaskan keadaannya (fail-closed)',
  )

  // 5. Fitur berbasis IPC tidak boleh tampil setengah jadi di mode browser:
  //    panel studio hanya dirender saat DB ok (IPC berhasil).
  check(!/Papan proyek/.test(text), 'papan proyek tidak dirender tanpa IPC (sesuai rancangan)')

  // 6. Tidak ada error konsol yang tercatat lewat window.onerror.
  const errs = await post(`/session/${sessionId}/execute/sync`, {
    script: 'return (window.__vsErrors || []).length',
    args: [],
  })
  check((errs.json?.value ?? 0) === 0, 'tidak ada window error tercatat')

  // 7. CSS dimuat (bukan halaman polos tanpa style).
  const bg = await post(`/session/${sessionId}/execute/sync`, {
    script: 'return getComputedStyle(document.body).backgroundColor',
    args: [],
  })
  check(/rgb\(/.test(bg.json?.value ?? ''), 'stylesheet terpasang')
} finally {
  if (sessionId) await del(`/session/${sessionId}`)
}

for (const m of okMsg) console.log('  ok   ' + m)
for (const m of fail) console.log('  FAIL ' + m)
process.exit(fail.length === 0 ? 0 : 1)
