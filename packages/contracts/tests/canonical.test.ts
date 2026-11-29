/**
 * Fixture bersama: kanonikalisasi JSON harus identik di TS dan Rust
 * (IMPLEMENTATION §2.2, §5.4). Fixture digenerate sekali dan diperiksa di
 * kedua sisi; perbedaan satu byte pun menggagalkan uji di sisi mana pun.
 */
import { describe, expect, it } from 'vitest'
import { canonicalSha256Hex, canonicalize } from '../src/canonical'

interface Case {
  name: string
  json: unknown
  canonical: string
  sha256: string
}

// Fixture diimpor sebagai JSON (resolveJsonModule) supaya tidak butuh @types/node.
import fixture from '../fixtures/canonical-hash.json'
const cases: Case[] = fixture as Case[]

describe('kanonikalisasi JSON (fixture bersama Rust↔TS)', () => {
  it('fixture tidak kosong', () => {
    expect(cases.length).toBeGreaterThanOrEqual(4)
  })

  for (const c of cases) {
    it(`canonical form: ${c.name}`, () => {
      expect(canonicalize(c.json)).toBe(c.canonical)
    })
    it(`sha256: ${c.name}`, () => {
      expect(canonicalSha256Hex(c.json)).toBe(c.sha256)
    })
  }

  it('urutan kunci tidak mempengaruhi hash', () => {
    const a = { x: 1, y: 2 }
    const b = { y: 2, x: 1 }
    expect(canonicalSha256Hex(a)).toBe(canonicalSha256Hex(b))
  })

  it('30 dan 30.0 menghasilkan hash sama', () => {
    expect(canonicalSha256Hex({ d: 30 })).toBe(canonicalSha256Hex({ d: 30.0 }))
  })

  it('menolak NaN/Infinity', () => {
    expect(() => canonicalize({ x: Number.NaN })).toThrow()
    expect(() => canonicalize({ x: Number.POSITIVE_INFINITY })).toThrow()
  })
})
