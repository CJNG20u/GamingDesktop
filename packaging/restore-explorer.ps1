# Gives this user the normal Windows desktop back, now and at every sign-in. Needs no administrator and no Gaming Desktop.
#
# From an empty screen: Ctrl+Alt+Del, Task Manager, Run new task, and one of
#   restore-explorer                                                          (installed with the setup)
#   powershell -ExecutionPolicy Bypass -File "C:\path\to\restore-explorer.ps1"
#
#   -RegistryOnly   only the setting for the next sign-in; running programs stay as they are
#   -WinlogonKey    for tests: another key than the real one
param([switch]$RegistryOnly, [string]$WinlogonKey = 'HKCU:\Software\Microsoft\Windows NT\CurrentVersion\Winlogon')
$ErrorActionPreference = 'Stop'

# 1. Without a value of the user's own, Windows starts Explorer. First: Explorer only opens a folder while another shell is set.
$old = (Get-ItemProperty -LiteralPath $WinlogonKey -Name Shell -ErrorAction SilentlyContinue).Shell
if ($null -ne $old) {
    $dir = Join-Path $env:LOCALAPPDATA 'GamingDesktop'
    try {
        New-Item -ItemType Directory -Force $dir | Out-Null
        Add-Content -LiteralPath (Join-Path $dir 'shell-removed.txt') -Value ('{0:yyyy-MM-dd HH:mm:ss}  {1}' -f (Get-Date), $old) -Encoding UTF8
    } catch { Write-Warning "The old value could not be noted down: $old" }
    Remove-ItemProperty -LiteralPath $WinlogonKey -Name Shell
    if ($null -ne (Get-ItemProperty -LiteralPath $WinlogonKey -Name Shell -ErrorAction SilentlyContinue).Shell) { Write-Error 'The setting could not be removed.'; exit 1 }
    Write-Host "Removed: $old"
} else { Write-Host 'Windows was already set to start its own desktop.' }

$machine = (Get-ItemProperty -LiteralPath 'HKLM:\Software\Microsoft\Windows NT\CurrentVersion\Winlogon' -Name Shell -ErrorAction SilentlyContinue).Shell
if ($machine -and $machine -notmatch '(^|\\)explorer\.exe"?\s*$') { Write-Warning "For the whole PC another shell is set: $machine. Only an administrator can change that." }
if ($RegistryOnly) { exit 0 }

# 2. Gaming Desktop ends by itself when asked, which also undoes Gaming Mode.
$session = (Get-Process -Id $PID).SessionId
function Get-Ours { @(Get-CimInstance Win32_Process -Filter "Name = 'gaming-desktop.exe'" | Where-Object SessionId -eq $session) }
$ours = Get-Ours
if ($ours) {
    $exe = $ours | ForEach-Object ExecutablePath | Where-Object { $_ } | Select-Object -First 1
    if ($exe) { try { Start-Process -FilePath $exe -ArgumentList '--quit' } catch { } }
    for ($i = 0; $i -lt 30 -and (Get-Ours); $i++) { Start-Sleep -Milliseconds 500 }
    # the one that would start it again goes first
    Get-Ours | Sort-Object { $_.CommandLine -notmatch '--shell' } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
}

# 3. The desktop itself, unless one is there already.
Add-Type -Namespace Win -Name Find -MemberDefinition '[DllImport("user32", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindow(string c, string n);'
$bar = { [Win.Find]::FindWindow('Shell_TrayWnd', $null) -ne [IntPtr]::Zero }
for ($i = 0; $i -lt 10 -and -not (& $bar); $i++) { Start-Sleep -Milliseconds 500 }
if (-not (& $bar)) {
    Start-Process -FilePath (Join-Path $env:SystemRoot 'explorer.exe')
    for ($i = 0; $i -lt 40 -and -not (& $bar); $i++) { Start-Sleep -Milliseconds 500 }
}
if (& $bar) { Write-Host 'The Windows desktop is back.'; exit 0 }
Write-Warning 'The desktop did not appear. Sign out and in again: it starts then.'
exit 1
