<img src="desktop/assets/icon.svg" width="72" alt="">

# Unhush

Opens sites your internet provider blocks. One button, no terminal, no account, no VPN server.

[Türkçe](README.tr.md)

Many providers block sites by reading the site name in the first packet of a connection. Unhush reshapes that packet so the filter cannot read it, and your traffic still goes straight to the site. Providers differ, so Unhush tries many methods on your own connection and keeps the one that works. The engine underneath is [zapret2](https://github.com/bol-van/zapret2).

## What it does

- **Finds what works for you.** Tests methods against the sites you chose and checks the winner three times.
- **Adapts.** If sites stop opening on a new network, it searches again by itself and remembers the result for that provider.
- **Encrypted DNS**, so the provider cannot hand out wrong addresses.
- **Only touches the sites you list**, unless you ask otherwise.
- **Cleans up after itself.** Network settings go back when it stops, even if it crashes. If a new setup cuts your internet, it returns to the old one within 15 seconds.
- Sends no data about you to us. See [Privacy](#privacy).

It cannot help when a site's IP address is fully blocked. Only a VPN can, and Unhush tells you when that is the case. It does not hide your IP address or make you anonymous.

## Install

| System | File | Notes |
|---|---|---|
| Windows 10/11, x64 | `unhush-setup.exe` | Not code-signed yet, so SmartScreen may warn you |
| macOS 11+ | `unhush-macos.dmg` | First launch: allow it in System Settings > Privacy & Security |
| Debian, Ubuntu, Mint | `unhush_*.deb` | |
| Fedora, openSUSE | `unhush-*.rpm` | |
| Other Linux | `unhush-linux-*.tar.gz` | `sudo ./install.sh` |

On Linux the app asks for permission to install its background service the first time (or run `unhush setup`). **Advanced > System check** shows what is missing. `unhush setup --remove` undoes everything.

It works with systemd, OpenRC, runit, s6, dinit and sysvinit, on nftables or iptables. The prebuilt desktop app needs glibc 2.35 or newer (Ubuntu 22.04, Debian 12); the service and the command line tool run on any distribution, including musl ones. Recipes for Arch, Alpine, Void and Gentoo are in `packaging/linux`. Read-only systems and NixOS are not supported yet.

On macOS the engine is a local proxy, so only apps that follow the system proxy setting are covered, and Discord voice is not.

## Servers and scripts

```sh
sudo ./install.sh --cli
unhush find              # find what works and turn it on
unhush add youtube example.com
unhush set boot on       # start with the machine
unhush status --json
unhush help
```

`unhush test` exits with 0 only if every site opens.

## Privacy

Unhush talks to these services, and only for its own work:

- Cloudflare (1.1.1.1), or Google (8.8.8.8) if that fails, for encrypted DNS and to see whether you are online
- Cloudflare for your public IP address, then Team Cymru's public DNS records to turn its first three parts into a provider name
- The sites on your list, to test whether they open

With "Adapt when the network changes" off, the provider is looked up only when you run `unhush doctor`.

## Build

```sh
cargo build --release
sh packaging/fetch-engine.sh linux-x86_64 target/release/engine
sudo target/release/unhush-service run --allow-uid $(id -u)
target/release/unhush-app
```

`core` holds the shared logic, `service` the privileged background service, `cli` the command line tool and `desktop` the app. The service accepts a fixed set of commands and never runs text it receives.

## License

GPL-3.0-only. Bundled parts are listed in [THIRD-PARTY.md](THIRD-PARTY.md). Check the laws where you live before using it.
