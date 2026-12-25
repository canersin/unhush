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
    # Its main() becomes a thread of ours, and we call its run()
    more=; [ $f = proxy ] && more=-Drun=ciadpi_run
    $CC $more -D_DEFAULT_SOURCE -Dmain=ciadpi_main -I"$BYEDPI_DIR" -std=c99 -O2 -w -c "$BYEDPI_DIR/$f.c" -o "$TMP/$f.o"
done
BUILD=$(cat "$HERE/unhush-ps5.c" "$HERE/page.html" "$HERE/app.c" | cksum | cut -d ' ' -f 1)
$CC -D_DEFAULT_SOURCE -D_GNU_SOURCE -DPAGE="\"$HERE/page.html\"" -DBUILD="\"$BUILD\"" ${PS5_PAYLOAD_SDK:+-D__PROSPERO__} -std=gnu11 -O2 -Wall -Wextra -c "$HERE/unhush-ps5.c" -o "$TMP/unhush.o"
$CC "$TMP"/*.o -lpthread ${PS5_PAYLOAD_SDK:+-lSceSystemService -lSceUserService -lSceNetCtl} -o "$OUT"
[ -n "${PS5_PAYLOAD_SDK:-}" ] || { ls -l "$OUT"; exit 0; }

# The icon for the home screen: a folder for /data/homebrew. The converter that makes a title out of an ELF is a GPL project of its own.
BOILER=470695e0c557f99ff2df0e36e4df713c5e636526
: "${BOILER_DIR:=$TMP/boiler}"
[ -d "$BOILER_DIR" ] || {
    git init -q "$BOILER_DIR" && git -C "$BOILER_DIR" fetch -q --depth 1 https://github.com/drakmor/ps5-native-app-boilerplate "$BOILER" && git -C "$BOILER_DIR" checkout -q FETCH_HEAD
}
ID=FAKE10880; APP=$(dirname "$OUT")/$ID; NATIVE=$BOILER_DIR/tooling/native; LIB=$PS5_PAYLOAD_SDK/target/lib
rm -rf "${APP:?}"; mkdir -p "$APP/sce_sys" "$APP/sce_module"
clang++ -std=c++20 -O2 "$NATIVE/native_app_builder.cpp" "$NATIVE/self_container.cpp" "$NATIVE/elf_object.cpp" "$NATIVE/sce_module_writer.cpp" -lz -o "$TMP/tool" &
clang++ -std=c++20 -O2 "$NATIVE/libc_builder.cpp" -o "$TMP/libc" &
wait
title() { PS5_CLANG=clang sh "$BOILER_DIR/tooling/prospero-clang18" -O2 -Wall -Wextra -ffunction-sections -fdata-sections -ffile-prefix-map="$HERE=ps5" "$@"; }
title -std=gnu11 -DPAYLOAD="\"$OUT\"" -DBUILD="\"$BUILD\"" -c "$HERE/app.c" -o "$TMP/app.obj"
# The startup code needs two types from the C++ library, which an SDK built from source does not have
mkdir "$TMP/inc"
printf '#include <stddef.h>\nnamespace std { using ::size_t; }\n' >"$TMP/inc/cstddef"
printf '#include <stdint.h>\nnamespace std { using ::uint8_t; using ::uint64_t; }\n' >"$TMP/inc/cstdint"
title -I"$TMP/inc" -std=c++20 -fno-exceptions -fno-rtti -c "$NATIVE/app_crt.cpp" -o "$TMP/crt.obj"
"$PS5_PAYLOAD_SDK/bin/prospero-lld" -T "$NATIVE/ps5-pie.ld" --eh-frame-hdr --version-script "$NATIVE/app-symbols.map" -e _start \
    -o "$TMP/pie.elf" "$TMP/crt.obj" "$TMP/app.obj" --as-needed "$LIB"/*.so
"$TMP/tool" link --in "$TMP/pie.elf" --out "$TMP/eboot.elf" --stub-dir "$LIB" --module-sdk 0x02000009 --companion-sdk 0x08050001 --file-name eboot.elf
"$TMP/tool" self --sign --in "$TMP/eboot.elf" --out "$APP/eboot.bin" --magic 0x1D3D154F
"$TMP/libc" "$NATIVE/runtime/api-surface.txt" "$NATIVE/runtime/imports.txt" "$TMP/libc.elf"
"$TMP/tool" self --sign --in "$TMP/libc.elf" --out "$APP/sce_module/libc.prx"
(cd "$APP/sce_module" && sha256sum -c "$BOILER_DIR/runtime/libc.prx.sha256")
cp "$HERE/param.json" "$HERE/icon0.png" "$APP/sce_sys/"
ls -l "$OUT" "$APP/eboot.bin"
