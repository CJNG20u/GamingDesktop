# Runs test.ps1 -Machine in Windows Sandbox: a clean Windows 11 without Rust or anything else, thrown away afterwards.
# The packages are only readable in there; results and pictures come back to release\test\sandbox.
param([int]$Minutes = 12)
$ErrorActionPreference = 'Stop'
$box = "$env:SystemRoot\System32\WindowsSandbox.exe"
if (-not (Test-Path $box)) { throw 'Windows Sandbox is off: turn it on in "Windows features" and restart' }
$root = Split-Path $PSScriptRoot; $back = "$root\release\test\sandbox"
if (Test-Path $back) { Remove-Item $back -Recurse -Force }
New-Item -ItemType Directory $back | Out-Null
$map = { param($from, $to, $read) "<MappedFolder><HostFolder>$([Security.SecurityElement]::Escape($from))</HostFolder><SandboxFolder>$to</SandboxFolder><ReadOnly>$read</ReadOnly></MappedFolder>" }
# Smart App Control may be on in there and starts no unsigned program. Only the Sandbox changes.
$unsigned = 'Set-ItemProperty HKLM:\SYSTEM\CurrentControlSet\Control\CI\Policy VerifiedAndReputablePolicyState 0 -Type DWord; $null = citool.exe --refresh -json; Start-Sleep 3;'
@"
<Configuration>
  <Networking>Disable</Networking>
  <MappedFolders>$(& $map "$root\release" 'C:\GD\release' 'true')$(& $map $PSScriptRoot 'C:\GD\packaging' 'true')$(& $map $back 'C:\GD\back' 'false')</MappedFolders>
  <LogonCommand><Command>powershell -NoProfile -ExecutionPolicy Bypass -Command "$unsigned &amp; C:\GD\packaging\test.ps1 -Machine -Result C:\GD\back\result.txt -Pictures C:\GD\back\pictures *&gt; C:\GD\back\all.txt; Set-Content C:\GD\back\done.txt `$LASTEXITCODE"</Command></LogonCommand>
</Configuration>
"@ | Set-Content "$back\test.wsb" -Encoding UTF8
Start-Process $box "`"$back\test.wsb`""
for ($t = [Diagnostics.Stopwatch]::StartNew(); $t.Elapsed.TotalMinutes -lt $Minutes -and -not (Test-Path "$back\done.txt"); ) { Start-Sleep 2 }
if (Test-Path "$back\result.txt") { Get-Content "$back\result.txt" }
if (-not (Test-Path "$back\done.txt")) { Write-Host "Not finished after $Minutes minutes."; exit 1 }
exit [int](Get-Content "$back\done.txt")
