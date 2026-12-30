# Tests the packages in release\. Every line says PASS, FAIL or SKIP.
#   test.ps1            safe beside a Gaming Desktop in use: the portable program in a folder of its own, a copy of it with other
#                       window names on a desktop that is not shown, and the setup's test build, whose keys are stand-ins
#   test.ps1 -Machine   the real setup, the real shell setting, real services. Only in Windows Sandbox or on a CI machine.
param([switch]$Machine, [string]$Packages = (Join-Path (Split-Path $PSScriptRoot) 'release'), [string]$Result, [string]$Pictures)
$ErrorActionPreference = 'Stop'
$script:failed = 0; $script:lines = @()
function Say($what) { Write-Host $what; $script:lines += $what; if ($Result) { $script:lines | Set-Content -LiteralPath $Result -Encoding UTF8 } }
# names of its own: a check sees them instead of the caller's
function Test($_title, [scriptblock]$_check) {
    try { $_r = & $_check; $_ok = $_r -and ($_r -isnot [array] -or $_r[-1]) } catch { $_ok = $false; $_title += "  [$_]" }
    if ($_ok) { Say "PASS  $_title" } else { $script:failed++; Say "FAIL  $_title" }
}
function Skip($name, $why) { Say "SKIP  $name  ($why)" }
function Wait-For([int]$seconds, [scriptblock]$done) { $t = [Diagnostics.Stopwatch]::StartNew(); while ($t.Elapsed.TotalSeconds -lt $seconds) { if (& $done) { return $true }; Start-Sleep -Milliseconds 200 }; return $false }
function Run($exe, $arguments, [int]$seconds = 120) {
    $p = Start-Process -FilePath $exe -ArgumentList $arguments -PassThru -WindowStyle Hidden; $null = $p.Handle
    if (-not $p.WaitForExit($seconds * 1000)) { $p.Kill(); throw "no end after $seconds s" }
    $p.ExitCode
}
# Where a program hangs, when a debugger is at hand.
function Show-Hang($p) {
    $p.Refresh(); Say "      process $($p.Id): $([math]::Round($p.TotalProcessorTime.TotalSeconds, 1)) s of processor time"
    $cdb = "${env:ProgramFiles(x86)}\Windows Kits\10\Debuggers\x64\cdb.exe"
    if (Test-Path $cdb) { & $cdb -pv -p $p.Id -c '~*k 14;q' 2>$null | Where-Object { $_ -match '^\s*\.?\s*\d+\s+Id:|!|gaming_desktop' } | Select-Object -First 70 | ForEach-Object { Say "      $_" } }
}
if ($Machine -and -not ($env:CI -or $env:USERNAME -eq 'WDAGUtilityAccount')) { throw '-Machine changes the shell setting and stops services: only in Windows Sandbox or CI' }

