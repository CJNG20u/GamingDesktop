# Packages

    powershell -ExecutionPolicy Bypass -File packaging\build.ps1            # makes release\
    powershell -ExecutionPolicy Bypass -File packaging\test.ps1             # safe beside a Gaming Desktop in use
    powershell -ExecutionPolicy Bypass -File packaging\test-in-sandbox.ps1  # everything, in Windows Sandbox
    powershell -ExecutionPolicy Bypass -File packaging\test-pixelperch.ps1  # with Pixel Perch, over real restarts, in Windows Sandbox
    powershell -ExecutionPolicy Bypass -File packaging\test-console.ps1 -New <exe> [-Old <exe>]   # the window itself: mouse, keys, guide, load

Building needs Rust, a Windows SDK and Inno Setup 6.7 (`winget install JRSoftware.InnoSetup`). Using the packages needs only Windows 11 x64.

| File | What |
|---|---|
| `GamingDesktop-Setup-x64.exe` | Setup, for one user, without administrator rights |
| `GamingDesktop-Portable-x64.zip` | The same program without a setup; settings are still in `%LOCALAPPDATA%\GamingDesktop` |
| `install.ps1` | Checks the setup against `SHA256SUMS.txt` and runs it silently: `-Mode Launcher`, `Startup` or `Shell` |
| `uninstall.ps1` | Uninstalls silently; `-DeleteSettings` also removes settings and artwork |
| `restore-explorer.ps1` | Gives the normal Windows desktop back, from Task Manager too |
| `SHA256SUMS.txt` | Checksums. They show that a file is complete, not who made it: the packages are not code-signed |

The program is one file. It needs no DLL that Windows 11 does not have: the C runtime is linked in, and the parts for NVIDIA cards and the
Xbox button are used only where Windows has them. Nothing of WinRust's other programs or its installer is in the packages.

## What the setup changes

- Files in `%LOCALAPPDATA%\Programs\Gaming Desktop`, shortcuts in the Start menu, an entry under Installed apps.
- `App Paths` and a small file in `%LOCALAPPDATA%\Microsoft\WindowsApps`, so that `restore-explorer` can be typed into Task Manager's
  "Run new task".
- *Start with Windows*: `HKCU\...\CurrentVersion\Run`, value `Gaming Desktop`.
- *Desktop shell*: `HKCU\Software\Microsoft\Windows NT\CurrentVersion\Winlogon`, value `Shell`. What was there is kept in
  `HKCU\Software\GamingDesktop\Setup` and, readable, in `shell-backup.txt`. Uninstalling puts it back; if there was nothing, or that program
  is gone, the value is removed and Windows starts Explorer. `HKLM` and Windows' files are never changed.

It is for one user on purpose: the desktop is a setting of each user, and removing a program that others share would leave them with an
empty screen.

## With Pixel Perch

The setup contains the official `PixelPerch-Setup.exe` of [Pixel Perch](https://github.com/Rover1218/PixelPerch) 1.4.2, a separate program with
its own maintainer (MIT License, installed as `PixelPerch-LICENSE.txt`). `build.ps1` downloads it once and accepts only that file, by its
SHA-256 (`$perchSum`). For a newer version change `$perchVersion` and `$perchSum` there.

- It is installed for this user in `%LOCALAPPDATA%\Programs\PixelPerch`, without administrator rights, and starts at every sign-in:
  `HKCU\...\CurrentVersion\Run`, value `PixelPerch`. As the desktop shell Gaming Desktop comes first, then Explorer, which starts it.
- A new one begins with its dock, Start, Search and Alt+Tab switched on.
- One that is installed already keeps its version and settings; the setup only makes sure that it starts. If "start with Windows" is off
  in Pixel Perch's own settings, it removes that entry again.
- Silent: `/PIXELPERCH=yes`, or `install.ps1 -WithPixelPerch`. A new silent installation with it uses `/MODE=startup` unless another is given.
- To remove it: Installed apps, PixelPerch. The uninstaller of Gaming Desktop offers it too, but not when it runs silently.

## WinRust

The setup offered WinRust up to 0.2.1. It neither installs nor removes it now; an installed one stays and has its own entry under Installed
apps. Do not add Pixel Perch beside it: both bring a taskbar.

## Upgrades and failures

Running a newer setup upgrades. A running Gaming Desktop from the same folder is asked to end first, which also ends Gaming Mode; copies in
other folders are left alone. Before anything is changed the new program has to run once from a temporary folder. The old version is kept
until all is well, and comes back if the setup breaks off.
