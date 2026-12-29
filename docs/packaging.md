# Packages

    powershell -ExecutionPolicy Bypass -File packaging\build.ps1            # makes release\
    powershell -ExecutionPolicy Bypass -File packaging\test.ps1             # safe beside a Gaming Desktop in use
    powershell -ExecutionPolicy Bypass -File packaging\test-in-sandbox.ps1  # everything, in Windows Sandbox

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

## Upgrades and failures

Running a newer setup upgrades. A running Gaming Desktop from the same folder is asked to end first, which also ends Gaming Mode; copies in
other folders are left alone. Before anything is changed the new program has to run once from a temporary folder. The old version is kept
until all is well, and comes back if the setup breaks off.
