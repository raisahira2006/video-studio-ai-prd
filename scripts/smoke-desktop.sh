#!/usr/bin/env bash
# Smoke test proses nyata (Linux): jalankan aplikasi desktop sungguhan di Xvfb.
# Tiga tingkat bukti dibedakan tegas:
#
#   T1 proses      — proses hidup, tidak panic, shutdown SIGTERM bersih.
#   T2 persistensi — DB di AppDataDir dibuat saat startup dengan baseline +
#                    migrasi 002/003 + history versi sesuai rencana migrasi.
#   T3 IPC         — webview memanggil `app_db_status` dan `app_info` lewat
#                    `invoke` dan menerima jawaban. Bukti: `smoke-marker.json`
#                    yang HANYA ditulis command `smoke_marker` (didaftarkan
#                    khusus build debug) setelah kedua jawaban diterima.
#
# Tidak dibuktikan di sini: interaksi UI (klik/ketik) — tidak ada WebDriver.
# Uji `cargo test -p video-studio` menguji logika command langsung, dan itu
# BUKAN bukti IPC; lihat docs/SLICE-S0.md.
#
# Pemakaian: bash scripts/smoke-desktop.sh [path-binary]
set -uo pipefail
cd "$(dirname "$0")/.."

BIN="$(cd "$(dirname "${1:-target/debug/video-studio}")" && pwd)/$(basename "${1:-target/debug/video-studio}")"
[[ -x "$BIN" ]] || { echo "GAGAL: binary tidak ada: $BIN (cargo build -p video-studio)"; exit 1; }
command -v xvfb-run >/dev/null || { echo "SKIP: xvfb-run tidak tersedia"; exit 0; }

WORK="$(mktemp -d)"
export XDG_DATA_HOME="$WORK/data" XDG_CONFIG_HOME="$WORK/config" XDG_CACHE_HOME="$WORK/cache"
export XDG_RUNTIME_DIR="$WORK/run"
mkdir -p "$XDG_DATA_HOME" "$XDG_RUNTIME_DIR"
chmod 700 "$XDG_RUNTIME_DIR"
LOG="$WORK/app.log"
APP_DATA="$XDG_DATA_HOME/space.org.videostudio"
fail=0
ok()   { printf 'PASS  %s\n' "$1"; }
bad()  { printf 'FAIL  %s\n' "$1"; fail=1; }

# WEBKIT_DISABLE_COMPOSITING_MODE: Xvfb tanpa GPU; tanpa ini WebKitGTK tidak
# bisa membuat konteks render. Penyesuaian headless, bukan pelonggaran uji.
start=$(date +%s)
WEBKIT_DISABLE_COMPOSITING_MODE=1 WEBKIT_DISABLE_DMABUF_RENDERER=1 \
  xvfb-run -a -s "-screen 0 1280x800x24" "$BIN" >"$LOG" 2>&1 &
PID=$!
TMO=$(( start + 70 ))

# Nilai dari SQLite; WAL bisa belum di-checkpoint selama app hidup, jadi DB
# dibaca lewat file -wal yang sama (mode=ro tetap bisa melihatnya).
DBQ() {
  # Mode tulis (bukan ro): koneksi read-only tidak selalu menerapkan rangkaian
  # WAL proses lain, sehingga melihat snapshot lama. Koneksi biasa cukup
  # membaca data aktual tanpa mengubah apa pun di sini.
  python3 - "$APP_DATA/app.db" "$1" 2>/dev/null <<'PY'
import sqlite3, sys
try:
    con = sqlite3.connect(sys.argv[1], timeout=5)
    con.execute("PRAGMA query_only=ON")
    print(con.execute(sys.argv[2]).fetchone()[0])
except Exception:
    pass
PY
}

# ---------------------------------------------------------------- T1 proses
if for _ in $(seq 1 20); do kill -0 "$PID" 2>/dev/null || exit 1; sleep 0.5; done; then
  ok "T1 proses hidup 10 detik"
else
  bad "T1 proses keluar terlalu cepat"
fi
if grep -qiE "panicked at" "$LOG"; then bad "T1 panic di log"; else ok "T1 tidak ada panic di log"; fi

