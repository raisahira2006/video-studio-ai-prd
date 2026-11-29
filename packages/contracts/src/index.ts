/**
 * Kontrak IPC S0 — cermin `DbStatusPayload`, `DbStatus`, `AppInfo` di Rust
 * (`crates/media-core/src/db.rs`, `apps/desktop/src-tauri/src/commands`).
 *
 * Sumber tunggal (ADR-002): tipe ditulis di sini (zod), frontend memakainya
 * untuk mem-parse payload; uji `contracts.test.ts` memastikan parser menolak
 * payload yang tidak lengkap. Rust tidak membangkitkan dari zod di S0 — belum
 * ada generator yang disahkan — tetapi bentuknya diuji silang oleh
 * `cargo test` (field IPC wajib) dan `npm test` (field yang sama di TS).
 */
import { z } from 'zod'

/** Status skema setelah DB dibuka. Nama field camelCase = `#[serde(rename_all)]` Rust. */
export const DbStatus = z.object({
  path: z.string().min(1),
  schemaVersion: z.number().int().nonnegative(),
  appSchemaVersion: z.number().int().nonnegative(),
  tables: z.number().int().nonnegative(),
  views: z.number().int().nonnegative(),
  triggers: z.number().int().nonnegative(),
  schemaFingerprint: z.string().length(64).nullable(),
  seedVersion: z.string().nullable(),
  integrityOk: z.boolean(),
  journalMode: z.string(),
  foreignKeys: z.boolean(),
})
export type DbStatus = z.infer<typeof DbStatus>

/** Hasil `app.db.status`: sukses membawa status, gagal membawa pesan untuk UI. */
export const DbStatusPayload = z.discriminatedUnion('ok', [
  z.object({ ok: z.literal(true), status: DbStatus }),
  z.object({ ok: z.literal(false), error: z.string().min(1) }),
])
export type DbStatusPayload = z.infer<typeof DbStatusPayload>

export const AppInfo = z.object({
  name: z.string(),
  version: z.string(),
  tauriVersion: z.string(),
  platform: z.string(),
  arch: z.string(),
})
export type AppInfo = z.infer<typeof AppInfo>

/**
 * Kontrak `__seek(t)` (TRD §4.3) — hanya tipe di S0. Implementasinya di S2
 * (renderer deterministik). Dideklarasikan sekarang supaya template dan uji
 * S2 tidak menemukan dua definisi berbeda.
 */
export interface SeekHost {
  __seek(tSeconds: number): Promise<void>
  __ready(): Promise<boolean>
}

/** Nama command IPC. Titik pada API.md diubah ke `_` karena Tauri membatasi
 *  nama command Rust/CamelCase; pemetaan ini satu-satunya tempat. */
export const IPC = {
  dbStatus: 'db_status',
  appInfo: 'app_info',
} as const

export type IpcCommand = (typeof IPC)[keyof typeof IPC]

/** Versi baseline yang diharapkan UI pada instalasi baru (cermin
 *  `media_core::db::SCHEMA_BASELINE_VERSION` + migrasi bawaan). */
export const EXPECTED_APP_SCHEMA_VERSION = 2
