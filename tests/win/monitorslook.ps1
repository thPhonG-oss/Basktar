# Captures both bars on the two halves of one screen, over our own backdrop. Shows which apps are open, so the picture
# stays in target\look.
param([string]$Ground = 'sky')
. "$PSScriptRoot\common.ps1"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$out = "$PSScriptRoot\..\..\target\look"; [void](New-Item -ItemType Directory -Force $out); $env:FRAME_LOG = 'debug'; $env:FRAME_SPLIT = "$env:FRAME_HOME\split"; Set-Content $env:FRAME_SPLIT 'x'
$mouse = New-Object W+P; [void][W]::GetCursorPos([ref]$mouse)
function Pump([int]$Ms) { $sw = [Diagnostics.Stopwatch]::StartNew(); while ($sw.ElapsedMilliseconds -lt $Ms) { [Windows.Forms.Application]::DoEvents(); Start-Sleep -Milliseconds 5 } }
$b = [Windows.Forms.Screen]::PrimaryScreen.Bounds
try {
  Set-Config "hide_windows_taskbar = false`nscene = '$Ground'`npinned = [{ name = 'Files', path = 'C:\Windows\explorer.exe' }, { name = 'Terminal', path = 'shell:AppsFolder\Microsoft.WindowsTerminal_8wekyb3d8bbwe!App' }, { name = 'Notepad', path = 'shell:AppsFolder\Microsoft.WindowsNotepad_8wekyb3d8bbwe!App' }]"
  $a = New-Object Windows.Forms.Form -Property @{ Text = 'Notes'; StartPosition = 'Manual'; Left = [int]($b.Width * 0.62); Top = 100; Width = 460; Height = 200 }; $a.Show(); Pump 150; Click-Form $a; Pump 150
  $back = New-Object Windows.Forms.Form -Property @{ FormBorderStyle = 'None'; StartPosition = 'Manual'; ShowInTaskbar = $false; BackgroundImageLayout = 'Stretch' }
  $back.Bounds = New-Object Drawing.Rectangle $b.X, ($b.Bottom - 300), $b.Width, 300; $back.BackgroundImage = [Drawing.Image]::FromFile([IO.Path]::GetFullPath("$PSScriptRoot\..\..\docs\design\wallpapers\$Ground.jpg"))
  $p = Start-Frame; [void](Wait-Until { (Get-Log) -match 'bar 1: ' } 4000); Pump 900; $back.Show(); Click-Form $a; Pump 300; [W]::Under($back.Handle, (Get-Bar)); Pump 300
  $r = [W]::Rect((Get-Bar)); $shot = New-Object Drawing.Bitmap $b.Width, 130; $c = [Drawing.Graphics]::FromImage($shot); $c.CopyFromScreen($b.X, $r.b - 130, 0, 0, $shot.Size); $c.Dispose(); $shot.Save("$out\monitors-$Ground.png"); "saved, $r and $([W]::Rect([W]::FindWindowW('FrameSideBar', [NullString]::Value)))"
  Stop-Frame; [void]$p.WaitForExit(3000)
} finally { $a, $back | Where-Object { $_ } | ForEach-Object { $_.Close() }; Remove-Item Env:FRAME_SPLIT; [void][W]::SetCursorPos($mouse.x, $mouse.y); Complete-Test }
