# Makes a Steam folder with invented games and drawn artwork, for tests and pictures. Only in Windows Sandbox: it also tells
# Windows that Steam lies there.
param([string]$To = 'C:\Steam')
$ErrorActionPreference = 'Stop'
if ($env:USERNAME -ne 'WDAGUtilityAccount') { throw 'only in Windows Sandbox' }
Add-Type -AssemblyName System.Drawing
function Tone($c, $f) { [Drawing.Color]::FromArgb([math]::Min(255, $c.R * $f), [math]::Min(255, $c.G * $f), [math]::Min(255, $c.B * $f)) }
function Scenery($file, $w, $h, $sky, $glow, $seed, $title) {
    $b = New-Object Drawing.Bitmap $w, $h; $g = [Drawing.Graphics]::FromImage($b); $g.SmoothingMode = 'AntiAlias'; $g.TextRenderingHint = 'AntiAlias'
    $s = [Drawing.ColorTranslator]::FromHtml($sky); $l = [Drawing.ColorTranslator]::FromHtml($glow); $r = New-Object Random $seed
    $all = New-Object Drawing.Rectangle 0, 0, $w, $h
    $g.FillRectangle((New-Object Drawing.Drawing2D.LinearGradientBrush $all, $s, $l, 90), $all)
    for ($i = 0; $i -lt 90; $i++) { $d = 1 + $r.NextDouble() * $h / 260; $g.FillEllipse((New-Object Drawing.SolidBrush ([Drawing.Color]::FromArgb(150, 255, 255, 255))), [single]($r.NextDouble() * $w), [single]($r.NextDouble() * $h * 0.45), [single]$d, [single]$d) }
    $d = $h * 0.34; $x = $w * (0.55 + 0.25 * $r.NextDouble()); $y = $h * 0.16
    for ($i = 9; $i -ge 0; $i--) { $e = $d * (1 + $i * 0.12); $g.FillEllipse((New-Object Drawing.SolidBrush ([Drawing.Color]::FromArgb($(if ($i) { 16 } else { 235 }), 255, 244, 224))), [single]($x - $e / 2), [single]($y + $d / 2 - $e / 2), [single]$e, [single]$e) }
    foreach ($k in 0..3) {
        $p = New-Object Collections.Generic.List[Drawing.PointF]; $p.Add((New-Object Drawing.PointF 0, $h)); $a = $r.NextDouble() * 9; $base = $h * (0.55 + 0.12 * $k)
        for ($i = 0; $i -le 80; $i++) { $u = $i / 80 * $w / $h; $p.Add((New-Object Drawing.PointF ([single]($i / 80 * $w)), ([single]($base - $h * 0.11 * ([math]::Sin($u * 3.1 + $a) * 0.6 + [math]::Abs([math]::Sin($u * 7.3 + $a * 2)) * 0.7))))) }
        $p.Add((New-Object Drawing.PointF $w, $h)); $g.FillPolygon((New-Object Drawing.SolidBrush (Tone $l (0.62 - 0.16 * $k))), $p.ToArray())
    }
    if ($title) { $f = New-Object Drawing.Font 'Segoe UI', ([single]([math]::Min($w / 11, $h / 9))), 'Bold', 'Pixel'; $t = New-Object Drawing.StringFormat; $t.Alignment = 'Center'; $t.LineAlignment = 'Far'; $g.DrawString($title.ToUpper(), $f, [Drawing.Brushes]::White, (New-Object Drawing.RectangleF 0, 0, $w, ($h * 0.94)), $t) }
    $j = [Drawing.Imaging.ImageCodecInfo]::GetImageEncoders() | Where-Object MimeType -eq 'image/jpeg'; $q = New-Object Drawing.Imaging.EncoderParameters 1; $q.Param[0] = New-Object Drawing.Imaging.EncoderParameter ([Drawing.Imaging.Encoder]::Quality), 90L
    $b.Save($file, $j, $q); $g.Dispose(); $b.Dispose()
}
$games = @('Starfall Outpost', '#141c3a', '#7d8fc9', 1), @('Neon Drift', '#1b0f33', '#d0569f', 5), @('Ember Keep', '#2a1010', '#e0813f', 7), @('Deep Signal', '#04202c', '#3fb0b8', 9), @('Frostline', '#1d3550', '#c3dcec', 12), @('Hollow Harbor', '#182420', '#86b083', 15), @('Iron Meadow', '#27200f', '#d9bc62', 21)
New-Item -ItemType Directory "$To\steamapps\common" -Force | Out-Null
Copy-Item "$env:SystemRoot\System32\ping.exe" "$To\steam.exe"
"`"libraryfolders`" { `"0`" { `"path`" `"$($To.Replace('\', '\\'))`" } }" | Set-Content "$To\steamapps\libraryfolders.vdf" -Encoding ASCII
$now = [DateTimeOffset]::Now.ToUnixTimeSeconds(); $id = 9000000; $n = 0
foreach ($g in $games) {
    $id++; $n++; $art = "$To\appcache\librarycache\$id"; New-Item -ItemType Directory $art, "$To\steamapps\common\$($g[0])" -Force | Out-Null
    "`"AppState`" { `"appid`" `"$id`" `"name`" `"$($g[0])`" `"StateFlags`" `"4`" `"installdir`" `"$($g[0])`" `"SizeOnDisk`" `"$(($n * 13 + 21) * 1GB)`" `"LastPlayed`" `"$($now - $n * $n * 40000)`" }" | Set-Content "$To\steamapps\appmanifest_$id.acf" -Encoding ASCII
    Scenery "$art\library_hero.jpg" 1920 1080 $g[1] $g[2] $g[3] $null
    Scenery "$art\library_600x900.jpg" 600 900 $g[1] $g[2] $g[3] $g[0]
    Scenery "$art\library_header.jpg" 460 215 $g[1] $g[2] $g[3] $g[0]
}
New-Item HKCU:\Software\Valve\Steam -Force | Out-Null
Set-ItemProperty HKCU:\Software\Valve\Steam SteamPath $To.Replace('\', '/')
