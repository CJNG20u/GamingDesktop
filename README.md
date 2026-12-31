# Gaming Desktop

A fullscreen gaming desktop for Windows 11, written in native Rust. It puts the games of all your launchers in one library, works
with a controller, mouse or keyboard, and steps aside when you want the normal desktop.

> [!WARNING]
> **Young software.** The latest release is [0.3.0](https://github.com/CJNG20u/GamingDesktop/releases/tag/gaming-desktop-v0.3.0). It has been
> tested on very few PCs and is not code-signed, so Windows may [block it](#smart-app-control). Read [Recovery](#recovery) before you let it replace the Windows desktop.

<img width="3434" height="1367" alt="image" src="https://github.com/user-attachments/assets/af1124d6-442f-44ea-bbe3-460b6cd70b00" />



*The screenshots show the real interface with made-up sample games and artwork.*

## Features

- **Discover**: the chosen game's artwork fills the screen, with a row of your games below it and nothing else.
- **Your picture at the top right** opens Gaming Mode, Performance, Customize, Game Platforms, audio and power.
- **Library**: favorites, filters by platform, sorting, play time and size on disk. Games and apps
  can also be added by hand.
- **Search** over games and apps. If Steam or the Xbox app is installed, it also searches their stores for games you do not have, and
  opens the result in that launcher. Gaming Desktop itself never buys or installs a game.
- **Tools & Apps**: every program of the Start menu.
- **Auto-hiding taskbar**, **gaming guide** and **Gaming Mode**: see below.
- **Performance**: processor, memory, graphics card and video memory with graphs, free storage and a speed test on a page of their own.
- **Customize**: themes, accent colors, your own background, and whether the button hints are shown. *Reduced effects* is for slower PCs.
- **Game Platforms**: opens the launchers installed on this PC.
- **Speed test** with Ookla's Speedtest program, which you install yourself (see [Optional](#optional)).
- **Audio page**: volume, mute, and the default device for playback and microphone.
- **Windows Update page**: looks for updates and installs the ones you choose. It never restarts the PC without being asked.
- **Time, date and weather** for a city you pick.
- **Switch to desktop** and back at any time.
- **With Pixel Perch**, if you like: a dock and a bar for the normal desktop, installed by the same setup.

| Library | Game page |
|---|---|
| ![Library with platform filters](docs/gaming-desktop/library.png) | ![Page of one game](docs/gaming-desktop/game.png) |
| **Gaming Mode** | **Settings** |
| ![Choosing services to pause and apps to close](docs/gaming-desktop/gaming-mode.png) | ![Settings](docs/gaming-desktop/settings.png) |

![Customize: themes, accent colors, background and layout](docs/gaming-desktop/customize.png)

## Supported gaming platforms

| Platform | Installed games | Store search |
|---|:-:|:-:|
| Steam | yes, and games you played before | yes |
| Xbox app | yes | yes |
| Epic Games | yes | no |
| Battle.net | yes | no |
| GOG | yes | no |
| Any other program | added by hand | no |

Games start through their own launcher. Launchers that are not installed are left out.

## Controller navigation

Gaming Desktop reads controllers through XInput (Xbox controllers and compatible ones).

| Button | Does |
|---|---|
| D-pad or left stick | Move |
| A | Select |
| B | Back |
| X | Add the game to favorites, or remove it |
| Y | Search |
| Menu | Options of the selected game |
| View | Jump to the taskbar and back |
| LB / RB | Previous or next tab |
| Xbox button | Open or close the guide |

## Gaming guide overlay

<img src="docs/gaming-desktop/guide.png" alt="The guide: back to the gaming desktop, library, recent games, volume" width="300">

A small panel at the left edge: back to the game, the gaming desktop or the Windows desktop, running apps, recent games, Gaming Mode,
performance, volume, sound device, controller battery, settings and power. Restart, shut down and sign out ask first. Open it with
**Ctrl + Alt + G** (the shortcut can be changed in Settings), or with the controller's Xbox button where Windows gives that button to
programs; not every version of Windows 11 does. B or the Xbox button closes it.

It is an ordinary window: nothing is loaded into the game. While it is open it has the focus instead of the game, so the
controller, keys and mouse work the guide only. Some games pause then, and a game that reads the controller in the background still hears
it. Settings can keep the guide away from games. A game in exclusive fullscreen may cover it or go down to the taskbar meanwhile.

## Auto-hiding taskbar

![The taskbar at the bottom of the screen, selected with a controller](docs/gaming-desktop/taskbar.png)

The taskbar has all apps, search, your pinned apps, open windows, network, volume, clock and power. It hides until the pointer touches
the bottom edge, or until you press View or the Windows key, or move down past the end of a page. Tray icons of other programs are not shown.
Settings has three kinds: *Auto-hide*, *Always visible* and *Disabled*, which leaves only the console.

## Hardware monitoring

The figures update once a second while they can be seen and sleep otherwise. Graphics card load, temperature and video memory are
read from NVIDIA cards only for now. Processor temperature and frames per second are not shown.

## Gaming Mode

The switch first asks what to stop, and remembers your choice:

- **Pause services** that games do not need, such as printing, telemetry or the search index. Only services from a fixed list that are
  running are offered. Windows asks for administrator permission. They start again when Gaming Mode or Gaming Desktop ends. Their
  startup type is not changed, so a restart brings them back too.
- **Close apps** you pick. None is picked at first. Apps that keep their window open or play sound are left alone. Closed apps are not
  opened again.
- Common background apps are slowed down, and Windows' transparency effects are turned off, until Gaming Mode ends.

How much this helps depends on the PC; no performance gain is promised.

## Memory use

In a Windows Sandbox (1520 x 823, seven games) Gaming Desktop 0.2.0 took about **14 MB** for itself on Discover and 38 MB once the guide
or the Performance page had been open; 67 and 105 MB with the parts of Windows it shares. On the developer's PC at 1920 x 1080, 0.1.0 took
about 128 MB with everything counted. It changes with the screen, the artwork, the graphics driver and the size of the library. Hidden or
behind a fullscreen game, its own threads sleep.

## Requirements

- Windows 11, 64-bit (x64). Other versions are untested.
- To build: Git; [Rust](https://rustup.rs) 1.95 or later with the MSVC toolchain; and Visual Studio Build Tools with the workload
  *Desktop development with C++* and a Windows 11 SDK.
- WinRust does not have to be installed.

## Install

1. **Turn Smart App Control off** if it is on: **Windows Security > App & browser control > Smart App Control settings > Off**. On many PCs it
   is off already, and there is nothing to do. Read [what that means](#smart-app-control) first.
2. Download `GamingDesktop-Setup-x64.exe` from [release 0.3.0](https://github.com/CJNG20u/GamingDesktop/releases/tag/gaming-desktop-v0.3.0) and run it.
3. It is not code-signed, so Windows may warn: choose *More info*, then *Run anyway*.

There is a portable version too; how both
work is in [docs/packaging.md](docs/packaging.md). In short: the setup installs for your user only, needs no administrator rights,
asks whether Gaming Desktop should be a launcher, start with Windows or be your desktop shell, and puts the earlier desktop setting back
when it is uninstalled.

### Smart App Control

Gaming Desktop is not code-signed, and there is no plan to sign it: it is a personal project, and you use it at your own risk. Where Windows' Smart App Control is on, it may block the setup or the program, without a *Run
anyway*. That is why it has to be off. Leave the other protections of Windows on; they do not have to be changed.

Before you turn it off:

- **It makes the whole PC less protected**, not only for this program: Windows then no longer stops other unknown programs this way. Download
  Gaming Desktop only from [this project's releases](https://github.com/CJNG20u/GamingDesktop/releases). If you are unsure, leave Smart App
  Control on and do not install it.
- **It has to stay off while you use Gaming Desktop.** Programs are checked each time they start, not only during setup, so turning it
  on again can block Gaming Desktop.
- **Before you turn it on again**, switch off *Replace the Windows desktop* in Gaming Desktop's Settings, or uninstall it. Otherwise the
  screen may stay empty at the next sign-in; see [Recovery](#recovery).
- **Turning it on again needs an up-to-date Windows 11.** Older versions only allow that after Windows is reset or installed again.

### With Pixel Perch

From version 0.3.0 the setup can also install [Pixel Perch](https://github.com/Rover1218/PixelPerch) 1.4.2 by Rover1218 (MIT License), a separate
program with a dock and a bar for the normal desktop. Its official setup is inside ours, so nothing is downloaded. It is selected; choose
*Gaming Desktop only* to leave it out. Both then start each time you sign in. In Gaming Desktop the Windows key opens Gaming Desktop's
taskbar, on the normal desktop Pixel Perch's Start. If a program that runs as administrator is in front, the key opens Windows' own Start.

Both together use more memory than Windows alone, about 190 MB on the developer's PC. Details and removal: [docs/packaging.md](docs/packaging.md).

Do not add it beside WinRust, which has a taskbar of its own. Up to 0.2.1 the setup offered WinRust; it does not any more. One that is
installed stays, and can be removed under Settings, Apps, Installed apps.

## Build

```powershell
git clone https://github.com/CJNG20u/GamingDesktop.git
cd GamingDesktop
cargo build --release --locked -p gaming-desktop
.\target\release\gaming-desktop.exe
```

Build only the package `gaming-desktop`, as above. The repository also holds the WinRust programs it is based on. Their installer
changes Windows and is locked in this fork; [FORK.md](FORK.md) explains why.

| Command | Does |
|---|---|
| `gaming-desktop.exe` | Start, or bring it to the front |
| `gaming-desktop.exe --desktop` | Back to the normal desktop |
| `gaming-desktop.exe --toggle` | Change between the two |
| `gaming-desktop.exe --guide` | Open the guide |
| `gaming-desktop.exe --quit` | End it |
| `gaming-desktop.exe --replace-desktop on` or `off` | Start it at sign-in instead of the Windows desktop, or stop doing so |

Checks:

```powershell
cargo clippy --locked -p gaming-desktop --all-targets -- -D warnings
cargo test --locked -p gaming-desktop
```

### Optional

The speed test needs `winget install Ookla.Speedtest.CLI`. Run `speedtest` once yourself to read and accept Ookla's terms; the free
program is for personal, non-commercial use. It is not part of this repository. One test can use about 1 GB of data.

## Recovery

Gaming Desktop runs on top of the normal desktop. Only **Settings > Replace the Windows desktop** changes what Windows starts at
sign-in, and only for your user. If it crashes three times within a minute, it turns that off and gives you the desktop back.

If you are ever left with an empty screen and used the setup: **Ctrl + Alt + Del**, **Task Manager**, **Run new task**, type
`restore-explorer`, or `"%LOCALAPPDATA%\Programs\Gaming Desktop\restore-explorer.cmd"`. Otherwise:

1. Press **Ctrl + Alt + Del** and open **Task Manager**.
2. Choose **Run new task** and run this with your own path. It stops Gaming Desktop from replacing the desktop:

   ```
   "C:\path\to\gaming-desktop.exe" --replace-desktop off
   ```

   If the program is gone, run this instead:

   ```
   reg delete "HKCU\Software\Microsoft\Windows NT\CurrentVersion\Winlogon" /v Shell /f
   ```

3. Choose **Run new task** again and run `explorer.exe`: the normal desktop opens. In the other order, Windows only opens a folder
   window. If nothing appears, sign out and in again.

While "Replace the Windows desktop" is on, do not move or delete `gaming-desktop.exe`: Windows starts it from that path.

If services are still paused after a crash, restart the PC. Settings and downloaded artwork are in `%LOCALAPPDATA%\GamingDesktop\gaming`.

## How it is built

One native program: no web view, no browser engine, no .NET.

- **Drawing**: Direct2D, DirectWrite and Direct3D 11, through Microsoft's `windows` crate.
- **Library** (`src/library`): one reader per platform, reading the launchers' own local records.
- **Interface** (`src/ui`): the pages, controller focus and input. It returns effects, which the window (`src/win`) carries out.
- **Background work** runs on threads that sleep while the window is hidden or a game is in front.
- **Administrator rights** are only asked for when needed (pausing services, installing updates), by a separate short-lived copy.

All of this is in [`plugins/gaming-desktop`](plugins/gaming-desktop); shared helpers from WinRust are in [`common`](common).

### What goes over the internet

There is no telemetry. Gaming Desktop contacts: the games' own stores, for missing artwork and store search; Open-Meteo, for the weather
of your chosen city; Windows Update and Speedtest, when you use them. Artwork downloads can be turned off in Settings.

## Known limits

- Experimental: expect bugs and changes.
- As the desktop shell without WinRust, Windows' own desktop loads behind Gaming Desktop at sign-in and starts the programs that start
  with Windows (such as Steam or Discord). It uses memory like any Windows desktop.
- "Pause the desktop while gaming" only works with an installed WinRust desktop.
- The interface is in English only.
- The program is not code-signed, so Windows may warn about it.

## Based on WinRust

Gaming Desktop is an independent fork of [WinRust](https://github.com/HuhDept/WinRust) v0.9.0 by Lemxy and its
[contributors](CONTRIBUTORS.md), and is not affiliated with or endorsed by that project. What was changed is in [FORK.md](FORK.md).
WinRust's own documentation is kept in [README.winrust.md](README.winrust.md) and its translations, and its notices are kept as well,
including its [AI training refusal](ANTHROPIC-AI-TRAINING-REFUSAL.md). Please report problems with Gaming Desktop here, not to WinRust.

## License

Licensed under either the [MIT License](LICENSE-MIT) (Copyright (c) 2026 Lemxy) or the [Apache License 2.0](LICENSE-APACHE), at your
option, like WinRust. Parts by others keep their own terms:

- WinRust's taskbar icons (Lucide, Fluent, Material Symbols, Tabler and others): [notices](plugins/topbar/src/status/system-icons-NOTICES.txt).
- Emoji data: [Unicode License](plugins/topbar/LICENSE-UNICODE).
- `.github/moderation`: [its own license](.github/moderation/LICENSE).

The weather and speed test services have terms of their own, which rule out commercial use without a paid plan:
[docs/third-party-services.md](docs/third-party-services.md). Weather data by [Open-Meteo.com](https://open-meteo.com/) (CC BY 4.0).

Steam, Xbox, Windows, Epic Games, Battle.net, GOG, NVIDIA and Speedtest are trademarks of their owners, who are not connected with this
project. The repository contains no game artwork.
