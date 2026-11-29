# INSTALL.md — Requirement Check & Alur Instalasi (dengan Persetujuan)
**Versi:** 1.1 · **Tanggal:** 2026-11-29 · **Turunan dari:** [OPS.md](OPS.md) · [PRD.md](PRD.md) FR-16 · [SECURITY.md](SECURITY.md)
**Aturan pengguna yang diwujudkan:** *sebelum instalasi aplikasi, cek requirement dulu; yang belum terpasang diusulkan pemasangannya dan menunggu persetujuan pengguna; baru setelah semua requirement terpenuhi proses instalasi dilanjutkan.*

---

## 1. Prinsip

1. **Cek dulu, pasang kemudian.** Tidak ada satu byte pun ditulis ke sistem sebelum pemeriksaan selesai dan pengguna menyetujui.
2. **Hanya yang kurang yang dipasang.** Yang sudah ada tidak disentuh, tidak di-upgrade.
3. **Persetujuan per item, bukan per batch buta.** Pengguna melihat nama, versi, ukuran unduhan, sumber, dan cara pemasangan sebelum menekan setuju.
4. **Tidak ada `-y`/`--silent` untuk dependensi sistem tanpa persetujuan eksplisit.** Tidak ada penerimaan ToS otomatis.
5. **Bila gagal, berhenti dengan jelas.** Status "BELUM SIAP", daftar item yang gagal, dan langkah manual — bukan melanjutkan setengah jalan.
6. **Bisa dilewati hanya untuk yang opsional.** Requirement wajib tidak bisa dilewati.

## 2. Dua titik pemeriksaan

| Titik | Waktu | Yang diperiksa |
|---|---|---|
| **Gerbang A — installer** | sebelum file aplikasi disalin (`NSIS_HOOK_PREINSTALL` di Windows; skrip pra-instal di macOS/Linux) | OS & arsitektur, ruang disk, hak akses, runtime/redistribusi wajib |
| **Gerbang B — first run** | saat aplikasi pertama kali dibuka | binari runtime pengguna: FFmpeg, encoder hardware, **Blender (opsional)**, **provider API key (wajib untuk fitur AI)**, folder library |

Gerbang A mencegah aplikasi terpasang di sistem yang jelas tidak memenuhi syarat. Gerbang B menangani hal yang tidak layak dipaksakan di installer (mis. Blender 300+ MB, API key milik pengguna).

## 3. Daftar requirement

### 3.1 Wajib (tidak bisa dilewati)

| ID | Requirement | Cek | Bila tidak ada |
|---|---|---|---|
| RQ-01 | Windows 10 1809+ / macOS 13+ / glibc 2.35+ (Ubuntu 22.04+) | baca versi OS | Installer berhenti: `E_OS_UNSUPPORTED` |
| RQ-02 | x86_64 atau arm64 | `std::env::consts::ARCH` | Installer berhenti: `E_ARCH_UNSUPPORTED` |
| RQ-03 | Ruang disk ≥ 800 MB (aplikasi + cache awal) | cek volume tujuan | Installer berhenti: `E_DISK_LOW` (menampilkan kebutuhan vs tersedia) |
| RQ-04 | Windows: WebView2 Runtime ≥ 109 | registry `HKLM\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F30…}` atau `Get-AppxPackage` | Tawarkan pemasangan (lihat §4.1) |
| RQ-05 | Windows: VC++ 2015-2022 Redistributable x64 | registry `HKLM\SOFTWARE\Microsoft\VisualStudio\14.0\VC\Runtimes\x64` (`Installed=1`) | Tawarkan pemasangan |
| RQ-06 | Linux: `libwebkit2gtk-4.1`, `libgtk-3`, `libayatana-appindicator3` | `dpkg -s` / `rpm -q` | Tampilkan perintah `apt install …` + tombol "Salin perintah" |
| RQ-07 | macOS: arsitektur cocok dengan build | `uname -m` | Berhenti: `E_ARCH_UNSUPPORTED` |
| RQ-08 | FFmpeg **LGPL** tersedia (bundel atau sistem) | jalankan `ffmpeg -version`, periksa tidak ada `--enable-gpl` | Tawarkan: pakai bundel / pasang dari paket OS |

### 3.2 Opsional (boleh dilewati, fitur terkait dinonaktifkan)

| ID | Requirement | Cek | Bila tidak ada |
|---|---|---|---|
| OQ-01 | **Blender ≥ 4.2 + addon MCP** | `blender --version`; berkas addon | Fitur 3D Blender nonaktif; jalur Three.js tetap jalan |
| OQ-02 | Encoder hardware (VideoToolbox/MF/VAAPI) | probe FFmpeg `-encoders` | Fallback OpenH264 (lebih lambat), peringatan |
| OQ-03 | API key provider (LLM/TTS/video) | bukan requirement installer; diminta di first-run | Fitur AI nonaktif sampai key ditambahkan |
| OQ-04 | GPU dengan driver terbaru | probe WebGL2 di WebView | Software rendering (SwiftShader), lebih lambat |

