$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
$pack = Join-Path $PSScriptRoot '../assets/packs/dndavid'

function New-Art($file, $width, $height, $paint) {
    $bitmap = [Drawing.Bitmap]::new($width, $height)
    $graphics = [Drawing.Graphics]::FromImage($bitmap)
    try {
        $graphics.SmoothingMode = 'AntiAlias'
        & $paint $graphics
        $bitmap.Save((Join-Path $pack $file), [Drawing.Imaging.ImageFormat]::Png)
    } finally {
        $graphics.Dispose()
        $bitmap.Dispose()
    }
}

function Color($value) { [Drawing.ColorTranslator]::FromHtml($value) }
function Fill($g, $color, $x, $y, $w, $h) {
    $brush = [Drawing.SolidBrush]::new((Color $color))
    try { $g.FillRectangle($brush, [single]$x, [single]$y, [single]$w, [single]$h) }
    finally { $brush.Dispose() }
}
function Oval($g, $color, $x, $y, $w, $h) {
    $brush = [Drawing.SolidBrush]::new((Color $color))
    try { $g.FillEllipse($brush, [single]$x, [single]$y, [single]$w, [single]$h) }
    finally { $brush.Dispose() }
}
function Stroke($g, $color, $width, $x, $y, $right, $bottom) {
    $pen = [Drawing.Pen]::new((Color $color), $width)
    $pen.StartCap = 'Round'
    $pen.EndCap = 'Round'
    try { $g.DrawLine($pen, [single]$x, [single]$y, [single]$right, [single]$bottom) }
    finally { $pen.Dispose() }
}
function Polygon($g, $color, $vertices) {
    $points = for ($i = 0; $i -lt $vertices.Length; $i += 2) {
        [Drawing.PointF]::new($vertices[$i], $vertices[$i + 1])
    }
    $brush = [Drawing.SolidBrush]::new((Color $color))
    try { $g.FillPolygon($brush, [Drawing.PointF[]]$points) }
    finally { $brush.Dispose() }
}
function Stone($g, $x, $y, $size, $face) {
    Polygon $g '#383534' @($x, ($y + $size * .20), ($x + $size * .55), $y, ($x + $size), ($y + $size * .37), ($x + $size * .81), ($y + $size), ($x + $size * .15), ($y + $size * .82))
    Polygon $g $face @(($x + $size * .14), ($y + $size * .26), ($x + $size * .54), ($y + $size * .09), ($x + $size * .89), ($y + $size * .39), ($x + $size * .66), ($y + $size * .70), ($x + $size * .22), ($y + $size * .68))
}

