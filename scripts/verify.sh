#!/usr/bin/env bash
# Gerbang verifikasi Video Studio — satu perintah, keluar 1 bila ada yang gagal.
# Dipakai lokal dan di CI (.github/workflows/verify.yml).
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

run "Skema & konformansi"      python3 db/tests/conformance.py
run "Paritas instalasi 3 OS"   python3 db/check_parity.py
run "Integritas skill"         python3 skills/check_skills.py
run "Traceability FR -> QA"    python3 docs/tests/check_traceability.py
run "Tautan & referensi dokumen" python3 docs/tests/check_links.py

printf '\n========================================\n'
if [ "$fail" -ne 0 ]; then
  echo "HASIL KESELURUHAN: GAGAL"
  exit 1
fi
echo "HASIL KESELURUHAN: LULUS"
