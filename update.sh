#!/bin/sh
# Memperbarui instalasi Kartel Studio yang sudah ada dengan source
# dari folder ini. Cara pakai:
#
#   ./update.sh /path/ke/folder/instalasi-lama
#
# Contoh bila instalasi lama ada di Downloads:
#
#   ./update.sh ~/Downloads/multiakun
#
# Script ini menyalin seluruh source baru ke folder tujuan, kecuali
# node_modules dan src-tauri/target milik instalasi lama, supaya
# tidak perlu npm install dan compile ulang dari nol. Data akun dan
# sesi login tinggal di folder Application Support, tidak disentuh.
set -eu

SRC="$(cd "$(dirname "$0")" && pwd)"
DST="${1:-}"

if [ -z "$DST" ]; then
  echo "Pakai: ./update.sh /path/ke/folder/instalasi-lama" >&2
  exit 1
fi

mkdir -p "$DST"

if command -v rsync >/dev/null 2>&1; then
  rsync -a \
    --exclude node_modules \
    --exclude src-tauri/target \
    --exclude .git \
    "$SRC"/ "$DST"/
else
  # Cadangan tanpa rsync: salin per bagian yang dikenal.
  cp -R "$SRC/ui" "$DST/"
  cp -R "$SRC/src-tauri" "$DST/" 2>/dev/null || true
  rm -rf "$DST/src-tauri/target"
  cp "$SRC/package.json" "$SRC/README.md" "$SRC/CHANGELOG.md" \
     "$SRC/LICENSE" "$SRC/update.sh" "$DST/"
  mkdir -p "$DST/docs"
  cp -R "$SRC/docs/." "$DST/docs/"
fi

echo "Source Kartel Studio sudah diperbarui di: $DST"
echo "Berikutnya: cd \"$DST\" lalu npm run dev"