# ------------------------------------------------------ T3 + T2 (jajak pendapat)
MARKER="$APP_DATA/smoke-marker.json"
while :; do
  M="$(cat "$MARKER" 2>/dev/null || true)"
  V="$(DBQ "SELECT MAX(version) FROM schema_migrations")"
  [[ -n "$M" && "$V" == "2" ]] && break
  [[ $(date +%s) -gt $TMO ]] && break
  kill -0 "$PID" 2>/dev/null || break
  sleep 0.5
done

if [[ -n "$M" ]]; then
  ok "T3 marker IPC ditulis oleh smoke_marker"
  ok "T3 marker IPC: $M"
  [[ "$M" == *'"dbOk":true'* ]] && ok "T3 app_db_status → ok=true" || bad "T3 app_db_status tidak ok"
  [[ "$M" == *"\"schemaVersion\":3"* ]] && ok "T3 versi skema via IPC = 3" || bad "T3 versi skema via IPC salah (harap 3)"
  [[ "$M" == *'"appVersion":"0.1.0"'* ]] && ok "T3 app_info → versi 0.1.0" || bad "T3 app_info versi salah"
  # Command fitur (S7+) di proses nyata: harus "ok:<n>" (DB punya ≥1 workspace dari seed).
  [[ "$M" == *'"featureWorkspaceList":"ok:'* ]] && ok "T3 command fitur workspace_list hidup" || bad "T3 workspace_list gagal: $(grep -o '"featureWorkspaceList":"[^"]*"' <<<"$M")"
else
  bad "T3 marker IPC tidak muncul dalam 70 detik"
fi

# `DbStatus.tables` di Rust menghitung SEMUA tabel (termasuk internal
# `sqlite_*`); angka itu yang dilaporkan IPC. Samakan definisinya di sini,
# bukan membandingkan dua definisi berbeda.
T="$(DBQ "SELECT COUNT(*) FROM sqlite_master WHERE type='table'")"
IL="$(DBQ "SELECT COUNT(*) FROM sqlite_master WHERE name='item_library_event'")"
[[ "$T" == "60" ]] && ok "T2 tabel=$T (53 baseline non-internal + item_library_event + item_library_state + schema_migrations + 4 internal sqlite_*)" || bad "T2 tabel='$T', harap 60"
# Versi tertinggi mengikuti rencana migrasi di media-core (003 sejak S5-A).
[[ "$V" == "3"  ]] && ok "T2 history versi=$V" || bad "T2 history versi='$V', harap 3"
[[ "$IL" == "1" ]] && ok "T2 migrasi 002 diterapkan" || bad "T2 tabel migrasi 002 tidak ada"
IDX="$(DBQ "SELECT COUNT(*) FROM sqlite_master WHERE name='ux_unit_request'")"
[[ "$IDX" == "1" ]] && ok "T2 migrasi 003 diterapkan (indeks antrean)" || bad "T2 indeks migrasi 003 tidak ada"

# ---------------------------------------------------------------- T1 shutdown
kill -TERM "$PID" 2>/dev/null
for _ in $(seq 1 40); do kill -0 "$PID" 2>/dev/null || break; sleep 0.25; done
if kill -0 "$PID" 2>/dev/null; then
  kill -KILL "$PID" 2>/dev/null
  bad "T1 proses tidak berhenti setelah SIGTERM"
else
  wait "$PID" 2>/dev/null; rc=$?
  if grep -qiE "panicked at|Segmentation fault" "$LOG"; then bad "T1 shutdown melaporkan crash"; else ok "T1 shutdown tanpa crash (exit=$rc)"; fi
fi

printf '\nWaktu total: %ss\n' "$(( $(date +%s) - start ))"
if [[ $fail -ne 0 ]]; then
  echo "--- 40 baris log terakhir ---"; tail -40 "$LOG"
  echo "WORK=$WORK (dipertahankan untuk investigasi)"
  echo "HASIL: GAGAL"; exit 1
fi
echo "HASIL: LULUS (T1 proses + T2 persistensi + T3 IPC via marker)"
rm -rf "$WORK"
