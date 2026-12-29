# Captures the bar with one app closed, one running, one minimized and one in front, over our own backdrop.
param([string]$Ground = 'ember', [int]$Dpi = 96, [int]$Zoom = 4, [switch]$Keyboard)
. "$PSScriptRoot\common.ps1"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$out = "$PSScriptRoot\..\..\target\look"; [void](New-Item -ItemType Directory -Force $out)
$b = ([Windows.Forms.Screen]::AllScreens | Where-Object { [W]::Dpi($_.Bounds.X + 5, $_.Bounds.Y + 5) -eq $Dpi } | Select-Object -First 1).Bounds
if (!$b) { "no monitor at $Dpi dpi"; exit 2 }
$env:FRAME_LOG = 'debug'; $kids = @()
try {
  foreach ($x in 'charmap', 'dxdiag', 'osk') { if (Get-Process $x -ErrorAction SilentlyContinue) { "SKIP  $x is open"; return } }
  Set-Config "hide_windows_taskbar = false`nscene = '$Ground'`npinned = [{ name = 'Files', path = 'C:\Windows\explorer.exe.none' }, { name = 'Character Map', path = 'C:\Windows\System32\charmap.exe' }, { name = 'Notepad', path = 'C:\Windows\System32\cmd.exe' }, { name = 'Terminal', path = 'shell:AppsFolder\Microsoft.WindowsTerminal_8wekyb3d8bbwe!App' }]"
  $kids += Start-Process charmap.exe -PassThru
  $form = New-Object Windows.Forms.Form -Property @{ Text = 'x'; FormBorderStyle = 'None'; StartPosition = 'Manual'; Bounds = "$($b.X), $($b.Y), $($b.Width), $($b.Height)" ; ShowInTaskbar = $false; TopMost = $true; BackgroundImageLayout = 'Stretch' }
  $form.Bounds = New-Object Drawing.Rectangle $b.X, ($b.Bottom - 260), $b.Width, 260
  $form.BackgroundImage = [Drawing.Image]::FromFile([IO.Path]::GetFullPath("$PSScriptRoot\..\..\docs\design\wallpapers\$Ground.jpg")); $form.Show(); [Windows.Forms.Application]::DoEvents()
  $p = Start-Frame; [void](Wait-Until { (Get-Log) -match 'row ' } 4000); Start-Sleep -Milliseconds 900
  if ($Keyboard) { [W]::Hold(0x12); [W]::Key(0x42); [W]::Release(0x12); Start-Sleep -Milliseconds 200; if ([W]::GetForegroundWindow() -ne (Get-Bar)) { throw 'the bar did not get the keyboard' }; [W]::Key(0x27); Start-Sleep -Milliseconds 300 }
  "state: $(((Get-Log) -match 'row ')[-1] -replace '.*row ')"
  $r = [W]::Rect((Get-Bar)); [W]::Under($form.Handle, (Get-Bar)); [Windows.Forms.Application]::DoEvents(); Start-Sleep -Milliseconds 150
  $shot = New-Object Drawing.Bitmap ($r.w + 28), ($r.h + 14); $c = [Drawing.Graphics]::FromImage($shot); $c.CopyFromScreen($r.l - 14, $r.t - 14, 0, 0, $shot.Size); $c.Dispose()
  $big = New-Object Drawing.Bitmap ($shot.Width * $Zoom), ($shot.Height * $Zoom); $c = [Drawing.Graphics]::FromImage($big); $c.InterpolationMode = 'NearestNeighbor'; $c.PixelOffsetMode = 'Half'; $c.DrawImage($shot, 0, 0, $big.Width, $big.Height); $c.Dispose()
  $big.Save("$out\lights-$Ground-$Dpi.png"); "saved lights-$Ground-$Dpi.png"
  Stop-Frame; [void]$p.WaitForExit(3000)
} finally { if ($form) { $form.Close() }; $kids | ForEach-Object { if (!$_.HasExited) { Stop-Process -Id $_.Id } }; Complete-Test }
