# The name of an app: after a rest, at once on the next key, and never in the way.
. "$PSScriptRoot\common.ps1" @args
$mouse = New-Object W+P; [void][W]::GetCursorPos([ref]$mouse)
function Tip { [W]::FindWindowW('FrameTip', [NullString]::Value) }
function Shows { [W]::IsWindowVisible((Tip)) }
function Key-At([int]$k) { $r = [W]::Rect((Get-Bar)); $s = [W]::Dpi($r.l + 50, $r.t) / 96; @([int]($r.l + (116 + 54 * $k + 24) * $s), ($r.b - [int](28 * $s))) }
function Go-Key([int]$k) { $x, $y = Key-At $k; [W]::Go($x, $y); if ([W]::At($x, $y) -ne 'FrameBar') { throw 'the bar is not under the mouse' } }
try {
  Set-Config "hide_windows_taskbar = false`npinned = [{ name = 'One', path = 'C:\nowhere\1.exe' }, { name = 'A much longer name', path = 'C:\nowhere\2.exe' }, { name = 'Three', path = 'C:\nowhere\3.exe' }]"
  [W]::Go(400, 300); $front = [W]::GetForegroundWindow()
  $p = Start-Frame; [void](Wait-Until { (Get-Log) -match 'visible_ms' } 3000); Start-Sleep -Milliseconds 900
  Go-Key 0; Start-Sleep -Milliseconds 250; Check 'not at once' (!(Shows))
  Check 'after a rest' (Wait-Until { Shows } 500); Start-Sleep -Milliseconds 150
  $r = [W]::Rect((Tip)); $bar = [W]::Rect((Get-Bar)); $x, $y = Key-At 0; $s = [W]::Dpi($bar.l + 50, $bar.t) / 96
  Check 'above the bar, over its key' ($r.b -le $bar.t -and $r.b -ge $bar.t - 12 * $s -and [Math]::Abs(($r.l + $r.r) / 2 - $x) -le 1) "$r"
  Go-Key 1; Check 'at once on the next key' (Wait-Until { (Shows) -and [W]::Rect((Tip)).w -gt $r.w } 120) "$([W]::Rect((Tip)))"
  [W]::Down(); Start-Sleep -Milliseconds 120; Check 'a press takes it away' (!(Shows)); [W]::Go($x, $y - 300); [W]::Up()
  Go-Key 2; Start-Sleep -Milliseconds 650; $was = Shows; [W]::Go($x, $y - 300); Check 'leaving takes it away' ($was -and (Wait-Until { !(Shows) } 200))
  Go-Key 0; [W]::RightDown(); [W]::RightUp(); Start-Sleep -Milliseconds 700
  Check 'not while a menu is open' (!(Shows) -and [W]::IsWindowVisible([W]::FindWindowW('FramePopup', [NullString]::Value)))
  if ([W]::GetForegroundWindow() -eq [W]::FindWindowW('FramePopup', [NullString]::Value)) { [W]::Key(0x1B) }; Start-Sleep -Milliseconds 200
  Check 'the focus never moved for it' ([W]::GetForegroundWindow() -eq $front)
  Stop-Frame; [void]$p.WaitForExit(3000)
} finally { [void][W]::SetCursorPos($mouse.x, $mouse.y); Complete-Test }
