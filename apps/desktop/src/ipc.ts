/**
 * Jembatan IPC tunggal untuk webview.
 *
 * Aturan: komponen tidak memanggil `@tauri-apps/api` langsung. Semua panggilan
 * lewat sini supaya (a) payload divalidasi kontrak, (b) mode non-Tauri (vite di
 * browser) menghasilkan error yang jelas, bukan promise menggantung.
 */
import { invoke } from '@tauri-apps/api/core'
import { AppInfo, DbStatusPayload, IPC } from '@videostudio/contracts'

export function isTauri(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window
}

export async function dbStatus(): Promise<DbStatusPayload> {
  const raw = await invoke<unknown>(IPC.dbStatus)
  return DbStatusPayload.parse(raw)
}

export async function appInfo(): Promise<AppInfo> {
  const raw = await invoke<unknown>(IPC.appInfo)
  return AppInfo.parse(raw)
}
