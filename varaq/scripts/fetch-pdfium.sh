#!/usr/bin/env bash
# PDFium kutubxonasini yuklab, ./pdfium papkasiga joylaydi.
# Ishlatish: scripts/fetch-pdfium.sh [platforma]
#   platforma: mac-univ | mac-arm64 | mac-x64 | win-x64 | linux-x64 (standart: joriy tizim)
set -euo pipefail

PDFIUM_VERSION="${PDFIUM_VERSION:-8206}"

platform="${1:-}"
if [[ -z "$platform" ]]; then
  case "$(uname -s)-$(uname -m)" in
    Darwin-arm64) platform=mac-arm64 ;;
    Darwin-x86_64) platform=mac-x64 ;;
    Linux-x86_64) platform=linux-x64 ;;
    MINGW*|MSYS*|CYGWIN*) platform=win-x64 ;;
    *) echo "Noma'lum platforma: $(uname -s)-$(uname -m)" >&2; exit 1 ;;
  esac
fi

cd "$(dirname "$0")/.."
url="https://github.com/bblanchon/pdfium-binaries/releases/download/chromium%2F${PDFIUM_VERSION}/pdfium-${platform}.tgz"
echo "Yuklanmoqda: $url"
rm -rf pdfium && mkdir -p pdfium
curl -fsSL "$url" | tar xz -C pdfium

# Windows arxivida DLL bin/ ichida bo'ladi — qolganlari bilan bir joyga qo'yamiz.
if [[ -f pdfium/bin/pdfium.dll ]]; then
  mkdir -p pdfium/lib && cp pdfium/bin/pdfium.dll pdfium/lib/
fi
echo "Tayyor: $(ls pdfium/lib)"
