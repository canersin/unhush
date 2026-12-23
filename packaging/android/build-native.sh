#!/bin/sh
# Builds everything native into android/app/src/main/jniLibs.   build-native.sh [arm64-v8a x86_64]
# Needs ANDROID_NDK_HOME, cargo-ndk and the Rust targets. Sources can be given with BYEDPI_DIR and HEV_DIR.
# Android only runs files that the installer unpacked as lib*.so, hence the names.
set -eu
HERE=$(cd "$(dirname "$0")" && pwd); ROOT=$(cd "$HERE/../.." && pwd); ABIS=${*:-arm64-v8a x86_64}
BYEDPI=97bdf6b4735ae0d004bed76aee4af0372cd55ab7
HEV=c6e985795197a32c0371b266963b94b278811fd5
TMP=$(mktemp -d); trap 'rm -rf "$TMP"' EXIT
OUT=$ROOT/android/app/src/main/jniLibs; API=26
source_at() { # DIZIN DEPO COMMIT: commit kimligi icerigin ozetidir
    git init -q "$1" && git -C "$1" fetch -q --depth 1 "https://github.com/$2" "$3" && git -C "$1" checkout -q FETCH_HEAD
    git -C "$1" submodule update -q --init --recursive --depth 1
}
[ -n "${BYEDPI_DIR:-}" ] || { BYEDPI_DIR=$TMP/byedpi; source_at "$BYEDPI_DIR" hufrea/byedpi $BYEDPI; }
[ -n "${HEV_DIR:-}" ] || { HEV_DIR=$TMP/hev; source_at "$HEV_DIR" heiher/hev-socks5-tunnel $HEV; }
"$ANDROID_NDK_HOME/ndk-build" -s NDK_PROJECT_PATH="$TMP/ndk" APP_BUILD_SCRIPT="$HEV_DIR/Android.mk" NDK_APPLICATION_MK="$HEV_DIR/Application.mk" \
    APP_PLATFORM=android-$API APP_ABI="$ABIS" APP_CFLAGS="-O3 -ffile-prefix-map=$HEV_DIR=hev" hev-socks5-tunnel -j"$(nproc)" >/dev/null
BIN=$(echo "$ANDROID_NDK_HOME"/toolchains/llvm/prebuilt/*/bin)
for abi in $ABIS; do
    case $abi in
        arm64-v8a) triple=aarch64-linux-android; engine=arm64 ;;
        x86_64) triple=x86_64-linux-android; engine=x86_64 ;;
        *) echo "unknown abi: $abi" >&2; exit 1 ;;
    esac
    D=$OUT/$abi; mkdir -p "$D"
    "$BIN/llvm-strip" "$TMP/ndk/obj/local/$abi/libhev-socks5-tunnel.so" -o "$D/libhev-socks5-tunnel.so"
    (cd "$BYEDPI_DIR" && "$BIN/$triple$API-clang" -D_DEFAULT_SOURCE -I. -std=c99 -O2 -w -fPIE -pie -Wl,-z,max-page-size=16384 -s \
        packets.c main.c conev.c proxy.c desync.c mpool.c extend.c -o "$D/libciadpi.so")
    sh "$HERE/../fetch-engine.sh" "android-$engine" "$TMP/engine-$abi" >/dev/null
    cp "$TMP/engine-$abi/nfqws2" "$D/libnfqws2.so"
    for f in "$TMP/engine-$abi"/lua/*.lua; do cp "$f" "$D/lib$(basename "$f").so"; done
    cd "$ROOT"
    cargo ndk -t "$abi" -P $API build --locked --release -p unhush-service
    UNHUSH_HEV="$D" cargo ndk -t "$abi" -P $API build --locked --release -p unhush-android
    T=${CARGO_TARGET_DIR:-target}/$triple/release
    cp "$T/unhush-service" "$D/libunhush-service.so"
    cp "$T/libunhush_android.so" "$D/"
done
ls -l "$OUT"/*
