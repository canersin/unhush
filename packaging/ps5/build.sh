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
[ -n "${PS5_PAYLOAD_SDK:-}" ] || { ls -l "$OUT"; exit 0; }

# The icon for the home screen: a folder for /data/homebrew
ID=FAKE10880; APP=$(dirname "$OUT")/$ID; SAMPLE=$PS5_PAYLOAD_SDK/samples/install_app
rm -rf "${APP:?}"; mkdir -p "$APP/sce_sys"
$CC -std=gnu11 -O2 -Wall -Wextra -fno-builtin -DPAYLOAD="\"$OUT\"" -c "$HERE/app.c" -o "$TMP/app.o"
"$PS5_PAYLOAD_SDK/bin/prospero-lld" --static -T "$SAMPLE/eboot.x" -o "$TMP/app.elf" "$TMP/app.o"
python3 "$SAMPLE/make_fself.py" --ptype fake --paid 0x3800000000000022 --auth-info "$(sed -n '/^AUTHINFO/,/[^\\]$/p' "$SAMPLE/Makefile" | tr -d '\\\n' | sed 's/^AUTHINFO *:= *//')" \
    --app-version 0x07590001 --fw-version 0x07590001 "$TMP/app.elf" "$APP/eboot.bin" >/dev/null
cp "$HERE/param.json" "$APP/sce_sys/param.json"
cp "$HERE/icon0.png" "$APP/sce_sys/icon0.png"
ls -l "$OUT" "$APP/eboot.bin"
