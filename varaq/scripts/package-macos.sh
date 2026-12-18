#!/usr/bin/env bash
# macOS uchun universal (Apple Silicon + Intel) Varaq.app, .dmg va .pkg yig'adi.
# Faqat macOS'da ishlaydi (Xcode Command Line Tools kerak).
# Natija: dist/Varaq-<versiya>-macos.dmg va dist/Varaq-<versiya>-macos.pkg
set -euo pipefail
cd "$(dirname "$0")/.."

version=$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)
export MACOSX_DEPLOYMENT_TARGET=11.0

echo "==> Rust target'lari"
rustup target add aarch64-apple-darwin x86_64-apple-darwin

echo "==> PDFium (universal)"
if [[ ! -f pdfium/lib/libpdfium.dylib ]] || ! lipo -info pdfium/lib/libpdfium.dylib | grep -q x86_64; then
  scripts/fetch-pdfium.sh mac-univ
fi

echo "==> Yig'ish"
cargo build --release --target aarch64-apple-darwin
cargo build --release --target x86_64-apple-darwin

rm -rf dist && mkdir -p dist
app=dist/Varaq.app
mkdir -p "$app/Contents/MacOS" "$app/Contents/Frameworks" "$app/Contents/Resources"
lipo -create -output "$app/Contents/MacOS/varaq" \
  target/aarch64-apple-darwin/release/varaq \
  target/x86_64-apple-darwin/release/varaq
cp pdfium/lib/libpdfium.dylib "$app/Contents/Frameworks/"
[[ -f pdfium/LICENSE ]] && cp pdfium/LICENSE "$app/Contents/Resources/PDFium-LICENSE.txt"
sed "s/__VERSION__/$version/g" packaging/macos/Info.plist > "$app/Contents/Info.plist"
printf 'APPL????' > "$app/Contents/PkgInfo"

echo "==> Ikonka"
iconset=dist/Varaq.iconset
mkdir -p "$iconset"
for size in 16 32 128 256 512; do
  sips -z $size $size assets/icon.png --out "$iconset/icon_${size}x${size}.png" >/dev/null
  double=$((size * 2))
  sips -z $double $double assets/icon.png --out "$iconset/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$iconset" -o "$app/Contents/Resources/Varaq.icns"
rm -rf "$iconset"

echo "==> Imzo (ad-hoc)"
codesign --force --sign - "$app/Contents/Frameworks/libpdfium.dylib"
codesign --force --sign - "$app"
codesign --verify --verbose "$app"
lipo -info "$app/Contents/MacOS/varaq"

echo "==> .dmg"
stage=dist/dmg
mkdir -p "$stage"
cp -R "$app" "$stage/"
ln -s /Applications "$stage/Applications"
hdiutil create -volname "Varaq $version" -srcfolder "$stage" -ov -format UDZO \
  "dist/Varaq-$version-macos.dmg"
rm -rf "$stage"

echo "==> .pkg"
root=dist/pkgroot
mkdir -p "$root"
cp -R "$app" "$root/"
pkgbuild --analyze --root "$root" dist/component.plist
# Ilova har doim /Applications ga o'rnatilsin, boshqa joydagi nusxasiga emas.
plutil -replace 0.BundleIsRelocatable -bool NO dist/component.plist
pkgbuild --root "$root" --component-plist dist/component.plist \
  --identifier uz.varaq.app --version "$version" \
  --install-location /Applications "dist/Varaq-$version-macos.pkg"
rm -rf "$root" dist/component.plist

ls -lh dist
