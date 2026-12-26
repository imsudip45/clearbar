# Draws the logo in every size the Store package needs, into .\Assets.
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
$out = "$PSScriptRoot\Assets"; New-Item $out -ItemType Directory -Force | Out-Null

function Get-Round([single]$x, [single]$y, [single]$w, [single]$h, [single]$r) {
    $p = New-Object System.Drawing.Drawing2D.GraphicsPath; $d = 2 * $r
    $p.AddArc($x, $y, $d, $d, 180, 90); $p.AddArc($x + $w - $d, $y, $d, $d, 270, 90)
    $p.AddArc($x + $w - $d, $y + $h - $d, $d, $d, 0, 90); $p.AddArc($x, $y + $h - $d, $d, $d, 90, 90); $p.CloseFigure(); $p
}
function Get-Colour($a, $hex) { [System.Drawing.Color]::FromArgb($a, [System.Drawing.ColorTranslator]::FromHtml($hex)) }

# A glass bar with three lights, before a night sky. $part is how much of the picture the tile fills.
function Save-Logo([int]$size, [string]$name, [single]$part = 1) {
    $big = [math]::Max(4 * $size, 512) # drawn large and scaled down, so that small sizes stay clean
    $b = New-Object System.Drawing.Bitmap $big, $big; $g = [System.Drawing.Graphics]::FromImage($b); $g.SmoothingMode = 'AntiAlias'
    $s = $big * $part; $o = ($big - $s) / 2
    $tile = Get-Round $o $o $s $s ($s * 0.22)
    $area = New-Object System.Drawing.RectangleF $o, $o, $s, $s
    $g.FillPath((New-Object System.Drawing.Drawing2D.LinearGradientBrush $area, (Get-Colour 255 '#5B7CFA'), (Get-Colour 255 '#141B3C'), 60), $tile)
    $g.SetClip($tile)
    $glow = New-Object System.Drawing.Drawing2D.GraphicsPath; $glow.AddEllipse([single]($o + $s * 0.35), [single]($o - $s * 0.35), [single]$s, [single]$s)
    $light = New-Object System.Drawing.Drawing2D.PathGradientBrush $glow; $light.CenterColor = Get-Colour 150 '#E3B8FF'; $light.SurroundColors = @((Get-Colour 0 '#E3B8FF'))
    $g.FillPath($light, $glow); $g.ResetClip()
    $w = $s * 0.76; $h = $s * 0.30; $x = $o + ($s - $w) / 2; $y = $o + ($s - $h) / 2
    $bar = Get-Round $x $y $w $h ($h / 2)
    $g.FillPath((New-Object System.Drawing.SolidBrush (Get-Colour 70 '#FFFFFF')), $bar)
    $g.DrawPath((New-Object System.Drawing.Pen (Get-Colour 190 '#FFFFFF'), ([single]($s * 0.018))), $bar)
    $d = $h * 0.42; $i = 0
    foreach ($a in 255, 210, 165) { $g.FillEllipse((New-Object System.Drawing.SolidBrush (Get-Colour $a '#FFFFFF')), [single]($x + $w * (0.22 + 0.28 * $i) - $d / 2), [single]($y + ($h - $d) / 2), [single]$d, [single]$d); $i++ }
    $r = New-Object System.Drawing.Bitmap $size, $size; $q = [System.Drawing.Graphics]::FromImage($r); $q.InterpolationMode = 'HighQualityBicubic'; $q.PixelOffsetMode = 'HighQuality'
    $q.DrawImage($b, 0, 0, $size, $size); $r.Save("$out\$name.png", [System.Drawing.Imaging.ImageFormat]::Png)
    $q.Dispose(); $r.Dispose(); $g.Dispose(); $b.Dispose()
}

foreach ($scale in 100, 200, 400) {
    Save-Logo (50 * $scale / 100) "StoreLogo.scale-$scale"
    Save-Logo (44 * $scale / 100) "Square44x44Logo.scale-$scale"
    Save-Logo (150 * $scale / 100) "Square150x150Logo.scale-$scale" 0.66
}
foreach ($size in 16, 24, 32, 48, 256) { Save-Logo $size "Square44x44Logo.targetsize-${size}_altform-unplated" }
Save-Logo 300 'Listing' # for the page in the Store, not part of the package
Write-Host "Drew the logo in $out"