Add-Type -TypeDefinition @'
using System; using System.Text; using System.Threading; using System.Collections.Generic; using System.Runtime.InteropServices;
// Starts a program on a desktop of its own and works its windows with messages. No name: the desktop that is shown.
public class Stage {
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] struct SI { public int cb; public string r, desk, title; public int x, y, w, h, cx, cy, f, flags; public short show, r2; public IntPtr r3, i, o, e; }
  [StructLayout(LayoutKind.Sequential)] struct PI { public IntPtr p, t; public int pid, tid; }
  [StructLayout(LayoutKind.Sequential)] struct RECT { public int l, t, r, b; }
  [DllImport("user32", CharSet = CharSet.Unicode, SetLastError = true)] static extern IntPtr CreateDesktop(string n, IntPtr a, IntPtr b, int f, uint access, IntPtr s);
  [DllImport("user32", SetLastError = true)] static extern bool SetThreadDesktop(IntPtr d);
  [DllImport("user32")] static extern bool CloseDesktop(IntPtr d);
  [DllImport("kernel32", CharSet = CharSet.Unicode, SetLastError = true)] static extern bool CreateProcess(string a, StringBuilder c, IntPtr x, IntPtr y, bool i, int f, IntPtr e, string d, ref SI s, out PI p);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr FindWindow(string c, string n);
  [DllImport("user32")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32")] static extern bool GetClientRect(IntPtr h, out RECT r);
  [DllImport("user32")] static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  string name; IntPtr desk;
  public Stage(string n) { name = n; if (n != null) { desk = CreateDesktop(n, IntPtr.Zero, IntPtr.Zero, 0, 0x10000000, IntPtr.Zero); if (desk == IntPtr.Zero) throw new Exception("no desktop " + Marshal.GetLastWin32Error()); } }
  T On<T>(Func<T> f) { T r = default(T); Exception e = null; var t = new Thread(() => { try { if (name != null && !SetThreadDesktop(desk)) throw new Exception("SetThreadDesktop"); r = f(); } catch (Exception x) { e = x; } }); t.Start(); t.Join(); if (e != null) throw e; return r; }
  public int Start(string exe, string args) { return On(() => { var s = new SI(); s.cb = Marshal.SizeOf(typeof(SI)); s.desk = name; PI p; if (!CreateProcess(exe, new StringBuilder("\"" + exe + "\" " + args), IntPtr.Zero, IntPtr.Zero, false, 0, IntPtr.Zero, null, ref s, out p)) throw new Exception("start " + Marshal.GetLastWin32Error()); return p.pid; }); }
  public bool Seen(string c) { return On(() => { var h = FindWindow(c, null); return h != IntPtr.Zero && IsWindowVisible(h); }); }
  public bool There(string c, string title) { return On(() => FindWindow(c, title) != IntPtr.Zero); }
  public void Key(string c, int vk) { On(() => PostMessage(FindWindow(c, null), 0x100, (IntPtr)vk, IntPtr.Zero)); }
  // in the units of a 1920 x 1080 screen, as the program draws
  public void Click(string c, double x, double y) { On(() => { var h = FindWindow(c, null); RECT r; GetClientRect(h, out r); double k = Math.Max(0.5, Math.Min(r.r / 1920.0, r.b / 1080.0)); var l = (IntPtr)(((int)(y * k) << 16) | (int)(x * k)); PostMessage(h, 0x200, IntPtr.Zero, l); PostMessage(h, 0x201, (IntPtr)1, l); return PostMessage(h, 0x202, IntPtr.Zero, l); }); }
  public string Size(string c) { return On(() => { RECT r; GetClientRect(FindWindow(c, null), out r); return r.r + "x" + r.b; }); }
}
'@

$work = Join-Path $env:TEMP ('GD test ' + [char]0xE9 + ' ' + $PID) # a space and a letter beyond ASCII, as in many user names
New-Item -ItemType Directory $work | Out-Null
$realLocal = $env:LOCALAPPDATA; $realPath = $env:PATH
Say "Windows $([Environment]::OSVersion.Version), $(if ($Machine) { 'test machine' } else { 'safe tests only' })"

# ---------- the packages
Test 'checksums: every file is listed and right' {
    $sums = Get-Content "$Packages\SHA256SUMS.txt"
    $names = Get-ChildItem $Packages -File | Where-Object Name -ne 'SHA256SUMS.txt'
    $sums.Count -eq 5 -and -not ($names | Where-Object { $sums -notcontains "$((Get-FileHash $_.FullName).Hash.ToLower())  $($_.Name)" })
}
Expand-Archive "$Packages\GamingDesktop-Portable-x64.zip" $work
$folder = "$work\GamingDesktop"; $exe = "$folder\gaming-desktop.exe"
Test 'portable: only the six expected files' { ((Get-ChildItem $folder -Recurse | Sort-Object Name | ForEach-Object Name) -join ' ') -eq 'gaming-desktop.exe LICENSES.txt README.txt restore-explorer.cmd restore-explorer.ps1 THIRD-PARTY-NOTICES.txt' }

