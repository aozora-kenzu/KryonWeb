$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing

$root = Split-Path -Parent $PSScriptRoot
$srcPath = Join-Path $root 'assets\brand-full.jpg'
$iconPngPath = Join-Path $root 'assets\icon.png'
$logoPngPath = Join-Path $root 'assets\logo.png'
$icoPath = Join-Path $root 'assets\kryonweb.ico'

$src = [System.Drawing.Bitmap]::FromFile($srcPath)

try {
    # Locate the orb center automatically inside the upper emblem region (excludes text below)
    $scanW = $src.Width
    $scanH = [int]($src.Height * 0.65)
    $minX = $scanW; $maxX = 0; $minY = $scanH; $maxY = 0
    for ($y = 0; $y -lt $scanH; $y += 4) {
        for ($x = 0; $x -lt $scanW; $x += 4) {
            $p = $src.GetPixel($x, $y)
            $lum = [int]$p.R + [int]$p.G + [int]$p.B
            if ($lum -gt 65) {
                if ($x -lt $minX) { $minX = $x }
                if ($x -gt $maxX) { $maxX = $x }
                if ($y -lt $minY) { $minY = $y }
                if ($y -gt $maxY) { $maxY = $y }
            }
        }
    }

    $cx = [int](($minX + $maxX) / 2)
    $cy = [int](($minY + $maxY) / 2)
    $detectedSize = [Math]::Max($maxX - $minX, $maxY - $minY)
    # Add modest padding for the outer neon glow without touching the text below
    $cropSize = [int]([Math]::Max(940, [Math]::Min(1080, $detectedSize + 40)))
    $cropX = [Math]::Max(0, [Math]::Min($src.Width - $cropSize, $cx - [int]($cropSize / 2)))
    $cropY = [Math]::Max(0, [Math]::Min($src.Height - $cropSize, $cy - [int]($cropSize / 2)))

    Write-Output "Detected orb bounds: ($minX,$minY)-($maxX,$maxY) center=($cx,$cy) -> crop=($cropX,$cropY,${cropSize}x${cropSize})"

    # Crop into a 32bpp ARGB bitmap
    $cropped = New-Object System.Drawing.Bitmap($cropSize, $cropSize, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [System.Drawing.Graphics]::FromImage($cropped)
    $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
    $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::HighQuality
    $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
    $g.CompositingQuality = [System.Drawing.Drawing2D.CompositingQuality]::HighQuality
    $g.Clear([System.Drawing.Color]::Transparent)
    $srcRect = New-Object System.Drawing.Rectangle($cropX, $cropY, $cropSize, $cropSize)
    $dstRect = New-Object System.Drawing.Rectangle(0, 0, $cropSize, $cropSize)
    $g.DrawImage($src, $dstRect, $srcRect, [System.Drawing.GraphicsUnit]::Pixel)
    $g.Dispose()

    # Apply fast LockBits circular mask + dark-halo alpha ramp near the outer edge
    $lockRect = New-Object System.Drawing.Rectangle(0, 0, $cropSize, $cropSize)
    $bd = $cropped.LockBits($lockRect, [System.Drawing.Imaging.ImageLockMode]::ReadWrite, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $byteCount = [Math]::Abs($bd.Stride) * $cropSize
    $bytes = New-Object byte[] $byteCount
    [System.Runtime.InteropServices.Marshal]::Copy($bd.Scan0, $bytes, 0, $byteCount)

    $half = $cropSize / 2.0
    $outerRadius = $half * 0.96
    $featherStart = $half * 0.89
    $innerSolid = $half * 0.78

    for ($y = 0; $y -lt $cropSize; $y++) {
        $dy = $y + 0.5 - $half
        $rowOff = $y * $bd.Stride
        for ($x = 0; $x -lt $cropSize; $x++) {
            $dx = $x + 0.5 - $half
            $r = [Math]::Sqrt($dx * $dx + $dy * $dy)
            $idx = $rowOff + $x * 4
            $b = $bytes[$idx]
            $gr = $bytes[$idx + 1]
            $rd = $bytes[$idx + 2]
            $maxC = [Math]::Max($rd, [Math]::Max($gr, $b))

            if ($r -ge $outerRadius) {
                $bytes[$idx + 3] = 0
                continue
            }

            $edgeAlpha = 1.0
            if ($r -gt $featherStart) {
                $t = ($outerRadius - $r) / ($outerRadius - $featherStart)
                $edgeAlpha = $t * $t * (3.0 - 2.0 * $t)
            }

            # Fade near-black background outside the inner sphere smoothly to transparent
            if ($r -gt $innerSolid) {
                $zoneT = ($r - $innerSolid) / ($outerRadius - $innerSolid)
                $glowAlpha = 1.0
                if ($maxC -lt 58) {
                    $lumT = [Math]::Max(0.0, ($maxC - 6.0) / 52.0)
                    $glowAlpha = $lumT * $lumT
                }
                $alpha = $edgeAlpha * ((1.0 - $zoneT) + $zoneT * $glowAlpha)
                $bytes[$idx + 3] = [byte][Math]::Max(0, [Math]::Min(255, [int][Math]::Round($alpha * 255.0)))
            } else {
                $bytes[$idx + 3] = 255
            }
        }
    }

    [System.Runtime.InteropServices.Marshal]::Copy($bytes, 0, $bd.Scan0, $byteCount)
    $cropped.UnlockBits($bd)

    function Save-ResizedPng {
        param(
            [System.Drawing.Bitmap]$Source,
            [int]$Size,
            [string]$OutPath
        )
        $bmp = New-Object System.Drawing.Bitmap($Size, $Size, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
        $gfx = [System.Drawing.Graphics]::FromImage($bmp)
        $gfx.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
        $gfx.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::HighQuality
        $gfx.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
        $gfx.CompositingQuality = [System.Drawing.Drawing2D.CompositingQuality]::HighQuality
        $gfx.Clear([System.Drawing.Color]::Transparent)
        $gfx.DrawImage($Source, (New-Object System.Drawing.Rectangle(0, 0, $Size, $Size)))
        $gfx.Dispose()
        $bmp.Save($OutPath, [System.Drawing.Imaging.ImageFormat]::Png)
        $bmp.Dispose()
    }

    function Get-ResizedPngBytes {
        param(
            [System.Drawing.Bitmap]$Source,
            [int]$Size
        )
        $bmp = New-Object System.Drawing.Bitmap($Size, $Size, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
        $gfx = [System.Drawing.Graphics]::FromImage($bmp)
        $gfx.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
        $gfx.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::HighQuality
        $gfx.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
        $gfx.CompositingQuality = [System.Drawing.Drawing2D.CompositingQuality]::HighQuality
        $gfx.Clear([System.Drawing.Color]::Transparent)
        $gfx.DrawImage($Source, (New-Object System.Drawing.Rectangle(0, 0, $Size, $Size)))
        $gfx.Dispose()
        $ms = New-Object System.IO.MemoryStream
        $bmp.Save($ms, [System.Drawing.Imaging.ImageFormat]::Png)
        $bmp.Dispose()
        $arr = $ms.ToArray()
        $ms.Dispose()
        return ,$arr
    }

    Save-ResizedPng -Source $cropped -Size 256 -OutPath $iconPngPath
    Save-ResizedPng -Source $cropped -Size 512 -OutPath $logoPngPath

    # Build multi-resolution PNG-encoded ICO
    $sizes = @(16, 24, 32, 48, 64, 256)
    $frames = @()
    foreach ($sz in $sizes) {
        $frames += [PSCustomObject]@{
            Size = $sz
            Data = (Get-ResizedPngBytes -Source $cropped -Size $sz)
        }
    }

    $fs = [System.IO.File]::Open($icoPath, [System.IO.FileMode]::Create)
    $bw = New-Object System.IO.BinaryWriter($fs)
    try {
        # ICONDIR header (6 bytes)
        $bw.Write([uint16]0)                 # reserved
        $bw.Write([uint16]1)                 # type = ICO
        $bw.Write([uint16]$frames.Count)     # image count

        $offset = 6 + (16 * $frames.Count)
        foreach ($f in $frames) {
            $dim = if ($f.Size -ge 256) { [byte]0 } else { [byte]$f.Size }
            $bw.Write($dim)                  # width
            $bw.Write($dim)                  # height
            $bw.Write([byte]0)               # color count
            $bw.Write([byte]0)               # reserved
            $bw.Write([uint16]1)             # planes
            $bw.Write([uint16]32)            # bpp
            $bw.Write([uint32]$f.Data.Length)# bytes in res
            $bw.Write([uint32]$offset)       # image offset
            $offset += $f.Data.Length
        }

        foreach ($f in $frames) {
            $bw.Write($f.Data)
        }
    } finally {
        $bw.Dispose()
        $fs.Dispose()
    }

    $cropped.Dispose()
    Get-Item $iconPngPath, $logoPngPath, $icoPath | Select-Object Name, Length | Format-Table -AutoSize
} finally {
    $src.Dispose()
}
