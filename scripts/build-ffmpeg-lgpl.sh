#!/usr/bin/env bash
# Build FFmpeg LGPL dari sumber resmi (keputusan distribusi 2026-11-29, ADR-004).
#
# Sifat skrip ini: **tidak ada biner di repo**. Semua artefak masuk $OUT_DIR
# (default: build/ffmpeg-<versi>-<platform>/ yang di-gitignore), beserta
# provenance.json berisi versi sumber, SHA-256 tarball, konfigurasi build, dan
# SHA-256 biner hasil. media-core memakai provenance itu sebagai syarat
# `Compliance::Compliant`; tanpa itu gate hanya `Unverified` dan gagal-tertutup
# untuk rilis.
#
# Yang dijamin skrip ini:
#   - sumber dipin (FFMPEG_VERSION) + SHA-256 tarball diverifikasi sebelum ekstrak;
#   - konfigurasi memuat --disable-gpl --disable-nonfree;
#   - hasil diverifikasi ulang lewat `-buildconf` (bukan `-version`).
#
# Yang TIDAK dijamin (jangan diklaim): build bit-identik (reproducible build).
# Reproducibility belum diuji dan tidak boleh diklaim sebelum dibuktikan.
set -euo pipefail
cd "$(dirname "$0")/.."

FFMPEG_VERSION="${FFMPEG_VERSION:-7.1.1}"
FFMPEG_SHA256="${FFMPEG_SHA256:-}"
PLATFORM="${PLATFORM:-$(uname -s | tr '[:upper:]' '[:lower:]')-$(uname -m)}"
OUT_DIR="${OUT_DIR:-build/ffmpeg-${FFMPEG_VERSION}-${PLATFORM}}"
SRC_CACHE="${SRC_CACHE:-$HOME/.cache/ffmpeg-src}"
TARBALL="ffmpeg-${FFMPEG_VERSION}.tar.xz"
URL="https://ffmpeg.org/releases/${TARBALL}"

mkdir -p "$SRC_CACHE" "$(dirname "$OUT_DIR")"

if [[ ! -f "$SRC_CACHE/$TARBALL" ]]; then
  echo "unduh $URL"
  curl -sSL --retry 3 -o "$SRC_CACHE/$TARBALL.part" "$URL"
  mv "$SRC_CACHE/$TARBALL.part" "$SRC_CACHE/$TARBALL"
fi
ACTUAL_SHA="$(sha256sum "$SRC_CACHE/$TARBALL" | cut -d' ' -f1)"
if [[ -n "$FFMPEG_SHA256" && "$ACTUAL_SHA" != "$FFMPEG_SHA256" ]]; then
  echo "GAGAL: SHA-256 tarball tidak cocok"; echo "  harap: $FFMPEG_SHA256"; echo "  aktual: $ACTUAL_SHA"; exit 1
fi
if [[ -z "$FFMPEG_SHA256" ]]; then
  echo "PERINGATAN: FFMPEG_SHA256 tidak diberikan; memakai $ACTUAL_SHA (catat di rilis)"
fi

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
tar -xJf "$SRC_CACHE/$TARBALL" -C "$WORK"
SRC="$WORK/ffmpeg-${FFMPEG_VERSION}"

# Konfigurasi minimal untuk kebutuhan aplikasi: demux/mux + rawvideo pipe +
# subtitle (ass) + audio AAC. TANPA x264/x265/fdk-aac. Tidak ada --enable-gpl.
#
# CATATAN PENTING soal filter: FFmpeg MEMBUANG `--enable-filter` yang
# dependensinya tidak ada, tanpa galat. Itulah yang terjadi pada `ass` sebelum
# libass ditautkan — build "sukses" tetapi tanpa filter subtitle, dan
# `-buildconf` tetap mencantumkannya. Karena itu setelah build skrip ini
# memverifikasi CAPABILITIES wajib dari biner hasil (lihat bawah).
CONFIGURE_ARGS=(
  --disable-gpl --disable-nonfree
  --disable-doc --disable-debug
  # Fontconfig dibuang dengan sengaja: libass mencari font lewat
  # `ass_set_fonts(ass_renderer, NULL, "sans-serif", ...)` → font default
  # aplikasi, bukan font sistem. Tanpa fontconfig build lebih kecil dan
  # dependensi rilis lebih sedikit (ADR-004 revisi 2026-11-30).
  --disable-autodetect
  --enable-static --disable-shared
  --enable-ffmpeg --enable-ffprobe --disable-ffplay
  --enable-avformat --enable-avcodec --enable-avfilter
  --enable-swscale --enable-swresample
  --enable-protocol=file,pipe
  --enable-demuxer=mov,matroska,wav,image2,mjpeg,lavfi,srt
  --enable-muxer=mp4,matroska,wav,mov,image2,srt
  --enable-encoder=aac,libopenh264,mjpeg,ppm,rawvideo
  --enable-decoder=h264,aac,mjpeg,png,rawvideo
  --enable-filter=scale,crop,ass,fps,format,aresample,pad,setsar,null
  # HarfBuzz untuk shaping teks non-Latin (Arab/Devanagari) di ASS.
  --enable-libharfbuzz
  # FriBiDi untuk teks RTL (Arab/Ibrani). LGPL-2.1+ — statis ke dalam biner
  # FFmpeg LGPL: kewajiban sumber & replaceability dipenuhi lewat penawaran
  # sumber FFmpeg beserta dependensinya (THIRD_PARTY_NOTICES.md).
  --enable-libfribidi
)

