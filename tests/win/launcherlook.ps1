# Captures the launcher over our own backdrop: opening, resting, with a search, and with nothing found.
# The pictures show installed apps, so they stay in target\look.
param([string]$Ground = 'sky', [int]$Dpi = 120)
. "$PSScriptRoot\common.ps1"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$out = "$PSScriptRoot\..\..\target\look"; [void](New-Item -ItemType Directory -Force $out); $env:FRAME_LOG = 'debug'
$mouse = New-Object W+P; [void][W]::GetCursorPos([ref]$mouse)
function Pump([int]$Ms) { $sw = [Diagnostics.Stopwatch]::StartNew(); while ($sw.ElapsedMilliseconds -lt $Ms) { [Windows.Forms.Application]::DoEvents(); Start-Sleep -Milliseconds 5 } }
function Launcher { [W]::FindWindowW('FrameLauncher', [NullString]::Value) }
function Enter-Text([string]$Text) { foreach ($c in $Text.ToUpper().ToCharArray()) { if ([W]::GetForegroundWindow() -ne (Launcher)) { throw 'the launcher does not have the keyboard' }; [W]::Key([byte]$c); Start-Sleep -Milliseconds 12 }; Pump 700 }
function Get-Shot { $shot = New-Object Drawing.Bitmap $area.Width, $area.Height; $c = [Drawing.Graphics]::FromImage($shot); $c.CopyFromScreen($area.X, $area.Y, 0, 0, $shot.Size); $c.Dispose(); $shot }
$b = ([Windows.Forms.Screen]::AllScreens | Where-Object { [W]::Dpi($_.Bounds.X + 5, $_.Bounds.Y + 5) -eq $Dpi } | Select-Object -First 1).Bounds
if (!$b) { "no monitor at $Dpi dpi"; exit 2 }
$s = $Dpi / 96; $area = $null
try {
  Set-Config "hide_windows_taskbar = false`nscene = '$Ground'`npinned = [{ name = 'Files', path = 'C:\Windows\explorer.exe' }, { name = 'Terminal', path = 'shell:AppsFolder\Microsoft.WindowsTerminal_8wekyb3d8bbwe!App' }]"
  $back = New-Object Windows.Forms.Form -Property @{ FormBorderStyle = 'None'; StartPosition = 'Manual'; ShowInTaskbar = $false; BackgroundImageLayout = 'Stretch' }
  $back.Bounds = New-Object Drawing.Rectangle $b.X, ($b.Bottom - 560), $b.Width, 560
  $back.BackgroundImage = [Drawing.Image]::FromFile([IO.Path]::GetFullPath("$PSScriptRoot\..\..\docs\design\wallpapers\$Ground.jpg"))
  $p = Start-Frame; [void](Wait-Until { (Get-Log) -match 'row ' } 4000); Pump 900; $back.Show(); Pump 300; [W]::Under($back.Handle, (Get-Bar)); Pump 200
  $r = [W]::Rect((Get-Bar)); $area = New-Object Drawing.Rectangle ([int]($b.X + $b.Width / 2 - 380 * $s)), ($r.b - [int](390 * $s)), ([int](760 * $s)), ([int](390 * $s)); $x = [int]($r.l + 140 * $s); $y = $r.b - [int](28 * $s); [W]::Go($x, $y); Pump 150
  if ([W]::At($x, $y) -ne 'FrameBar') { throw 'covered' }
  $frames = @(); $at = @(); [W]::Down(); [W]::Up(); $sw = [Diagnostics.Stopwatch]::StartNew(); while ($sw.ElapsedMilliseconds -lt 420) { $at += $sw.ElapsedMilliseconds; $frames += Get-Shot }
  Pump 1500; $rest = Get-Shot
  $pick = @(0..3 | ForEach-Object { [int]($_ * ($frames.Count - 1) / 4) }); $w = [int]($area.Width / 2); $h = [int]($area.Height / 2)
  $sheet = New-Object Drawing.Bitmap ($w * 2), ($h * 2); $c = [Drawing.Graphics]::FromImage($sheet); 0..3 | ForEach-Object { $c.DrawImage($frames[$pick[$_]], ($_ % 2) * $w, [Math]::Floor($_ / 2) * $h, $w, $h) }; $c.Dispose()
  $sheet.Save("$out\launcher-opening-$Ground-$Dpi.png"); "$($frames.Count) frames, shown at $(($pick | ForEach-Object { $at[$_] }) -join ', ') ms"
  $rest.Save("$out\launcher-$Ground-$Dpi.png")
  Enter-Text 'no'; [W]::Key(0x27); Pump 200; (Get-Shot).Save("$out\launcher-search-$Ground-$Dpi.png")
  Enter-Text 'zzqx'; (Get-Shot).Save("$out\launcher-none-$Ground-$Dpi.png")
  Stop-Frame; [void]$p.WaitForExit(3000)
} finally { if ($back) { $back.Close() }; [void][W]::SetCursorPos($mouse.x, $mouse.y); Complete-Test }