# ---------- the program, with a settings folder of its own and nothing but Windows in PATH
$env:LOCALAPPDATA = "$work\local"; $env:PATH = "$env:SystemRoot\System32;$env:SystemRoot"
$stage = $null
try {
    $keep = "$env:LOCALAPPDATA\GamingDesktop\gaming"; New-Item -ItemType Directory $keep | Out-Null
    # a stand-in game that leaves a mark when it runs
    $game = "$work\Stand-in game.exe"; $mark = "$work\game-ran.txt"
    Add-Type -OutputType WindowsApplication -OutputAssembly $game -TypeDefinition "class G { static void Main() { System.IO.File.WriteAllText(@`"$mark`", `"ran`"); } }"
    # last played tomorrow: it has to be the first in the list, or the test would start one of the user's own games
    $soon = [DateTimeOffset]::UtcNow.AddDays(1).ToUnixTimeSeconds()
    @{ manual = @(@{ name = 'Stand-in game'; path = $game; game = $true }); launched = @{ "manual:$($game.ToLowerInvariant())" = $soon }; rest_desktop = $false; animations = $false; download_art = $false } | ConvertTo-Json -Depth 4 | Set-Content "$keep\settings.json" -Encoding UTF8
    $s = [IO.File]::ReadAllText("$keep\settings.json"); [IO.File]::WriteAllText("$keep\settings.json", $s) # without a byte order mark
    $list = & { $o = "$work\scan.txt"; Start-Process $exe '--scan' -Wait -WindowStyle Hidden -RedirectStandardOutput $o; Get-Content $o -Encoding UTF8 }
    Test 'game discovery: the added game is found' { $list -match 'Stand-in game' }
    $found = @($list | Where-Object { $_ -like '{*' } | ForEach-Object { ($_ | ConvertFrom-Json).platform } | Where-Object { $_ -ne 'Added by you' } | Group-Object | ForEach-Object { "$($_.Name) $($_.Count)" }) -join ', '
    if ($found) { Say "PASS  game discovery: from launchers: $found" } else { Skip 'game discovery from launchers' 'none is installed here' }

    Add-Type -AssemblyName System.Drawing
    $jobs = foreach ($page in 'discover', 'discover view', 'library', 'apps', 'settings', 'audio', 'boost', 'weather', 'guide', 'library right down a') {
        $w = $page.Split(' ', 2); $file = "$work\$($page -replace ' ', '-').png"
        [pscustomobject]@{ Page = $page; File = $file; Process = Start-Process $exe "--shot `"$file`" 1280 720 $page" -PassThru -WindowStyle Hidden }
    }
    $drawn = [Diagnostics.Stopwatch]::StartNew()
    foreach ($j in $jobs) {
        Test "draws: $($j.Page)" {
            if (-not $j.Process.WaitForExit([math]::Max(1000, 75000 - $drawn.ElapsedMilliseconds))) { Show-Hang $j.Process; $j.Process.Kill(); throw 'no end' }
            $b = [Drawing.Bitmap]::FromFile($j.File)
            try { $c = @{}; for ($x = 3; $x -lt $b.Width; $x += 9) { for ($y = 3; $y -lt $b.Height; $y += 9) { $c[$b.GetPixel($x, $y).ToArgb()] = 1 } }; $c.Count -gt 12 } finally { $b.Dispose() }
        }
    }
    Test 'taskbar auto-hide: hidden on the page, shown when the controller asks for it' { (Get-FileHash "$work\discover.png").Hash -ne (Get-FileHash "$work\discover-view.png").Hash }
    Test 'controller presses move through the pages' { (Get-FileHash "$work\library.png").Hash -ne (Get-FileHash "$work\library-right-down-a.png").Hash }
    if ($Pictures) { New-Item -ItemType Directory -Force $Pictures | Out-Null; Copy-Item "$work\*.png" $Pictures }

    # ---------- the live windows
    if ($Machine) { $stage = [Stage]::new([NullString]::Value); $live = $exe; $main = 'GamingDesktopMain'; $guide = 'GamingDesktopGuide' } else {
        # the same program, byte for byte, but for the names that let only one run
        $live = "$work\live.exe"; $bytes = [IO.File]::ReadAllBytes($exe); $one = [Text.Encoding]::GetEncoding(28591)
        $t = $one.GetString($bytes); $n = 0
        foreach ($id in 'GamingDesktopMain', 'GamingDesktopGuide', 'GamingDesktop-Gaming', 'GamingDesktop-Rest') { $u = $one.GetString([Text.Encoding]::Unicode.GetBytes($id)); if ($t.Contains($u)) { $n++; $t = $t.Replace($u, $one.GetString([Text.Encoding]::Unicode.GetBytes($id.Replace('GamingDesktop', 'GamingDeskTst')))) } }
        if ($n -ne 4) { throw 'the names in the program have changed' }
        [IO.File]::WriteAllBytes($live, $one.GetBytes($t))
        $stage = New-Object Stage "GamingDesktopTest$PID"; $main = 'GamingDeskTstMain'; $guide = 'GamingDeskTstGuide'
    }
    $id = $stage.Start($live, '')
    Test 'live: starts and fills the screen' { Wait-For 20 { $stage.Seen($main) } }
    Say "      screen $($stage.Size($main))"
    Start-Sleep 3
    $null = $stage.Start($live, '--guide')
    Test 'live: guide opens' { Wait-For 10 { $stage.Seen($guide) } }
    $null = $stage.Start($live, '--guide')
    Test 'live: guide closes' { Wait-For 10 { -not $stage.Seen($guide) } }
    $null = $stage.Start($live, '--desktop')
    Test 'live: switch to the desktop hides it, still running' { (Wait-For 10 { -not $stage.Seen($main) }) -and (Get-Process -Id $id) }
    $null = $stage.Start($live, '--guide')
    Test 'live: guide opens over the desktop' { (Wait-For 10 { $stage.Seen($guide) }) -and -not $stage.Seen($main) }
    $null = $stage.Start($live, '')
    Test 'live: back to gaming' { (Wait-For 10 { $stage.Seen($main) }) -and -not $stage.Seen($guide) }
    if (@($list)[0] -notmatch 'Stand-in game') { $script:failed++; Say 'FAIL  live: a game is started from the page  [the stand-in is not the first game, nothing was pressed]' } else {
        $stage.Key($main, 0x27); Start-Sleep -Milliseconds 600; $stage.Key($main, 0x0D) # right, Enter: Play
        Test 'live: a game is started from the page' { Wait-For 15 { Test-Path $mark } }
    }
    if ($Machine) {
        function Snap($file) { Add-Type -AssemblyName System.Windows.Forms; $r = [Windows.Forms.SystemInformation]::VirtualScreen; $b = New-Object Drawing.Bitmap $r.Width, $r.Height; $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen($r.Location, [Drawing.Point]::Empty, $r.Size); $b.Save($file); $g.Dispose(); $b.Dispose() }
        $spooler = { (Get-Service Spooler).Status.ToString() }
        $look = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize'
        $clear = { (Get-ItemProperty $look -ErrorAction SilentlyContinue).EnableTransparency }
        try { Start-Service Spooler } catch { }
        if ((& $spooler) -ne 'Running') { Skip 'live: Gaming Mode' 'the print service does not run here' } else {
            $before = & $clear
            $null = $stage.Start($live, ''); Start-Sleep 2
            $px = $stage.Size($main) -split 'x'; $wide = $px[0] / [math]::Max(0.5, [math]::Min($px[0] / 1920, $px[1] / 1080))
            $stage.Click($main, $wide - 56, 53); Start-Sleep 2 # the person at the top right
            $stage.Click($main, $wide - 222, 199); Start-Sleep 3 # Gaming Mode, the first in that menu, opens its page
            Test 'live: Gaming Mode asks first' { (& $spooler) -eq 'Running' }
            $stage.Click($main, 169, 232) # Start Gaming Mode
            Test 'live: Gaming Mode pauses services' { Wait-For 30 { (& $spooler) -eq 'Stopped' } }
            Test 'live: Gaming Mode turns transparency off' { Wait-For 5 { (& $clear) -eq 0 } }
            Start-Sleep 12 # while it says "Pausing services" it does not listen
            if ($Pictures) { $null = Snap "$Pictures\gaming-mode-on.png" }
            $stage.Click($main, 169, 232) # the same button ends it
            Test 'live: services run again when it is switched off' { Wait-For 40 { (& $spooler) -eq 'Running' } }
            if ($Pictures -and (& $spooler) -ne 'Running') { $null = Snap "$Pictures\gaming-mode-ignored.png" } # seen once in nine, cause unknown
            Test 'live: transparency is as before' { Wait-For 10 { (& $clear) -eq $before -or ($null -eq $before -and (& $clear) -eq 1) } }
            Start-Sleep 2; $stage.Click($main, 169, 232)
            $paused = Wait-For 30 { (& $spooler) -eq 'Stopped' }
            $null = $stage.Start($live, '--quit')
            Test 'live: closing the program ends Gaming Mode too' { $paused -and (Wait-For 40 { (& $spooler) -eq 'Running' }) }
        }
    } else { Skip 'live: Gaming Mode with real services' 'only on a test machine' }
    $null = $stage.Start($live, '--quit')
    Test 'live: ends' { Wait-For 15 { -not (Get-Process -Id $id -ErrorAction SilentlyContinue) } }
    Test 'live: no crash was logged' { -not (Test-Path "$env:LOCALAPPDATA\GamingDesktop\gaming-desktop-crash.log") }
} finally {
    if (-not $Machine) { Get-Process live -ErrorAction SilentlyContinue | Where-Object Path -eq "$work\live.exe" | Stop-Process -Force }
    $env:LOCALAPPDATA = $realLocal; $env:PATH = $realPath
}

# ---------- setup
function Test-Setup($setup, $root, $kept, $id, $name, $prefix) {
    $winlogon = "$root\Winlogon"; $run = "$root\Run"
    if ($root -like '*CurrentVersion') { $winlogon = 'HKCU:\Software\Microsoft\Windows NT\CurrentVersion\Winlogon'; $run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' } else { New-Item -Force $winlogon, $run | Out-Null }
    $app = "$realLocal\Programs\$name"; $exe = "$app\gaming-desktop.exe"; $line = "`"$exe`" --shell"
    $entry = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\${id}_is1"
    $group = "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\$name"
    $paths = "HKCU:\Software\Microsoft\Windows\CurrentVersion\App Paths\${prefix}restore-explorer.exe"
    $short = "$realLocal\Microsoft\WindowsApps\${prefix}restore-explorer.cmd"
    $shell = { (Get-ItemProperty $winlogon -Name Shell -ErrorAction SilentlyContinue).Shell }
    $start = { (Get-ItemProperty $run -Name 'Gaming Desktop' -ErrorAction SilentlyContinue).'Gaming Desktop' }
    $quiet = '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART'
    if (Test-Path $entry) { throw "$name is installed already" }
    $good = (Get-FileHash "$folder\gaming-desktop.exe").Hash
    $spoil = { $b = [IO.File]::ReadAllBytes($exe); [IO.File]::WriteAllBytes($exe, $b + [byte[]](1, 2, 3)); (Get-FileHash $exe).Hash }
    $remove = { param($more) & "$PSScriptRoot\uninstall.ps1" -AppId $id @more | Out-Null; $LASTEXITCODE }

    if ($prefix) {
        Test 'setup: a failing first install leaves nothing' { ((Run $setup ($quiet + '/FAIL=1' + '/MODE=shell')) -ne 0) -and -not (Test-Path $exe) -and -not (Test-Path $entry) -and $null -eq (& $shell) }
    }
    Test 'setup: installs as launcher and changes no shell or start setting' { ((Run $setup ($quiet + "/LOG=`"$work\setup.log`"")) -eq 0) -and (Get-FileHash $exe).Hash -eq $good -and $null -eq (& $shell) -and $null -eq (& $start) }
    Test 'setup: Installed Apps, Start menu, restore-explorer' { (Get-ItemProperty $entry).DisplayName -eq $name -and (Get-ItemProperty $entry).DisplayVersion -and (Test-Path "$group\$name.lnk") -and (Test-Path "$group\Restore the Windows desktop.lnk") -and (Get-ItemProperty $paths).'(default)' -eq "$app\restore-explorer.cmd" -and (Get-Content $short) -match 'Programs' }
    Test 'setup: the installed program runs' { (Run $exe '--scan') -eq 0 }
    $pin = if ($prefix) { "$realLocal\GamingDesktopTest\TaskBar\$name.lnk" } else { "$env:APPDATA\Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar\$name.lnk" }
    $rust = Test-Path 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\WinRust'
    Test "setup: button on WinRust's taskbar, only with WinRust ($rust)" { (Test-Path $pin) -eq $rust -and (-not $rust -or (New-Object -ComObject WScript.Shell).CreateShortcut($pin).TargetPath -eq $exe) }
    Remove-Item $pin -ErrorAction SilentlyContinue # as someone who does not want it
    $null = & $spoil
    Test 'setup: upgrade replaces the program, start with Windows' { ((Run $setup ($quiet + '/MODE=startup')) -eq 0) -and (Get-FileHash $exe).Hash -eq $good -and (& $start) -eq "`"$exe`"" -and $null -eq (& $shell) }
    Test 'setup: the upgrade does not bring that button back' { -not (Test-Path $pin) }
    Test 'setup: shell mode' { ((Run $setup ($quiet + '/MODE=shell')) -eq 0) -and (& $shell) -eq $line -and $null -eq (& $start) }
    Test 'setup: upgrade without /MODE keeps shell mode' { ((Run $setup $quiet) -eq 0) -and (& $shell) -eq $line }
    if ($prefix) {
        $spoilt = & $spoil
        Test 'setup: an upgrade that would not run changes nothing' { ((Run $setup ($quiet + '/FAIL=1' + '/MODE=launcher')) -ne 0) -and (Get-FileHash $exe).Hash -eq $spoilt -and (& $shell) -eq $line }
        Add-Content "$app\README.txt" 'old version'
        $lock = [IO.File]::Open($exe, 'Open', 'Read', 'Read') # README.txt is written over before Setup fails at this one
        try { $code = Run $setup ($quiet + '/MODE=launcher' + "/LOG=`"$work\broken.log`"") } finally { $lock.Close() }
        Test 'setup: an upgrade that breaks off half way brings the old version back' { $code -ne 0 -and (Get-Content "$app\README.txt" -Raw) -match 'old version' -and (Get-FileHash $exe).Hash -eq $spoilt -and (& $shell) -eq $line -and (Test-Path $entry) -and -not (Test-Path "$app\previous") }
        $old = $env:LOCALAPPDATA; $env:LOCALAPPDATA = "$work\restore"
        Test 'restore-explorer.ps1 removes the shell value and notes it down' { ((Run powershell "-NoProfile -ExecutionPolicy Bypass -File `"$app\restore-explorer.ps1`" -RegistryOnly -WinlogonKey $winlogon") -eq 0) -and $null -eq (& $shell) -and (Get-Content "$work\restore\GamingDesktop\shell-removed.txt" -Raw) -match 'gaming-desktop' }
        $env:LOCALAPPDATA = $old
        $null = Run $setup ($quiet + '/MODE=shell')
    }
    Test 'uninstall: nothing is left, Windows starts Explorer' { ((& $remove) -eq 0) -and -not (Test-Path $app) -and -not (Test-Path $entry) -and -not (Test-Path $group) -and -not (Test-Path $paths) -and -not (Test-Path $short) -and -not (Test-Path $kept) -and $null -eq (& $shell) -and $null -eq (& $start) }

    $null = Run $setup $quiet
    Test 'uninstall: takes the button off as well' { (Test-Path $pin) -eq $rust -and (& $remove) -eq 0 -and -not (Test-Path $pin) }

    # someone who already had another shell and another start entry
    $other = "`"$work\Stand-in game.exe`" -x"
    Set-ItemProperty $winlogon -Name Shell -Value $other; Set-ItemProperty $run -Name 'Gaming Desktop' -Value 'D:\Elsewhere\gaming-desktop.exe'
    Test 'setup: launcher mode leaves another shell alone' { ((Run $setup ($quiet + '/MODE=launcher')) -eq 0) -and (& $shell) -eq $other -and (& $start) -eq 'D:\Elsewhere\gaming-desktop.exe' }
    Test 'setup: shell mode over it, twice' { ((Run $setup ($quiet + '/MODE=shell')) -eq 0) -and ((Run $setup ($quiet + '/MODE=shell')) -eq 0) -and (& $shell) -eq $line }
    Test 'uninstall: the earlier shell is back' { ((& $remove) -eq 0) -and (& $shell) -eq $other -and (& $start) -eq 'D:\Elsewhere\gaming-desktop.exe' }
    Set-ItemProperty $winlogon -Name Shell -Value '"C:\Gone\shell.exe"'
    Test 'uninstall: an earlier shell that no longer exists gives Explorer' { ((Run $setup ($quiet + '/MODE=shell')) -eq 0) -and ((& $remove) -eq 0) -and $null -eq (& $shell) }
    Remove-ItemProperty $run -Name 'Gaming Desktop'
}
try {
    $real = 'HKCU:\Software\Microsoft\Windows NT\CurrentVersion\Winlogon'
    $shellBefore = (Get-ItemProperty $real -Name Shell -ErrorAction SilentlyContinue).Shell
    if (Test-Path "$Packages\test\GamingDesktop-Setup-Test.exe") {
        Test-Setup "$Packages\test\GamingDesktop-Setup-Test.exe" 'HKCU:\Software\GamingDesktopTest' 'HKCU:\Software\GamingDesktopTest\Setup' '{8C1B0C5E-6E0B-4C55-9B0B-6D1F0B7E57A0}' 'Gaming Desktop Test' 'gdtest-'
        Test "this user's real shell setting was not touched" { (Get-ItemProperty $real -Name Shell -ErrorAction SilentlyContinue).Shell -eq $shellBefore }
        Remove-Item 'HKCU:\Software\GamingDesktopTest' -Recurse -Force -ErrorAction SilentlyContinue
    }
    # install.ps1 must refuse a damaged file
    $bad = "$work\bad"; New-Item -ItemType Directory $bad | Out-Null
    Copy-Item "$Packages\install.ps1", "$Packages\SHA256SUMS.txt" $bad
    $b = [IO.File]::ReadAllBytes("$Packages\GamingDesktop-Setup-x64.exe"); $b[$b.Length - 100] = $b[$b.Length - 100] -bxor 1; [IO.File]::WriteAllBytes("$bad\GamingDesktop-Setup-x64.exe", $b)
    Test 'install.ps1 refuses a changed setup' { ((Run powershell "-NoProfile -ExecutionPolicy Bypass -File `"$bad\install.ps1`"") -eq 1) -and -not (Test-Path "$realLocal\Programs\Gaming Desktop") }

    if ($Machine) {
        Test-Setup "$Packages\GamingDesktop-Setup-x64.exe" 'HKCU:\Software\Microsoft\Windows\CurrentVersion' 'HKCU:\Software\GamingDesktop\Setup' '{3F0B8E52-5B0D-4F7C-9A43-1D6E2C7A9B14}' 'Gaming Desktop' ''
        $app = "$realLocal\Programs\Gaming Desktop\gaming-desktop.exe"
        $shell = { (Get-ItemProperty $real -Name Shell -ErrorAction SilentlyContinue).Shell }
        $bar = { $stage.There('Shell_TrayWnd', $null) }
        $mine = { @(Get-Process gaming-desktop -ErrorAction SilentlyContinue) }
        Test 'install.ps1 installs in shell mode' { ((Run powershell "-NoProfile -ExecutionPolicy Bypass -File `"$Packages\install.ps1`" -Mode Shell") -eq 0) -and (& $shell) -eq "`"$app`" --shell" }
        # as after signing in: no Explorer, only what Windows starts
        Stop-Process -Name explorer -Force -ErrorAction SilentlyContinue
        $gone = Wait-For 5 { -not (& $bar) }
        if (-not $gone) { Skip 'shell: a start without Explorer' 'Windows brings Explorer back here at once' }
        $null = $stage.Start($app, '--shell')
        Test 'shell: Gaming Desktop comes up' { Wait-For 30 { $stage.Seen($main) } }
        Start-Sleep 3
        (& $mine) | Where-Object { (Get-CimInstance Win32_Process -Filter "ProcessId = $($_.Id)").CommandLine -like '*--session*' } | Stop-Process -Force
        Test 'shell: comes back after a crash' { (Wait-For 5 { -not $stage.Seen($main) }) -and (Wait-For 20 { $stage.Seen($main) }) }
        Start-Sleep 3
        Test 'upgrade while it runs as the shell' { ((Run "$Packages\GamingDesktop-Setup-x64.exe" '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART' 180) -eq 0) -and (& $shell) -eq "`"$app`" --shell" }
        Test 'the Windows desktop was given back for it' { Wait-For 30 $bar }
        Test 'and the program runs again' { Wait-For 20 { (& $mine).Count -gt 0 } }
        Test 'restore-explorer, typed as in Task Manager' {
            Start-Process restore-explorer
            (Wait-For 60 { (& $mine).Count -eq 0 -and $null -eq (& $shell) }) -and (Wait-For 30 $bar)
        }
        $null = Run "$Packages\GamingDesktop-Setup-x64.exe" '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /MODE=shell'
        $null = $stage.Start($app, '--shell'); $null = Wait-For 30 { $stage.Seen($main) }; Start-Sleep 3
        Test 'uninstall.ps1 while it runs as the shell' { ((Run powershell "-NoProfile -ExecutionPolicy Bypass -File `"$Packages\uninstall.ps1`" -DeleteSettings" 180) -eq 0) -and -not (Test-Path (Split-Path $app)) -and $null -eq (& $shell) -and (& $mine).Count -eq 0 -and -not (Test-Path "$realLocal\GamingDesktop\gaming") }
        Test 'and the Windows desktop is there' { Wait-For 30 $bar }
    } else { Skip 'the real setup, the shell in use, upgrade and removal while it runs' 'only on a test machine' }
} catch { $script:failed++; Say "FAIL  stopped: $_ $($_.InvocationInfo.PositionMessage)" } finally { Remove-Item $work -Recurse -Force -ErrorAction SilentlyContinue }
Say "$(@($script:lines -like 'PASS*').Count) passed, $script:failed failed, $(@($script:lines -like 'SKIP*').Count) skipped"
exit [int]($script:failed -gt 0)
