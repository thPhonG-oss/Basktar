# Frame and the Windows taskbar on one edge. Always puts the taskbar setting back.
. "$PSScriptRoot\common.ps1" @args
$mouse = New-Object W+P; [void][W]::GetCursorPos([ref]$mouse)
$first = [W]::TaskbarState()
Add-Type -AssemblyName System.Windows.Forms
$b = ([Windows.Forms.Screen]::AllScreens | Sort-Object { $_.Primary } | Select-Object -First 1).Bounds   # not the primary, if there is another
$s = [W]::Dpi($b.X + 5, $b.Y + 5) / 96; $edge = $b.Bottom - 1
$class = if ($b.X -eq 0 -and $b.Y -eq 0) { 'Shell_TrayWnd' } else { 'Shell_SecondaryTrayWnd' }
function Tray { [W]::Rect([W]::FindWindowW($class, [NullString]::Value)) }
function Tray-Hidden { (Tray).t -ge $b.Bottom - 4 }
function Run-Frame { Remove-Item "$env:FRAME_HOME\frame.log" -ErrorAction SilentlyContinue; $q = Start-Frame; [void](Wait-Until { (Get-Log) -match 'visible_ms' } 3000); $q }
function Quit-Frame($q) { Stop-Frame; [void]$q.WaitForExit(6000) }
try {
  if ($first -band 1) { "SKIP  the Windows taskbar already hides itself"; return }
  Set-Config "hide_windows_taskbar = false`n"; $p = Run-Frame
  $id = Get-Log | ForEach-Object { if ($_ -match "monitor (\S+) \S+ at $($b.X),$($b.Y) ") { $matches[1] } } | Select-Object -First 1
  $off = "hide_windows_taskbar = false`nmonitor = '$id'`n"; $on = "hide_windows_taskbar = true`nmonitor = '$id'`n"
  Quit-Frame $p; Set-Config $off; $p = Run-Frame; Start-Sleep -Milliseconds 700
  Check 'when kept, the setting is untouched' ([W]::TaskbarState() -eq $first)
  Check 'and Frame sits above the taskbar' ([W]::Rect((Get-Bar)).b -eq (Tray).t) "bar $([W]::Rect((Get-Bar))), taskbar $(Tray)"
  Quit-Frame $p

  Set-Config $on; $p = Run-Frame
  Check 'the bar takes the real edge at once' ([W]::Rect((Get-Bar)).b -eq $b.Bottom)
  Check 'the taskbar is told to hide' (Wait-Until { [W]::TaskbarState() -band 1 } 5000)
  Check 'and does' (Wait-Until { Tray-Hidden } 9000) "$(Tray)"
  $want = $b.Bottom - [int][Math]::Round(56 * $s, [MidpointRounding]::AwayFromZero)
  Check 'maximized windows stop at the bar' (Wait-Until { [W]::Work($b.X + 5, $b.Y + 5).b -eq $want } 2000) "$([W]::Work($b.X + 5, $b.Y + 5))"
  foreach ($x in ($b.X + 200), ($b.X + [int]($b.Width / 2))) {
    [W]::Go($x, $edge); Start-Sleep -Milliseconds 1300
    Check "the mouse on the edge at $x wakes nothing" (Tray-Hidden) "taskbar $(Tray), under the mouse $([W]::At($x, $edge))"
  }
  [W]::Go($b.X + 300, $b.Y + 300)
  Quit-Frame $p
  Check 'quitting puts the setting back' ([W]::TaskbarState() -eq $first)

  $p = Run-Frame; [void](Wait-Until { [W]::TaskbarState() -band 1 } 5000); Stop-Process -Id $p.Id -Force; Start-Sleep -Milliseconds 300
  Check 'after a kill the taskbar still hides itself' ([W]::TaskbarState() -band 1)
  $p = Run-Frame; Start-Sleep -Milliseconds 300; Quit-Frame $p
  Check 'the next run knows the first setting' ([W]::TaskbarState() -eq $first)

  $p = Run-Frame; [void](Wait-Until { [W]::TaskbarState() -band 1 } 5000)
  [void][W]::SendMessageW((Get-Bar), 0x16, [IntPtr]1, [IntPtr]0)   # WM_ENDSESSION
  Check 'signing out puts the setting back' ([W]::TaskbarState() -eq $first)
  Quit-Frame $p
} finally {
  foreach ($q in $script:Started) { if (!$q.HasExited) { Stop-Process -Id $q.Id -Force } }
  if ([W]::TaskbarState() -ne $first) { [W]::SetTaskbarState($first) }
  [void][W]::SetCursorPos($mouse.x, $mouse.y); "INFO  taskbar setting $first -> $([W]::TaskbarState())"; Complete-Test
}
