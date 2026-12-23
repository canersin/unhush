#!/bin/sh
# build.sh amd64|arm64 VERSION CLI_BUILD GUI_BUILD ENGINE_DIR OUT_DIR      needs dpkg-deb
set -eu
ARCH=$1; V=$2; OUT=$6; HERE=$(cd "$(dirname "$0")" && pwd); D=$(mktemp -d)
trap 'rm -rf "$D"' EXIT
sh "$HERE/../stage.sh" "$D" /usr/lib/unhush "$3" "$4" "$5"
mkdir -p "$D/DEBIAN" "$D/usr/share/doc/unhush"
mv "$D/usr/share/licenses/unhush/LICENSE" "$D/usr/share/doc/unhush/copyright"
mv "$D/usr/share/licenses/unhush/THIRD-PARTY.md" "$D/usr/share/doc/unhush/"
rm -r "$D/usr/share/licenses"
cat > "$D/DEBIAN/control" <<C
Package: unhush
Version: $V
Architecture: $ARCH
Maintainer: canersin <139127503+canersin@users.noreply.github.com>
Section: net
Priority: optional
Installed-Size: $(du -sk "$D" | cut -f1)
Depends: nftables | iptables
Recommends: pkexec | policykit-1, libgl1, libegl1, libxkbcommon0, libxkbcommon-x11-0, libwayland-client0, libx11-6, libxcursor1, libxi6, libxrandr2
Homepage: https://github.com/canersin/unhush
Description: opens blocked sites with one button
 Desktop app, command line tool and background service that get around
 deep packet inspection. No third-party server is involved. Uses zapret2.
C
echo /etc/xdg/autostart/unhush-tray.desktop > "$D/DEBIAN/conffiles"
printf '#!/bin/sh\nset -e\nif [ "$1" = configure ] && [ -n "${2:-}" ]; then /usr/lib/unhush/unhush-service refresh || true; fi\n' > "$D/DEBIAN/postinst"
printf '#!/bin/sh\nset -e\nif [ "$1" = remove ]; then /usr/lib/unhush/unhush-service uninstall || true; fi\n' > "$D/DEBIAN/prerm"
chmod 755 "$D/DEBIAN/postinst" "$D/DEBIAN/prerm" "$D"
dpkg-deb --root-owner-group -Zxz --build "$D" "$OUT/unhush_${V}_$ARCH.deb"
