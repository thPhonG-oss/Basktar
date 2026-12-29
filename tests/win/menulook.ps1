# Captures the app menu and the window list of this script's own windows, over our own backdrop.
param([string]$Ground = 'sky', [int]$Dpi = 120, [int]$Zoom = 2)
. "$PSScriptRoot\common.ps1"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$out = "$PSScriptRoot\..\..\target\look"; [void](New-Item -ItemType Directory -Force $out); $env:FRAME_LOG = 'debug'
$mouse = New-Object W+P; [void][W]::GetCursorPos([ref]$mouse)
function Pump([int]$Ms) { $sw = [Diagnostics.Stopwatch]::StartNew(); while ($sw.ElapsedMilliseconds -lt $Ms) { [Windows.Forms.Application]::DoEvents(); Start-Sleep -Milliseconds 10 } }
$b = ([Windows.Forms.Screen]::AllScreens | Where-Object { [W]::Dpi($_.Bounds.X + 5, $_.Bounds.Y + 5) -eq $Dpi } | Select-Object -First 1).Bounds
if (!$b) { "no monitor at $Dpi dpi"; exit 2 }
$s = $Dpi / 96; $forms = @()
try {
  Set-Config "hide_windows_taskbar = false`nscene = '$Ground'`npinned = [{ name = 'Files', path = 'C:\Windows\explorer.exe' }, { name = 'Terminal', path = 'shell:AppsFolder\Microsoft.WindowsTerminal_8wekyb3d8bbwe!App' }]"
  $back = New-Object Windows.Forms.Form -Property @{ Text = ''; FormBorderStyle = 'None'; StartPosition = 'Manual'; ShowInTaskbar = $false; BackgroundImageLayout = 'Stretch' }
  $back.Bounds = New-Object Drawing.Rectangle $b.X, ($b.Bottom - 420), $b.Width, 420
  $back.BackgroundImage = [Drawing.Image]::FromFile([IO.Path]::GetFullPath("$PSScriptRoot\..\..\docs\design\wallpapers\$Ground.jpg"))
  foreach ($t in 'Release notes', 'Hyprland wiki, tiling and gaps between windows', 'Inbox') { $f = New-Object Windows.Forms.Form -Property @{ Text = $t; StartPosition = 'Manual'; Left = $b.X + 200 + 480 * $forms.Count; Top = $b.Y + 100; Width = 460; Height = 200 }; $f.Show(); Pump 120; $forms += $f }
  $forms[2].WindowState = 'Minimized'; Pump 200; Click-Form $forms[0]; Pump 200; $back.Show(); Click-Form $forms[0]; Pump 200
  $p = Start-Frame; [void](Wait-Until { (Get-Log) -match 'row ' } 4000); Pump 1200
  $row = ((Get-Log) -match 'row ')[-1] -replace '.*row \d+ \S+ (\S+).*', '$1'; $k = $row.IndexOf('A'); "state $row"
  $r = [W]::Rect((Get-Bar)); $x = [int]($r.l + (116 + 54 * $k + 24) * $s); $y = $r.b - [int](28 * $s)
  foreach ($what in 'menu', 'list') {
    [W]::Go($x, $y); Pump 100; if ([W]::At($x, $y) -ne 'FrameBar') { throw 'covered' }
    if ($what -eq 'menu') { [W]::RightDown(); [W]::RightUp() } else { [W]::Down(); [W]::Up() }
    Pump 450; $h = [W]::FindWindowW('FramePopup', [NullString]::Value); $q = [W]::Rect($h)
    if ((((Get-Log) -match '(menu|windows) of ')[-1]) -notmatch 'pwsh\.exe$') { throw 'not ours' }
    [W]::Go([int](($q.l + $q.r) / 2), $q.t + [int]((13 + 38 + 19) * $s)); Pump 250   # on the second row
    [W]::Under($back.Handle, (Get-Bar)); Pump 200
    $l = [Math]::Min($q.l, $r.l) - 10; $t = $q.t - 16; $w = [Math]::Max($q.r, $r.r) + 10 - $l; $hh = $r.b - $t
    $shot = New-Object Drawing.Bitmap $w, $hh; $c = [Drawing.Graphics]::FromImage($shot); $c.CopyFromScreen($l, $t, 0, 0, $shot.Size); $c.Dispose()
    $big = New-Object Drawing.Bitmap ($w * $Zoom), ($hh * $Zoom); $c = [Drawing.Graphics]::FromImage($big); $c.InterpolationMode = 'NearestNeighbor'; $c.PixelOffsetMode = 'Half'; $c.DrawImage($shot, 0, 0, $big.Width, $big.Height); $c.Dispose()
    $big.Save("$out\$what-$Ground-$Dpi.png"); "saved $what-$Ground-$Dpi.png  $q"
    if ([W]::GetForegroundWindow() -eq $h) { [W]::Key(0x1B) }; Pump 300
  }
  Stop-Frame; [void]$p.WaitForExit(3000)
} finally { $forms + $back | Where-Object { $_ } | ForEach-Object { $_.Close() }; [void][W]::SetCursorPos($mouse.x, $mouse.y); Complete-Test }
