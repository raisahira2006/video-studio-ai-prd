#!/usr/bin/env bash
# Verifikasi paket Linux (INS: preflight installer & first-run, FR-16).
#
# Yang dibuktikan (dan yang TIDAK):
#   ✔ `.deb` terbentuk, metadata benar (nama, versi, arsitektur)
#   ✔ isi paket: binary ada & executable, .desktop, ikon, lisensi pihak ketiga
#   ✔ deklarasi `Depends` memuat runtime yang memang dibutuhkan (webkit, gtk)
#   ✔ binary hasil paket benar-benar JALAN dan menulis DB (bukan hanya ada)
#   ✔ paket membawa THIRD_PARTY_NOTICES (kewajiban ADR-004)
#   ✘ TIDAK menguji Windows/macOS, tidak melakukan notarisasi/tanda tangan,
#     tidak memasang sistem-wide (butuh root).
#
# Sifat: GAGAL bila paket tidak ada — bukan skip.
set -uo pipefail
cd "$(dirname "$0")/.."

fail=0
ok()  { printf 'PASS  %s\n' "$1"; }
bad() { printf 'FAIL  %s\n' "$1"; fail=1; }

DEB="$(ls -1 target/release/bundle/deb/*.deb 2>/dev/null | head -1)"
if [[ -z "$DEB" ]]; then
  echo "GAGAL: .deb tidak ditemukan (jalankan: npm run tauri -w @videostudio/desktop -- build --bundles deb)"
  exit 1
fi
ok "paket: $DEB"

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

# ---------------------------------------------------------------- metadata
dpkg-deb -f "$DEB" Package Version Architecture Depends > "$WORK/meta.txt" 2>/dev/null
PKG=$(sed -n 's/^Package: //p' "$WORK/meta.txt")
VER=$(sed -n 's/^Version: //p' "$WORK/meta.txt")
ARCH=$(sed -n 's/^Architecture: //p' "$WORK/meta.txt")
DEPS=$(sed -n 's/^Depends: //p' "$WORK/meta.txt")

[[ -n "$PKG" ]] && ok "nama paket: $PKG" || bad "nama paket kosong"
[[ -n "$VER" ]] && ok "versi: $VER" || bad "versi kosong"
case "$ARCH" in amd64|arm64|i386) ok "arsitektur: $ARCH";; *) bad "arsitektur tidak wajar: '$ARCH'";; esac

# Depends harus menyebut runtime webview & gtk: tanpa itu aplikasi tidak bisa
# membuat window di mesin bersih (INS-01 kategori runtime).
grep -qi "webkit2gtk" <<<"$DEPS" && ok "Depends memuat webkit2gtk" || bad "Depends tidak memuat webkit2gtk: $DEPS"
grep -qi "libgtk-3" <<<"$DEPS" && ok "Depends memuat libgtk-3" || bad "Depends tidak memuat libgtk-3: $DEPS"
# Tidak boleh menyebut dependensi yang memasang sesuatu otomatis / GPL encoder.
! grep -qi "libx264\|libx265" <<<"$DEPS" && ok "Depends tidak menarik encoder ber-GPL" || bad "Depends menarik libx264/libx265"

dpkg-deb -x "$DEB" "$WORK/root"
BIN_PATH="$(find "$WORK/root" -maxdepth 4 -type f -perm -u+x -path '*bin*' | head -1)"
[[ -n "$BIN_PATH" ]] && ok "binary ada: ${BIN_PATH#"$WORK/root"}" || bad "binary tidak ada di paket"
[[ -n "$BIN_PATH" ]] && file "$BIN_PATH" | grep -q ELF && ok "binary ELF" || bad "binary bukan ELF"

find "$WORK/root" -name '*.desktop' | grep -q . && ok ".desktop ada" || bad ".desktop tidak ada"
find "$WORK/root" -path '*icons*' -name '*.png' | grep -q . && ok "ikon ada" || bad "ikon tidak ada"

