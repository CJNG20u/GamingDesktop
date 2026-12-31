# Checks GamingDesktop-Setup-x64.exe against SHA256SUMS.txt and installs it, or upgrades an installed version.
#   powershell -ExecutionPolicy Bypass -File install.ps1 [-Mode Launcher|Startup|Shell] [-Directory <folder>] [-DesktopIcon] [-WithPixelPerch]
# -WithPixelPerch also installs Pixel Perch, a dock and a bar for the normal desktop. Without -Mode both then start at each sign-in.
# Without -Mode a new installation is a plain launcher and an upgrade keeps what was chosen.
# The checksum shows that the file is complete and unchanged since SHA256SUMS.txt was made. Get both from the project's own page.
param(
    [ValidateSet('Launcher', 'Startup', 'Shell')][string]$Mode, [string]$Directory, [switch]$DesktopIcon, [switch]$WithPixelPerch,
    [string]$Setup = (Join-Path $PSScriptRoot 'GamingDesktop-Setup-x64.exe'),
    [string]$Checksums = (Join-Path $PSScriptRoot 'SHA256SUMS.txt'),
    [string]$Log = (Join-Path $env:TEMP 'GamingDesktop-install.log')
)
$ErrorActionPreference = 'Stop'
function Stop-Here($why) { Write-Host "Not installed: $why" -ForegroundColor Red; exit 1 }

if (-not (Test-Path -LiteralPath $Setup -PathType Leaf)) { Stop-Here "$Setup is missing." }
if (-not (Test-Path -LiteralPath $Checksums -PathType Leaf)) { Stop-Here "$Checksums is missing." }
$name = Split-Path $Setup -Leaf
$wanted = Get-Content -LiteralPath $Checksums | ForEach-Object { if ($_ -match '^([0-9a-fA-F]{64}) [ *](.+)$' -and $Matches[2] -eq $name) { $Matches[1] } } | Select-Object -First 1
if (-not $wanted) { Stop-Here "SHA256SUMS.txt does not list $name." }
$real = (Get-FileHash -LiteralPath $Setup -Algorithm SHA256).Hash
if ($real -ne $wanted) { Stop-Here "the checksum of $name is wrong. Download it again.`n  expected $wanted`n  found    $real" }
Write-Host "Checksum of $name is right."

$options = @('/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', "/LOG=`"$Log`"")
if ($Mode) { $options += "/MODE=$($Mode.ToLower())" }
if ($Directory) { $options += "/DIR=`"$Directory`"" }
if ($WithPixelPerch) { $options += '/PIXELPERCH=yes' }
if ($DesktopIcon) { $options += '/MERGETASKS=desktopicon' }
$p = Start-Process -FilePath $Setup -ArgumentList $options -PassThru -Wait
if ($p.ExitCode -ne 0) { Stop-Here "setup ended with code $($p.ExitCode) and put everything back. Details: $Log" }
Write-Host 'Gaming Desktop is installed.' -ForegroundColor Green
if ($Mode -eq 'Shell') { Write-Host 'It starts instead of the desktop from the next sign-in. If the screen stays empty: Ctrl+Alt+Del, Task Manager, Run new task: restore-explorer' }
exit 0