## 3.3 Matriks paritas tiga OS (wajib dijaga)

Setiap OS harus punya cek pada lima kategori inti: **versi OS, arsitektur, ruang disk, paket/runtime, dan binari**. Tabel ini adalah penjaga agar tidak ada OS yang "diperlakukan lebih ringan" dari yang lain.

| Kebutuhan | Windows | macOS | Linux (.deb) | Linux (AppImage) |
|---|---|---|---|---|
| Versi OS minimum | 10 1809+ (`RQ-01`) | 13 Ventura+ (`RQ-07`) | glibc 2.35 / Ubuntu 22.04+ (`RQ-01`) | sama (`RQ-01`) |
| Arsitektur | x64/arm64, build terpisah (`RQ-12`) | arm64/x86_64, universal (`RQ-09`) | x86_64/arm64 (`RQ-02`) | sama (`RQ-02`) |
| Ruang disk | 800 MB (`RQ-03`) | 800 MB + 2 GB cache (`RQ-03`, `RQ-11`) | 800 MB (`RQ-03`) | 800 MB (`RQ-03`) |
| Runtime wajib | WebView2 109+ (`RQ-04`), VC++ 2015-2022 (`RQ-05`) | WKWebView = bagian OS → **tidak ada** komponen terpisah | libwebkit2gtk-4.1, libgtk-3, libayatana-appindicator3 (`RQ-06`) | deklarasi `Depends` tidak berlaku → cek manual (`RQ-06`) |
| Integritas distribusi | Authenticode (dicek oleh SmartScreen), installer menolak arsitektur lain | **Gatekeeper**: `spctl -a -vv` harus `accepted` (`RQ-10`) | dpkg memverifikasi paket; AppImage: checksum + tanda tangan GPG (opsional) | checksum manual |
| Mode instalasi | per-user (tanpa admin) atau per-machine (`RQ-13`) | `/Applications`, butuh izin admin untuk menulis | `dpkg -i` sebagai root | jalan dari folder mana pun |
| Binari yang diperiksa | FFmpeg LGPL (`RQ-08`) | FFmpeg LGPL (`RQ-08`) | FFmpeg + glibc nyata (`RQ-08`, `RQ-14`) | sama |
| Kondisi khusus | — | — | font/ikon tema (`RQ-15`), sesi Wayland/X11 (`RQ-16`) | sama |

**Kesimpulan yang harus benar:** ketiganya **dapat dipasang**, tetapi *jenis* pemeriksaannya berbeda — dan perbedaan itu harus tertulis, bukan disembunyikan.

## 4. Cara memasang yang kurang (per platform)

### 4.1 Windows

| Item | Metode | Catatan persetujuan |
|---|---|---|
| WebView2 | `winget install --id Microsoft.EdgeWebView2Runtime -e` atau bootstrapper resmi Microsoft | winget menampilkan ToS-nya sendiri; **jangan** menambahkan `--accept-*-agreements` |
| VC++ Redist | bootstrapper `vc_redist.x64.exe` (mode interaktif) | installer Microsoft menampilkan EULA; pengguna mengklik sendiri |
| FFmpeg (opsional, bila tidak mau bundel) | `winget install --id Gyan.FFmpeg -e` | tampilkan perintah + sumber; eksekusi hanya setelah setuju |

Implementasi: `src-tauri/windows/hooks.nsh` dengan makro `NSIS_HOOK_PREINSTALL` — hook ini berjalan **sebelum penyalinan file**, jadi cocok sebagai gerbang A. Praktik yang disarankan: cek dulu keberadaan dependensi lewat registry/berkas, jangan pasang ulang.

### 4.2 macOS

| Item | Cek | Bila tidak memenuhi |
|---|---|---|
| macOS ≥ 13 | `sw_vers -productVersion` | `E_OS_UNSUPPORTED` + tautan pembaruan |
| Arsitektur cocok | `uname -m` vs build (universal menerima keduanya) | `E_ARCH_UNSUPPORTED`, tawarkan build yang tepat |
| Gatekeeper | `spctl -a -vv` pada bundle → `accepted` | **`E_NOTARIZATION`**: jelaskan langkah "Open Anyway" di System Settings → Privacy & Security; jangan menyuruh menonaktifkan Gatekeeper |
| Karantina | atribut `com.apple.quarantine` setelah unduh | panduan klik-kanan → Open (sekali saja) |
| WKWebView | bagian dari OS, tidak bisa/harus dipasang | tidak ada item; cukup versi OS |
| Rosetta (build x64 di Apple Silicon) | `arch -x86_64 true` | tawarkan build arm64 (disarankan) |
| FFmpeg | **dibundel** (LGPL), tidak memaksa Homebrew | item `bundled` |
| Blender | `/Applications/Blender.app` atau `mdfind` | opsional; fitur dinonaktifkan |

