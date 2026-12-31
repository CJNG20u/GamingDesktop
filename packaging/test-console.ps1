# Works the real window with real mouse and key presses in Windows Sandbox, and compares its load with an older version.
#   test-console.ps1 -New <gaming-desktop.exe> [-Old <gaming-desktop.exe>] [-NoLoad]
# -NoLoad leaves out the comparison of the load, not a test. Do not click or type in the Sandbox meanwhile.
# Results and pictures: release\test\console-<time>. Nothing on this PC is started or changed.
param([string]$New, [string]$Old, [int]$Minutes = 8, [switch]$NoLoad, [switch]$Inside)
$ErrorActionPreference = 'Stop'
if (-not $Inside) {
    $root = Split-Path $PSScriptRoot; $back = "$root\release\test\console-$(Get-Date -Format HHmmss)"
    New-Item -ItemType Directory "$back\in" | Out-Null
    Copy-Item $New "$back\in\new.exe"; if ($Old) { Copy-Item $Old "$back\in\old.exe" }
    Copy-Item $PSCommandPath, "$PSScriptRoot\sample-library.ps1" "$back\in"
    @"
<Configuration><Networking>Disable</Networking><MemoryInMB>6144</MemoryInMB>
<MappedFolders><MappedFolder><HostFolder>$([Security.SecurityElement]::Escape($back))</HostFolder><SandboxFolder>C:\back</SandboxFolder><ReadOnly>false</ReadOnly></MappedFolder></MappedFolders>
<LogonCommand><Command>powershell -NoProfile -WindowStyle Hidden -ExecutionPolicy Bypass -File C:\back\in\test-console.ps1 -Inside$(if ($NoLoad) { ' -NoLoad' })</Command></LogonCommand></Configuration>
"@ | Set-Content "$back\test.wsb" -Encoding UTF8
    Start-Process "$env:SystemRoot\System32\WindowsSandbox.exe" "`"$back\test.wsb`""
    for ($t = [Diagnostics.Stopwatch]::StartNew(); $t.Elapsed.TotalMinutes -lt $Minutes -and -not (Test-Path "$back\done.txt"); ) { Start-Sleep 1 }
    $back; Get-Content "$back\result.txt"
    if (-not (Test-Path "$back\done.txt")) { "Not finished after $Minutes minutes."; exit 1 }
    exit @((Get-Content "$back\result.txt") -match '^FAIL').Count
}

if ($env:USERNAME -ne 'WDAGUtilityAccount') { throw 'only in Windows Sandbox' }
# Smart App Control may be on in here and starts no unsigned program. Only this Sandbox changes, and it is gone when it closes.
if ((Get-ItemProperty HKLM:\SYSTEM\CurrentControlSet\Control\CI\Policy -ErrorAction SilentlyContinue).VerifiedAndReputablePolicyState) {
    Set-ItemProperty HKLM:\SYSTEM\CurrentControlSet\Control\CI\Policy VerifiedAndReputablePolicyState 0 -Type DWord; $null = citool.exe --refresh -json; Start-Sleep 3
}
$back = 'C:\back'; $dir = "$env:LOCALAPPDATA\GamingDesktop\gaming"
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
Add-Type -ReferencedAssemblies System.Drawing -TypeDefinition @'
using System; using System.Text; using System.Runtime.InteropServices;
public static class W {
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int l, t, r, b; }
  [DllImport("user32")] static extern bool SetProcessDPIAware();
  [DllImport("user32")] static extern short GetAsyncKeyState(int k);
  // Keys and buttons that are down though the test presses none: somebody is using the Sandbox.
  public static string Held() { var s = ""; foreach (var k in new[] { 1, 2, 0x10, 0x11, 0x12, 0x5b, 0x5c }) if (GetAsyncKeyState(k) < 0) s += k.ToString("x") + " "; return s; }
  [DllImport("user32")] static extern IntPtr GetForegroundWindow();
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr FindWindow(string c, string n);
  [DllImport("user32")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32")] static extern bool ShowWindowAsync(IntPtr h, int c);
  [DllImport("user32")] static extern void SwitchToThisWindow(IntPtr h, bool alt);
  [DllImport("user32")] static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32")] static extern void keybd_event(byte vk, byte scan, uint f, UIntPtr x);
  [DllImport("user32")] static extern void mouse_event(uint f, int x, int y, int d, UIntPtr e);
  [DllImport("user32")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32")] public static extern int GetSystemMetrics(int i);
  [DllImport("ntdll")] static extern int NtQueryInformationThread(IntPtr h, int c, out IntPtr v, int n, IntPtr r);
  [DllImport("kernel32")] static extern IntPtr OpenThread(uint a, bool i, int id);
  [DllImport("kernel32")] static extern bool CloseHandle(IntPtr h);
  [DllImport("kernel32")] static extern bool QueryThreadCycleTime(IntPtr h, out ulong c);
  // Million processor cycles of each thread so far, and whether the graphics driver started it.
  public static System.Collections.Generic.Dictionary<int, double[]> Cycles(System.Diagnostics.Process p) {
    p.Refresh(); var all = new System.Collections.Generic.Dictionary<int, double[]>(); long from = 0, to = 0;
    foreach (System.Diagnostics.ProcessModule m in p.Modules) if (m.ModuleName.ToLower().StartsWith("nvwgf2um")) { from = m.BaseAddress.ToInt64(); to = from + m.ModuleMemorySize; }
    foreach (System.Diagnostics.ProcessThread t in p.Threads) { IntPtr h = OpenThread(0x840, false, t.Id), v; ulong c; if (h == IntPtr.Zero) continue;
      NtQueryInformationThread(h, 9, out v, IntPtr.Size, IntPtr.Zero); QueryThreadCycleTime(h, out c); CloseHandle(h); long a = v.ToInt64(); all[t.Id] = new double[] { c / 1e6, a >= from && a < to ? 1 : 0 }; }
    return all; }
  // Since then, thread by thread: one that ended meanwhile must not count as less than nothing.
  public static double Used(System.Collections.Generic.Dictionary<int, double[]> a, System.Collections.Generic.Dictionary<int, double[]> b, int driver) {
    double n = 0; foreach (var t in b) if (t.Value[1] == driver) n += t.Value[0] - (a.ContainsKey(t.Key) ? a[t.Key][0] : 0); return n; }
  public static void Init() { SetProcessDPIAware(); }
  public static string Front() { var s = new StringBuilder(64); GetClassName(GetForegroundWindow(), s, 64); return s.ToString(); }
  // What the button on WinRust's taskbar does with a window that is hidden: shows it without asking its program.
  public static void Unhide(string c) { var h = FindWindow(c, null); ShowWindowAsync(h, 5); System.Threading.Thread.Sleep(50); SwitchToThisWindow(h, true); }
  [DllImport("user32")] static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32")] static extern uint GetWindowThreadProcessId(IntPtr h, IntPtr p);
  [DllImport("user32")] static extern bool AttachThreadInput(uint a, uint b, bool on);
  [DllImport("kernel32")] static extern uint GetCurrentThreadId();
  // Windows lets only the thread in front give the front away: join it for a moment.
  static void Front(IntPtr h) { uint me = GetCurrentThreadId(), it = GetWindowThreadProcessId(GetForegroundWindow(), IntPtr.Zero); bool on = it != me && AttachThreadInput(me, it, true); SetForegroundWindow(h); if (on) AttachThreadInput(me, it, false); }
  // The front goes to `h` and back to the window that had it. True when it did.
  public static bool Blink(IntPtr h) { var was = GetForegroundWindow(); Front(h); System.Threading.Thread.Sleep(30); bool there = GetForegroundWindow() == h; Front(was); System.Threading.Thread.Sleep(30); return there && was != h && GetForegroundWindow() == was; }
  public static bool Shown(string c) { var h = FindWindow(c, null); return h != IntPtr.Zero && IsWindowVisible(h); }
  public static RECT Place(string c) { RECT r; GetWindowRect(FindWindow(c, null), out r); return r; }
  public static void Key(params byte[] vk) { foreach (var k in vk) keybd_event(k, 0, k >= 0x21 && k <= 0x2e ? 1u : 0u, UIntPtr.Zero); System.Threading.Thread.Sleep(40); Array.Reverse(vk); foreach (var k in vk) keybd_event(k, 0, (k >= 0x21 && k <= 0x2e ? 1u : 0u) | 2u, UIntPtr.Zero); System.Threading.Thread.Sleep(90); }
  public static void Click(bool right) { mouse_event(right ? 8u : 2u, 0, 0, 0, UIntPtr.Zero); System.Threading.Thread.Sleep(40); mouse_event(right ? 16u : 4u, 0, 0, 0, UIntPtr.Zero); }
  public static string Look(int x, int y, int w, int h, string file) {
    using (var b = new System.Drawing.Bitmap(w, h)) { using (var g = System.Drawing.Graphics.FromImage(b)) g.CopyFromScreen(x, y, 0, 0, b.Size);
      if (!String.IsNullOrEmpty(file)) b.Save(file);
      long n = 17; for (int j = 0; j < h; j += 3) for (int i = 0; i < w; i += 3) n = n * 31 + b.GetPixel(i, j).ToArgb(); return n.ToString(); } }
}
'@
[W]::Init(); $w = [W]::GetSystemMetrics(0); $h = [W]::GetSystemMetrics(1); $u = [math]::Min($w / 1920, $h / 1080)
$LEFT = 0x25; $UP = 0x26; $RIGHT = 0x27; $DOWN = 0x28; $ENTER = 0x0d; $ESC = 0x1b; $MENU = 0x5d; $TAB = 9
# Another window has the front for a blink, as some programs do in the background.
function Blink { $f = New-Object Windows.Forms.Form; $f.ShowInTaskbar = $false; $f.Show(); [Windows.Forms.Application]::DoEvents(); $ok = [W]::Blink($f.Handle); $f.Close(); $ok }
function Say($t) { Add-Content "$back\result.txt" $t -Encoding UTF8 }
function Test($name, [scriptblock]$check) { try { $ok = & $check; if ($ok -is [array]) { $ok = $ok[-1] } } catch { $ok = $false; $name += "  [$_]" }; if ([W]::Held()) { $name += "  [held: $([W]::Held())]" }; Say "$(if ($ok) { 'PASS' } else { 'FAIL' })  $name" }
function Wait-For([double]$s, [scriptblock]$done) { $t = [Diagnostics.Stopwatch]::StartNew(); while ($t.Elapsed.TotalSeconds -lt $s) { if (& $done) { return $true }; Start-Sleep -Milliseconds 100 }; $false }
function Picture($name) { Start-Sleep -Milliseconds 700; $null = [W]::Look(0, 0, $w, $h, "$back\$name.png") }
function Press { foreach ($k in $args) { [W]::Key([byte[]]@($k)) } }
function Guide { [W]::Key([byte[]](0x11, 0x12, 0x47)); Start-Sleep -Milliseconds 700 }
function Point($x, $y) { $null = [W]::SetCursorPos($x, $y); Start-Sleep -Milliseconds 60; $null = [W]::SetCursorPos($x + 1, $y); Start-Sleep -Milliseconds 900 }
# the middle of the bottom edge, where nothing but the taskbar ever is
function Dock { [W]::Look($w / 2 - 120 * $u, $h - 66 * $u, 240 * $u, 60 * $u, $null) }
function Keep($set) { New-Item -ItemType Directory $dir -Force | Out-Null; $set | ConvertTo-Json | Set-Content "$dir\settings.json" -Encoding ASCII }
$app = $null
function Begin($exe) { $script:app = Start-Process $exe -PassThru; $null = $app.Handle; $null = Wait-For 15 { [W]::Shown('GamingDesktopMain') }; Start-Sleep 3 }
function End { Start-Process $app.Path '--quit' -Wait; if (-not $app.WaitForExit(8000)) { $app.Kill() } }
function Load([double]$s, [scriptblock]$do) {
    $app.Refresh(); $a = $app.TotalProcessorTime; $t = [Diagnostics.Stopwatch]::StartNew(); if ($do) { & $do }; while ($t.Elapsed.TotalSeconds -lt $s) { Start-Sleep -Milliseconds 100 }
    $app.Refresh(); ($app.TotalProcessorTime - $a).TotalSeconds / $t.Elapsed.TotalSeconds * 100
}
function Private { $app.Refresh(); $n = (Get-CimInstance Win32_PerfFormattedData_PerfProc_Process -Filter "IDProcess=$($app.Id)"); '{0,4:n0} MB own, {1,4:n0} MB working set' -f ($n.WorkingSetPrivate / 1MB), ($app.WorkingSet64 / 1MB) }
$game = @'
Add-Type -AssemblyName System.Windows.Forms; $f = New-Object Windows.Forms.Form; $f.FormBorderStyle = 'None'; $f.Text = 'Stand-in game'
$f.Bounds = [Windows.Forms.Screen]::PrimaryScreen.Bounds; $f.StartPosition = 'Manual'; $f.BackColor = 'DarkSlateBlue'; $f.Add_Shown({ $f.Activate() }); $f.KeyPreview = $true; $f.Add_KeyDown({ Add-Content C:\keys.txt $_.KeyCode }); $f.Add_KeyUp({ Add-Content C:\keys.txt "$($_.KeyCode) up" }); $f.Add_MouseDown({ Add-Content C:\keys.txt mouse }); [Windows.Forms.Application]::Run($f)
'@
$game | Set-Content C:\game.ps1
# a dock that takes the Windows key with a hook, as Pixel Perch does: writes down each Win it gets to see, but not the one we send (0x4744)
@'
Add-Type -TypeDefinition @"
using System; using System.Runtime.InteropServices;
public static class H {
  public delegate IntPtr P(int c, IntPtr w, IntPtr l); static P keep;
  [DllImport("user32")] static extern IntPtr SetWindowsHookEx(int i, P p, IntPtr m, uint t);
  [DllImport("user32")] static extern IntPtr CallNextHookEx(IntPtr h, int c, IntPtr w, IntPtr l);
  [DllImport("user32")] static extern int GetMessage(byte[] m, IntPtr h, uint a, uint b);
  [DllImport("kernel32", CharSet = CharSet.Unicode)] static extern IntPtr GetModuleHandle(string n);
  public static void Run() {
    keep = (c, w, l) => { if (c == 0 && Marshal.ReadInt32(l) == 0x5b && (Marshal.ReadInt32(l, 8) & 0x80) != 0 && Marshal.ReadInt64(l, 16) != 0x4744) System.IO.File.AppendAllText("C:\\dock.txt", "win "); return CallNextHookEx(IntPtr.Zero, c, w, l); };
    if (SetWindowsHookEx(13, keep, GetModuleHandle(null), 0) != IntPtr.Zero) System.IO.File.WriteAllText("C:\\dock.txt", "ready ");
    while (GetMessage(new byte[64], IntPtr.Zero, 0, 0) > 0) { } }
}
"@
[H]::Run()
'@ | Set-Content C:\dock.ps1
function Game { Start-Process powershell '-NoProfile -WindowStyle Hidden -ExecutionPolicy Bypass -File C:\game.ps1' -PassThru }

try {
    Say "Screen $w x $h, $((Get-CimInstance Win32_Processor).NumberOfLogicalProcessors) processors, $((Get-CimInstance Win32_VideoController).Name -join ', ')"
    & "$back\in\sample-library.ps1"

    # ---------- the same work for both versions
    $versions = @(); if (Test-Path "$back\in\old.exe") { $versions += , @('old', 'before      ', @{}) }
    $versions += , @('new', 'now         ', @{}); $versions += , @('new', 'now, reduced', @{ reduced_effects = $true })
    if ($NoLoad) { $versions = @(); Copy-Item "$back\in\new.exe" C:\new.exe -Force }
    foreach ($v in $versions) {
        Keep $v[2]; Copy-Item "$back\in\$($v[0]).exe" "C:\$($v[0]).exe" -Force
        $null = [W]::SetCursorPos($w / 2, $h * 0.2); Begin "C:\$($v[0]).exe"; Start-Sleep 3
        $still = Load 10; $mem = Private
        $busy = Load 12 { 1..10 | ForEach-Object { Press $RIGHT $RIGHT $LEFT $LEFT; Start-Sleep -Milliseconds 300 } }; $after = Private
        Start-Process $app.Path '--desktop' -Wait; Start-Sleep 1; $hidden = Load 10; $away = Private
        Start-Process $app.Path -Wait; Start-Sleep 3; $g = Game; $null = Wait-For 15 { [W]::Front() -like 'WindowsForms*' }; Start-Sleep 5; $behind = Load 15; $under = Private; $g.Kill(); Start-Sleep 1
        Say ("MEASURED  {0}  at rest {1:n1} % of one core, {2} | moving {3:n1} %, {4} | hidden {5:n1} %, {6} | behind a game {7:n2} %, {8}" -f $v[1], $still, $mem, $busy, $after, $hidden, $away, $behind, $under)
        End
    }

    # ---------- the window
    Keep @{}; $null = [W]::SetCursorPos($w / 2, $h * 0.2); Begin C:\new.exe
    Test 'the console covers the screen and is in front' { $r = [W]::Place('GamingDesktopMain'); ([W]::Front() -eq 'GamingDesktopMain') -and $r.l -eq 0 -and $r.t -eq 0 -and $r.r -eq $w -and $r.b -eq $h }
    Picture '1-discover'
    $empty = Dock
    Test 'the taskbar is hidden, comes at the bottom edge and goes again' { Point ($w / 2) ($h - 1); $up = Dock; Picture '2-taskbar'; Point ($w / 2) ($h * 0.2); ($up -ne $empty) -and ((Dock) -eq $empty) }
    Test 'keys: down from the games brings the taskbar, Esc hides it' { Press $DOWN $DOWN $DOWN $DOWN; Start-Sleep 1; $up = Dock; Press $ESC; Start-Sleep 1; ($up -ne $empty) -and ((Dock) -eq $empty) }
    Test 'the Windows key brings the taskbar, which waits for the pointer; again hides it; Start stays closed' {
        Point ($w / 2) ($h * 0.2); Press 0x5b; Start-Sleep 1; $up = Dock; $a = [W]::Front(); Point ($w / 2) ($h * 0.4); $wait = Dock; Picture '2-windows-key'; Press 0x5b; Start-Sleep 1
        ($up -ne $empty) -and ($wait -ne $empty) -and ((Dock) -eq $empty) -and $a -eq 'GamingDesktopMain' -and [W]::Front() -eq 'GamingDesktopMain' }
    Test 'the taskbar outlasts a window that has the front for a blink' { Point ($w / 2) ($h * 0.2); Press 0x5b; Start-Sleep 1; $b = Blink; Start-Sleep 1; $up = Dock; Press 0x5b; Start-Sleep 1; $b -and $up -ne $empty -and (Dock) -eq $empty }
    $d = Start-Process powershell '-NoProfile -WindowStyle Hidden -ExecutionPolicy Bypass -File C:\dock.ps1' -PassThru
    Test 'a dock that started later does not get the Windows key' {
        $on = Wait-For 20 { Test-Path C:\dock.txt }; $null = Wait-For 5 { [W]::Front() -eq 'GamingDesktopMain' }; Start-Sleep 4; Press 0x5b; Start-Sleep 1; $up = Dock; Press 0x5b; Start-Sleep 1
        $t = Get-Content C:\dock.txt -Raw; if ($t -ne 'ready ') { Say "the dock saw: $t" }; $on -and $t -eq 'ready ' -and $up -ne $empty }
    Test 'on the desktop the Windows key is left to the dock and Windows' {
        Start-Process C:\new.exe '--desktop' -Wait; $null = Wait-For 5 { -not [W]::Shown('GamingDesktopMain') }; Start-Sleep 1; Press 0x5b; Start-Sleep 2; $t = Get-Content C:\dock.txt -Raw; $s = [W]::Front(); Press $ESC; Start-Sleep 1
        Say "in front after the key: $s"; Start-Process C:\new.exe -Wait; $back = Wait-For 5 { [W]::Front() -eq 'GamingDesktopMain' }; $null = [W]::SetCursorPos($w / 2, $h * 0.2); Start-Sleep 1; Press $LEFT <# after the pointer the first key only shows the focus #>; $t -eq 'ready win ' -and $back }
    if (-not $d.HasExited) { $d.Kill() }
    Test 'the row of games changes the background' { Start-Sleep 1; $a = [W]::Look($w * 0.8, $h * 0.2, 200, 200, $null); Press $RIGHT; Start-Sleep 2; $b = [W]::Look($w * 0.8, $h * 0.2, 200, 200, $null); Picture '3-next-game'; $a -ne $b }
    Press $MENU; Picture '4-options'; Press $ESC
    Test 'the person''s menu leads to Performance' { $x = $w - 50 * $u; Point $x (42 * $u); [W]::Click($false); Picture '4-person'; $a = [W]::Look($w * 0.05, $h * 0.25, 300, 200, $null); Point ($w - 222 * $u) (229 * $u); [W]::Click($false); Picture '4-performance'; $b = [W]::Look($w * 0.05, $h * 0.25, 300, 200, $null); Press $ESC; Start-Sleep 1; $a -ne $b }
    Test 'a right click opens the options, a click beside closes them' { Point ($w * 0.9) ($h * 0.3); $a = [W]::Look($w / 2 - 100, $h / 2 - 60, 200, 100, $null); Point ($w * 0.5) ($h * 0.13); [W]::Click($true); Start-Sleep 1; $b = [W]::Look($w / 2 - 100, $h / 2 - 60, 200, 100, $null); Point ($w * 0.9) ($h * 0.5); [W]::Click($false); Start-Sleep 1; ($a -ne $b) -and ($a -eq [W]::Look($w / 2 - 100, $h / 2 - 60, 200, 100, $null)) }
    foreach ($p in '5-library', '6-apps', '7-search', '8-settings') { Press $TAB; Picture $p }
    Press $TAB

    # ---------- the guide and the power question
    Test 'the shortcut opens the guide and closes it; the console keeps the focus' { Guide; $a = [W]::Shown('GamingDesktopGuide'); Picture '9-guide'; Guide; $a -and -not [W]::Shown('GamingDesktopGuide') -and [W]::Front() -eq 'GamingDesktopMain' }
    Test 'power in the guide asks first, Esc goes back one step at a time' {
        Guide; Press $DOWN; 1..16 | ForEach-Object { Press $DOWN }; Press $ENTER; Picture '10-guide-power'; Press $DOWN $DOWN $ENTER; Picture '11-guide-question'
        Press $ESC $ESC; $still = [W]::Shown('GamingDesktopGuide'); Press $ESC; Start-Sleep 1; $still -and -not [W]::Shown('GamingDesktopGuide') }
    Test 'to the desktop and back' { Start-Process C:\new.exe '--desktop' -Wait; $gone = Wait-For 5 { -not [W]::Shown('GamingDesktopMain') }; Guide; $g = [W]::Shown('GamingDesktopGuide'); Picture '12-guide-over-desktop'; Guide; Start-Process C:\new.exe '--toggle' -Wait; $gone -and $g -and (Wait-For 5 { [W]::Front() -eq 'GamingDesktopMain' }) }
    Test 'shown again by a taskbar, it hears keys' {
        Start-Process C:\new.exe '--desktop' -Wait; $gone = Wait-For 5 { -not [W]::Shown('GamingDesktopMain') }; [W]::Unhide('GamingDesktopMain'); $up = Wait-For 5 { [W]::Front() -eq 'GamingDesktopMain' }; Start-Sleep 2
        $a = [W]::Look($w * 0.05, $h * 0.25, 300, 200, $null); Picture '12-shown-by-taskbar'; Press $TAB; Start-Sleep 1; $b = [W]::Look($w * 0.05, $h * 0.25, 300, 200, $null); Press $TAB $TAB $TAB $TAB; $gone -and $up -and $a -ne $b }

    # ---------- a fullscreen game
    $g = Game
    Test 'a fullscreen game takes the front, and the console does nothing behind it' { $on = Wait-For 15 { [W]::Front() -like 'WindowsForms*' }; Start-Sleep 5; $a = [W]::Cycles($app); $l = Load 15; $b = [W]::Cycles($app); $own = [W]::Used($a, $b, 0); $ended = @($a.Keys | Where-Object { -not $b.ContainsKey($_) }).Count; Say ('MEASURED  behind a game: {0:n2} % of one core; in 15 s {1:n1} million cycles in own threads, {2:n1} in the graphics driver''s, {4} threads ended; {3}' -f $l, $own, [W]::Used($a, $b, 1), (Private), $ended); $on -and $own -lt 15 * (Get-CimInstance Win32_Processor).MaxClockSpeed * 0.001 } # under 0.1 % of one core
    Test 'the bottom edge brings nothing over the game' { $a = Dock; Point ($w / 2) ($h - 1); $b = Dock; Point ($w / 2) ($h * 0.3); ($a -eq $b) -and [W]::Front() -like 'WindowsForms*' }
    Test 'a second start does not cover the game' { Start-Process C:\new.exe -Wait; Start-Sleep 2; [W]::Front() -like 'WindowsForms*' }
    # what the game hears, without the shortcut that opens the guide
    function Heard { @(Get-Content C:\keys.txt -ErrorAction SilentlyContinue | Where-Object { $_ -match '^(Down|Up|Return|Escape|mouse)' }) -join ' ' }
    Test 'the stand-in game hears keys' { Press $DOWN; Start-Sleep 1; (Heard) -like 'Down*' }
    Test 'the guide over the game has the focus, the game hears nothing and gets the focus back' {
        Remove-Item C:\keys.txt; Guide; $a = [W]::Shown('GamingDesktopGuide') -and [W]::Front() -eq 'GamingDesktopGuide'; Picture '13-guide-over-game'; Press $DOWN $DOWN $UP $ESC; Start-Sleep 1
        $b = -not [W]::Shown('GamingDesktopGuide') -and [W]::Front() -like 'WindowsForms*'; Guide; Press $DOWN $ENTER; $null = Wait-For 5 { [W]::Front() -eq 'GamingDesktopMain' }; $h = Heard
        if ($h) { Say "the game heard: $h" }; $a -and $b -and -not $h }
    if (-not $g.HasExited) { $g.Kill() }; Start-Sleep 2; $g = Game; $null = Wait-For 15 { [W]::Front() -like 'WindowsForms*' }; Start-Sleep 2
    Test 'the guide leads from the game to the console' { Guide; $r = [W]::Place('GamingDesktopGuide'); Point (($r.l + $r.r) / 2) ($r.t + 172 * $u); [W]::Click($false); Wait-For 5 { [W]::Front() -eq 'GamingDesktopMain' } }
    if (-not $g.HasExited) { $g.Kill() }
    Test 'after the game the console is there' { Start-Sleep 2; [W]::Front() -eq 'GamingDesktopMain' }
    $g = Game; $null = Wait-For 15 { [W]::Front() -like 'WindowsForms*' }; Start-Sleep 2
    Test 'the guide leads from the game to the desktop' { Guide; $r = [W]::Place('GamingDesktopGuide'); Point (($r.l + $r.r) / 2) ($r.t + 717 * $u); [W]::Click($false); Wait-For 8 { [W]::Front() -notlike 'WindowsForms*' -and -not [W]::Shown('GamingDesktopMain') -and -not [W]::Shown('GamingDesktopGuide') } }
    if (-not $g.HasExited) { $g.Kill() }
    End

    # ---------- the other two taskbars, and settings of the version before
    foreach ($b in @(1, 'always visible', $true), @(2, 'disabled', $false)) {
        Keep @{ taskbar = $b[0] }; $null = [W]::SetCursorPos($w / 2, $h * 0.2); Begin C:\new.exe
        Test "the taskbar $($b[1])" { $a = Dock; Point ($w / 2) ($h - 1); $c = Dock; Point ($w / 2) ($h * 0.2); if ($b[2]) { $a -ne $empty } else { ($a -eq $empty) -and ($c -eq $empty) } }
        if (-not $b[2]) { Test 'the guide works without a taskbar' { Guide; $a = [W]::Shown('GamingDesktopGuide'); Guide; $a -and -not [W]::Shown('GamingDesktopGuide') } }
        Picture "14-taskbar-$($b[0])"; End
    }
    Remove-Item HKCU:\Software\Valve -Recurse; Keep @{}; Begin C:\new.exe; Picture '15-no-games'
    Test 'without games the console is there as well' { [W]::Front() -eq 'GamingDesktopMain' }
    End
} catch { Say "FAIL  the test itself: $_ $($_.InvocationInfo.PositionMessage)" }
'done' | Set-Content "$back\done.txt"; Stop-Computer -Force
