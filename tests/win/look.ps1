# Draws the bar over our own backdrop, captures only that part of the screen, and saves it enlarged.
# look.ps1 -Grounds ember,sky,#151416 -Dpi 96 -Size auto   ->  target\look\<ground>-<dpi>-<size>.png
param([string]$Grounds = 'ember,sky,#151416', [int]$Dpi = 96, [string]$Size = 'auto', [int]$Zoom = 4, [string]$Extra = '', [int]$HoverKey = -1, [switch]$Click, [string]$Tag = '')
. "$PSScriptRoot\common.ps1"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$out = "$PSScriptRoot\..\..\target\look"; [void](New-Item -ItemType Directory -Force $out)
$screen = [Windows.Forms.Screen]::AllScreens | Where-Object { [W]::Dpi($_.Bounds.X + 5, $_.Bounds.Y + 5) -eq $Dpi } | Select-Object -First 1
if (!$screen) { "no monitor at $Dpi dpi"; exit 2 }
$b = $screen.Bounds
$mouse = New-Object W+P; [void][W]::GetCursorPos([ref]$mouse)
$form = New-Object Windows.Forms.Form -Property @{ FormBorderStyle = 'None'; ShowInTaskbar = $false; TopMost = $true; StartPosition = 'Manual'; Bounds = $b; BackgroundImageLayout = 'Stretch' }
try {
  Set-Config "hide_windows_taskbar = false`n"
  $p = Start-Frame; [void](Wait-Until { (Get-Log) -match 'visible_ms' } 3000); Stop-Frame; [void]$p.WaitForExit(3000)
  $id = Get-Log | ForEach-Object { if ($_ -match "monitor (\S+) \S+ at $($b.X),$($b.Y) ") { $matches[1] } } | Select-Object -First 1
  Set-Config "hide_windows_taskbar = false`nmonitor = '$id'`nsize = '$Size'`n$Extra"
  foreach ($g in $Grounds -split ',') {
    if ($g[0] -eq '#') { $form.BackgroundImage = $null; $form.BackColor = [Drawing.ColorTranslator]::FromHtml($g) }
    else { $form.BackgroundImage = [Drawing.Image]::FromFile([IO.Path]::GetFullPath("$PSScriptRoot\..\..\docs\design\wallpapers\$g.jpg")) }
    $form.Show(); $form.Refresh(); [Windows.Forms.Application]::DoEvents()
    Remove-Item "$env:FRAME_HOME\frame.log" -ErrorAction SilentlyContinue
    $p = Start-Frame; [void](Wait-Until { (Get-Log) -match 'visible_ms' } 3000)
    [void](Wait-Until { (Get-Log) -match 'icons_ms' } 1500)
    $r = [W]::Rect((Get-Bar))
    if ($HoverKey -ge 0) { $k = $Dpi / 96; [W]::Go([int]($r.l + (170 + 54 * $HoverKey + 24) * $k), $r.b - [int](28 * $k)); Start-Sleep -Milliseconds 300; if ($Click -and [W]::At([int]($r.l + (170 + 54 * $HoverKey + 24) * $k), $r.b - [int](28 * $k)) -eq 'FrameBar') { [W]::Down(); [W]::Up(); Start-Sleep -Milliseconds 200 } }
    # Reserving space makes Windows rearrange other windows, so put the backdrop back directly under the bar.
    [W]::Under($form.Handle, (Get-Bar)); [Windows.Forms.Application]::DoEvents(); Start-Sleep -Milliseconds 120
    $strange = foreach ($x in ($r.l - 10), $r.l, (($r.l + $r.r) / 2), $r.r, ($r.r + 10)) { foreach ($y in ($r.t - 12), ($r.t - 3)) { $at = [W]::At([int]$x, $y); if ($at -notlike 'WindowsForms*' -and $at -ne 'FrameBar') { $at } } }
    if ($strange) { Check "only our own windows in the picture of $g" $false ($strange -join ' '); Stop-Frame; [void]$p.WaitForExit(3000); continue }
    $pad = 14; $w = $r.w + 2 * $pad; $h = $r.h + $pad
    $shot = New-Object Drawing.Bitmap $w, $h; $c = [Drawing.Graphics]::FromImage($shot)
    $c.CopyFromScreen($r.l - $pad, $r.t - $pad, 0, 0, $shot.Size); $c.Dispose()
    $big = New-Object Drawing.Bitmap ($w * $Zoom), ($h * $Zoom); $c = [Drawing.Graphics]::FromImage($big)
    $c.InterpolationMode = 'NearestNeighbor'; $c.PixelOffsetMode = 'Half'; $c.DrawImage($shot, 0, 0, $big.Width, $big.Height); $c.Dispose()
    $name = "$($g -replace '#', '')-$Dpi-$Size$Tag.png"; $big.Save("$out\$name"); "saved $name  bar $r"
    Stop-Frame; [void]$p.WaitForExit(3000)
  }
} finally { $form.Close(); [void][W]::SetCursorPos($mouse.x, $mouse.y); Complete-Test }
