# Third-party software

Unhush is licensed under the GPL-3.0-only. It ships or builds on:

| Part | Used for | License |
|---|---|---|
| [zapret2](https://github.com/bol-van/zapret2) v1.0.9 (`nfqws2`, `winws2`, Lua scripts) | engine on Linux and Windows | MIT |
| [zapret](https://github.com/bol-van/zapret) v72.13 (`tpws`) | engine on macOS | MIT |
| [WinDivert](https://github.com/basil00/WinDivert) | packet capture on Windows, shipped with zapret2 | LGPL-3.0 or GPL-2.0 |
| [Cygwin](https://cygwin.com) runtime (`cygwin1.dll`) | shipped with zapret2 on Windows | LGPL-3.0 with linking exception |
| [Material Symbols](https://github.com/google/material-design-icons) (subset) | icons | Apache-2.0 |
| egui, rustls, ring and other Rust crates | see `Cargo.lock` | MIT, Apache-2.0, ISC and similar |

Engine files are the unmodified official releases, verified with SHA-256 by `packaging/fetch-engine.sh`.
`zapret-gui.lua` is part of this project.
