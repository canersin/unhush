#!/bin/sh
# unhush-linux-ARCH.tar.gz uretir.  build.sh x86_64|arm64 CIKTI_KLASORU KOMUT_SATIRI_DERLEMESI [ARAYUZ_DERLEMESI]
# Komut satiri ve servis musl ile duragan derlenir (her dagitimda calisir); arayuz hangi libc ile derlendiyse onu ister.
set -eu
ARCH=$1; OUT=$2; CLI=$3; GUI=${4:-}; HERE=$(cd "$(dirname "$0")" && pwd); D=$OUT/unhush-linux-$ARCH
[ ! -e "$D" ] || { echo "$D zaten var" >&2; exit 1; }
mkdir -p "$D/files"
cp "$CLI/unhush" "$CLI/unhush-service" "$D/files/"
[ -z "$GUI" ] || cp "$GUI/unhush-app" "$D/files/"
cp "$HERE/../../desktop/assets/icon.png" "$HERE/../../desktop/assets/icon.svg" "$HERE/../../LICENSE" "$HERE/../../THIRD-PARTY.md" "$D/files/"
sh "$HERE/../fetch-engine.sh" "linux-$ARCH" "$D/files/engine"
cp "$HERE/install.sh" "$D/"
chmod 755 "$D/install.sh" "$D/files/unhush"*
tar czf "$OUT/unhush-linux-$ARCH.tar.gz" -C "$OUT" "unhush-linux-$ARCH"
