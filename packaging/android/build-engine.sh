#!/bin/sh
# Builds the root engine (nfqws2) for Android from source, with everything it links to.
#   build-engine.sh OUT_DIR arm64-v8a|x86_64 ...      -> OUT_DIR/ABI/nfqws2 and OUT_DIR/lua
# Needs ANDROID_NDK_HOME, make, a C compiler for this computer, curl, git and bzip2.
# Options follow zapret2's own release build (.github/workflows/build.yml there).
set -eu
export LC_ALL=C   # files are always taken in the same order
OUT=$1; shift; API=26
ZAPRET=7ed891086e276c9b749825d4d4b4d4e23180a593   # v1.0.9, the version in fetch-engine.sh
LUAJIT=dcc9c9ee67e1a5d3d636bd7745e95ddb4a1c70bc   # v2.1-20250826
mkdir -p "$OUT"; OUT=$(cd "$OUT" && pwd)
TMP=$(mktemp -d); trap 'rm -rf "$TMP"' EXIT
source_at() { # DIR REPOSITORY COMMIT: the commit id is a digest of the content
    git init -q "$1" && git -C "$1" fetch -q --depth 1 "https://github.com/$2" "$3" && git -C "$1" checkout -q FETCH_HEAD
}
netfilter() { # NAME VERSION SHA256
    curl -fsSL --retry 5 -o "$TMP/$1.tar.bz2" "https://www.netfilter.org/pub/$1/$1-$2.tar.bz2"
    echo "$3  $TMP/$1.tar.bz2" | sha256sum -c - >/dev/null
    mkdir "$TMP/$1" && tar xjf "$TMP/$1.tar.bz2" -C "$TMP/$1" --strip-components=1
}
source_at "$TMP/zapret2" bol-van/zapret2 $ZAPRET
source_at "$TMP/luajit" openresty/luajit2 $LUAJIT
netfilter libmnl 1.0.5 274b9b919ef3152bfb3da3a13c950dd60d6e2bcd54230ffeca298d03b40d0525
netfilter libnfnetlink 1.0.2 b064c7c3d426efb4786e60a8e6859b82ee2f2c5e49ffeea640cfe4fe33cbc376
netfilter libnetfilter_queue 1.0.5 f9ff3c11305d6e03d81405957bdc11aea18e0d315c3e3f48da53a24ba251b9f5
patch -s -p1 -d "$TMP/libnetfilter_queue" < "$TMP/zapret2/.github/workflows/libnetfilter_queue-android.patch"
: > "$TMP/config.h"

BIN=$(echo "$ANDROID_NDK_HOME"/toolchains/llvm/prebuilt/*/bin)
SMALL="-Oz -flto -ffunction-sections -fdata-sections -ffile-prefix-map=$TMP=."
INC="-I$TMP -I$TMP/libmnl/include -I$TMP/libnfnetlink/include -I$TMP/libnetfilter_queue/include"
for abi in "$@"; do
    case $abi in
        arm64-v8a) triple=aarch64-linux-android ;;
        x86_64) triple=x86_64-linux-android ;;
        *) echo "unknown abi: $abi" >&2; exit 1 ;;
    esac
    CC="$BIN/clang --target=$triple$API"; W=$TMP/$abi; mkdir -p "$W" "$OUT/$abi"
    cp -R "$TMP/luajit" "$W/luajit"
    # x86_64 and arm64 need the same 64-bit layout on this computer: a plain cc is enough
    make -s -C "$W/luajit" BUILDMODE=static XCFLAGS="-DLUAJIT_DISABLE_FFI" HOST_CC=cc CROSS= CC="$CC" TARGET_SYS=Linux \
        TARGET_AR="$BIN/llvm-ar rcus" TARGET_STRIP="$BIN/llvm-strip" TARGET_CFLAGS="$SMALL -fPIC -w" TARGET_LDFLAGS="-flto" -j"$(nproc)" amalg >/dev/null
    (
        cd "$TMP"
        # libnetfilter_queue/src/extra (packet printing) is not used by the engine
        for f in libmnl/src/*.c libnfnetlink/src/*.c libnetfilter_queue/src/*.c; do
            $CC $SMALL -fPIE -w $INC -I"${f%%/*}/src" -c "$f" -o "$W/$(echo "$f" | tr / _).o"
        done
    )
    (
        cd "$TMP/zapret2/nfq2"
        $CC -std=gnu99 $SMALL -fPIE -w -DZAPRET_GH_VER=v1.0.9 -DZAPRET_GH_HASH=$ZAPRET -DLUAJIT $INC -I"$W/luajit/src" \
            -o "$OUT/$abi/nfqws2" *.c crypto/*.c andr/*.c "$W"/*.o "$W/luajit/src/libluajit.a" -lz -lm -llog \
            -pie -s -Wl,--gc-sections -Wl,-z,max-page-size=16384
    )
done
mkdir -p "$OUT/lua" && cp "$TMP/zapret2/lua/zapret-lib.lua" "$TMP/zapret2/lua/zapret-antidpi.lua" "$OUT/lua/"
