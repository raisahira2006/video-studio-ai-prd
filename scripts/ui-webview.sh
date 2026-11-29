#!/usr/bin/env bash
# Uji UI interaktif di **webview sungguhan** (WebKitGTK) lewat WebDriver.
#
# Kenapa ini ada: build TS yang lulus hanya membuktikan tipe benar. Yang tidak
# dibuktikan: tombol benar-benar memanggil IPC, dan hasil IPC sampai ke DOM.
#
# Batas yang disengaja (jangan diklaim lebih):
#   - Ini WebKitGTK di Linux/Xvfb. WebView2 (Windows) dan WKWebView (macOS)
#     TIDAK diuji di sini.
#   - Bukan tauri-driver: kita menjalankan WebKitWebDriver dengan
#     `--automation` + devUrl, sehingga webview diuji **sebagai webview**.
#     Lapisan IPC Tauri tetap diuji lewat scripts/smoke-desktop.sh.
#
# Sifat: GAGAL (bukan skip) bila prasyarat hilang, karena "lulus tanpa
# menjalankan apa pun" adalah cacat yang pernah terjadi di S1.
set -uo pipefail
cd "$(dirname "$0")/.."

ok()  { echo "PASS  $*"; }
bad() { echo "FAIL  $*"; FAIL=$((FAIL+1)); }
FAIL=0

need() {
  command -v "$1" >/dev/null 2>&1 || { echo "GAGAL: butuh '$1'"; exit 2; }
}
need xvfb-run
need node
need WebKitWebDriver

node -e "require.resolve('playwright-core')" 2>/dev/null || {
  echo "GAGAL: playwright-core tidak terpasang (jalankan npm install)"; exit 2;
}

WORK="$(mktemp -d)"
export XDG_DATA_HOME="$WORK/data"
export XDG_RUNTIME_DIR="$WORK/run"
mkdir -p "$XDG_DATA_HOME" "$XDG_RUNTIME_DIR"

cleanup() {
  [[ -n "${DRV_PID:-}" ]] && kill "$DRV_PID" 2>/dev/null
  [[ -n "${VITE_PID:-}" ]] && kill "$VITE_PID" 2>/dev/null
  rm -rf "$WORK"
}
trap cleanup EXIT

# 1. Server dev (frontend saja) — UI diuji di webview, bukan di Chromium.
npm run dev -w @videostudio/desktop -- --port 5199 --strictPort > "$WORK/vite.log" 2>&1 &
VITE_PID=$!
for _ in $(seq 1 60); do
  if grep -q "5199" "$WORK/vite.log" 2>/dev/null && curl -sf http://127.0.0.1:5199/ >/dev/null 2>&1; then break; fi
  kill -0 "$VITE_PID" 2>/dev/null || { echo "GAGAL: vite mati"; tail -20 "$WORK/vite.log"; exit 1; }
  sleep 0.5
done
curl -sf http://127.0.0.1:5199/ >/dev/null || { echo "GAGAL: dev server tidak menjawab"; exit 1; }
ok "dev server hidup di 5199"

# 2. WebKitWebDriver (bukan Chromium): webview Linux yang sebenarnya.
xvfb-run -a WebKitWebDriver --port=4445 --host=127.0.0.1 > "$WORK/driver.log" 2>&1 &
DRV_PID=$!
for _ in $(seq 1 40); do
  curl -sf http://127.0.0.1:4445/status >/dev/null 2>&1 && break
  kill -0 "$DRV_PID" 2>/dev/null || { echo "GAGAL: WebKitWebDriver mati"; tail -20 "$WORK/driver.log"; exit 1; }
  sleep 0.5
done
curl -sf http://127.0.0.1:4445/status >/dev/null || { echo "GAGAL: WebDriver tidak menjawab"; exit 1; }
ok "WebKitWebDriver hidup di 4445"

# 3. Jalankan skrip uji DOM lewat WebDriver.
node scripts/ui-webview-check.mjs http://127.0.0.1:4445 http://127.0.0.1:5199/
RC=$?
if [[ $RC -eq 0 ]]; then ok "uji DOM webview"; else bad "uji DOM webview (rc=$RC)"; fi

printf '\n'
if [[ $FAIL -ne 0 ]]; then echo "HASIL: GAGAL"; exit 1; fi
echo "HASIL: LULUS (UI webview WebKitGTK di Linux/Xvfb)"
