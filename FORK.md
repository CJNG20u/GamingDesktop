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

## Gaming mode

`plugins/gaming-desktop` is new in this fork: a fullscreen window drawn with Direct2D, over whatever desktop is running. It
replaces nothing, so switching between the two modes only shows or hides that window.

    cargo build --release -p gaming-desktop
    target\release\gaming-desktop.exe            start, or bring it up
    target\release\gaming-desktop.exe --desktop  back to the traditional desktop
    target\release\gaming-desktop.exe --toggle | --guide | --quit | --scan

- Ctrl+Alt+G (Settings) or the Xbox Home button opens the guide. Neither appears over a fullscreen game unless Settings allow it.
- D-pad or left stick moves, A selects, B goes back, X favorite, Y search, Menu plays, View opens Settings, LB/RB change page.
- Settings and artwork: `%LOCALAPPDATA%\GamingDesktop\gaming`. Missing covers come from the game's own store, over https.
- `--shot file.png 3840 2160 library` draws any page without a window.
- Update Windows (sidebar) looks through the Windows Update Agent and installs what Windows recommends; drivers and other
  optional updates are installed only when ticked. Installing runs in a second, administrator copy (`--install-updates`) after
  Windows' permission prompt. The PC restarts only after "Restart now" is pressed twice.
