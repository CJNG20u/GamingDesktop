# Gaming Desktop

An independent development fork of [WinRust](https://github.com/HuhDept/WinRust), tag `v0.9.0`, commit
`b2ee254914cfebaad4c1947e008626592fca28b8`. WinRust is by Lemxy and its contributors (`CONTRIBUTORS.md`) under MIT or Apache-2.0
(`LICENSE-MIT`, `LICENSE-APACHE`); this fork keeps those terms, the upstream history (see "History" below) and every notice, including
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

## History

The upstream commits up to `v0.9.0` are all here, with their authors, dates and messages. One file was taken out of them:
`assets/th.jpg`, a picture from a film that no program used and that WinRust's licence cannot cover. Taking it out changed the commit
hashes, and upstream's commit signatures could not be kept. Upstream's `b2ee254` (v0.9.0) is `c0069446` here. So Git sees no common
ancestor with upstream: bring its newer commits over with `git cherry-pick`, or `git format-patch` and `git am -3`, not with `git merge`.

## Gaming mode

`plugins/gaming-desktop` is new in this fork: a fullscreen window drawn with Direct2D, over whatever desktop is running. It
replaces nothing unless asked to (below), so switching between the two modes only shows or hides that window.

    cargo build --release -p gaming-desktop
    target\release\gaming-desktop.exe            start, or bring it up
    target\release\gaming-desktop.exe --desktop  back to the traditional desktop
    target\release\gaming-desktop.exe --toggle | --guide | --quit | --scan

- Ctrl+Alt+G (Settings) or the Xbox Home button opens the guide. Over a fullscreen game the guide takes no focus; Settings can keep it away.
- D-pad or left stick moves, A selects, B goes back, X favorite, Y search, Menu options, View jumps into the taskbar and back, LB/RB change the tab. Keys: arrows, Enter, Esc, Tab, menu key.
- Settings and artwork: `%LOCALAPPDATA%\GamingDesktop\gaming`. Missing covers come from the game's own store, over https.
- `--shot file.png 3840 2160 library` draws any page without a window.
- Windows Update (Settings, or the menu of the person at the top right) looks through the Windows Update Agent and installs what Windows recommends; drivers and other
  optional updates are installed only when ticked. Installing runs in a second, administrator copy (`--install-updates`) after
  Windows' permission prompt. The PC restarts only after "Restart now" is pressed twice.
- Glass is the background's own picture, blurred once in 160 x 90 (`src/backdrop.rs`), not a live blur; `src/ui/scene.rs` fades and draws it.
- The Windows key by itself brings the taskbar while the window is in front (`src/win/winkey.rs`): a keyboard hook, renewed every 3 seconds so that it
  stays ahead of docks such as Pixel Perch. Otherwise the key is left alone.
- The taskbar can also stay or be off. It hides until the pointer is at the bottom edge, or View or Down brings the controller to it (Settings).
- The taskbar is a dock drawn by the gaming window: all apps, search, the apps pinned to the Windows taskbar (only read), open
  windows, network, volume (click opens Audio, wheel changes), clock and power (lock, sleep, restart, shut down, sign out; the last three ask first). The desktop's own taskbar is not touched. Tray icons of
  other programs are not in it.
- Audio (Settings, or the taskbar's speaker): volume, mute and default device for playback and microphone. A device is made the
  default for every role, through `common/src/audio.rs`.
- The Performance page and the guide show processor, graphics card (NVIDIA), memory and video memory, as any program may read them.
- Time, date and weather are at the top right (`src/ui/weather_page.rs`); the city is chosen on the Weather page. `src/weather.rs` asks
  Open-Meteo every half hour while the window is shown. Its free service is for non-commercial use only and wants the credit that is shown:
  selling Gaming Desktop, or advertising in it, needs a paid plan or another service.
- "Pause the desktop while gaming" (Settings, on at first; `src/rest.rs`) ends WinRust's desktop and its watcher while Gaming Desktop covers
  them, and starts them again for "Switch to desktop", or when Gaming Desktop ends in any way. A small copy (`--rest-desktop`) sees to it.
- Gaming Mode (menu of the person) first asks on its own page what to stop, then stops services a game does not need (`GROUPS` in `src/boost.rs`) and starts them again when it is
  switched off or Gaming Desktop ends. An administrator copy (`--pause-services`) does it; no start mode is changed, so a restart brings
  everything back too. It also slows common background apps (`src/calmer.rs`: efficiency mode, low memory priority; not the one in
  front, none with sound) and turns Windows' transparency off. `gaming-mode.json` remembers that until it is put back.
  Apps picked on that page (none at first) are closed once when it goes on (`src/closer.rs`): asked first, left open when they keep their
  window or have sound, ended when they only hide. They are not opened again.
- Search also asks the shops of Steam and Xbox, when those launchers are installed, for what was typed (once typing rests). A press
  opens the game there: Steam's install window for games of the account, else the game's page. Nothing is bought or installed from here.
- Speed test (Performance) runs Ookla's Speedtest program (`winget install Ookla.Speedtest.CLI`; run it once by hand to accept
  its terms; personal use only, not to be shipped with this program), only when pressed. It stops when a game starts or the window is hidden. `--shot file.png 1920 1080 discover=speed` runs it for real.
- "Replace the Windows desktop" (Settings, or `--replace-desktop on|off`) sets HKCU `Winlogon\Shell` to `gaming-desktop.exe --shell`,
  for this user only. That copy starts the window (`--session`) and starts it again after a crash; after three failures in a minute
  it switches itself off and gives the desktop back. With WinRust, its sign-in tasks still bring its desktop up below, and its overlay
  starts the Run entries Explorer would have started. Without it, Explorer is started below the window and does that itself. Rescue: Ctrl+Alt+Del, Task Manager, run `gaming-desktop.exe --replace-desktop off`.
