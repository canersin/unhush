#!/bin/sh
# Lays out the installed files; every package format uses this.
#   stage.sh DESTDIR LIBDIR CLI_BUILD GUI_BUILD ENGINE_DIR      (GUI_BUILD may be "")
# LIBDIR is /usr/lib/unhush or /usr/libexec/unhush. Nothing is registered here:
# the app (or `unhush setup`) asks for permission and runs `unhush-service install`.
set -eu
D=$1; LIB=$2; CLI=$3; GUI=$4; ENGINE=$5; HERE=$(cd "$(dirname "$0")" && pwd); ROOT=$HERE/../..
mkdir -p "$D$LIB" "$D/usr/bin" "$D/usr/share/licenses/unhush"
install -m755 "$CLI/unhush" "$CLI/unhush-service" "$D$LIB/"
cp -R "$ENGINE" "$D$LIB/engine"
chmod -R u=rwX,go=rX "$D$LIB/engine"
ln -s "$LIB/unhush" "$D/usr/bin/unhush"
install -m644 "$ROOT/LICENSE" "$ROOT/THIRD-PARTY.md" "$D/usr/share/licenses/unhush/"
[ -n "$GUI" ] || exit 0
install -m755 "$GUI/unhush-app" "$D$LIB/"
ln -s "$LIB/unhush-app" "$D/usr/bin/unhush-app"
mkdir -p "$D/usr/share/applications" "$D/etc/xdg/autostart" "$D/usr/share/icons/hicolor/256x256/apps" "$D/usr/share/icons/hicolor/scalable/apps"
install -m644 "$ROOT/desktop/assets/icon.png" "$D/usr/share/icons/hicolor/256x256/apps/unhush.png"
install -m644 "$ROOT/desktop/assets/icon.svg" "$D/usr/share/icons/hicolor/scalable/apps/unhush.svg"
install -m644 "$HERE/unhush.desktop" "$D/usr/share/applications/unhush.desktop"
sed 's/^Exec=.*/& --login/' "$HERE/unhush.desktop" > "$D/etc/xdg/autostart/unhush-tray.desktop"
echo NoDisplay=true >> "$D/etc/xdg/autostart/unhush-tray.desktop"
chmod 644 "$D/etc/xdg/autostart/unhush-tray.desktop"
