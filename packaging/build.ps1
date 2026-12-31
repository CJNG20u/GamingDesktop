# Makes the packages in release\: setup, portable zip, scripts and SHA256SUMS.txt. Installs and publishes nothing.
#   powershell -ExecutionPolicy Bypass -File packaging\build.ps1 [-Iscc <path to ISCC.exe>]
# Needs Rust, a Windows SDK and Inno Setup 6.7 or later (winget install JRSoftware.InnoSetup). Downloads Pixel Perch's setup once.
param([string]$Iscc)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$out = Join-Path $root 'release'; $stage = Join-Path $out 'stage\GamingDesktop'; $target = Join-Path $root 'target\package'
if (-not $Iscc) {
    $Iscc = "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe", "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe", "$env:ProgramFiles\Inno Setup 6\ISCC.exe" | Where-Object { Test-Path $_ } | Select-Object -First 1
    if (-not $Iscc) { throw 'Inno Setup 6 is missing: winget install JRSoftware.InnoSetup' }
}
$version = ([regex]'(?m)^version = "([^"]+)"').Match((Get-Content "$root\plugins\gaming-desktop\Cargo.toml" -Raw)).Groups[1].Value
if ((Get-Content "$root\plugins\gaming-desktop\app.rc" -Raw) -notmatch [regex]::Escape("`"FileVersion`", `"$version`"")) { throw "app.rc does not say version $version" }

# ---------- Pixel Perch, which the setup can install as well: its official file, and only that
$perchVersion = '1.4.2'; $perchSum = 'cb25f2136c7e89394df3341f192ee51bf59d2c60cffe4a60ed392bf9271d60d2'
$perch = "$root\target\pixelperch\$perchVersion\PixelPerch-Setup.exe"
if (-not (Test-Path $perch)) {
    New-Item -ItemType Directory -Force (Split-Path $perch) | Out-Null
    [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
    (New-Object Net.WebClient).DownloadFile("https://github.com/Rover1218/PixelPerch/releases/download/v$perchVersion/PixelPerch-Setup.exe", $perch)
}
if ((Get-FileHash $perch).Hash -ne $perchSum) { throw "$perch is not the official file: delete it and try again" }

# ---------- the program: messages must not carry the folders of the PC that built it
$cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { "$env:USERPROFILE\.cargo" }
$was = $env:CARGO_ENCODED_RUSTFLAGS
$env:CARGO_ENCODED_RUSTFLAGS = @('-C', 'target-feature=+crt-static', "--remap-path-prefix=$cargoHome=cargo", "--remap-path-prefix=$root=gaming-desktop") -join [char]0x1f
Push-Location $root
try {
    # cargo reports on stderr, which Windows PowerShell would take for a failure
    $ErrorActionPreference = 'Continue'
    cargo build --release --locked -p gaming-desktop --target-dir $target; $code = $LASTEXITCODE
    $tree = cargo tree --locked -p gaming-desktop -e normal --target x86_64-pc-windows-msvc --prefix none -f '{p}|{l}' 2>$null | Sort-Object -Unique
    $meta = cargo metadata --locked --format-version 1 --filter-platform x86_64-pc-windows-msvc 2>$null | ConvertFrom-Json
    $ErrorActionPreference = 'Stop'
} finally { Pop-Location; $env:CARGO_ENCODED_RUSTFLAGS = $was }
if ($code) { throw 'cargo build failed' }
$exe = "$target\release\gaming-desktop.exe"
$bytes = [IO.File]::ReadAllBytes($exe)
$text = [Text.Encoding]::GetEncoding(28591).GetString($bytes)
foreach ($p in $env:USERPROFILE, $root) { if ($text.IndexOf($p, [StringComparison]::OrdinalIgnoreCase) -ge 0 -or $text.IndexOf(($p.ToCharArray() -join "`0"), [StringComparison]::OrdinalIgnoreCase) -ge 0) { throw "the program contains the path $p" } }

# ---------- what is handed out
if (Test-Path $out) { Remove-Item $out -Recurse -Force }
New-Item -ItemType Directory $stage | Out-Null
Copy-Item $exe, "$PSScriptRoot\README.txt", "$PSScriptRoot\restore-explorer.cmd", "$PSScriptRoot\restore-explorer.ps1" $stage
$utf8 = New-Object Text.UTF8Encoding $false
$licences = "Gaming Desktop may be used under either of the two licences below, at your option, like WinRust on which it is based.`r`nhttps://github.com/HuhDept/WinRust`r`n`r`n" + (Get-Content "$root\LICENSE-MIT" -Raw).Trim() + "`r`n`r`n" + ('-' * 78) + "`r`n`r`n" + (Get-Content "$root\LICENSE-APACHE" -Raw).Trim() + "`r`n"
[IO.File]::WriteAllText("$stage\LICENSES.txt", ($licences -replace "`r?`n", "`r`n"), $utf8)
$notes = New-Object Text.StringBuilder
[void]$notes.AppendLine("The program contains the Rust standard library (MIT or Apache-2.0, https://github.com/rust-lang/rust) and these Rust packages.`r`n")
$count = 0
foreach ($line in $tree) {
    if ($line -notmatch '^(\S+) v(\S+)( \(proc-macro\))?( \(\*\))?\|(.*)$') { continue } # packages of this repository have a path: LICENSES.txt
    $p = $meta.packages | Where-Object { $_.name -eq $Matches[1] -and $_.version -eq $Matches[2] } | Select-Object -First 1
    if (-not $p) { throw "no licence data for $line" }
    $files = @(Get-ChildItem (Split-Path $p.manifest_path) -File | Where-Object Name -match '^(licen[sc]e|copying|notice|unlicense)' | Sort-Object Name)
    if (-not $files) { Write-Warning "$($p.name) $($p.version) comes without a licence file ($($p.license))" }
    [void]$notes.AppendLine(('=' * 78) + "`r`n$($p.name) $($p.version)  -  $($p.license)`r`n$($p.repository)`r`n" + $(if ($p.authors) { "Authors: $($p.authors -join ', ')`r`n" }))
    foreach ($f in $files) { [void]$notes.AppendLine("--- $($f.Name)`r`n" + (Get-Content $f.FullName -Raw -Encoding UTF8) + "`r`n") }
    $count++
}
if (-not $count) { throw 'no packages were found for the notices' }
[IO.File]::WriteAllText("$stage\THIRD-PARTY-NOTICES.txt", ($notes.ToString() -replace "`r?`n", "`r`n"), $utf8)

# ---------- packages
Add-Type -AssemblyName System.IO.Compression.FileSystem
[IO.Compression.ZipFile]::CreateFromDirectory($stage, "$out\GamingDesktop-Portable-x64.zip", [IO.Compression.CompressionLevel]::Optimal, $true)
New-Item -ItemType Directory "$out\test" | Out-Null
foreach ($kind in @(), @('/DTest')) {
    $dir = if ($kind) { "$out\test" } else { $out }
    & $Iscc /Qp "/DVersion=$version" "/DStage=$stage" "/DOut=$dir" "/DPerch=$perch" "/DPerchVersion=$perchVersion" @kind "$PSScriptRoot\GamingDesktop.iss"
    if ($LASTEXITCODE) { throw 'Inno Setup failed' }
}
Copy-Item "$PSScriptRoot\install.ps1", "$PSScriptRoot\uninstall.ps1", "$PSScriptRoot\restore-explorer.ps1" $out
$sums = Get-ChildItem $out -File | Sort-Object Name | ForEach-Object { "$((Get-FileHash $_.FullName).Hash.ToLower())  $($_.Name)" }
[IO.File]::WriteAllText("$out\SHA256SUMS.txt", ($sums -join "`n") + "`n", $utf8)

"Version $version, $count packages in the notices"
Get-ChildItem $out -File | ForEach-Object { '{0,10:n0}  {1}' -f $_.Length, $_.Name }
'{0,10:n0}  unpacked' -f (Get-ChildItem $stage -File | Measure-Object Length -Sum).Sum
