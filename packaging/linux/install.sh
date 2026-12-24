#!/bin/sh
# Unhush for Linux (systemd, OpenRC, runit, s6, dinit, sysvinit) routers (OpenWrt, Entware) and FreeBSD.
#   sudo ./install.sh            install or update
#   sudo ./install.sh --cli      without the desktop app (servers)
#   sudo ./install.sh --remove   remove everything
set -eu
DEST=/opt/unhush
BIN=/usr/local/bin
BSD=0; [ "$(uname -s)" != FreeBSD ] || BSD=1
if [ -f /etc/openwrt_release ]; then BIN=/usr/bin; elif [ ! -d /run/systemd/system ] && [ -f /opt/etc/init.d/rc.func ]; then BIN=/opt/bin; fi
SRC=$(cd "$(dirname "$0")" && pwd)/files
tr_() { case "${LC_ALL:-${LANG:-}}" in tr*) echo "$1" ;; *) echo "$2" ;; esac; }

if [ "$(id -u)" != 0 ]; then
    tr_ "Root gerekli: sudo $0 $*" "Root is needed: sudo $0 $*"; exit 1
fi

if [ "${1:-}" = --remove ]; then
    [ ! -x "$DEST/unhush-service" ] || "$DEST/unhush-service" uninstall
    rm -rf "$DEST" /var/lib/unhush
    rm -f "$BIN/unhush" /usr/local/bin/unhush-app /usr/share/applications/unhush.desktop \
        /usr/share/icons/hicolor/256x256/apps/unhush.png /usr/share/icons/hicolor/scalable/apps/unhush.svg /etc/xdg/autostart/unhush-tray.desktop
    tr_ "Kaldırıldı. Kişisel ayarlar ~/.config/unhush içinde duruyor." "Removed. Personal settings are still in ~/.config/unhush."
    exit 0
fi

case "$(uname -m)" in x86_64|amd64) ELF=3e ;; aarch64|arm64) ELF=b7 ;; armv7*|armv8l) ELF=28 ;; *) ELF=none ;; esac
# Modemlerde od olmayabilir: o zaman programin acilip acilmadigina bakilir
if command -v od >/dev/null 2>&1; then [ "$(od -An -tx1 -j18 -N1 "$SRC/unhush-service" | tr -d ' ')" = "$ELF" ] && FITS=1 || FITS=0
elif "$SRC/unhush" --version >/dev/null 2>&1; then FITS=1; else FITS=0; fi
if [ $FITS = 0 ]; then
    tr_ "Bu paket bu işlemci için değil ($(uname -m))." "This package is not for this processor ($(uname -m))."; exit 1
fi

# OpenWrt motorun kullandigi cekirdek modulunu ayri paket olarak verir
if [ -f /etc/openwrt_release ]; then
    if [ -x /usr/sbin/nft ]; then KMOD=kmod-nft-queue; KO=nft_queue; else KMOD=kmod-ipt-nfqueue; KO=xt_NFQUEUE; fi
    if [ ! -f "/lib/modules/$(uname -r)/$KO.ko" ] && [ ! -d "/sys/module/$KO" ]; then
        tr_ "$KMOD kuruluyor..." "Installing $KMOD..."
        if command -v apk >/dev/null 2>&1; then apk --update-cache add $KMOD; else opkg update && opkg install $KMOD; fi
    fi
fi

has() { command -v "$1" >/dev/null 2>&1 || [ -x "/usr/sbin/$1" ] || [ -x "/sbin/$1" ] || [ -x "/opt/sbin/$1" ]; }
if [ $BSD = 0 ] && ! has nft && ! has iptables; then
    tr_ "nftables gerekli. Şununla kur, sonra yeniden çalıştır:" "nftables is needed. Install it, then run this again:"
    for p in "apt-get:apt-get install nftables" "dnf:dnf install nftables" "pacman:pacman -S nftables" "zypper:zypper install nftables" \
        "apk:apk add nftables" "xbps-install:xbps-install nftables" "emerge:emerge net-firewall/nftables"; do
        has "${p%%:*}" && echo "  ${p#*:}"
    done
    exit 1
