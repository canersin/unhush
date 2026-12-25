<img src="desktop/assets/icon.svg" width="84" alt="">

# Unhush

**English** | [Türkçe](README.tr.md)

Opens sites your internet provider blocks. One button, no account, no VPN server.

Many providers block sites by reading the site name in the first packet of a connection. Unhush reshapes that packet so the filter cannot read it, and your traffic still goes straight to the site at full speed. Providers differ, so Unhush tries many methods on your own connection and keeps the one that works.

It runs on Linux, Windows, macOS, Android, OpenWrt and Entware routers, and FreeBSD. The engine underneath is [zapret2](https://github.com/bol-van/zapret2).

![Turning Unhush on and moving between pages](docs/screenshots/demo.gif)

- [Features](#features)
- [Screenshots](#screenshots)
- [Which package do I need?](#which-package-do-i-need)
- [Installation](#installation)
- [First start](#first-start)
- [In the terminal](#in-the-terminal)
- [Settings](#settings)
- [How it works](#how-it-works)
- [Limits](#limits)
- [Files and folders](#files-and-folders)
- [Troubleshooting](#troubleshooting)
- [Reporting a problem](#reporting-a-problem)
- [Privacy](#privacy)
- [Uninstalling](#uninstalling)
- [Building from source](#building-from-source)
- [License](#license)

## Features

- **Finds what works for you.** Tests methods against the sites you chose and checks the winner three times.
- **Adapts.** If sites stop opening on a new network, it searches again by itself and remembers the result for that provider.
- **Encrypted DNS**, so the provider cannot hand out wrong addresses. If a local DNS program such as dnscrypt-proxy stops, Unhush answers in its place.
- **"Why won't it open?"** runs every check and gives one answer, with a button that fixes it when that is possible.
- **Updates from inside the app** on Windows and Android. The download is checked against GitHub's checksum before it is installed.
- **Share a working setup** as a code or a file, between computers and phones.
- **Whitelist or blacklist.** By default only the sites you list are touched. Ready-made groups for Discord, Roblox, YouTube, Instagram, X, Reddit, Wikipedia and more.
- **Pick the apps.** Apply it to every app, only the ones you pick, or all but those. Linux with systemd and nftables, Windows and Android.
- **Discord voice** on Linux, Windows, FreeBSD and Android with root.
- **Cleans up after itself.** Network settings go back when it stops, even if it crashes. If a new setup cuts your internet, it returns to the old one within 15 seconds.
- **Three ways to use it:** a desktop app, a full-screen terminal interface with shortcuts and mouse, and a scriptable command line. All three share the same settings.
- **Community lists:** browse official and community lists inside the app or on [the site](https://unhush.netlify.app), pick as many as you like and add them to your whitelist or blacklist with one tap, send your own, or give yours to a friend as a link. Lists join yours instead of replacing it, and taking one off leaves the sites it shares with your other lists. A site that won't open or breaks is reported with one button.
- **24 color themes**, or the color of your wallpaper or system. English and Turkish.
- **Light.** A small Rust service in the background and no web view.

## Screenshots

| | |
|---|---|
| ![Home](docs/screenshots/home.png) | ![Methods](docs/screenshots/methods.png) |
| ![Sites](docs/screenshots/sites.png) | ![Themes](docs/screenshots/appearance.png) |

`unhush tui`:

![The terminal interface](docs/screenshots/tui.png)

## Which package do I need?

Everything is on the [releases page](https://github.com/canersin/unhush/releases/latest).

| System | File |
|---|---|
| Windows 10/11, 64-bit | `unhush-setup.exe` |
| macOS 11+ | `unhush-macos.dmg` |
| Android 8+ | `unhush-android.apk`, or [our F-Droid repository](https://canersin.github.io/unhush/) |
| Debian, Ubuntu, Mint, Pop!_OS | `unhush_<version>_amd64.deb` or `_arm64.deb` |
| Fedora, openSUSE, Nobara | `unhush-<version>-1.x86_64.rpm` or `.aarch64.rpm` |
| Arch and derivatives | AUR: `unhush-bin` or `unhush-git` |
| NixOS | flake in this repository |
| Alpine, Gentoo, Void | recipes in [`packaging/linux`](packaging/linux) |
| postmarketOS, Alpine and other musl systems | `unhush-linux-musl-<arch>.tar.gz` |
| Any other Linux, servers | `unhush-linux-<arch>.tar.gz` |
| OpenWrt, Keenetic, Asus and other Entware routers | `unhush-router-<arch>.tar.gz` |
| FreeBSD 14 and 15 | `unhush-freebsd-x86_64.tar.gz` |

`SHA256SUMS.txt` on the same page lets you check a download: `sha256sum -c SHA256SUMS.txt --ignore-missing`.

What has been tried so far:

| | Tried on | Not tried yet |
|---|---|---|
| Picking apps | Debian 12, Android's VPN mode in an emulator | real Windows, a phone with root |
| Linux | systemd, OpenRC, runit, s6, dinit and sysvinit; nftables and iptables | building with Nix |
| Android | with root and in VPN mode, each on a blocked line | |
| OpenWrt | 25.12 on x86 in a virtual machine | real routers, ARM |
| Entware | the x86 version with its own iptables | real Keenetic and Asus routers |
| FreeBSD | 15.2 on x86 in a virtual machine | 14, a gateway for other devices |

Reports from real devices are very welcome, see [Reporting a problem](#reporting-a-problem).

## Installation

### Windows

Run `unhush-setup.exe`. It is not code-signed yet, so SmartScreen may warn you: **More info > Run anyway**. Some antivirus programs flag WinDivert, the driver that lets the engine see packets.

### macOS

Open the `.dmg` and drag Unhush to Applications. On first launch allow it in **System Settings > Privacy & Security**. The engine is a local proxy there, so only apps that follow the system proxy setting are covered. Unhush does not touch Discord voice on macOS: it works if your provider does not block it, and Unhush cannot unblock it if it does.

### Android

Install the `.apk`, or add [our F-Droid repository](https://canersin.github.io/unhush/) to the F-Droid app and get updates there. The two are separate apps, so use only one of them.

Unhush has two modes:

- **Without root** it uses Android's local VPN slot. Nothing is sent to a VPN server; the "VPN" ends on your own phone.
- **With root** it uses the same engine as Linux and leaves the VPN slot free. Unhush offers this only once root access is granted.

### Debian, Ubuntu, Linux Mint, Pop!_OS

```sh
sudo apt install ./unhush_<version>_amd64.deb
```

### Fedora, openSUSE, Nobara

```sh
sudo dnf install ./unhush-<version>-1.x86_64.rpm
```

On openSUSE: `sudo zypper install --allow-unsigned-rpm ./unhush-<version>-1.x86_64.rpm`.

### Arch Linux and derivatives (AUR)

```sh
yay -S unhush-bin    # ready-made
yay -S unhush-git    # compiled from the latest source
unhush setup         # starts the service and lets your user control it
```

The engine comes from the AUR package `zapret2` or `zapret2-bin`. Do not enable its own `zapret2.service` at the same time.

### NixOS

Add the flake and turn the service on. `users` may control it without root, and each needs a fixed `uid`.

```nix
{
  inputs.unhush.url = "github:canersin/unhush";

  outputs = { nixpkgs, unhush, ... }: {
    nixosConfigurations.myhost = nixpkgs.lib.nixosSystem {
      modules = [
        unhush.nixosModules.default
        { services.unhush = { enable = true; users = [ "me" ]; }; }
      ];
    };
  };
}
```

### Alpine, Gentoo, Void

Copy the recipe for your distribution from `packaging/linux` into your own overlay or `void-packages` tree and build it the usual way (`abuild -r`, `emerge`, `./xbps-src pkg unhush`).

### Any other Linux, and servers

```sh
tar xzf unhush-linux-x86_64.tar.gz
cd unhush-linux-x86_64
sudo ./install.sh          # or: sudo ./install.sh --cli   without the desktop app
```

The installer works with systemd, OpenRC, runit, s6, dinit and sysvinit, on nftables or iptables. The desktop app in this file needs glibc 2.35 or newer (Ubuntu 22.04, Debian 12); on musl distributions take the `unhush-linux-musl` file. The service and the command line tool run everywhere.

### Linux phones

The desktop app fits a phone screen and works with the on-screen keyboard. Most phones are `arm64`: on Mobian take the `.deb`, on postmarketOS `unhush-linux-musl-arm64.tar.gz`. The phone's kernel needs NFQUEUE support; `unhush doctor` tells you whether it is there.

There is no Flatpak, Snap or AppImage: Unhush needs a root service and firewall rules, which those formats cannot provide.

### OpenWrt

Installed on the router, Unhush covers every device in the house: phones, televisions and consoles. Pick the file for your processor (`uname -m` shows it: `aarch64` is `arm64`, `armv7l` is `armv7`). It needs about 5 MB of free space. MIPS routers are not supported yet.

```sh
scp -O unhush-router-arm64.tar.gz root@192.168.1.1:/tmp/
ssh root@192.168.1.1
cd /tmp && tar xzf unhush-router-arm64.tar.gz && cd unhush-router-arm64
sh ./install.sh
unhush find              # find what works and turn it on
unhush set boot on       # start with the router
```

The installer adds the one kernel module it needs (`kmod-nft-queue`). Things to know:

- Turn off **flow offloading** (Network > Firewall) if sites open on the router but not on your devices. `unhush doctor` tells you when it is on.
- Encrypted DNS covers devices that use the router as their DNS server, which is the default.
- A firmware upgrade keeps your settings but removes the program, so run the installer again.

### Entware (Keenetic, Asus and others)

You need Entware on a USB drive. On Keenetic also install the **Kernel modules for Netfilter** component. The steps are the same as for OpenWrt. The program lives in `/opt/unhush` on the drive and starts with Entware. When the router rewrites its firewall, Unhush puts its own rules back within 20 seconds.

### FreeBSD

```sh
tar xzf unhush-freebsd-x86_64.tar.gz
cd unhush-freebsd-x86_64
sudo sh ./install.sh
unhush tui
```

It loads `ipfw` and `ipdivert` when needed and uses rule set 27 only. If `ipfw` was not loaded before, it is loaded with "allow" as the default, so nothing else changes. Encrypted DNS points `/etc/resolv.conf` at a local resolver while it is on. This is for the machine itself; using it as a gateway next to `pf` (pfSense, OPNsense) is not supported.

## First start

1. Open Unhush. On Linux it asks for permission once to install its background service (or run `unhush setup`).
2. Pick your sites under **Sites**. Discord and Roblox are there already.
3. Press **Find what works for me**. It takes a minute or two and turns itself on when done.
4. If nothing works, try **Deep search**, which goes through many more methods.

Restart your browser if a site still shows the block page: it remembers the wrong address for a while.

## In the terminal

`unhush tui` shows everything on one screen. Use the arrow keys, the mouse, or:

| Key | | Key | |
|---|---|---|---|
| `p` | turn on or off | `m` | whitelist or blacklist |
| `f` / `d` | search / deep search | `t` / `T` | next / previous theme |
| `r` | check the sites | `l` | language |
| `a` | add a site | `g` | report a problem |
| `x`, `Del` | remove a site | `1`-`4`, `Tab` | switch panel |
| `Enter` | select | `?` / `q` | help / quit |

The same from scripts:

```sh
unhush find              # find what works and turn it on
unhush on                # or: off
unhush add youtube example.com
unhush mode except       # everything except the listed sites
unhush apps add discord  # pick an app, then: unhush apps only | except | all
unhush why               # why sites do not open, and fix it
unhush export            # your setup as a code; use one with: unhush import CODE
unhush update            # is there a newer version
unhush test              # exits with 0 only if every site opens
unhush status --json
unhush doctor            # what is missing, what may conflict
unhush help
```

## PS5, Xbox and TV

There are two ways:

- **Through your computer:** open Settings > Console and TV (`unhush console on` in a terminal). Enter the address and port it shows in the device's proxy settings. On a PS5: Settings > Network > Settings > Set Up Internet Connection, Options on your network, Advanced Settings, Proxy Server. The computer has to stay on. Games themselves and voice chat mostly ignore a proxy.
- **Through your router:** install Unhush on the [router](#openwrt). The console needs no setup and all of its connections are covered.

Sharing only accepts connections from your home network and only connects to addresses on the internet; your computer and other devices at home cannot be reached through it. Anyone on the same network can use it, so turn it off on shared networks. On Windows it adds the firewall permission itself and removes it when turned off. On Linux it shows the command if your firewall is on.

For a jailbroken PS5 there is also a [payload](packaging/ps5) that needs no computer.

Not yet tried with a real console.

## Settings

| Setting | `unhush set` | Default | |
|---|---|---|---|
| Start with the computer | `boot on` | off | uses the last setup that worked |
| Adapt when the network changes | `adapt off` | on | searches again on a new network when sites do not open |
| Encrypted DNS | `dns off` | on | asks Cloudflare over HTTPS, then Google |
| Discord voice | `voice off` | on | |
| TCP and UDP ports | `tcp-ports 80,443` | `443`, `50000-50100` | |
| Timeout | `timeout 10` | 5 s | raise it on slow connections |
| Animations | in the app, **Appearance** | on | |

## How it works

Unhush has two parts.

**The service** runs as root and does the work. The firewall hands it only the first packets of each connection on the chosen ports, the engine changes those, and everything after flows normally. That is why there is no speed loss. It accepts a fixed set of commands from the users you allow and never runs text it receives.

**The app, the terminal interface and the command line** run as you and talk to the service over a local socket. Closing them does not stop anything.

| System | Engine | How it sees packets |
|---|---|---|
| Linux, routers, Android with root | `nfqws2` | nftables or iptables, NFQUEUE |
| Windows | `winws2` | WinDivert |
| FreeBSD | `dvtws2` | ipfw divert |
| macOS | `tpws` | local proxy |
| Android without root | ByeDPI | local VPN |

A second small process watches the service. If the service is killed, it removes the firewall rules and restores DNS.

## Limits

- When a site's IP address itself is blocked, no such tool can help. Only a VPN can, and Unhush tells you when that is the case.
- It does not hide your IP address or make you anonymous.
- It gets in the way of an active VPN. Turn one of them off.
- Picking apps on Linux works for apps opened from the menu. Apps started in a terminal count as the terminal. A change applies to new connections.
- Read-only systems such as Silverblue or SteamOS are not supported yet.

## Files and folders

| | Linux | Windows | macOS |
|---|---|---|---|
| Your settings | `~/.config/unhush` | `%APPDATA%\unhush` | `~/Library/Application Support/unhush` |
| What the service remembers | `/var/lib/unhush` | `%ProgramData%\unhush` | same folder |

OpenWrt keeps the second one in `/etc/unhush`, Entware in `/opt/etc/unhush` and FreeBSD in `/var/db/unhush`.

## Troubleshooting

Start with `unhush doctor`, or **Advanced > System check** in the app.

- **Nothing opens:** run the search again, then the deep search. Methods stop working when a provider changes its filter.
- **It opens in one browser only:** the other one may use its own DNS or still remember the old address. Restart it.
- **A site broke in blacklist mode:** add that site to the list, or go back to whitelist mode.
- **A picked app is not affected:** close it fully and open it from the menu again. On Windows the name must match the program file, such as `discord.exe`.
- **Discord opens but voice does not:** check that Discord voice is on. On macOS Unhush cannot unblock voice, so it works only where the provider leaves it alone.
- **Another zapret, GoodbyeDPI or VPN is running:** Unhush finds it and tells you. Use one at a time.
- **Another tool comes back after a restart:** `systemctl stop` lasts only until the next boot. Unhush shows the command that turns it off for good.
- **The service does not start on Fedora:** `ausearch -m avc -c unhush-service` shows whether SELinux stopped it.

## Reporting a problem

Use **Advanced > Report a problem**, press `g` in `unhush tui`, or run `unhush report --github`. It opens a GitHub page filled with a report you can read first; nothing is sent until you submit it. The report leaves out your IP address, site list and user name.

If it works for you, that is worth reporting too: your provider, your device and the method it found.

## Privacy

There is no telemetry and no account. Unhush talks to these services, and only for its own work:

- Cloudflare (1.1.1.1), or Google (8.8.8.8) if that fails, for encrypted DNS and to see whether you are online
- Cloudflare for your public IP address, then Team Cymru's public DNS records to turn its first three parts into a provider name
- GitHub, a few times a day, to see whether there is a newer version (not for pacman installs, and not from the plain command line)
- When a search ends, Unhush may offer to send the result. Nothing is sent unless you press **Send**, and **Details** shows the exact text. It has the method, your system's version, how long the search took and how each ready-made site such as Discord or Roblox failed. Your country and provider name are saved with it. Your IP address, your user name and the sites you added yourself are not. `unhush set ask-share off` stops the question
- When a search starts, the same server is asked which methods worked for others on your provider and in your country, so new findings reach you without an update. Only the engine's name is sent; your IP address is not stored
- The Sites and Community pages load the lists and their logos from the same server (in the terminal, only when you ask for them). Nothing about your own list is sent
- If you report a site, its name, the kind of problem, the app version and your system are sent; your country and provider name are saved with it, your IP address is not
- A list you submit to the community is saved with the name, e-mail address and logo you give, plus your country and provider name. It appears only after the developer approves it, and your e-mail is never shown. If it is refused, the e-mail and logo are erased. Your answer to "Does this list work for you?" is saved with your country and provider name. Your IP address is not saved
- A shared list link holds the sites after the `#`, which browsers do not send, so the server never sees them
- The sites on your list, to test whether they open

With "Adapt when the network changes" off, the provider is looked up only when you run `unhush doctor`.

## Uninstalling

| | |
|---|---|
| Windows | **Settings > Apps** |
| macOS | run `/Applications/Unhush.app/Contents/MacOS/unhush-service uninstall`, then delete it from Applications |
| Debian, Fedora, Arch | your package manager; it also removes the service |
| `install.sh`, routers, FreeBSD | `sudo ./install.sh --remove` |

Your own settings stay in the folder above.

## Building from source

You need Rust 1.95 or newer and a C compiler.

```sh
git clone https://github.com/canersin/unhush && cd unhush
make && sudo make install
unhush setup
```

To try it without installing:

```sh
cargo build --release
sh packaging/fetch-engine.sh linux-x86_64 target/release/engine
sudo target/release/unhush-service run --allow-uid $(id -u)
target/release/unhush-app
```

Other targets: `packaging/router/build.sh` (OpenWrt, Entware, FreeBSD), `packaging/android/build-native.sh` followed by `./gradlew assembleGithubRelease` in `android`.

| Folder | |
|---|---|
| `core` | shared logic: methods, search, DNS, settings |
| `service` | the privileged background service |
| `cli` | command line and terminal interface |
| `desktop` | the desktop app (egui) |
| `android` | the Android app (Kotlin, Compose) and its bridge to `core` |
| `palette` | color themes |
| `packaging` | installers and package recipes |

`cargo test` runs the tests. `unhush-service check` lets the engine itself validate every method.

## License

GPL-3.0-only. Bundled parts are listed in [THIRD-PARTY.md](THIRD-PARTY.md). Check the laws where you live before using it.
