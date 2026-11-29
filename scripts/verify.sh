#!/usr/bin/env bash
# Gerbang verifikasi Video Studio — satu perintah, keluar 1 bila ada yang gagal.
# Dipakai lokal dan di CI (docs/ci/verify.yml).
set -uo pipefail
cd "$(dirname "$0")/.."

fail=0
run() {
  local name="$1"; shift
  printf '\n=== %s\n' "$name"
  if "$@"; then
    :
  else
    fail=1
    printf 'GAGAL: %s\n' "$name"
  fi
}

# Gerbang dokumen & data (selalu wajib).
run "Skema & konformansi"      python3 db/tests/conformance.py
run "Paritas instalasi 3 OS"   python3 db/check_parity.py
run "Integritas skill"         python3 skills/check_skills.py
run "Traceability FR -> QA"    python3 docs/tests/check_traceability.py
run "Tautan & referensi dokumen" python3 docs/tests/check_links.py

# Gerbang kode: dijalankan bila toolchain tersedia. Bila tidak, gerbang
# **GAGAL** (bukan dilewati diam-diam) — kecuali VS_ALLOW_MISSING_TOOLCHAIN=1
# untuk lingkungan yang memang tidak memasang Rust/Node.
skip_or_fail() { # $1 = nama, $2 = perintah pengecek
  local name="$1"; shift
  if "$@" >/dev/null 2>&1; then
    return 1
  fi
  printf 'TIDAK TERSEDIA: %s\n' "$name"
  if [[ "${VS_ALLOW_MISSING_TOOLCHAIN:-0}" == "1" ]]; then
    printf 'SKIP (VS_ALLOW_MISSING_TOOLCHAIN=1): %s\n' "$name"
    return 1
  fi
  fail=1
  printf 'GAGAL: %s tidak tersedia\n' "$name"
  return 1
}

# Biner FFmpeg/ffprobe untuk uji media. Bila tidak ada, uji media DILEWATI —
# kecuali VS_REQUIRE_MEDIA_BINS=1 (dipakai di sini supaya gerbang tidak
# melaporkan LULUS tanpa bukti encode). Bangun dulu: scripts/build-ffmpeg-lgpl.sh
if [[ -z "${VS_FFMPEG:-}" ]]; then
  for cand in build/ffmpeg-*/ffmpeg; do
    if [[ -x "$cand" ]]; then
      export VS_FFMPEG="$PWD/$cand"
      export VS_FFPROBE="$PWD/${cand%ffmpeg}ffprobe"
      break
    fi
  done
fi
[[ -n "${VS_FFMPEG:-}" ]] && export VS_REQUIRE_MEDIA_BINS=1

if command -v cargo >/dev/null 2>&1 || [[ -x "$HOME/.cargo/bin/cargo" ]]; then
  export PATH="$HOME/.cargo/bin:$PATH"
  run "Rust: format"   cargo fmt --all -- --check
  run "Rust: clippy"   cargo clippy --workspace --all-targets -- -D warnings
  run "Rust: uji"      cargo test --workspace --all-targets
else
  skip_or_fail "cargo" true
fi

if command -v npm >/dev/null 2>&1 && [[ -d node_modules ]]; then
  run "JS: kontrak IPC"      npm test
  run "Renderer: QA-RD-01"   npm test -w @videostudio/renderer
  run "JS: typecheck+build"  npm run build
else
  skip_or_fail "npm/node_modules" true
fi

# UI di webview sungguhan (WebKitGTK/Xvfb) — DOM, bukan hanya tipe TS.
# Gagal bila prasyarat (WebKitWebDriver/xvfb) tidak ada: "lulus tanpa
# menjalankan apa pun" adalah cacat yang pernah terjadi.
if [[ "${VS_SKIP_UI_WEBVIEW:-0}" == "1" ]]; then
  echo "SKIP  UI: webview (VS_SKIP_UI_WEBVIEW=1)"
else
  run "UI: webview DOM" bash scripts/ui-webview.sh
fi

# INS-13: paritas tiga OS untuk preflight installer (PRD FR-16.11).
run "Installer: paritas 3 OS" python3 scripts/check-installer-parity.py

printf '\n========================================\n'
if [ "$fail" -ne 0 ]; then
  echo "HASIL KESELURUHAN: GAGAL"
  exit 1
fi
echo "HASIL KESELURUHAN: LULUS"
