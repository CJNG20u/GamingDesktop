Gaming Desktop - portable version for Windows 11 (x64)

Experimental software. Start gaming-desktop.exe; nothing has to be installed.

  Close it                        Alt+F4
  Back to the normal desktop      "Switch to desktop" in the menu at the top right
  The guide                       Ctrl+Alt+G

"Portable" means that it runs without a setup. Your settings and artwork are still kept in
%LOCALAPPDATA%\GamingDesktop, not in this folder.

"Replace the Windows desktop" in Settings makes Windows start it from this folder at sign-in. Do not move or delete the
folder while that is on. If you want to use it that way, the setup is the better choice.

If the screen stays empty: press Ctrl+Alt+Del, open Task Manager, choose "Run new task" and type, with your own path:
  "C:\path\to\restore-explorer.cmd"

To remove it: turn off "Replace the Windows desktop", close it, and delete this folder and %LOCALAPPDATA%\GamingDesktop.

Weather: Open-Meteo.com (CC BY 4.0). The free service is for non-commercial use only.
Speed test: needs Ookla's Speedtest CLI, which is not included (winget install Ookla.Speedtest.CLI). Its free licence is for
personal, non-commercial use only.

Based on WinRust by Lemxy and contributors. Licences: LICENSES.txt and THIRD-PARTY-NOTICES.txt.
Source and help: https://github.com/CJNG20u/GamingDesktop
