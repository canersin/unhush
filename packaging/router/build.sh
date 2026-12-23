#!/bin/sh
# Builds unhush-router-ARCH.tar.gz (OpenWrt, Entware) or unhush-freebsd-x86_64.tar.gz: command line and service.
#   build.sh x86_64|arm64|armv7|freebsd-x86_64 OUT_DIR
# Needs the Rust target, a C compiler for it and, for FreeBSD, clang with lld.
# ENGINE_DIR: a prepared engine folder. FREEBSD_SYSROOT: an unpacked base.txz. Both are downloaded when missing.
set -eu
ARCH=$1; ROOT=$(cd "$(dirname "$0")/../.." && pwd); mkdir -p "$2"; OUT=$(cd "$2" && pwd); cd "$ROOT"
TMP=$(mktemp -d); trap 'rm -rf "$TMP"' EXIT
NAME=unhush-router-$ARCH
first() { for c in "$@"; do command -v "${c%% *}" >/dev/null 2>&1 && { echo "$c"; return; }; done; echo "no C compiler: $*" >&2; exit 1; }
# The glibc headers of the build machine would ask musl for functions it does not have
NOFORTIFY="-U_FORTIFY_SOURCE -D_FORTIFY_SOURCE=0"
case $ARCH in
    x86_64) T=x86_64-unknown-linux-musl; ENGINE=linux-x86_64; CC=$(first musl-gcc gcc); export CC_x86_64_unknown_linux_musl="$CC" CFLAGS_x86_64_unknown_linux_musl="$NOFORTIFY" ;;
    arm64) T=aarch64-unknown-linux-musl; ENGINE=linux-arm64; CC=$(first aarch64-linux-gnu-gcc "clang --target=aarch64-linux-musl")
        export CC_aarch64_unknown_linux_musl="$CC" CFLAGS_aarch64_unknown_linux_musl="$NOFORTIFY" CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_LINKER=rust-lld ;;
    armv7) T=armv7-unknown-linux-musleabihf; ENGINE=linux-arm; CC=$(first arm-linux-gnueabihf-gcc "clang --target=armv7-linux-musleabihf")
        export CC_armv7_unknown_linux_musleabihf="$CC" CFLAGS_armv7_unknown_linux_musleabihf="$NOFORTIFY" CARGO_TARGET_ARMV7_UNKNOWN_LINUX_MUSLEABIHF_LINKER=rust-lld ;;
    freebsd-x86_64) T=x86_64-unknown-freebsd; ENGINE=$ARCH; NAME=unhush-$ARCH
        if [ -z "${FREEBSD_SYSROOT:-}" ]; then
            FREEBSD_SYSROOT=$TMP/base; mkdir "$FREEBSD_SYSROOT"
            curl -fsSL --retry 3 -o "$TMP/base.txz" https://download.freebsd.org/releases/amd64/14.5-RELEASE/base.txz
            echo "d16b68fe0e9e136ce67ab1084042c848bbffecd1eb295f206bd1c6785deb45a4  $TMP/base.txz" | sha256sum -c - >/dev/null
            tar xJf "$TMP/base.txz" -C "$FREEBSD_SYSROOT" ./usr/include ./usr/lib ./lib 2>/dev/null
        fi
        printf '#!/bin/sh\nexec clang --target=x86_64-unknown-freebsd14 --sysroot="%s" -fuse-ld=lld "$@"\n' "$FREEBSD_SYSROOT" > "$TMP/cc"; chmod 755 "$TMP/cc"
        export CC_x86_64_unknown_freebsd="$TMP/cc" AR_x86_64_unknown_freebsd=llvm-ar CARGO_TARGET_X86_64_UNKNOWN_FREEBSD_LINKER="$TMP/cc" ;;
    *) echo "unknown target: $ARCH" >&2; exit 1 ;;
esac
# The builder's home folder does not belong in the program
RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=$ROOT=/unhush --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo --remap-path-prefix=$(rustc --print sysroot)=/rust" \
    cargo build --locked --profile small -p unhush -p unhush-service --target "$T"
D=$TMP/$NAME; mkdir -p "$D/files"
cp "${CARGO_TARGET_DIR:-target}/$T/small/unhush" "${CARGO_TARGET_DIR:-target}/$T/small/unhush-service" LICENSE THIRD-PARTY.md "$D/files/"
if [ -n "${ENGINE_DIR:-}" ]; then cp -R "$ENGINE_DIR" "$D/files/engine"; else sh packaging/fetch-engine.sh "$ENGINE" "$D/files/engine"; fi
cp packaging/linux/install.sh "$D/"
chmod 755 "$D/install.sh" "$D/files/unhush" "$D/files/unhush-service" "$D"/files/engine/*ws2
tar czf "$OUT/$NAME.tar.gz" --owner=0 --group=0 -C "$TMP" "$NAME"
ls -l "$OUT/$NAME.tar.gz"
