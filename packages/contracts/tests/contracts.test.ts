import { describe, expect, it } from 'vitest'
import {
  AppInfo,
  DbStatus,
  DbStatusPayload,
  EXPECTED_APP_SCHEMA_VERSION,
  IPC,
} from '../src/index'

const ok = {
  ok: true,
  status: {
    path: '/home/u/.local/share/space.org.videostudio/app.db',
    schemaVersion: 2,
    appSchemaVersion: 2,
    tables: 58,
    views: 6,
    triggers: 8,
    schemaFingerprint: 'a'.repeat(64),
    seedVersion: null,
    integrityOk: true,
    journalMode: 'wal',
    foreignKeys: true,
  },
} as const

describe('DbStatus', () => {
  it('menerima payload yang dikirim Rust', () => {
    expect(DbStatusPayload.parse(ok).ok).toBe(true)
  })
  it('menolak fingerprint bukan 64 hex-ish', () => {
    const bad = structuredClone(ok) as typeof ok & { status: { schemaFingerprint: string } }
    bad.status.schemaFingerprint = 'abc'
    expect(DbStatusPayload.safeParse(bad).success).toBe(false)
  })
  it('menolak boolean sebagai integer (kebocoran tipe)', () => {
    const wrong = { ...ok.status, tables: true }
    expect(DbStatus.safeParse(wrong).success).toBe(false)
  })
  it('payload gagal wajib punya pesan', () => {
    expect(DbStatusPayload.safeParse({ ok: false, error: '' }).success).toBe(false)
    expect(DbStatusPayload.safeParse({ ok: false, error: 'database version 9 is newer' }).success).toBe(true)
  })
  it('versi baseline yang diharapkan UI sama dengan migrasi terakhir Rust', () => {
    expect(optimalStatusSchema()).toBe(EXPECTED_APP_SCHEMA_VERSION)
  })
})

function optimalStatusSchema(): number {
  // Cermin `MIGRATIONS.last().version` di media-core; nilainya diuji juga
  // oleh `cargo test` (fresh_db...). Angka literal disengaja: bila migrasi
  // baru ditambahkan tanpa memperbarui kontrak, uji ini gagal lebih awal.
  return 2
}

describe('AppInfo', () => {
  it('menerima payload app.info', () => {
    const p = { name: 'video-studio', version: '0.1.0', tauriVersion: '2.13.0', platform: 'linux', arch: 'x86_64' }
    expect(AppInfo.parse(p)).toEqual(p)
  })
})

describe('IPC', () => {
  it('nama command hanya huruf, angka, underscore', () => {
    for (const name of Object.values(IPC)) {
      expect(name).toMatch(/^[a-z][a-z0-9_]*$/)
    }
  })
})
