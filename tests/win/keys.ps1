# The bar with the keyboard alone. Uses two windows of its own and Character Map.
. "$PSScriptRoot\common.ps1" @args
Add-Type -AssemblyName System.Windows.Forms
$env:FRAME_LOG = 'debug'; $mouse = New-Object W+P; [void][W]::GetCursorPos([ref]$mouse)
function Pump([int]$Ms) { $sw = [Diagnostics.Stopwatch]::StartNew(); while ($sw.ElapsedMilliseconds -lt $Ms) { [Windows.Forms.Application]::DoEvents(); Start-Sleep -Milliseconds 10 } }
function Popup { [W]::FindWindowW('FramePopup', [NullString]::Value) }
function Map { [W]::FindWindowW([NullString]::Value, 'Character Map') }
function Focus { $l = (Get-Log) -match 'keyboard on (\S+)' | Select-Object -Last 1; $l -replace '.*keyboard on (\S+).*', '$1' }
function Bar-Has { [W]::GetForegroundWindow() -eq (Get-Bar) }
# Keys go to our own windows only: the bar, its menu, or the test window.
function Press([byte]$Key, [byte]$With = 0) {
  if ([W]::GetForegroundWindow() -notin (Get-Bar), (Popup), $a.Handle) { throw 'another app has the keyboard' }
  if ($With) { [W]::Hold($With) }; [W]::Key($Key); if ($With) { [W]::Release($With) }; Pump 160
}
$alt = 0x12; $shift = 0x10; $b_ = 0x42; $left = 0x25; $right = 0x27; $up = 0x26; $down = 0x28; $home_ = 0x24; $enter = 0x0D; $esc = 0x1B; $f10 = 0x79
try {
  if (Get-Process charmap -ErrorAction SilentlyContinue) { 'SKIP  Character Map is already open'; return }
  $a = New-Object Windows.Forms.Form -Property @{ Text = 'secret one'; StartPosition = 'Manual'; Left = 900; Top = 100; Width = 460; Height = 200 }
  $box = New-Object Windows.Forms.TextBox -Property @{ Dock = 'Bottom' }; $a.Controls.Add($box); $a.Show(); $a.WindowState = 'Normal'; Pump 150; Click-Form $a; Pump 200
  Set-Config "hide_windows_taskbar = false`npinned = [{ name = 'Character Map', path = 'C:\Windows\System32\charmap.exe' }, { name = 'Gone', path = 'C:\nowhere\gone.exe' }]"
  $p = Start-Frame; [void](Wait-Until { (Get-Log) -match 'row ' } 4000); Pump 900
  $n = [int](((Get-Log) -match 'row (\d+)')[-1] -replace '.*row (\d+).*', '$1'); $ours = ((Get-Log) -match 'row ')[-1] -replace '.*row \d+ (\S+).*', '$1'
  Press $b_ $alt; Check 'Alt + B gives the bar the keyboard, on the app in front' ((Bar-Has) -and (Focus) -eq $ours) "key $(Focus), in front $ours"
  Press $esc; Check 'Esc gives it back' ([W]::GetForegroundWindow() -eq $a.Handle -and (Focus) -eq '-')
  Press $b_ $alt; Press $home_; $first = Focus; Press $left; $last = Focus; Press $right; Check 'arrows go around' ($first -eq '0' -and $last -eq "$($n - 1)" -and (Focus) -eq '0') "$first, $last, $(Focus)"
  Press 0x58; Press 0x59; Check 'letters do nothing' ((Bar-Has) -and (Focus) -eq '0')
  Press $f10 $shift; Check 'Shift + F10 opens the menu' ([W]::IsWindowVisible((Popup)) -and [W]::GetForegroundWindow() -eq (Popup))
  Press $esc; Check 'Esc in the menu goes back to the key' ((Bar-Has) -and (Focus) -eq '0' -and ![W]::IsWindowVisible((Popup)))
  Press $b_ $alt; Check 'Alt + B again leaves' ([W]::GetForegroundWindow() -eq $a.Handle -and (Focus) -eq '-')
  Press $b_ $alt; Press $home_; Press $enter; [void](Wait-Until { [Windows.Forms.Application]::DoEvents(); (Map) -ne [IntPtr]::Zero } 5000); Pump 700
  Check 'Enter opens an app, in front' ([W]::GetForegroundWindow() -eq (Map) -and (Focus) -eq '-')
  Get-Process charmap | Stop-Process; Pump 700; Click-Form $a; Pump 300
  Press $b_ $alt; Press $home_; Press $right; Press $enter; Pump 600; Check 'a missing app gives the keyboard back' ([W]::GetForegroundWindow() -eq $a.Handle)
  Press $b_ $alt; Click-Form $a; Pump 300; Check 'a click elsewhere takes the outline away' ((Focus) -eq '-')
  $c = New-Object Windows.Forms.Form -Property @{ Text = 'secret two'; StartPosition = 'Manual'; Left = 300; Top = 100; Width = 460; Height = 200 }; $c.Show(); Pump 300; Click-Form $a; Pump 300
  Press $b_ $alt; Press $enter; Check 'Enter on an app with two windows lists them' ([W]::IsWindowVisible((Popup)))
  $of = (Get-Log) -match '(menu|windows) of ' | Select-Object -Last 1; if ($of -notmatch 'windows of .*pwsh\.exe$') { throw "not our list: $of" }
  Press $down; Press $enter; Pump 300; Check 'and brings the chosen one forward' ([W]::GetForegroundWindow() -eq $c.Handle)
  $c.Close(); Pump 200; Check 'nothing was typed into the window behind' ($box.Text -eq '')
  Check 'no title was logged' (!((Get-Log) -match 'secret'))
  Stop-Frame; [void]$p.WaitForExit(3000)
} finally { [W]::Release($alt); [W]::Release($shift); Get-Process charmap -ErrorAction SilentlyContinue | Where-Object { $_.StartTime -gt $script:Began } | Stop-Process; [void][W]::SetCursorPos($mouse.x, $mouse.y); Complete-Test }
