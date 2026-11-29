#!/usr/bin/env bash
# Uji UI interaktif di **aplikasi nyata** (Tauri + WebKitGTK), bukan di browser.
#
# Perbedaan dengan scripts/ui-webview.sh:
#   ui-webview.sh   → WebDriver + dev server: membuktikan DOM/CSS/structure
#                     tanpa IPC (mode browser).
#   ui-app-ui.sh    → binary aplikasi sungguhan; UI mengetik & mengklik, dan
#                     hasilnya diperiksa dari DB yang sama yang ditulis command
#                     IPC. Inilah bukti "tombol benar-benar bekerja".
#
# Mekanisme: build debug memuat `ui_test::maybe_run` yang diaktifkan HANYA bila
# VS_UI_TEST_SCRIPT di-set oleh induk (proses uji). Skrip yang sama yang akan
# dipakai penguji manual dikirim ke webview, mengisi form lewat event DOM
# asli, lalu melaporkan hasilnya lewat console → ditangkap log proses.
set -uo pipefail
cd "$(dirname "$0")/.."

BIN="$(cd "$(dirname "${1:-target/debug/video-studio}")" && pwd)/$(basename "${1:-target/debug/video-studio}")"
[[ -x "$BIN" ]] || { echo "GAGAL: binary tidak ada: $BIN"; exit 1; }
command -v xvfb-run >/dev/null || { echo "GAGAL: butuh xvfb-run"; exit 2; }

WORK="$(mktemp -d)"
export XDG_DATA_HOME="$WORK/data" XDG_CONFIG_HOME="$WORK/config" XDG_CACHE_HOME="$WORK/cache"
export XDG_RUNTIME_DIR="$WORK/run"
mkdir -p "$XDG_DATA_HOME" "$XDG_RUNTIME_DIR"; chmod 700 "$XDG_RUNTIME_DIR"
APP_DATA="$XDG_DATA_HOME/space.org.videostudio"
LOG="$WORK/app.log"
fail=0
ok()  { printf 'PASS  %s\n' "$1"; }
bad() { printf 'FAIL  %s\n' "$1"; fail=1; }

cat > "$WORK/ui.js" <<'JS'
// Dijalankan DI DALAM webview aplikasi. Semua interaksi memakai event DOM asli
// (input event + click), bukan memanggil fungsi internal React.
var steps = [];
function q(sel) { return document.querySelector(sel); }
function byText(sel, re) {
  return Array.prototype.slice.call(document.querySelectorAll(sel)).filter(function (e) {
    return re.test(e.textContent || '');
  })[0];
}
function setVal(el, v) {
  var setter = Object.getOwnPropertyDescriptor(el.constructor.prototype, 'value').set;
  setter.call(el, v);
  el.dispatchEvent(new Event('input', { bubbles: true }));
  el.dispatchEvent(new Event('change', { bubbles: true }));
}
function sleep(ms) { return new Promise(function (r) { setTimeout(r, ms); }); }

// React butuh siklus render; tunggu kondisi DOM dengan batas waktu.
async function waitFor(fn, ms) {
  var t0 = Date.now();
  while (Date.now() - t0 < ms) {
    try { if (fn()) return true; } catch (e) {}
    await sleep(120);
  }
  return false;
}

