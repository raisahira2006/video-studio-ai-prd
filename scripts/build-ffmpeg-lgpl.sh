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
CONFIGURE_ARGS=(
  --disable-gpl --disable-nonfree
  --disable-doc --disable-debug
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
)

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

# Verifikasi hasil + provenance lewat skrip Python (parsing teruji, bukan awk).
python3 scripts/ffmpeg_provenance.py write "$OUT_DIR" "$SRC_CACHE/$TARBALL" || {
  echo "GAGAL: verifikasi konfigurasi/provenance"; exit 1
}
echo "OK  $OUT_DIR/ffmpeg"
echo "OK  provenance: $OUT_DIR/provenance.json"
