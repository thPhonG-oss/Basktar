# Real mouse input: hovering and pressing steal nothing, one click starts one app in front, a missing app stays quiet.
. "$PSScriptRoot\common.ps1" @args
$pins = "hide_windows_taskbar = false`npinned = [{ name = 'Character Map', path = 'C:\Windows\System32\charmap.exe' }, { name = 'Gone', path = 'C:\nowhere\gone.exe' }]"
$mouse = New-Object W+P; [void][W]::GetCursorPos([ref]$mouse)
$before = @(Get-Process charmap -ErrorAction SilentlyContinue | ForEach-Object Id)
function New-Charmap { @(Get-Process charmap -ErrorAction SilentlyContinue | Where-Object { $before -notcontains $_.Id }) }
# Never clicks unless our bar is under the mouse.
function Go-Key([int]$k) {
  $r = [W]::Rect((Get-Bar)); $s = [W]::Dpi($r.l + 50, $r.t) / 96
  $x = [int]($r.l + (170 + 54 * $k + 24) * $s); $y = $r.b - [int](28 * $s)
  [W]::Go($x, $y); Start-Sleep -Milliseconds 120
  if ([W]::At($x, $y) -ne 'FrameBar') { throw 'the bar is not under the mouse' }
}
try {
  Set-Config $pins
  $p = Start-Frame; [void](Wait-Until { (Get-Log) -match 'visible_ms' } 3000)
  $front = [W]::GetForegroundWindow()
  Go-Key 0
  Check 'hovering does not take focus' ([W]::GetForegroundWindow() -eq $front)
  [W]::Down(); Start-Sleep -Milliseconds 150
  Check 'pressing starts nothing and does not take focus' (([W]::GetForegroundWindow() -eq $front) -and !(New-Charmap))
  Go-Key 1; [W]::Up(); Start-Sleep -Milliseconds 400
  Check 'letting go elsewhere starts nothing' (!(New-Charmap) -and !((Get-Log) -match 'launch'))
  Go-Key 1; [W]::Down(); [W]::Up()
  Check 'a missing app is logged' (Wait-Until { (Get-Log) -match 'gone.exe did not launch' } 3000)
  Check 'without a dialog' ([W]::GetForegroundWindow() -eq $front)
  Go-Key 0; [W]::Down(); [W]::Up()
  [void](Wait-Until { (New-Charmap).Count -ge 1 -and (New-Charmap)[0].MainWindowHandle -ne 0 } 5000)
  Check 'a clicked app comes to the front' (Wait-Until { [W]::GetForegroundWindow() -eq (New-Charmap)[0].MainWindowHandle } 1000)
  New-Charmap | Stop-Process; Start-Sleep -Milliseconds 500
  # After a double click the app opens behind: Windows ties the right to come forward to the last click. Phase 2 fixes that.
  Go-Key 0; [W]::Down(); [W]::Up(); Start-Sleep -Milliseconds 60; [W]::Down(); [W]::Up()
  $ok = Wait-Until { (New-Charmap).Count -ge 1 -and (New-Charmap)[0].MainWindowHandle -ne 0 } 5000
  Start-Sleep -Milliseconds 600
  Check 'a double click starts one app' ($ok -and (New-Charmap).Count -eq 1) "$((New-Charmap).Count) started"
  Stop-Frame; [void]$p.WaitForExit(3000)
} finally { [W]::Up(); New-Charmap | Stop-Process; [void][W]::SetCursorPos($mouse.x, $mouse.y); Complete-Test }
