# Removes Gaming Desktop and puts the earlier desktop setting back.
#   powershell -ExecutionPolicy Bypass -File uninstall.ps1 [-DeleteSettings]
# Settings, favorites and artwork stay unless -DeleteSettings is given.
param([switch]$DeleteSettings, [string]$AppId = '{3F0B8E52-5B0D-4F7C-9A43-1D6E2C7A9B14}')
$ErrorActionPreference = 'Stop'
$key = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\${AppId}_is1"
$entry = Get-ItemProperty -LiteralPath $key -ErrorAction SilentlyContinue
if (-not $entry) { Write-Host 'Gaming Desktop is not installed for this user.'; exit 0 }
$exe = $entry.UninstallString.Trim('"')
if (-not (Test-Path -LiteralPath $exe -PathType Leaf)) {
    Write-Host "The uninstaller is missing: $exe`nInstall Gaming Desktop again and then uninstall it, or run restore-explorer.ps1 to get the normal desktop." -ForegroundColor Red
    exit 1
}
$options = @('/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART')
if ($DeleteSettings) { $options += '/DELETESETTINGS' }
$p = Start-Process -FilePath $exe -ArgumentList $options -PassThru -Wait
# it goes on from a copy of itself
for ($i = 0; $i -lt 240 -and (Test-Path -LiteralPath $key); $i++) { Start-Sleep -Milliseconds 500 }
if (Test-Path -LiteralPath $key) { Write-Host "Gaming Desktop is still installed (code $($p.ExitCode)). Close it and try again." -ForegroundColor Red; exit 1 }
Write-Host 'Gaming Desktop is removed.' -ForegroundColor Green
exit 0