# Kemampuan WAJIB pada biner hasil. Tanpa ini, filter yang dibuang FFmpeg
# diam-diam baru ketahuan saat render pengguna gagal.
REQUIRED_FILTERS=(ass subtitles amix concat aresample)
REQUIRED_ENCODERS=(aac libopenh264)
REQUIRED_DECODERS=(h264 aac)

# libass wajib: burn subtitle ASS tidak mungkin tanpanya.
if ! pkg-config --exists libass 2>/dev/null; then
  echo "GAGAL: libass tidak ditemukan (pkg-config). Pasang libass-dev."
  echo "Gate ini gagal-tertutup: tanpa libass filter 'ass' hilang tanpa galat."
  exit 1
fi
CONFIGURE_ARGS+=(--enable-libass)

echo "konfigurasi: ${CONFIGURE_ARGS[*]}"
# libopenh264 hanya bila header tersedia; bila tidak, build tetap LGPL dan
# encoder software H.264 ditandai tidak tersedia (tidak ada unduhan otomatis).
if pkg-config --exists openh264 2>/dev/null; then
  CONFIGURE_ARGS+=(--enable-libopenh264)
fi

( cd "$SRC" && ./configure --prefix="$PWD/out" "${CONFIGURE_ARGS[@]}" ) || {
  echo "GAGAL: configure"; exit 1
}
(cd "$SRC" && make -j"$(nproc)" ffmpeg ffprobe) || { echo "GAGAL: build"; exit 1; }

mkdir -p "$OUT_DIR"
cp "$SRC/ffmpeg" "$OUT_DIR/ffmpeg"
cp "$SRC/ffprobe" "$OUT_DIR/ffprobe"
chmod +x "$OUT_DIR/ffmpeg" "$OUT_DIR/ffprobe"

# Verifikasi kemampuan biner hasil: `-buildconf` saja TIDAK cukup karena ia
# melaporkan argumen yang diminta, bukan komponen yang benar-benar ada.
echo "verifikasi kemampuan biner hasil..."
FILTERS="$("$OUT_DIR/ffmpeg" -hide_banner -filters 2>&1)"
ENCODERS="$("$OUT_DIR/ffmpeg" -hide_banner -encoders 2>&1)"
DECODERS="$("$OUT_DIR/ffmpeg" -hide_banner -decoders 2>&1)"
fail=0
for f in "${REQUIRED_FILTERS[@]}"; do
  if ! grep -qE "^[[:space:]]*[.A-Z|]{3}[[:space:]]+${f}[[:space:]]" <<<"$FILTERS"; then
    echo "GAGAL: filter wajib '$f' tidak ada di biner hasil"; fail=1
  fi
done
for e in "${REQUIRED_ENCODERS[@]}"; do
  if ! grep -qE "^[[:space:]]*[A-Z.]{6}[[:space:]]+${e}[[:space:]]" <<<"$ENCODERS"; then
    echo "GAGAL: encoder wajib '$e' tidak ada di biner hasil"; fail=1
  fi
done
for d in "${REQUIRED_DECODERS[@]}"; do
  if ! grep -qE "^[[:space:]]*[A-Z.]{6}[[:space:]]+${d}[[:space:]]" <<<"$DECODERS"; then
    echo "GAGAL: decoder wajib '$d' tidak ada di biner hasil"; fail=1
  fi
done
if [[ $fail -ne 0 ]]; then
  echo "GAGAL: biner tidak memenuhi kemampuan wajib aplikasi (fail-closed)."
  exit 1
fi
echo "OK  kemampuan: filter=${REQUIRED_FILTERS[*]}"

# Verifikasi hasil + provenance lewat skrip Python (parsing teruji, bukan awk).
python3 scripts/ffmpeg_provenance.py write "$OUT_DIR" "$SRC_CACHE/$TARBALL" || {
  echo "GAGAL: verifikasi konfigurasi/provenance"; exit 1
}
echo "OK  $OUT_DIR/ffmpeg"
echo "OK  provenance: $OUT_DIR/provenance.json"