New-Art 'objects/column_stone.png' 64 64 {
    param($g)
    Fill $g '#555050' 6 6 52 52
    Fill $g '#a69d87' 9 9 42 42
    Oval $g '#514a42' 12 12 40 40
    Oval $g '#bfb6a0' 14 13 34 34
    Oval $g '#958c7c' 20 18 24 24
    Stroke $g '#d9cdb6' 2 24 24 34 20
}
New-Art 'objects/ruins_stone.png' 128 128 {
    param($g)
    $rng = [Random]::new(623)
    for ($i = 0; $i -lt 28; $i++) {
        Stone $g ($rng.Next(9,99)) ($rng.Next(12,101)) ($rng.Next(9,24)) '#827668'
    }
    Stone $g 22 17 42 '#afa492'
    Stone $g 50 45 38 '#938676'
}
New-Art 'objects/rocks_stone.png' 64 64 {
    param($g)
    Stone $g 10 5 38 '#87847c'
    Stone $g 29 30 27 '#686a67'
    Stone $g 5 38 18 '#a49b89'
}
New-Art 'objects/skull_bones.png' 64 64 {
    param($g)
    Stroke $g '#a09279' 5 10 49 51 24
    Stroke $g '#a09279' 5 9 25 52 47
    Oval $g '#594c3e' 16 13 33 32
    Oval $g '#d1c5a5' 16 11 31 30
    Fill $g '#b7a988' 23 30 18 12
    Oval $g '#50443c' 21 24 8 7
    Oval $g '#50443c' 34 23 8 7
    Stroke $g '#74634f' 2 30 38 30 42
    Stroke $g '#74634f' 2 35 38 35 42
}
New-Art 'objects/skeleton_bones.png' 64 128 {
    param($g)
    Oval $g '#c7b998' 24 12 16 18
    Oval $g '#665342' 28 20 4 4
    Oval $g '#665342' 35 20 4 4
    Stroke $g '#ac9d80' 4 32 31 29 72
    foreach ($y in 38,44,50,56) { Stroke $g '#d3c4a4' 3 21 $y 39 ($y + 3) }
    foreach ($line in @(@(23,37,13,57),@(13,57,9,73),@(42,38,51,58),@(51,58,56,71),@(24,74,18,99),@(18,99,15,118),@(34,76,45,95),@(45,95,49,116))) {
        Stroke $g '#beaf90' 4 $line[0] $line[1] $line[2] $line[3]
    }
    Oval $g '#a99a7c' 22 65 19 14
}
New-Art 'objects/wall_shackles.png' 64 64 {
    param($g)
    Stroke $g '#353943' 7 11 20 54 19
    foreach ($x in 18,46) {
        Stroke $g '#26282c' 5 $x 20 $x 48
        foreach ($y in 23,29,35,41) { Oval $g '#858690' ($x - 3) $y 6 7 }
        Oval $g '#454852' ($x - 8) 44 16 14
        Oval $g '#a49b83' ($x - 4) 47 8 7
    }
}
New-Art 'objects/statue_stone.png' 64 64 {
    param($g)
    Fill $g '#4c4a47' 8 8 49 47
    Fill $g '#847b6d' 11 10 42 40
    Polygon $g '#aca393' @(19,43,24,18,40,18,46,43)
    Oval $g '#d1c8b3' 26 12 14 17
    Stroke $g '#80786b' 3 26 33 33 43
    Stroke $g '#7c796d' 3 40 30 35 42
}
foreach ($flag in @(@('crimson','#953e34','#d2a763'), @('blue','#335774','#d3c48e'))) {
    New-Art ('objects/flag_' + $flag[0] + '.png') 64 64 {
        param($g)
        Stroke $g '#5c4a32' 4 14 8 14 54
        Polygon $g $flag[1] @(15,13,39,9,55,14,48,25,54,34,32,28,15,34)
        Stroke $g $flag[2] 2 17 15 37 12
        Polygon $g $flag[2] @(28,19,34,15,40,20,34,25)
    }
}
New-Art 'objects/stone_bridge.png' 256 64 {
    param($g)
    Fill $g '#524942' 0 8 256 48
    for ($row = 0; $row -lt 4; $row++) {
        for ($col = 0; $col -le 12; $col++) {
            $x = 21 * $col - 7 * ($row % 2)
            Fill $g '#968a76' ($x + 1) (11 + $row * 11) 19 9
            Stroke $g '#b6a58e' 1 ($x + 3) (12 + $row * 11) ($x + 16) (12 + $row * 11)
        }
    }
    Stroke $g '#685d50' 5 0 9 256 9
    Stroke $g '#685d50' 5 0 55 256 55
}
New-Art 'objects/sailing_ship.png' 768 320 {
    param($g)
    Polygon $g '#372925' @(5,160,79,66,158,23,569,16,700,45,762,160,700,275,569,304,158,297,79,254)
    Polygon $g '#73503b' @(14,160,87,73,163,32,569,25,690,53,752,160,690,267,569,295,163,288,87,247)
    $deck = [Drawing.Drawing2D.GraphicsPath]::new()
    $points = @([Drawing.Point]::new(30,160),[Drawing.Point]::new(102,80),[Drawing.Point]::new(170,44),[Drawing.Point]::new(565,39),[Drawing.Point]::new(681,65),[Drawing.Point]::new(735,160),[Drawing.Point]::new(681,255),[Drawing.Point]::new(565,281),[Drawing.Point]::new(170,276),[Drawing.Point]::new(102,240))
    $deck.AddPolygon([Drawing.Point[]]$points)
    $state = $g.Save()
    $g.SetClip($deck)
    Fill $g '#ad835d' 0 24 768 276
    for ($row = 0; $row -lt 30; $row++) {
        $y = 34 + $row * 9
        $color = @('#aa805a','#b48a63','#a17b55','#ba926a')[$row % 4]
        Fill $g $color 0 $y 768 8
        for ($x = ($row * 43) % 97; $x -lt 768; $x += 97) {
            Fill $g '#876146' $x $y 2 8
        }
    }
    $g.Restore($state)
    $deck.Dispose()
    foreach ($x in 226, 493) {
        Oval $g '#5a3f2d' ($x - 13) 147 26 26
        Oval $g '#d0a478' ($x - 8) 151 16 16
        Stroke $g '#654939' 2 $x 85 $x 235
    }
    Fill $g '#634730' 602 120 54 80
    Fill $g '#986d49' 608 126 43 68
    foreach ($y in 132,143,154,165,176,187) { Stroke $g '#594331' 2 611 $y 648 $y }
    Stroke $g '#46312b' 4 16 160 60 160
}
New-Art 'textures/road_sand.png' 64 64 {
    param($g)
    Fill $g '#bfa17a' 0 0 64 64
    $rng = [Random]::new(81)
    for ($i = 0; $i -lt 1900; $i++) {
        $color = @('#ab8e69','#cbb28c','#b59774','#d2b58e')[$rng.Next(0,4)]
        Fill $g $color ($rng.Next(0,64)) ($rng.Next(0,64)) 1 1
    }
}
