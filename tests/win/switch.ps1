# Real clicks on one key: start, minimize, restore, bring forward, and a double click. Then an app that hangs.
. "$PSScriptRoot\common.ps1" @args
Add-Type -AssemblyName System.Windows.Forms
$env:FRAME_LOG = 'debug'
$mouse = New-Object W+P; [void][W]::GetCursorPos([ref]$mouse)
$before = @(Get-Process charmap -ErrorAction SilentlyContinue | ForEach-Object Id)
function New-Charmap { @(Get-Process charmap -ErrorAction SilentlyContinue | Where-Object { $before -notcontains $_.Id }) }
function Map { [W]::FindWindowW([NullString]::Value, 'Character Map') }
function In-Front { (Map) -ne [IntPtr]::Zero -and [W]::GetForegroundWindow() -eq (Map) }
function Click-Key([int]$k, [int]$Times = 1) {
  $r = [W]::Rect((Get-Bar)); $s = [W]::Dpi($r.l + 50, $r.t) / 96; $x = [int]($r.l + (116 + 54 * $k + 24) * $s); $y = $r.b - [int](28 * $s)
  [W]::Go($x, $y); Start-Sleep -Milliseconds 80
  if ([W]::At($x, $y) -ne 'FrameBar') { throw 'the bar is not under the mouse' }
  foreach ($i in 1..$Times) { [W]::Down(); [W]::Up(); Start-Sleep -Milliseconds 60 }
}
try {
  if ($before.Count) { 'SKIP  Character Map is already open'; return }
  Set-Config "hide_windows_taskbar = false`npinned = [{ name = 'Character Map', path = 'C:\Windows\System32\charmap.exe' }, { name = 'Hang', path = 'C:\nowhere\hang.exe' }]"
  $p = Start-Frame; [void](Wait-Until { (Get-Log) -match 'row ' } 4000); Start-Sleep -Milliseconds 700
  Click-Key 0; Check 'a click starts it in front' (Wait-Until { In-Front } 5000)
  Start-Sleep -Milliseconds 600; Click-Key 0; Check 'a click on the app in front minimizes it' (Wait-Until { [W]::IsIconic((Map)) } 1500)
  Start-Sleep -Milliseconds 600; Click-Key 0; Check 'a click brings it back' (Wait-Until { (In-Front) -and ![W]::IsIconic((Map)) } 1500)
  $f = New-Object Windows.Forms.Form -Property @{ Text = 'other'; StartPosition = 'Manual'; Left = 1100; Top = 100 }; $f.Show(); [Windows.Forms.Application]::DoEvents()
  [W]::Go(1200, 112); [W]::Down(); [W]::Up(); foreach ($i in 1..40) { [Windows.Forms.Application]::DoEvents(); Start-Sleep -Milliseconds 10 }
  $behind = !(In-Front)
  Click-Key 0; $ok = Wait-Until { [Windows.Forms.Application]::DoEvents(); In-Front } 1500
  Check 'a click brings it forward from behind another window' ($ok -and $behind) "was behind: $behind, front now: $([W]::Class([W]::GetForegroundWindow())), $(((Get-Log) -match 'row ')[-1] -replace '.*row ')"
  $f.Close(); New-Charmap | Stop-Process; Start-Sleep -Milliseconds 700
  Click-Key 0 2; Check 'a double click starts one, in front' ((Wait-Until { In-Front } 5000) -and (New-Charmap).Count -eq 1) "$((New-Charmap).Count) started"
  Start-Sleep -Milliseconds 500; Check 'and does not minimize it' (![W]::IsIconic((Map)))

  # Freeze it, as a hung app would be. The bar must still answer.
  [W]::Suspend((New-Charmap)[0].Id); Start-Sleep -Milliseconds 300
  Click-Key 0; Start-Sleep -Milliseconds 100
  $r = [W]::Rect((Get-Bar)); $s = [W]::Dpi($r.l + 50, $r.t) / 96; $dc = [W]::GetDC([IntPtr]::Zero); $px = [int]($r.l + (170 + 5) * $s); $y = $r.b - [int](28 * $s)
  $was = [W]::GetPixel($dc, $px, $y); $sw = [Diagnostics.Stopwatch]::StartNew(); [W]::Go([int]($r.l + 194 * $s), $y)
  while ([W]::GetPixel($dc, $px, $y) -eq $was -and $sw.ElapsedMilliseconds -lt 1500) { }
  Check 'a hung app does not hold up the bar' ($sw.ElapsedMilliseconds -lt 150) "$($sw.ElapsedMilliseconds) ms"
  [W]::Resume((New-Charmap)[0].Id)
  Stop-Frame; [void]$p.WaitForExit(3000)
} finally { New-Charmap | Stop-Process -Force; [void][W]::SetCursorPos($mouse.x, $mouse.y); Complete-Test }