return (async function () {
  // 1. Panel produk harus muncul setelah IPC workspace_list menjawab.
  //    Penanda yang tepat: papan kanban (butuh project_board sukses), bukan
  //    "Proyek baru" yang muncul bersama form sebelum IPC pulih.
  var studioUp = await waitFor(function () { return !!q('#kanban-h'); }, 12000);
  steps.push(['studio tampil setelah IPC', studioUp]);
  if (!studioUp) {
    // Diagnosa: apa yang sebenarnya dirender (bukan menebak).
    var dbg = (document.body.innerText || '').slice(0, 300).replace(/\n/g, ' | ');
    steps.push(['  diagnosa body: ' + dbg, false]);
  }

  // 2. Buat proyek lewat form (submit event asli).
  var title = q('form.card input[placeholder="Judul"]');
  steps.push(['form proyek ada', !!title]);
  if (!title) return steps;
  setVal(title, 'Proyek Uji UI');
  await sleep(150);
  var btn = byText('form.card button', /^Buat$/);
  steps.push(['tombol Buat aktif', !!(btn && !btn.disabled)]);
  if (btn) btn.click();

  var onBoard = await waitFor(function () {
    return /Proyek Uji UI/.test(document.body.innerText);
  }, 12000);
  steps.push(['proyek muncul di papan', onBoard]);

  // 3. Klik kartu → wizard membuka; isi brief lalu simpan.
  var card = byText('.card.project', /Proyek Uji UI/);
  if (card) card.click();
  var wizard = await waitFor(function () { return !!q('.wizard'); }, 8000);
  steps.push(['wizard terbuka', wizard]);

  var topic = q('.wizard input[placeholder="Topik"]');
  if (topic) {
    setVal(topic, 'kopi pagi');
    await sleep(150);
    var save = byText('.wizard button', /^Simpan brief$/);
    steps.push(['tombol simpan brief aktif', !!(save && !save.disabled)]);
    if (save) save.click();
    // Setelah brief tersimpan, langkah berikutnya tidak lagi "E_BRIEF_MISSING".
    var briefOk = await waitFor(function () {
      var t = (q('.wizard') || {}).innerText || '';
      return !/E_BRIEF_MISSING/.test(t);
    }, 10000);
    steps.push(['brief tersimpan (guard lepas)', briefOk]);
  } else {
    steps.push(['input topik ada', false]);
  }

  // 4. Panel library & ekspor tersedia.
  steps.push(['panel library ada', /Library script/.test(document.body.innerText)]);
  steps.push(['panel ekspor ada', /Ekspor varian/.test(document.body.innerText)]);
  return steps;
})()
JS

WEBKIT_DISABLE_COMPOSITING_MODE=1 WEBKIT_DISABLE_DMABUF_RENDERER=1 \
VS_UI_TEST_SCRIPT="$WORK/ui.js" \
  xvfb-run -a -s "-screen 0 1280x900x24" "$BIN" >"$LOG" 2>&1 &
PID=$!

# Tunggu hasil: command `ui_test_result` menulis ui-test-result.json.
RESULT_FILE="$APP_DATA/ui-test-result.json"
RESULT=""
for _ in $(seq 1 120); do
  if [[ -s "$RESULT_FILE" ]]; then RESULT="$(cat "$RESULT_FILE")"; break; fi
  kill -0 "$PID" 2>/dev/null || break
  sleep 0.5
done
kill "$PID" 2>/dev/null
wait "$PID" 2>/dev/null

if [[ -z "$RESULT" ]]; then
  echo "GAGAL: UI tidak melaporkan hasil (berkas $RESULT_FILE kosong)"
  grep -iE "ui-test|error|panic" "$LOG" | tail -15
  exit 1
fi
echo "hasil webview: $RESULT"

python3 - "$RESULT" "$APP_DATA/app.db" <<'PY'
import json, sys, sqlite3
raw, db = sys.argv[1], sys.argv[2]
fail = 0

def ok(m): print("PASS  " + m)
def bad(m):
    global fail
    fail += 1
    print("FAIL  " + m)

try:
    data = json.loads(raw)
except Exception as e:
    print("FAIL  hasil bukan JSON:", e, raw[:200]); sys.exit(1)

if not data.get("ok"):
    print("FAIL  skrip UI error:", data.get("error")); sys.exit(1)

for name, passed in data.get("result") or []:
    (ok if passed else bad)(name)

# Bukti independen: periksa efek UI di DB yang sama (bukan laporan UI).
try:
    con = sqlite3.connect(db, timeout=5)
    con.execute("PRAGMA query_only=ON")
    proj = con.execute("SELECT COUNT(*) FROM project WHERE title='Proyek Uji UI'").fetchone()[0]
    brief = con.execute(
        "SELECT COUNT(*) FROM brief b JOIN project p ON p.id=b.project_id "
        "WHERE p.title='Proyek Uji UI' AND b.topic='kopi pagi'").fetchone()[0]
except Exception as e:
    print("FAIL  tidak bisa membaca DB:", e); sys.exit(1)

(ok if proj == 1 else bad)(f"DB: tepat 1 proyek hasil klik (proj={proj})")
(ok if brief == 1 else bad)(f"DB: brief tersimpan lewat UI (brief={brief})")

print()
print("HASIL:", "LULUS (UI aplikasi nyata, WebKitGTK/Linux)" if fail == 0 else "GAGAL")
sys.exit(0 if fail == 0 else 1)
PY
RC=$?
rm -rf "$WORK"
exit $RC
