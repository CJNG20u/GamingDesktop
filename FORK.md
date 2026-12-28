# Gaming Desktop

An independent development fork of [WinRust](https://github.com/HuhDept/WinRust), tag `v0.9.0`, commit
`b2ee254914cfebaad4c1947e008626592fca28b8`. WinRust is by Lemxy and its contributors (`CONTRIBUTORS.md`) under MIT or Apache-2.0
(`LICENSE-MIT`, `LICENSE-APACHE`); this fork keeps those terms, the full upstream history and every notice, including
`ANTHROPIC-AI-TRAINING-REFUSAL.md`. The `upstream` remote is for fetching; pushing to it is disabled.

## What is different

| | WinRust | This fork |
|---|---|---|
| Programs | `topbar.exe`, `rust-explorer.exe`, ... | `gd-topbar.exe`, `gd-rust-explorer.exe`, ... and `gaming-desktop.exe` |
| Folders | `%ProgramFiles%\topbar`, `%APPDATA%\WinRust`, ... | `%ProgramFiles%\gd-topbar`, `%APPDATA%\GamingDesktop`, ... |
| Registry | `HKCU\Software\WinRust`, `...\rs-shell` | `HKCU\Software\GamingDesktop`, `...\gd-rs-shell` |
| Tasks, mutexes, pipes, window classes | `topbar`, `rs-search-*`, ... | `gd-topbar`, `gd-rs-search-*`, ... |
| Updates | hourly from GitHub releases | none: `UPSTREAM_UPDATES` in `common/src/install/mod.rs` is `false` |
| System installer | changes Windows | locked unless `GAMING_DESKTOP_ALLOW_SYSTEM_INSTALL=1` |

`scripts/isolate-identity.mjs` makes the renames and can be repeated after merging an upstream version.
`scripts/test-parallel.mjs` runs the workspace's tests side by side.

Some switches belong to Windows, not to a program: the shell itself, the Task Manager redirect, Windows Search. No rename can
split those, which is why the installer is locked. Do not start `gd-topbar`, `gd-rs` or `gd-rust-explorer --desktop` beside an
installed WinRust either: two bars would fight over one taskbar.
