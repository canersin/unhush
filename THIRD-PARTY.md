# Third-party software

Unhush is licensed under the GPL-3.0-only. It ships or builds on:

| Part | Used for | License |
|---|---|---|
| [zapret2](https://github.com/bol-van/zapret2) v1.0.9 (`nfqws2`, `dvtws2`, `winws2`, Lua scripts) | engine on Linux, routers, FreeBSD, Windows and rooted Android | MIT |
| [zapret](https://github.com/bol-van/zapret) v72.13 (`tpws`) | engine on macOS | MIT |
| [ByeDPI](https://github.com/hufrea/byedpi) v0.17.3 (`ciadpi`) | engine on Android without root | MIT |
| [hev-socks5-tunnel](https://github.com/heiher/hev-socks5-tunnel), with hev-task-system, hev-socks5-core, lwIP and libyaml | VPN tunnel on Android | MIT, BSD-3-Clause |
| AndroidX, Jetpack Compose, Kotlin | Android app | Apache-2.0 |
| [LuaJIT](https://github.com/openresty/luajit2) | inside `nfqws2` on Android | MIT |
| [libmnl](https://www.netfilter.org/projects/libmnl/), [libnfnetlink](https://www.netfilter.org/projects/libnfnetlink/), [libnetfilter_queue](https://www.netfilter.org/projects/libnetfilter_queue/) | inside `nfqws2` on Android | LGPL-2.1-or-later, GPL-2.0 |
| [WinDivert](https://github.com/basil00/WinDivert) | packet capture on Windows, shipped with zapret2 | LGPL-3.0 or GPL-2.0 |
| [Cygwin](https://cygwin.com) runtime (`cygwin1.dll`) | shipped with zapret2 on Windows | LGPL-3.0 with linking exception |
| [Material Symbols](https://github.com/google/material-design-icons) (subset) | icons | Apache-2.0 |
| egui, ratatui, rustls, ring and other Rust crates | see `Cargo.lock` | MIT, Apache-2.0, ISC and similar |

Engine files are the unmodified official releases, verified with SHA-256 by `packaging/fetch-engine.sh`. On Android `nfqws2` is built from the same version's source by `packaging/android/build-engine.sh`.
ByeDPI and hev-socks5-tunnel are built from the unmodified commits pinned in `packaging/android/build-native.sh`.
`zapret-gui.lua` is part of this project.
