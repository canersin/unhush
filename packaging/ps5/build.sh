#!/bin/sh
# Builds unhush-ps5.elf.   PS5_PAYLOAD_SDK=/opt/ps5-payload-sdk packaging/ps5/build.sh [OUT]
# Needs https://github.com/ps5-payload-dev/sdk, clang and lld. ByeDPI's source can be given with BYEDPI_DIR.
# CC=... builds the same program for this computer instead, for trying it out.
set -eu
HERE=$(cd "$(dirname "$0")" && pwd); OUT=${1:-unhush-ps5.elf}
BYEDPI=$(sed -n 's/^BYEDPI=//p' "$HERE/../android/build-native.sh")
TMP=$(mktemp -d); trap 'rm -rf "$TMP"' EXIT
[ -n "${BYEDPI_DIR:-}" ] || {
    BYEDPI_DIR=$TMP/byedpi
    git init -q "$BYEDPI_DIR" && git -C "$BYEDPI_DIR" fetch -q --depth 1 https://github.com/hufrea/byedpi "$BYEDPI" && git -C "$BYEDPI_DIR" checkout -q FETCH_HEAD
}
: "${CC:=${PS5_PAYLOAD_SDK:?}/bin/prospero-clang}"
CC="$CC -ffile-prefix-map=$BYEDPI_DIR=byedpi -ffile-prefix-map=$HERE=ps5"
for f in packets main conev proxy desync mpool extend; do
    # Its main() becomes a thread of ours
    $CC -D_DEFAULT_SOURCE -Dmain=ciadpi_main -I"$BYEDPI_DIR" -std=c99 -O2 -w -c "$BYEDPI_DIR/$f.c" -o "$TMP/$f.o"
done
$CC -D_DEFAULT_SOURCE ${PS5_PAYLOAD_SDK:+-D__PROSPERO__} -std=gnu11 -O2 -Wall -Wextra -c "$HERE/unhush-ps5.c" -o "$TMP/unhush.o"
$CC "$TMP"/*.o -lpthread -o "$OUT"
ls -l "$OUT"
