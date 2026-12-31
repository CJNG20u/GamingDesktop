# Tests the setup together with Pixel Perch in Windows Sandbox, over three real restarts: both have to be there after each of them.
#   test-pixelperch.ps1      needs release\ from build.ps1; the sandbox has no network
# Results and pictures: release\test\pixelperch-<time>. The part with -Step runs in the sandbox, at each sign-in.
param([int]$Minutes = 12, [int]$Step = -1)
$ErrorActionPreference = 'Stop'
if ($Step -lt 0) {
    $root = Split-Path $PSScriptRoot; $back = "$root\release\test\pixelperch-$(Get-Date -Format HHmmss)"
    New-Item -ItemType Directory "$back\in" | Out-Null
    Copy-Item "$root\release\GamingDesktop-Setup-x64.exe", $PSCommandPath "$back\in"
    @"
<Configuration><Networking>Disable</Networking><MemoryInMB>6144</MemoryInMB>
<MappedFolders><MappedFolder><HostFolder>$([Security.SecurityElement]::Escape($back))</HostFolder><SandboxFolder>C:\back</SandboxFolder><ReadOnly>false</ReadOnly></MappedFolder></MappedFolders>
<LogonCommand><Command>powershell -NoProfile -ExecutionPolicy Bypass -File C:\back\in\test-pixelperch.ps1 -Step 0</Command></LogonCommand></Configuration>
"@ | Set-Content "$back\test.wsb" -Encoding UTF8
    Start-Process "$env:SystemRoot\System32\WindowsSandbox.exe" "`"$back\test.wsb`""
    for ($t = [Diagnostics.Stopwatch]::StartNew(); $t.Elapsed.TotalMinutes -lt $Minutes -and -not (Test-Path "$back\done.txt"); ) { Start-Sleep 2 }
    $back; Get-Content "$back\result.txt"
    if (-not (Test-Path "$back\done.txt")) { "Not finished after $Minutes minutes."; exit 1 }
    exit @((Get-Content "$back\result.txt") -match '^FAIL').Count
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
function Run($exe, $a, [int]$s = 120) { $p = Start-Process $exe $a -PassThru -WindowStyle Hidden; $null = $p.Handle; if (-not $p.WaitForExit($s * 1000)) { $p.Kill(); throw "no end after $s s" }; $p.ExitCode }
function Picture($name) { try { Add-Type -AssemblyName System.Drawing, System.Windows.Forms; $r = [Windows.Forms.SystemInformation]::VirtualScreen; $b = New-Object Drawing.Bitmap $r.Width, $r.Height; $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen($r.X, $r.Y, 0, 0, $b.Size); $b.Save("$back\$name.png"); $g.Dispose(); $b.Dispose() } catch { Say "      no picture: $_" } }
Add-Type -TypeDefinition @'
using System; using System.Text; using System.Runtime.InteropServices;
public static class Front {
  [DllImport("user32")] static extern IntPtr GetForegroundWindow();
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr FindWindow(string c, string n);
  [DllImport("user32")] static extern bool IsWindowVisible(IntPtr h);
  public static string Now() { var s = new StringBuilder(64); GetClassName(GetForegroundWindow(), s, 64); return s.ToString(); }
  public static bool Shown(string c) { var h = FindWindow(c, null); return h != IntPtr.Zero && IsWindowVisible(h); }
}
'@
function Next-Step([int]$n) {
    $a = New-ScheduledTaskAction -Execute "$env:SystemRoot\System32\conhost.exe" -Argument "--headless powershell -NoProfile -ExecutionPolicy Bypass -File $here\test-pixelperch.ps1 -Step $n"
    $who = New-ScheduledTaskPrincipal -UserId $env:USERNAME -LogonType Interactive -RunLevel Highest
    Register-ScheduledTask -Force -TaskName gd-test -Action $a -Principal $who -Trigger (New-ScheduledTaskTrigger -AtLogOn) -Settings (New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries) | Out-Null
    Restart-Computer -Force; Start-Sleep 60
}
$run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$off = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run'
$winlogon = 'HKCU:\Software\Microsoft\Windows NT\CurrentVersion\Winlogon'
$app = "$env:LOCALAPPDATA\Programs\Gaming Desktop"; $perch = "$env:LOCALAPPDATA\Programs\PixelPerch"
$value = { param($k, $n) (Get-ItemProperty $k -Name $n -ErrorAction SilentlyContinue).$n }
$up = { param($n) @(Get-Process $n -ErrorAction SilentlyContinue).Count -gt 0 }
$quiet = '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART'
$perchLine = "`"$perch\pixelperch.exe`" --startup"
# Windows started it, not the setup
$signedIn = { @(Get-CimInstance Win32_Process -Filter "Name = 'pixelperch.exe'" | Where-Object CommandLine -like '*--startup').Count -eq 1 }
try {
    switch ($Step) {
        0 {
            if (Test-Path $here) { exit } # the sandbox runs its command at every sign-in; the task goes on
            Copy-Item "$back\in" $here -Recurse
            Test 'a silent install without /PIXELPERCH leaves it out' { (Run $setup "$quiet /MODE=launcher") -eq 0 -and (Test-Path "$app\gaming-desktop.exe") -and -not (Test-Path $perch) -and $null -eq (& $value $run PixelPerch) }
            Test 'and is removed again' { (Run "$app\unins000.exe" $quiet) -eq 0 -and (Wait-For 30 { -not (Test-Path $app) }) }
            Test 'both are installed' { (Run $setup "$quiet /PIXELPERCH=yes /LOG=$back\setup.log") -eq 0 -and (Test-Path "$app\gaming-desktop.exe") -and (Test-Path "$perch\pixelperch.exe") -and (Test-Path "$app\PixelPerch-LICENSE.txt") }
            Test 'both start with Windows' { (& $value $run 'Gaming Desktop') -eq "`"$app\gaming-desktop.exe`"" -and (& $value $run PixelPerch) -eq $perchLine }
            Test 'Pixel Perch runs, with its dock and the first settings' { (Wait-For 20 { & $up pixelperch }) -and (Get-Content "$perch\data\config.toml" -Raw) -match 'start_opens = "pixelperch"' }
            Start-Sleep 6; Picture '0-installed'
            Next-Step 1
        }
        1 {
            Test 'restart 1, started with Windows: Gaming Desktop and Pixel Perch are there' { Wait-For 90 { (& $up gaming-desktop) -and (& $signedIn) } }
            Test 'Gaming Desktop is on the screen' { Wait-For 20 { [Front]::Shown('GamingDesktopMain') } }
            Start-Sleep 5; Picture '1-startup'
            Test 'a second install keeps Pixel Perch and its settings, and switches on again what was switched off' {
                Add-Content "$perch\data\config.toml" '# mine'; $a = (Get-Item "$perch\pixelperch.exe").LastWriteTime
                Remove-ItemProperty $run -Name PixelPerch; if (-not (Test-Path $off)) { New-Item -Force $off | Out-Null }; Set-ItemProperty $off -Name PixelPerch -Value ([byte[]](3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0)) -Type Binary
                (Run $setup "$quiet /MODE=shell /PIXELPERCH=yes") -eq 0 -and (Get-Item "$perch\pixelperch.exe").LastWriteTime -eq $a -and (Get-Content "$perch\data\config.toml" -Raw) -match '# mine' -and (& $value $run PixelPerch) -eq $perchLine -and $null -eq (& $value $off PixelPerch) }
            Test 'Gaming Desktop is the shell now' { (& $value $winlogon Shell) -eq "`"$app\gaming-desktop.exe`" --shell" -and $null -eq (& $value $run 'Gaming Desktop') }
            Next-Step 2
        }
        { $_ -in 2, 3 } {
            Test "restart ${Step}, as the shell: Gaming Desktop, Explorer and Pixel Perch are there" { Wait-For 90 { (& $up gaming-desktop) -and (& $up explorer) -and (& $signedIn) } }
            Start-Sleep 12; Picture "$Step-shell"
            Test 'Gaming Desktop is in front' { Wait-For 15 { [Front]::Now() -eq 'GamingDesktopMain' } }
            $null = Run "$app\gaming-desktop.exe" '--desktop'; Start-Sleep 3; Picture "$Step-desktop"
            Test 'the desktop with Pixel Perch is behind it' { -not [Front]::Shown('GamingDesktopMain') -and [Front]::Shown('Progman') -and (& $up pixelperch) }
            if ($Step -eq 2) { Next-Step 3 }
            Test 'Gaming Desktop is removed, Pixel Perch stays' { (Run "$app\unins000.exe" "$quiet /DELETESETTINGS") -eq 0 -and (Wait-For 60 { -not (Test-Path $app) }) -and $null -eq (& $value $winlogon Shell) -and (& $up pixelperch) -and (& $value $run PixelPerch) -eq $perchLine }
            Set-Content "$back\done.txt" done; Stop-Computer -Force
        }
    }
} catch { Say "FAIL  step $Step stopped: $_ $($_.InvocationInfo.PositionMessage)"; Set-Content "$back\done.txt" failed }
