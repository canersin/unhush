#!/bin/sh
# Prepares a folder ready to push to the AUR.      aur.sh unhush-bin|unhush-git OUT_DIR [SHA256SUMS]
# SHA256SUMS comes from the GitHub release and is needed for unhush-bin.
set -eu
P=$1; OUT=$2/$1; HERE=$(cd "$(dirname "$0")" && pwd)
V=$(sed -n 's/^version = "\(.*\)"/\1/p' "$HERE/../../../Cargo.toml" | head -1)
mkdir -p "$OUT"; cp "$HERE/$P/PKGBUILD" "$HERE/unhush.install" "$OUT/"
sed -i "s/^pkgver=.*/pkgver=$V/" "$OUT/PKGBUILD"
if [ "$P" = unhush-bin ]; then
    for a in x86_64:amd64 aarch64:arm64; do
        sum=$(awk -v f="unhush_${V}_${a#*:}.deb" '{sub(/^\*/, "", $2)} $2 == f {print $1}' "$3")
        [ -n "$sum" ] || { echo "no checksum for ${a#*:}" >&2; exit 1; }
        sed -i "s/^sha256sums_${a%:*}=.*/sha256sums_${a%:*}=('$sum')/" "$OUT/PKGBUILD"
    done
fi
(cd "$OUT" && makepkg --printsrcinfo > .SRCINFO)
echo "$OUT"
