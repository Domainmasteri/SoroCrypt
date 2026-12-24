#!/usr/bin/env bash
# Download only the pinned Mozilla distribution. No installer hooks.
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p .cache
pkg=.cache/pdfjs-dist-6.5.438.tgz
temp=$(mktemp .cache/pdfjs-XXXXXX)
trap 'rm -f "$temp"' EXIT
curl --proto '=https' -fsS --retry 2 -o "$temp" "https://registry.npmjs.org/pdfjs-dist/-/${pkg##*/}"
python3 scripts/pdf_assets.py "$temp"
mv "$temp" "$pkg"
echo 'PDF.js OK'
