import { defineConfig } from 'vite'
import react from '@vitejs/plugin-react'

// Port dev tetap 5173 dan `strictPort` aktif: `tauri.conf.json` menunjuk URL
// itu, dan port yang "bergeser" membuat Tauri menampilkan window kosong tanpa
// error — kegagalan yang sulit dilacak.
export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: {
    port: 5173,
    strictPort: true,
    watch: { ignored: ['**/src-tauri/**'] },
  },
  envPrefix: ['VITE_', 'TAURI_ENV_'],
  build: {
    // WebView2/WKWebView/WebKitGTK semuanya mendukung ES2021; target yang lebih
    // tinggi memaksa polyfill yang tidak perlu (ADR-001: tiga engine).
    target: ['es2021', 'chrome105', 'safari15'],
    // `TAURI_ENV_DEBUG` diisi Tauri CLI; dibaca lewat env Vite tanpa @types/node.
    sourcemap: (globalThis as { process?: { env?: Record<string, string | undefined> } }).process?.env?.TAURI_ENV_DEBUG === 'true',
  },
})
