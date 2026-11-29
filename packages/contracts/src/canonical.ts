/**
 * Kanonikalisasi JSON — implementasi TypeScript yang WAJIB identik dengan
 * `crates/media-core/src/canon.rs` (IMPLEMENTATION §2.2).
 *
 * Aturan: kunci terurut, tanpa spasi, bulat → int, null dibuang, angka
 * non-hingga ditolak. Diuji terhadap fixture bersama
 * `fixtures/canonical-hash.json` dari sisi TS **dan** Rust, sehingga kedua
 * bahasa tidak bisa melenceng tanpa uji gagal.
 */

export class CanonError extends Error {}

const MAX_DEPTH = 64

export function canonicalize(value: unknown): string {
  const out: string[] = []
  write(value, out, 0)
  return out.join('')
}

export function canonicalSha256Hex(value: unknown): string {
  return sha256Hex(canonicalize(value))
}

function write(v: unknown, out: string[], depth: number): void {
  if (depth > MAX_DEPTH) throw new CanonError(`kedalaman melebihi ${MAX_DEPTH}`)
  if (v === null || v === undefined) return // dibuang oleh pemanggil
  if (typeof v === 'boolean') {
    out.push(v ? 'true' : 'false')
    return
  }
  if (typeof v === 'number') {
    if (!Number.isFinite(v)) throw new CanonError('angka tidak hingga')
    if (Number.isInteger(v) && Math.abs(v) < 1e15) {
      out.push(String(v))
      return
    }
    out.push(trimZeros(v.toFixed(10)))
    return
  }
  if (typeof v === 'string') {
    out.push(quote(v))
    return
  }
  if (Array.isArray(v)) {
    out.push('[')
    let first = true
    for (const item of v) {
      if (item === null || item === undefined) continue
      if (!first) out.push(',')
      first = false
      write(item, out, depth + 1)
    }
    out.push(']')
    return
  }
  if (typeof v === 'object') {
    const obj = v as Record<string, unknown>
    const keys = Object.keys(obj)
      .filter((k) => obj[k] !== null && obj[k] !== undefined)
      .sort()
    out.push('{')
    let first = true
    for (const k of keys) {
      if (!first) out.push(',')
      first = false
      out.push(quote(k), ':')
      write(obj[k], out, depth + 1)
    }
    out.push('}')
    return
  }
  throw new CanonError(`tipe tidak didukung: ${typeof v}`)
}

function trimZeros(s: string): string {
  if (!s.includes('.')) return s
  let t = s.replace(/0+$/, '')
  if (t.endsWith('.')) t += '0'
  return t
}

function quote(s: string): string {
  let r = '"'
  for (const ch of s) {
    const cp = ch.codePointAt(0) ?? 0
    if (ch === '"') r += '\\"'
    else if (ch === '\\') r += '\\\\'
    else if (ch === '\n') r += '\\n'
    else if (ch === '\r') r += '\\r'
    else if (ch === '\t') r += '\\t'
    else if (cp < 0x20) r += '\\u' + cp.toString(16).padStart(4, '0')
    else r += ch
  }
  return r + '"'
}

/**
 * SHA-256 hex. Satu implementasi murni (tanpa `node:crypto`/`require`) supaya
 * berkas ini bisa di-typecheck tanpa `@types/node` dan berjalan identik di
 * Node maupun WebView. Jalur ini hanya untuk membandingkan hash, bukan operasi
 * keamanan (autentikasi tidak bergantung padanya).
 */
export function sha256Hex(text: string): string {
  return sha256FallbackHex(text)
}

function sha256FallbackHex(text: string): string {
  const utf8 = new TextEncoder().encode(text)
  const K = new Uint32Array([
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
  ])
  const H = new Uint32Array([
    0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
  ])
  const bitLen = utf8.length * 8
  const msg = new Uint8Array(((utf8.length + 9 + 63) >> 6) << 6)
  msg.set(utf8)
  msg[utf8.length] = 0x80
  const dv = new DataView(msg.buffer)
  dv.setUint32(msg.length - 4, bitLen >>> 0)
  dv.setUint32(msg.length - 8, Math.floor(bitLen / 0x100000000))
  const w = new Uint32Array(64)
  for (let off = 0; off < msg.length; off += 64) {
    for (let i = 0; i < 16; i++) w[i] = dv.getUint32(off + i * 4)
    for (let i = 16; i < 64; i++) {
      const s0 = rotr(w[i - 15]!, 7) ^ rotr(w[i - 15]!, 18) ^ (w[i - 15]! >>> 3)
      const s1 = rotr(w[i - 2]!, 17) ^ rotr(w[i - 2]!, 19) ^ (w[i - 2]! >>> 10)
      w[i] = (w[i - 16]! + s0 + w[i - 7]! + s1) >>> 0
    }
    let [a, b, c, d, e, f, g, h] = H as unknown as number[]
    for (let i = 0; i < 64; i++) {
      const S1 = rotr(e!, 6) ^ rotr(e!, 11) ^ rotr(e!, 25)
      const ch = (e! & f!) ^ (~e! & g!)
      const t1 = (h! + S1 + ch + K[i]! + w[i]!) >>> 0
      const S0 = rotr(a!, 2) ^ rotr(a!, 13) ^ rotr(a!, 22)
      const maj = (a! & b!) ^ (a! & c!) ^ (b! & c!)
      const t2 = (S0 + maj) >>> 0
      h = g; g = f; f = e; e = (d! + t1) >>> 0
      d = c; c = b; b = a; a = (t1 + t2) >>> 0
    }
    H[0] = (H[0]! + a!) >>> 0; H[1] = (H[1]! + b!) >>> 0
    H[2] = (H[2]! + c!) >>> 0; H[3] = (H[3]! + d!) >>> 0
    H[4] = (H[4]! + e!) >>> 0; H[5] = (H[5]! + f!) >>> 0
    H[6] = (H[6]! + g!) >>> 0; H[7] = (H[7]! + h!) >>> 0
  }
  return Array.from(H).map((x) => x.toString(16).padStart(8, '0')).join('')
}

function rotr(x: number, n: number): number {
  return ((x >>> n) | (x << (32 - n))) >>> 0
}