Catatan: macOS **tidak** punya mekanisme hook pra-instal seperti NSIS. Karena itu gerbang A di macOS dijalankan oleh **peluncur pertama** (bundle disalin, lalu aplikasi melakukan cek sebelum menulis library) — konsekuensinya diakui: file aplikasi sudah ada di disk saat cek berjalan.

### 4.3 Linux — dua varian dengan konsekuensi berbeda

| Aspek | `.deb` / `.rpm` | `.AppImage` |
|---|---|---|
| Dependensi | dideklarasikan di `Depends`, ditangani paket manager **dengan persetujuan pengguna di terminal/apt** | tidak bisa; harus dicek sendiri saat first run |
| Bila kurang | apt menawarkan pemasangan; pengguna menyetujui | aplikasi menampilkan daftar + perintah `apt install …` (tombol salin) |
| `sudo` | dijalankan apt atas persetujuan pengguna | aplikasi **tidak pernah** menjalankan `sudo` |
| Integrasi | menu, ikon, uninstall bersih | tidak ada integrasi; hapus manual |
| Rekomendasi | **jalur utama** | jalur alternatif untuk pengguna tanpa hak root |

### 4.3 Linux
- Berkas `.deb` mendeklarasikan `Depends: libwebkit2gtk-4.1, libgtk-3-0, libayatana-appindicator3-1` sehingga paket manager menangani prasyarat (dengan persetujuan pengguna di terminal/apt).
- `.AppImage` tidak bisa memaksa dependensi: first-run menampilkan daftar paket yang kurang + perintah `apt install` untuk disalin. **Aplikasi tidak menjalankan `sudo` sendiri.**

## 5. Alur (dengan persetujuan)

```mermaid
flowchart TD
    A[Installer dijalankan] --> B{Cek A: OS, arch, disk}
    B -- gagal --> B1[Tampilkan E_* + link bantuan] --> Z[Tidak ada file ditulis]
    B -- lolos --> C{Cek dependensi wajib ada?}
    C -- semua ada --> G[Mulai penyalinan file aplikasi]
    C -- ada yang kurang --> D[Dialog: daftar item, ukuran, sumber]
    D --> E{Setujui?}
    E -- tidak --> Z
    E -- ya --> F[Pasang satu per satu<br/>tampilkan progress]
    F --> F1{Berhasil?}
    F1 -- tidak --> F2[E_DEP_INSTALL_FAILED + langkah manual] --> Z
    F1 -- ya --> F3[Verifikasi ulang dependensi]
    F3 --> C
    G --> H[First run: Gerbang B]
    H --> I{Runtime siap?}
    I -- FFmpeg kurang --> J[Tawarkan bundel / perintah paket] --> K{Setujui?}
    K -- tidak --> L[Fitur render nonaktif + banner]
    K -- ya --> M[Pasang + verifikasi] --> I
    I -- Blender kurang --> N[Lewati: Blender opsional] --> O[Siapkan folder library]
    I -- siap --> O
    O --> P[Aplikasi siap dipakai]
```

## 6. Kontrak dialog (yang harus terlihat pengguna)

Sebelum menekan setuju, pengguna melihat baris per item:

```
WebView2 Runtime        109+      belum ada   72 MB    winget (Microsoft)
VC++ Redistributable    14.40     belum ada   25 MB    installer Microsoft
FFmpeg (LGPL)           7.x       belum ada   ~40 MB   bundel aplikasi
Blender                 4.2+      belum ada   ~320 MB  opsional, dilewati
```

Setiap baris punya: centang (bisa dimatikan hanya untuk opsional), tautan "dari mana ini diunduh", dan tombol "Lihat perintah yang akan dijalankan".

**Yang dilarang di dialog:** teks "Installing…" tanpa daftar; memasang tanpa menyebut sumber; menerima EULA atas nama pengguna; memasang item opsional secara default **aktif** tanpa penjelasan.

## 7. Kode error