fi

for z in /opt/zapret2 /opt/zapret; do
    [ ! -e "$z" ] || tr_ "Not: $z kurulu. Dokunulmayacak; ikisini birlikte çalıştırma." "Note: $z is installed. It is left alone; do not run both."
done

GUI=1
if [ "${1:-}" = --cli ] || [ ! -f "$SRC/unhush-app" ]; then GUI=0; fi

# Calisan servis durmadan eski dosyalar degistirilemez; yeni dosyalar yanina konup tek adimda gecilir
mkdir -p "${DEST%/*}"
rm -rf "$DEST.new"
cp -r "$SRC" "$DEST.new"
[ $GUI = 1 ] || rm -f "$DEST.new/unhush-app"
chown -R 0:0 "$DEST.new"
rm -rf "$DEST.old"
[ ! -d "$DEST" ] || mv "$DEST" "$DEST.old"
mv "$DEST.new" "$DEST"

# SELinux: servisin /opt'tan baslatilabilmesi icin
[ ! -e /sys/fs/selinux/enforce ] || chcon -t bin_t "$DEST"/unhush* "$DEST/engine/nfqws2" 2>/dev/null || true

# Kurulumu baslatan kisi (sudo/doas/pkexec bildirir) arayuzu ve komutu parolasiz kullanabilir
if ! "$DEST/unhush-service" install; then
    tr_ "Servis kurulamadı." "The service could not be installed."; exit 1
fi
rm -rf "$DEST.old"

# Simge tam yoluyla verilir: hicolor'a kopyalanani, eski simge onbellegi yuzunden KDE gormeyebiliyor
rm -f /usr/share/icons/hicolor/256x256/apps/unhush.png /usr/share/icons/hicolor/scalable/apps/unhush.svg
rm -f /usr/local/bin/unhush-app /usr/share/applications/unhush.desktop /etc/xdg/autostart/unhush-tray.desktop # --cli'ye gecilmis olabilir
mkdir -p "$BIN"
ln -sf "$DEST/unhush" "$BIN/unhush"
if [ $GUI = 1 ]; then
    mkdir -p /usr/local/bin
    ln -sf "$DEST/unhush-app" /usr/local/bin/unhush-app
    mkdir -p /usr/share/applications /etc/xdg/autostart
    entry() { printf '[Desktop Entry]\nType=Application\nName=Unhush\nComment=Opens blocked sites\nComment[tr]=Engelli siteleri açar\nExec=%s\nMimeType=x-scheme-handler/unhush;\nIcon=%s/icon.png\nTerminal=false\nCategories=Network;\nX-Purism-FormFactor=Workstation;Mobile;\nX-KDE-FormFactors=desktop;tablet;handset;\n' "$1" "$DEST"; }
    entry "$DEST/unhush-app %u" > /usr/share/applications/unhush.desktop
    { entry "$DEST/unhush-app --login"; echo NoDisplay=true; } > /etc/xdg/autostart/unhush-tray.desktop
    tr_ "Tamam. Uygulama menüsünden Unhush'ı aç." "Done. Open Unhush from your app menu."
fi
tr_ "Terminalden: unhush tui" "From a terminal: unhush tui"

# Terminalden kurulduysa ekrani ac: kurulumu baslatan kisi olarak, ayarlar onun klasorune yazilsin
if [ -t 0 ] && [ -t 1 ]; then
    WHO=${SUDO_USER:-${DOAS_USER:-root}}
    if [ "$WHO" = root ]; then "$DEST/unhush" tui || true
    elif has sudo; then sudo -H -u "$WHO" "$DEST/unhush" tui || true
    elif has doas; then doas -u "$WHO" "$DEST/unhush" tui || true
    fi
fi
