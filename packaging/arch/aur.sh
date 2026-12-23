#!/bin/sh
# Fills in the recipes and writes dist/aur/unhush-bin and dist/aur/unhush-git, ready to copy to the AUR.
#   packaging/arch/aur.sh [VERSION] [PKGREL]      VERSION: a published release, default: Cargo.toml
# Checksums come from the published files themselves. Needs curl and makepkg; run it as a normal user.
set -eu
HERE=$(cd "$(dirname "$0")" && pwd); ROOT=$(cd "$HERE/../.." && pwd); OUT=$ROOT/dist/aur
V=${1:-$(sed -n 's/^version = "\(.*\)"/\1/p' "$ROOT/Cargo.toml" | head -1)}; REL=${2:-1}
TMP=$(mktemp -d); trap 'rm -rf "$TMP"' EXIT
sum() { sha256sum "$1" | cut -d' ' -f1; }
published() {
    curl -fsSL --retry 3 -o "$TMP/$1" "https://github.com/canersin/unhush/releases/download/v$V/$1" || { echo "v$V: $1 is not published" >&2; exit 1; }
}
published unhush-linux-x86_64.tar.gz
published unhush-linux-arm64.tar.gz
rm -rf "$OUT"; mkdir -p "$OUT/unhush-bin" "$OUT/unhush-git"
cp "$HERE/unhush.install" "$OUT/unhush-git/"
cp "$HERE/unhush.install" "$ROOT/packaging/linux/unhush.service" "$ROOT/packaging/linux/unhush.desktop" "$OUT/unhush-bin/"
sed "s/@VERSION@/$V/; s/@SHA256@/$(sum "$TMP/unhush-linux-x86_64.tar.gz")/; s/@SHA256_AARCH64@/$(sum "$TMP/unhush-linux-arm64.tar.gz")/
s/@SHA256_SERVICE@/$(sum "$ROOT/packaging/linux/unhush.service")/; s/@SHA256_DESKTOP@/$(sum "$ROOT/packaging/linux/unhush.desktop")/; s/^pkgrel=.*/pkgrel=$REL/" \
    "$HERE/unhush-bin/PKGBUILD" > "$OUT/unhush-bin/PKGBUILD"
sed "s/^pkgver=.*/pkgver=$V/; s/^pkgrel=.*/pkgrel=$REL/" "$HERE/unhush-git/PKGBUILD" > "$OUT/unhush-git/PKGBUILD"
! grep -n '@[A-Z0-9_]*@' "$OUT"/*/PKGBUILD
for p in unhush-bin unhush-git; do (cd "$OUT/$p" && makepkg --printsrcinfo > .SRCINFO); done
ls -A "$OUT"/*