# Kewajiban lisensi (ADR-004): notis pihak ketiga wajib ikut terdistribusi.
NOTICE_PATH="$(find "$WORK/root" -iname 'THIRD_PARTY_NOTICES.md' | head -1)"
[[ -n "$NOTICE_PATH" ]] && ok "THIRD_PARTY_NOTICES.md ikut dalam paket" \
  || bad "THIRD_PARTY_NOTICES.md tidak ada di paket (cek bundle.resources)"
ADR_PATH="$(find "$WORK/root" -iname 'ADR-004*' | head -1)"
[[ -n "$ADR_PATH" ]] && ok "ADR-004 (lisensi FFmpeg) ikut dalam paket" \
  || bad "ADR-004 tidak ada di paket"

# ---------------------------------------------------------- binary benarebenar jalan
command -v xvfb-run >/dev/null || { bad "butuh xvfb-run untuk menjalankan binary paket"; }
if command -v xvfb-run >/dev/null && [[ -n "$BIN_PATH" ]]; then
  export XDG_DATA_HOME="$WORK/data" XDG_CONFIG_HOME="$WORK/config" XDG_CACHE_HOME="$WORK/cache" XDG_RUNTIME_DIR="$WORK/run"
  # SEMUA direktori XDG harus dibuat sebelum start. Tanpa CONFIG/CACHE, WebKitGTK
  # gagal inisialisasi dan setup Tauri tidak pernah berjalan — aplikasi tampak
  # "hidup" tetapi tidak membuat DB, tanpa pesan kesalahan. Ditemukan saat
  # verifikasi paket (bukan dengan menebak).
  mkdir -p "$XDG_DATA_HOME" "$XDG_CONFIG_HOME" "$XDG_CACHE_HOME" "$XDG_RUNTIME_DIR"
  chmod 700 "$XDG_RUNTIME_DIR"
  export WEBKIT_DISABLE_DMABUF_RENDERER=1
  WEBKIT_DISABLE_COMPOSITING_MODE=1 WEBKIT_DISABLE_DMABUF_RENDERER=1 \
    xvfb-run -a -s "-screen 0 1024x768x24" "$BIN_PATH" > "$WORK/run.log" 2>&1 &
  PID=$!
  DB="$XDG_DATA_HOME/space.org.videostudio/app.db"
  ALIVE=0
  # Jendela tunggu 25 s: startup rilis (WebKit + migrasi + seed 57 tabel)
  # Diukur: DB muncul 25–30 s setelah start (jeda sebelum setup = inisialisasi
  # WebKitGTK, lihat docs/STARTUP.md). Jendela 4 s dan 25 s sebelumnya
  # menghasilkan "DB tidak dibuat" yang SALAH: uji mengukur batas waktunya
  # sendiri, bukan aplikasi.
  for _ in $(seq 1 180); do
    if ! kill -0 "$PID" 2>/dev/null; then break; fi
    ALIVE=$((ALIVE+1))
    [[ -s "$DB" ]] && break
    sleep 0.25
  done
  SECS_ALIVE=$(( ALIVE / 4 ))
  if [[ $ALIVE -ge 40 ]]; then ok "binary paket hidup ${SECS_ALIVE}s"; else bad "binary paket mati terlalu cepat (${SECS_ALIVE}s)"; fi
  [[ -s "$DB" ]] && ok "DB dibuat oleh binary paket" || bad "DB tidak dibuat (periksa XDG_CONFIG/CACHE_DIR ikut dibuat)"
  if grep -qiE "panicked at|Segmentation fault" "$WORK/run.log"; then bad "binary paket crash"; else ok "tidak ada crash/panic"; fi
  kill "$PID" 2>/dev/null; wait "$PID" 2>/dev/null
fi

printf '\n'
if [[ $fail -ne 0 ]]; then echo "HASIL: GAGAL"; exit 1; fi
echo "HASIL: LULUS (paket .deb Linux terverifikasi)"
exit 0
