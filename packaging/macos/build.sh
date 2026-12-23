#!/bin/bash
# Unhush.app ve DMG uretir; macOS'ta calisir.  build.sh SURUM CIKTI_KLASORU DERLEME_KLASORU...
# Birden cok derleme klasoru (arm64, x86_64) verilirse tek evrensel dosyada birlestirilir.
set -euo pipefail
VER=$1; OUT=$2; shift 2; HERE=$(cd "$(dirname "$0")" && pwd)
APP="$OUT/dmg/Unhush.app"; M="$APP/Contents/MacOS"
[ ! -e "$OUT/dmg" ] || { echo "$OUT/dmg already exists" >&2; exit 1; }
mkdir -p "$M" "$APP/Contents/Resources"
for f in unhush unhush-app unhush-service; do lipo -create "${@/%//$f}" -output "$M/$f"; done
sh "$HERE/../fetch-engine.sh" macos "$M/engine"
mv "$M/engine/LICENSE-zapret.txt" "$APP/Contents/Resources/"
cp "$HERE/../../LICENSE" "$HERE/../../THIRD-PARTY.md" "$APP/Contents/Resources/"
T="$OUT/icon.iconset"; mkdir -p "$T"
for s in 16 32 128 256; do
    sips -z $s $s "$HERE/icon.png" --out "$T/icon_${s}x${s}.png" >/dev/null
    sips -z $((s * 2)) $((s * 2)) "$HERE/icon.png" --out "$T/icon_${s}x${s}@2x.png" >/dev/null
done
iconutil -c icns "$T" -o "$APP/Contents/Resources/app.icns"
cat > "$APP/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleName</key><string>Unhush</string>
<key>CFBundleIdentifier</key><string>app.unhush</string>
<key>CFBundleExecutable</key><string>unhush-app</string>
<key>CFBundleIconFile</key><string>app</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>$VER</string>
<key>CFBundleVersion</key><string>$VER</string>
<key>LSMinimumSystemVersion</key><string>11.0</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
EOF
chmod 755 "$M"/unhush* "$M/engine/tpws"; xattr -cr "$APP"
# Apple hesabi olmadan yerel imza: ilk acilista Gizlilik ve Guvenlik'ten izin gerekir
codesign --force --sign - "$M/engine/tpws" "$M/unhush" "$M/unhush-service"
codesign --force --sign - "$APP"
codesign --verify --strict "$APP"
ln -s /Applications "$OUT/dmg/Applications"
hdiutil create -quiet -volname Unhush -srcfolder "$OUT/dmg" -fs HFS+ -format ULMO "$OUT/unhush-macos.dmg"
ls -l "$OUT/unhush-macos.dmg"