| Kode | Kapan | Tindakan UI |
|---|---|---|
| `E_OS_UNSUPPORTED` | versi OS di bawah minimum | hentikan, tampilkan versi minimum |
| `E_ARCH_UNSUPPORTED` | arsitektur tidak cocok | tawarkan build yang sesuai |
| `E_DISK_LOW` | ruang < kebutuhan | tampilkan kebutuhan vs tersedia |
| `E_DEP_MISSING` | dependensi wajib tidak ada & pengguna menolak | hentikan instalasi (tidak menulis file) |
| `E_DEP_INSTALL_FAILED` | pemasangan dependensi gagal | log + perintah manual |
| `E_DEP_VERSION_OLD` | versi ada tapi terlalu lama | tawarkan pembaruan (bukan paksa) |
| `E_PERMISSION` | butuh hak admin | jelaskan alasannya, jangan diam-diam elevation |
| `E_FFMPEG_GPL` | FFmpeg sistem ber-GPL | gunakan bundel LGPL; peringatan lisensi |
| `E_OFFLINE` | butuh unduh dependensi tapi tidak ada jaringan | tampilkan ukuran & opsi offline (unduh manual) |
| `E_NOTARIZATION` | macOS: `spctl` menolak bundle | panduan "Open Anyway" + verifikasi tanda tangan; **jangan** menyuruh mematikan Gatekeeper |
| `E_QUARANTINE` | macOS: atribut karantina menghalangi | panduan klik-kanan → Open sekali |
| `E_ROSETTA_MISSING` | macOS arm64 menjalankan build x64 | tawarkan build arm64 |
| `E_NO_SUDO` | Linux: dependensi perlu root | tampilkan perintah untuk disalin, jangan elevasi sendiri |

## 8. Batas yang diakui

| Batas | Kenyataan |
|---|---|
| Installer tidak bisa "memasang tanpa izin" | Di Windows, pemasangan dependensi sistem memunculkan UAC; aplikasi tidak boleh melewatinya |
| AppImage tidak bisa mendeklarasikan dependensi | Hanya bisa mendeteksi + memberi perintah |
| macOS tidak punya hook pra-instal (NSIS) | Gerbang A di macOS berjalan di peluncur pertama; bundle sudah tersalin saat cek |
| Gatekeeper bertindak sebelum aplikasi | Bila tidak dinotarisasi/menandatangani, pengguna memblokirnya lebih dulu; kita hanya bisa memberi panduan |
| Paritas tidak berarti identik | Windows punya WebView2/VC++, macOS tidak; Linux punya deklarasi paket. Yang **sama** adalah lima kategori cek |
| Blender terlalu besar untuk dibundel | 300+ MB; karena itu opsional dan hanya dideteksi |
| Cek versi tidak sempurna | FFmpeg build kustom bisa tidak dikenali; verifikasi ulang saat render pertama |
| Offline | Aplikasi inti tetap bisa dipasang; fitur yang butuh unduhan ditandai "butuh jaringan" |

## 8b. Skrip uji paritas

Paritas tidak boleh hanya jadi janji di dokumen. Skrip ini **gagal** bila ada OS yang kehilangan kategori cek atau jumlahnya timpang:

```bash
python3 db/check_parity.py
# PASS windows / PASS macos / PASS linux
# PASS keseimbangan jumlah per OS (selisih <= 1)
# HASIL: LULUS
```

Skrip ini membaca `db/schema.sql` + `db/seed.sql` apa adanya, jadi ikut CI dan harus lulus sebelum rilis.

## 9. Uji wajib (QA)

| ID | Kasus |
|---|---|
| INS-01 | Mesin tanpa WebView2 → dialog muncul, setelah setuju terpasang, instalasi lanjut |
| INS-02 | Pengguna menolak → **tidak ada** file aplikasi yang ditulis |
| INS-03 | Disk 500 MB → `E_DISK_LOW`, tidak lanjut |
| INS-04 | OS di bawah minimum → `E_OS_UNSUPPORTED` |
| INS-05 | FFmpeg sistem ber-GPL → aplikasi memakai bundel LGPL + peringatan |
| INS-06 | Blender tidak ada → aplikasi tetap jalan; fitur 3D Blender nonaktif dengan panduan |
| INS-07 | Tanpa jaringan & dependensi kurang → `E_OFFLINE` dengan opsi manual |
| INS-08 | First run tanpa API key → wizard meminta key, fitur AI nonaktif sampai ditambahkan |
| INS-09 | Dependensi sudah ada semua → tidak ada pemasangan apa pun, lanjut langsung |
| INS-10 | Pemasangan dependensi gagal di tengah → `E_DEP_INSTALL_FAILED`, tidak melanjutkan |

## 10. Hubungan dengan dokumen lain

- [OPS.md](OPS.md) §2 gate build — pemeriksaan **saat membangun** (bukan saat memasang).
- [SECURITY.md](SECURITY.md) — tidak ada download tanpa verifikasi checksum/tanda tangan.
- [PRD.md](PRD.md) FR-16 — kebutuhan tingkat produk.
- [FSD.md](FSD.md) S-00 — layar "Pemeriksaan Sistem" saat first run.
