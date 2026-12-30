# Tests the setup together with WinRust in Windows Sandbox, over two real restarts, and measures Windows before and after.
#   test-winrust.ps1 -WinRust <WinRust.exe>      the official file; the sandbox has no network
# Results and pictures: release\test\winrust-<time>. The part with -Step runs in the sandbox, at each sign-in.
param([string]$WinRust, [int]$Minutes = 15, [int]$Step = -1)
$ErrorActionPreference = 'Stop'
if ($Step -lt 0) {
    $root = Split-Path $PSScriptRoot; $back = "$root\release\test\winrust-$(Get-Date -Format HHmmss)"

    New-Item -ItemType Directory "$back\in" | Out-Null
    Copy-Item $WinRust "$back\in\WinRust.exe"; Copy-Item "$root\release\GamingDesktop-Setup-x64.exe", $PSCommandPath "$back\in"
    @"
<Configuration><Networking>Disable</Networking><MemoryInMB>6144</MemoryInMB>
<MappedFolders><MappedFolder><HostFolder>$([Security.SecurityElement]::Escape($back))</HostFolder><SandboxFolder>C:\back</SandboxFolder><ReadOnly>false</ReadOnly></MappedFolder></MappedFolders>
<LogonCommand><Command>powershell -NoProfile -ExecutionPolicy Bypass -File C:\back\in\test-winrust.ps1 -Step 0</Command></LogonCommand></Configuration>
"@ | Set-Content "$back\test.wsb" -Encoding UTF8
    Start-Process "$env:SystemRoot\System32\WindowsSandbox.exe" "`"$back\test.wsb`""
    for ($t = [Diagnostics.Stopwatch]::StartNew(); $t.Elapsed.TotalMinutes -lt $Minutes -and -not (Test-Path "$back\done.txt"); ) { Start-Sleep 2 }
    Get-Content "$back\result.txt"
    if (-not (Test-Path "$back\done.txt")) { "Not finished after $Minutes minutes."; exit 1 }
    exit [int]((Get-Content "$back\result.txt") -match '^FAIL').Count
}

if ($env:USERNAME -ne 'WDAGUtilityAccount') { throw 'only in Windows Sandbox' }
# Smart App Control may be on in here and starts no unsigned program. Only this Sandbox changes, and it is gone when it closes.
if ((Get-ItemProperty HKLM:\SYSTEM\CurrentControlSet\Control\CI\Policy -ErrorAction SilentlyContinue).VerifiedAndReputablePolicyState) {
    Set-ItemProperty HKLM:\SYSTEM\CurrentControlSet\Control\CI\Policy VerifiedAndReputablePolicyState 0 -Type DWord; $null = citool.exe --refresh -json; Start-Sleep 3
}
$back = 'C:\back'; $here = 'C:\bundle'; $setup = "$here\GamingDesktop-Setup-x64.exe"
function Say($t) { Add-Content "$back\result.txt" $t -Encoding UTF8 }
function Test($name, [scriptblock]$check) { try { $ok = & $check; if ($ok -is [array]) { $ok = $ok[-1] } } catch { $ok = $false; $name += "  [$_]" }; Say "$(if ($ok) { 'PASS' } else { 'FAIL' })  $name" }
function Wait-For([int]$s, [scriptblock]$done) { $t = [Diagnostics.Stopwatch]::StartNew(); while ($t.Elapsed.TotalSeconds -lt $s) { if (& $done) { return $true }; Start-Sleep -Milliseconds 300 }; $false }
function Run($exe, $a, [int]$s = 240) { $p = Start-Process $exe $a -PassThru -WindowStyle Hidden; $null = $p.Handle; if (-not $p.WaitForExit($s * 1000)) { $p.Kill(); throw "no end after $s s" }; $p.ExitCode }
function Picture($name) { try { Add-Type -AssemblyName System.Drawing, System.Windows.Forms; $r = [Windows.Forms.SystemInformation]::VirtualScreen; $b = New-Object Drawing.Bitmap $r.Width, $r.Height; $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen($r.X, $r.Y, 0, 0, $b.Size); $b.Save("$back\$name.png"); $g.Dispose(); $b.Dispose() } catch { Say "      no picture: $_" } }
# After a restart and 60 quiet seconds, three samples: this script's own process is left out.
function Measure-Windows($label) {
    Start-Sleep 60
    $all = 1..3 | ForEach-Object {
        $p = @(Get-CimInstance Win32_PerfFormattedData_PerfProc_Process | Where-Object { $_.Name -notin '_Total', 'Idle', 'Memory Compression' -and $_.IDProcess -ne $PID })
        $os = Get-CimInstance Win32_OperatingSystem
        [pscustomobject]@{ Programs = $p.Count; Private = ($p | Measure-Object WorkingSetPrivate -Sum).Sum / 1MB; Used = ($os.TotalVisibleMemorySize - $os.FreePhysicalMemory) / 1KB }
        $script:last = $p; Start-Sleep 5
    }
    $m = { param($n) ($all.$n | Sort-Object)[1] }
    Say ('MEASURED  {0}: {1} processes, {2:n0} MB private memory of all programs, {3:n0} MB in use' -f $label, (& $m Programs), (& $m Private), (& $m Used))
    $script:last | Sort-Object WorkingSetPrivate -Descending | ForEach-Object { '{0,8:n1}  {1}' -f ($_.WorkingSetPrivate / 1MB), $_.Name } | Set-Content "$back\processes-$($label -replace '\W+', '-').txt"
}
# Who is in front, and whether a taskbar shows. Noted whenever it changes.
Add-Type -TypeDefinition @'
using System; using System.Text; using System.Runtime.InteropServices;
public static class Front {
  [StructLayout(LayoutKind.Sequential)] struct RECT { public int l, t, r, b; }
  [DllImport("user32")] static extern IntPtr GetForegroundWindow();
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32")] static extern uint GetWindowThreadProcessId(IntPtr h, out int pid);
  [DllImport("user32")] static extern IntPtr WindowFromPoint(long p);
  [DllImport("user32")] static extern IntPtr GetAncestor(IntPtr h, uint f);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr FindWindow(string c, string n);
  [DllImport("user32")] static extern bool GetWindowRect(IntPtr h, out RECT r);
  static string Name(IntPtr h) { if (h == IntPtr.Zero) return "nothing"; var s = new StringBuilder(64); GetClassName(h, s, 64); int p; GetWindowThreadProcessId(h, out p); string e = "?"; try { e = System.Diagnostics.Process.GetProcessById(p).ProcessName; } catch { } return e + "/" + s; }
  public static string Now() { return Name(GetForegroundWindow()); }
  // the window seen at the bottom edge of Gaming Desktop
  public static string Bottom() { var h = FindWindow("GamingDesktopMain", null); RECT r; if (h == IntPtr.Zero || !GetWindowRect(h, out r)) return "no window"; long x = (r.l + r.r) / 2 + 200, y = r.b - 20; return Name(GetAncestor(WindowFromPoint((y << 32) | (x & 0xffffffff)), 2)); }
}
'@
function Watch-Front([int]$seconds) {
    $old = ''; $t = [Diagnostics.Stopwatch]::StartNew()
    while ($t.Elapsed.TotalSeconds -lt $seconds) { $new = "front $([Front]::Now()), bottom edge $([Front]::Bottom())"; if ($new -ne $old) { Say ('      {0,4:n1} s  {1}' -f $t.Elapsed.TotalSeconds, $new); $old = $new }; Start-Sleep -Milliseconds 250 }
}
function Next-Step([int]$n) {
    $a = New-ScheduledTaskAction -Execute "$env:SystemRoot\System32\conhost.exe" -Argument "--headless powershell -NoProfile -ExecutionPolicy Bypass -File $here\test-winrust.ps1 -Step $n"
    $who = New-ScheduledTaskPrincipal -UserId $env:USERNAME -LogonType Interactive -RunLevel Highest
    Register-ScheduledTask -Force -TaskName gd-test -Action $a -Principal $who -Trigger (New-ScheduledTaskTrigger -AtLogOn) -Settings (New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries) | Out-Null
    Restart-Computer -Force; Start-Sleep 60
}
$uninstall = 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\WinRust'
$winlogon = 'HKCU:\Software\Microsoft\Windows NT\CurrentVersion\Winlogon'
$app = "$env:LOCALAPPDATA\Programs\Gaming Desktop"
$shell = { (Get-ItemProperty $winlogon -Name Shell -ErrorAction SilentlyContinue).Shell }
$quiet = '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART'
$up = { param($n) @(Get-Process $n -ErrorAction SilentlyContinue).Count -gt 0 }
try {
    switch ($Step) {
        0 {
            if (Test-Path $here) { exit } # the sandbox runs its command at every sign-in; the task goes on
            Copy-Item "$back\in" $here -Recurse
            Say "Windows $([Environment]::OSVersion.Version)"
            Next-Step 1
        }
        1 {
            Say "      restarted, up for $([int]((Get-Date) - (Get-CimInstance Win32_OperatingSystem).LastBootUpTime).TotalSeconds) s"
            Measure-Windows 'Windows alone'
            Picture 'windows'
            $search = (Get-CimInstance Win32_Service -Filter "Name='WSearch'").StartMode; Set-Content "$here\search.txt" "$search"
            Rename-Item "$here\WinRust.exe" good.exe; $b = [IO.File]::ReadAllBytes("$here\good.exe"); $b[$b.Length - 9] = $b[$b.Length - 9] -bxor 1; [IO.File]::WriteAllBytes("$here\WinRust.exe", $b)
            Test 'a changed WinRust file is refused and nothing is installed' { (Run $setup "$quiet /WINRUST=yes") -ne 0 -and -not (Test-Path $app) -and -not (Test-Path $uninstall) }
            Remove-Item "$here\WinRust.exe"; Rename-Item "$here\good.exe" WinRust.exe
            Test 'a silent install without /WINRUST leaves WinRust out' { (Run $setup "$quiet /MODE=launcher") -eq 0 -and (Test-Path "$app\gaming-desktop.exe") -and -not (Test-Path $uninstall) }
            Test 'both are installed, Gaming Desktop as the shell' { (Run $setup "$quiet /MODE=shell /WINRUST=yes /LOG=$back\setup.log") -eq 0 -and (Test-Path $uninstall) -and (& $shell) -like '*gaming-desktop.exe* --shell' }
            Copy-Item "$env:ProgramData\plugin-launcher\install.log" "$back\winrust-install.log" -ErrorAction SilentlyContinue
            Next-Step 2
        }
        2 {
            Test 'after a real sign-in Gaming Desktop is there' { Wait-For 60 { & $up gaming-desktop } }
            Test "WinRust's bar and desktop are there" { Wait-For 60 { (& $up topbar) -and (& $up rs-shell) } }
            Test 'Explorer does not run' { Start-Sleep 5; -not (& $up explorer) }
            # The sandbox makes its screen smaller just after the sign-in. WinRust 0.9.0's bar misses that and then hides for no
            # fullscreen window, so it is started again here. A screen that keeps its size does not need this.
            Start-Sleep 10; Stop-Process -Name topbar -Force; Start-ScheduledTask topbar; Start-Sleep 5
            Watch-Front 20; Picture 'gaming-desktop'
            Test 'Gaming Desktop is in front and no taskbar covers it' { [Front]::Now() -like '*GamingDesktopMain' -and [Front]::Bottom() -like '*GamingDesktopMain' }
            $null = Run "$app\gaming-desktop.exe" '--desktop'; Start-Sleep 8; Picture 'winrust-desktop'
            Test "WinRust's taskbar has the button" { (Get-Content "$env:APPDATA\topbar-taskband\pins.log") -match '^ok \| .*gaming-desktop\.exe' }
            Test 'Switch to desktop gives WinRust''s desktop' { Wait-For 15 { & $up rust-explorer } }
            Start-Process "$env:APPDATA\Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar\Gaming Desktop.lnk"
            Test 'the shortcut behind it brings Gaming Desktop back' { Wait-For 15 { [Front]::Now() -like '*GamingDesktopMain' } }
            $null = Run "$app\gaming-desktop.exe" '--quit'
            Set-ItemProperty $winlogon -Name Shell -Value (& $shell) # as it is
            Measure-Windows 'with WinRust'
            $start = Start-Process "$app\gaming-desktop.exe" -PassThru; Measure-Windows 'with WinRust and Gaming Desktop on the screen'; Watch-Front 1; Picture 'gaming-desktop-later'
            Test 'a second install leaves WinRust alone' { $a = (Get-Item "$env:ProgramFiles\WinRust\WinRust.exe").LastWriteTime; (Run $setup "$quiet /WINRUST=yes") -eq 0 -and (Get-Item "$env:ProgramFiles\WinRust\WinRust.exe").LastWriteTime -eq $a -and (& $shell) -like '*--shell' }
            Test 'restore-explorer brings a desktop with WinRust too' { (Run "$env:SystemRoot\System32\WindowsPowerShell\v1.0\powershell.exe" "-NoProfile -ExecutionPolicy Bypass -File `"$app\restore-explorer.ps1`"") -eq 0 -and $null -eq (& $shell) }
            Start-Sleep 3; Picture 'restored'
            Test 'the uninstaller removes both' { (Run "$app\unins000.exe" "$quiet /REMOVEWINRUST /DELETESETTINGS") -eq 0 -and (Wait-For 120 { -not (Test-Path $app) -and -not (Test-Path $uninstall) -and -not (Test-Path "$env:ProgramFiles\WinRust") }) }
            Copy-Item "$env:ProgramData\plugin-launcher\install.log" "$back\winrust-remove.log" -ErrorAction SilentlyContinue
            Next-Step 3
        }
        3 {
            Test "Windows' own desktop is back after a restart" { Wait-For 60 { & $up explorer } }
            Test 'nothing of WinRust or Gaming Desktop runs' { Start-Sleep 5; -not ((& $up topbar) -or (& $up rs-shell) -or (& $up gaming-desktop) -or (& $up rs)) }
            Test 'Windows Search starts as before' { "$((Get-CimInstance Win32_Service -Filter "Name='WSearch'").StartMode)" -eq (Get-Content "$here\search.txt") }
            Test 'Task Manager is Windows'' own' { $null -eq (Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\taskmgr.exe' -ErrorAction SilentlyContinue).Debugger }
            Start-Sleep 8; Picture 'removed'
            $rust = "$env:ProgramFiles\WinRust\WinRust.exe"
            $null = New-Item -ItemType Directory -Force (Split-Path $rust); Set-Content $rust leftover
            Test 'both can be installed again, with a leftover WinRust.exe too' { (Run $setup "$quiet /MODE=launcher /WINRUST=yes /LOG=$back\setup-again.log") -eq 0 -and (Test-Path "$app\gaming-desktop.exe") -and (Test-Path $uninstall) -and (Wait-For 60 { & $up topbar }) }
            Test 'WinRust removed on its own leaves its file' { (Run $rust 'rollback --yes') -eq 0 -and (Wait-For 60 { -not (Test-Path $uninstall) }) -and (Test-Path $rust) }
            Test 'the uninstaller deletes that file as well' { (Run "$app\unins000.exe" "$quiet /REMOVEWINRUST /DELETESETTINGS") -eq 0 -and (Wait-For 60 { -not (Test-Path $app) -and -not (Test-Path (Split-Path $rust)) }) }
            Set-Content "$back\done.txt" done; Stop-Computer -Force
        }
    }
} catch { Say "FAIL  step $Step stopped: $_ $($_.InvocationInfo.PositionMessage)"; Set-Content "$back\done.txt" failed }
