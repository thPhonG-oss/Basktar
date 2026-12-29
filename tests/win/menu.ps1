# Real clicks and keys in the app menu and the window list. The windows belong to this script, so their app is not pinned.
. "$PSScriptRoot\common.ps1" @args
Add-Type -AssemblyName System.Windows.Forms
$env:FRAME_LOG = 'debug'
$mouse = New-Object W+P; [void][W]::GetCursorPos([ref]$mouse)
function Pump([int]$Ms) { $sw = [Diagnostics.Stopwatch]::StartNew(); while ($sw.ElapsedMilliseconds -lt $Ms) { [Windows.Forms.Application]::DoEvents(); Start-Sleep -Milliseconds 10 } }
function Popup { [W]::FindWindowW('FramePopup', [NullString]::Value) }
function Is-Open { [W]::IsWindowVisible((Popup)) }
function Row { $l = (Get-Log) -match 'row (\d+) (\S+) (\S+)' | Select-Object -Last 1; if ($l -match 'row (\d+) (\S+) (\S+)') { @{ n = [int]$matches[1]; lights = $matches[3] } } else { @{ n = 0; lights = '' } } }
function New-Form([string]$Text, [int]$Left) { $f = New-Object Windows.Forms.Form -Property @{ Text = $Text; StartPosition = 'Manual'; Left = $Left; Top = 100; Width = 460; Height = 200 }; $f.Show(); $f.WindowState = 'Normal'; Pump 150; $f }
function Go-Key([int]$k) {
  $r = [W]::Rect((Get-Bar)); $s = [W]::Dpi($r.l + 50, $r.t) / 96; $x = [int]($r.l + (116 + 54 * $k + 24) * $s); $y = $r.b - [int](28 * $s)
  [W]::Go($x, $y); Pump 80; if ([W]::At($x, $y) -ne 'FrameBar') { throw 'the bar is not under the mouse' }
}
function Click-Key([int]$k) { Go-Key $k; [W]::Down(); [W]::Up(); Pump 450 }
function Right-Key([int]$k) { Go-Key $k; [W]::RightDown(); [W]::RightUp(); Pump 450 }
# Keys go only to a menu of ours. Commands such as Close must never reach another app of the person at this PC.
function Press([byte]$Key) {
  if ([W]::GetForegroundWindow() -ne (Popup)) { throw 'the menu does not have the focus' }
  $of = (Get-Log) -match '(menu|windows) of ' | Select-Object -Last 1
  if ($Key -ne $esc -and $of -notmatch 'pwsh\.exe$') { throw "this menu is not ours: $of" }
  [W]::Key($Key); Pump 120 }
$down = 0x28; $enter = 0x0D; $esc = 0x1B; $del = 0x2E
try {
  Set-Config "# mine`nhide_windows_taskbar = false`npinned = [{ name = 'Character Map', path = 'C:\Windows\System32\charmap.exe' }]`n"
  $a = New-Form 'secret one' 900; Click-Form $a; Pump 200
  $p = Start-Frame; [void](Wait-Until { (Get-Log) -match 'row ' } 4000); Pump 900
  if ([W]::GetForegroundWindow() -ne $a.Handle) { throw 'our window is not in front' }
  $ours = (Row).lights.IndexOf('A')
  Check 'our window is on the bar and in front' ($ours -ge 1) (Row).lights

  Right-Key $ours; Check 'a right click opens the menu, with the focus' ((Is-Open) -and [W]::GetForegroundWindow() -eq (Popup)) "$([W]::Rect((Popup)))"
  Check 'the ring stays on the app' ((Row).lights[$ours] -ceq 'A') (Row).lights
  Press $esc; Check 'Esc closes it and gives the focus back' (!(Is-Open) -and [W]::GetForegroundWindow() -eq $a.Handle)
  Right-Key $ours; Right-Key $ours; Check 'a second right click closes it' (!(Is-Open))
  Right-Key $ours; Click-Form $a; Pump 300; Check 'a click elsewhere closes it' (!(Is-Open) -and [W]::GetForegroundWindow() -eq $a.Handle)
  Right-Key $ours; Right-Key 0; Check 'a right click on another key moves on to that one' (Is-Open); Press $esc

  $n = (Row).n; Right-Key $ours; Press $down; Press $down; Press $enter; Pump 500
  $file = Get-Content "$env:FRAME_HOME\config.toml" -Raw
  Check 'Pin adds it to the settings and keeps the comment' ($file -match '# mine' -and $file -match 'pwsh' -and (Row).n -eq $n) (($file -split "`n" | Select-String 'name' ) -join ' ')
  Check 'its key moves behind the pins' ((Row).lights.IndexOf('A') -eq 1) (Row).lights
  Right-Key 1; Press $down; Press $down; Press $enter; Pump 500
  Check 'Unpin takes it out again' ((Get-Content "$env:FRAME_HOME\config.toml" -Raw) -notmatch 'pwsh')

  $b = New-Form 'secret two' 700; $c = New-Form 'secret three' 200; Click-Form $c; Pump 500; if ([W]::GetForegroundWindow() -ne $c.Handle) { throw 'our window is not in front' }; $ours = (Row).lights.IndexOf('A')
  Click-Key $ours; Check 'a click lists several windows' (Is-Open) "$([W]::Rect((Popup)))"
  Click-Key $ours; Check 'a second click closes the list' (!(Is-Open))
  Click-Key $ours; Press $down; Press $down; Press $enter; Pump 300
  Check 'choosing brings that window forward' (!(Is-Open) -and [W]::GetForegroundWindow() -in $a.Handle, $b.Handle)
  Click-Key $ours; $tall = [W]::Rect((Popup)).h; $c.Close(); Pump 400
  Check 'a window that closes leaves the list' ((Is-Open) -and [W]::Rect((Popup)).h -lt $tall) "$tall -> $([W]::Rect((Popup)).h)"
  Press $down; Press $del; Pump 400; $left = @($a, $b | Where-Object { !$_.IsDisposed -and $_.Visible }).Count
  Check 'Delete closes the chosen one' ($left -eq 1) "$left left"; if (Is-Open) { Press $esc }
  Right-Key $ours; Press $down; Press $down; Press $down; Press $enter; Pump 900
  Check 'Close window closes the last, and its key goes' (!(@($a, $b | Where-Object { !$_.IsDisposed -and $_.Visible }).Count) -and (Row).n -lt $n) "$((Row).n) of $n"
  Check 'no title was logged' (!((Get-Log) -match 'secret'))
  Stop-Frame; [void]$p.WaitForExit(3000)
} finally { [void][W]::SetCursorPos($mouse.x, $mouse.y); Complete-Test }
