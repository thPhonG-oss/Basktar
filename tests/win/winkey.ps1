# The way back to the normal desktop: the Windows key brings the taskbar up over Frame, and Frame returns after it.
# Opens and closes Start once. Also pretends to Frame alone that Explorer has restarted.
. "$PSScriptRoot\common.ps1" @args
$first = [W]::TaskbarState()
$b = @{ Bottom = [W]::Rect([W]::FindWindowW('Shell_TrayWnd', [NullString]::Value)).b }
function Tray { [W]::Rect([W]::FindWindowW('Shell_TrayWnd', [NullString]::Value)) }
function Tray-Hidden { (Tray).t -ge $b.Bottom - 4 }
function Over-Key { $r = [W]::Rect((Get-Bar)); [W]::At([int](($r.l + $r.r) / 2), $r.b - 20) }
try {
  if ($first -band 1) { 'SKIP  the Windows taskbar already hides itself'; return }
  Set-Config "hide_windows_taskbar = true`n"
  $p = Start-Frame
  Check 'the taskbar hides' (Wait-Until { Tray-Hidden } 12000)
  Check 'Frame is on top' ((Over-Key) -eq 'FrameBar')
  [W]::Key(0x5B)
  Check 'the Windows key brings the taskbar up' (Wait-Until { !(Tray-Hidden) } 3000) "$(Tray)"
  Start-Sleep -Milliseconds 500; "INFO  while it is up, the middle of the bar shows $(Over-Key)"
  [W]::Key(0x1B)
  Check 'it goes down again' (Wait-Until { Tray-Hidden } 6000)
  Check 'and Frame is back on top' (Wait-Until { (Over-Key) -eq 'FrameBar' } 1500) (Over-Key)
  [void][W]::SendMessageW((Get-Bar), [W]::RegisterWindowMessageW('TaskbarCreated'), [IntPtr]0, [IntPtr]0)
  Start-Sleep -Milliseconds 1500
  Check 'survives an Explorer restart notice' ((Get-Log) -match 'shell has restarted' -and !$p.HasExited -and (Over-Key) -eq 'FrameBar')
  $h = [W]::Rect((Get-Bar)); Check 'and still holds its space' ([W]::Work(5, 5).b -lt $b.Bottom - 40 -and $h.b -eq $b.Bottom) "work $([W]::Work(5, 5))"
  Stop-Frame; [void]$p.WaitForExit(6000)
} finally {
  foreach ($q in $script:Started) { if (!$q.HasExited) { Stop-Process -Id $q.Id -Force } }
  if ([W]::TaskbarState() -ne $first) { [W]::SetTaskbarState($first) }
  "INFO  taskbar setting $first -> $([W]::TaskbarState())"; Complete-Test
}
