# STARTUP — temuan waktu mulai aplikasi rilis

**Tanggal:** 2026-11-30 · **Status:** sebagian ditangani, akar masalah **belum** diketahui

## Temuan (terukur, bukan dugaan)

Diukur pada mesin build Linux (Xvfb, tanpa GPU), binary `target/release/video-studio`:

| Waktu | Kondisi |
|---|---|
| 0–25 s | proses hidup, **belum ada** `[vs] init` dan **belum ada** `app.db` |
| 25–30 s | `init` berjalan, DB + WAL + SHM muncul |
| 25 s+ | aplikasi normal |

Log yang muncul hanya peringatan driver:

```
libEGL warning: DRI3 error: Could not get DRI3 device
libEGL warning: Ensure your X-server supports DRI3 to get accelerated rendering
```

Artinya: **jeda terjadi sebelum `setup` Tauri**, yaitu di inisialisasi runtime
WebKitGTK/GTK — bukan di pembukaan SQLite (migrasi + seed 59 tabel hanya
beberapa ratus milidetik, terbukti di uji `bootstrap`).

## Yang sudah diperbaiki

- **Window disembunyikan sampai `setup` selesai** (`visible: false` di
  `tauri.conf.json`, lalu `show()` setelah `state::init`). Tanpa ini pengguna
  melihat window kosong ±25 detik dan menyangka aplikasi hang.
- **Jejak diagnosis** `VS_DEBUG_INIT=1` di `state::init` supaya kegagalan/kelambatan
  setup tidak lagi tidak terlihat pada build rilis.
- **Uji paket** kini menunggu 25 s (sebelumnya 4 s) — jendela lama menghasilkan
  kegagalan palsu.

## Belum diketahui

Penyebab pasti kelambatan WebKitGTK sebelum `setup`. Hipotesis yang **belum**
dibuktikan dan tidak boleh diklaim:

1. Inisialisasi font (fontconfig) memindai banyak font sistem pada host ini.
2. `WEBKIT_DISABLE_COMPOSITING_MODE`/DMABUF membuat jalur render lambat saat
   inisialisasi pada Xvfb tanpa GPU.
3. Konstruksi `WebView` sebelum `setup` (Tauri membuat window dari config lebih
   dulu).

**Yang harus dilakukan untuk menutup ini:** ukur dengan `perf record`/`strace -c`
pada binary rilis, dan bandingkan dengan mesin ber-GPU & mesin bersih (VM).
Sampai itu dilakukan, angka "startup ±25–30 s di Xvfb tanpa GPU" adalah satu-satunya
klaim yang boleh dibuat — **bukan** "aplikasi lambat" secara umum, dan **bukan**
"startup cepat".

## Dampak pada rilis

Jeda ini tidak memblokir fungsi (aplikasi berjalan benar setelahnya), tetapi
berdampak pada pengalaman pemakaian. Karena itu dicatat sebagai **risiko terbuka**
di `VERIFICATION-LEDGER.md`, bukan dianggap selesai.
