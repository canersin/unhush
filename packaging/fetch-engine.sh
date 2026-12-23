#!/bin/sh
# Motorun resmi surumunu indirir, SHA-256 ile dogrular ve uygulamanin bekledigi "engine" klasorunu kurar.
#   fetch-engine.sh linux-x86_64|linux-arm64|linux-arm|freebsd-x86_64|android-arm64|android-x86_64|windows-x86_64|macos CIKTI_KLASORU
# Surum degistirirken ozetler de degismeli; sonra "unhush-service check" calistirin.
set -eu
TARGET=$1; OUT=$2; HERE=$(cd "$(dirname "$0")" && pwd)
if [ "$TARGET" = macos ]; then
    NAME=zapret-v72.13; URL=https://github.com/bol-van/zapret/releases/download/v72.13/$NAME.tar.gz
    SUM=25c74e6c5f48963fa244c2955e76694a07c39447245a0457e2efdc74b3317e68
else
    NAME=zapret2-v1.0.9; URL=https://github.com/bol-van/zapret2/releases/download/v1.0.9/$NAME.tar.gz
    SUM=00144e38f19ad1a82e5671310fcf854f0a27a7af3a17e2038b027336eb8caac6
fi
TMP=$(mktemp -d); trap 'rm -rf "$TMP"' EXIT
FILE=${ENGINE_ARCHIVE:-$TMP/engine.tar.gz}   # onceden indirilmis arsiv verilebilir
[ -f "$FILE" ] || curl -fsSL --retry 3 -o "$FILE" "$URL"
GOT=$( (sha256sum "$FILE" 2>/dev/null || shasum -a 256 "$FILE") | cut -d' ' -f1)
[ "$GOT" = "$SUM" ] || { echo "SHA-256 mismatch: $GOT" >&2; exit 1; }
tar xzf "$FILE" -C "$TMP"
SRC=$TMP/$NAME
mkdir -p "$OUT/lua"
case $TARGET in
    macos) cp "$SRC/binaries/mac64/tpws" "$OUT/" ;;
    windows-x86_64) cp "$SRC/binaries/$TARGET/winws2.exe" "$SRC/binaries/$TARGET/cygwin1.dll" "$SRC/binaries/$TARGET/WinDivert.dll" "$SRC/binaries/$TARGET/WinDivert64.sys" "$OUT/" ;;
    linux-*|android-*) cp "$SRC/binaries/$TARGET/nfqws2" "$OUT/" ;;
    freebsd-*) cp "$SRC/binaries/$TARGET/dvtws2" "$OUT/" ;;
    *) echo "unknown target: $TARGET" >&2; exit 1 ;;
esac
if [ "$TARGET" = macos ]; then rmdir "$OUT/lua"; else
    cp "$SRC/lua/zapret-lib.lua" "$SRC/lua/zapret-antidpi.lua" "$HERE/../service/lua/zapret-gui.lua" "$OUT/lua/"
fi
cp "$SRC/docs/LICENSE.txt" "$OUT/LICENSE-zapret.txt"
chmod -R u+rwX,go+rX "$OUT"
echo "$NAME -> $OUT"
