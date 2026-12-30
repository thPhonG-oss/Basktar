# A bar on each monitor, on the two halves of one real monitor. FRAME_SPLIT names a file: while it exists, each monitor
# counts as two. So one can also go away and come back.
. "$PSScriptRoot\common.ps1" @args
Add-Type -AssemblyName System.Windows.Forms, UIAutomationClient, UIAutomationTypes
$env:FRAME_LOG = 'debug'; $env:FRAME_SPLIT = "$env:FRAME_HOME\split"; $mouse = New-Object W+P; [void][W]::GetCursorPos([ref]$mouse)
$AE = [Windows.Automation.AutomationElement]; $any = [Windows.Automation.Condition]::TrueCondition
function Pump([int]$Ms) { $sw = [Diagnostics.Stopwatch]::StartNew(); while ($sw.ElapsedMilliseconds -lt $Ms) { [Windows.Forms.Application]::DoEvents(); Start-Sleep -Milliseconds 10 } }
function Side { [W]::FindWindowW('FrameSideBar', [NullString]::Value) }
function Last([string]$Of) { $l = @((Get-Log) -match "$Of \d+ ")[-1]; if ($l) { $l -replace ".*$Of ", '' } }   # "2 0 Ar": apps, the one in front, lights
function Names($h) { @($AE::FromHandle($h).FindAll('Children', $any) | ForEach-Object { $_.Current.Name }) }
function Key-Of([IntPtr]$Bar, [string]$Name) { if (!$Name) { throw 'no name' }; $e = @($AE::FromHandle($Bar).FindAll('Children', $any) | Where-Object { $_.Current.Name -like "$Name*" })[0]; if (!$e) { throw "no key $Name" }; $q = $e.Current.BoundingRectangle; @([int](($q.Left + $q.Right) / 2), [int](($q.Top + $q.Bottom) / 2)) }
function Point-At([IntPtr]$Bar, [string]$Name, [string]$Class) { $x, $y = Key-Of $Bar $Name; [W]::Go($x, $y); Pump 80; if ([W]::At($x, $y) -ne $Class) { throw "the bar is not under the mouse" } }
function Click-Key([IntPtr]$Bar, [string]$Name, [string]$Class) { Point-At $Bar $Name $Class; [W]::Down(); [W]::Up(); Pump 450 }
# Takes our own window by its title and pulls it so that its middle lands on X.
function Drag($Form, [int]$X) {
  $q = [W]::Rect($Form.Handle); $from = $q.l + 120; $y = $q.t + 14; [W]::Go($from, $y); Pump 60
  if ([W]::GetForegroundWindow() -ne $Form.Handle) { throw 'not our window' }
  [W]::Pull($from, $y, $from + $X - [int](($q.l + $q.r) / 2)); Pump 900
}
function Displays { [void][W]::PostMessageW((Get-Bar), 0x7E, [IntPtr]32, [IntPtr]0); Pump 900 }
try {
  if (Get-Process charmap -ErrorAction SilentlyContinue) { 'SKIP  Character Map is already open'; return }
  Set-Content $env:FRAME_SPLIT 'x'
  $s = [Windows.Forms.Screen]::PrimaryScreen.Bounds; $dpi = [W]::Dpi(5, 5) / 96; $half = [int]($s.Width / 2)
  $a = New-Object Windows.Forms.Form -Property @{ Text = 'secret'; StartPosition = 'Manual'; Left = 200; Top = 120; Width = 460; Height = 220 }; $a.Show(); $a.WindowState = 'Normal'; Pump 150; Click-Form $a; Pump 200
  $base = "hide_windows_taskbar = false`npinned = [{ name = 'Characters', path = 'C:\Windows\System32\charmap.exe' }]"
  Set-Config $base; $p = Start-Frame; [void](Wait-Until { (Last 'bar 1:') } 4000); Pump 900
  $m = [W]::Rect((Get-Bar)); $r = [W]::Rect((Side))
  Check 'each half has a bar in its middle' ([Math]::Abs(($m.l + $m.r) / 2 - $half / 2) -le 2 -and [Math]::Abs(($r.l + $r.r) / 2 - $half * 1.5) -le 2 -and $m.b -eq $r.b) "$m and $r"
  Check 'only the main one has search' ((Names (Get-Bar))[0] -eq 'Search' -and @(Names (Side))[0] -like 'Characters*') "$((Names (Get-Bar)).Count) and $(@(Names (Side)).Count) keys"
  $here = (Names (Get-Bar)).Count; $there = @(Names (Side)).Count
  Check 'the app in front has its ring on its own bar' ((Last 'row') -match 'A' -and (Last 'bar 1:') -notmatch 'A') "$(Last 'row') and $(Last 'bar 1:')"

  Drag $a ([int]($half * 1.5)); Check 'a window that is dragged over takes its key along' ((Names (Get-Bar)).Count -eq $here - 1 -and @(Names (Side)).Count -eq $there + 1) "$((Names (Get-Bar)).Count) and $(@(Names (Side)).Count) keys"
  Check 'and the ring' ((Last 'row') -notmatch 'A' -and (Last 'bar 1:') -match 'A') "$(Last 'row') and $(Last 'bar 1:')"
  $mine = @(Names (Side) | Where-Object { $_ -match 'in front' })[0] -replace ',.*', ''
  Click-Key (Side) $mine 'FrameSideBar'; Check 'a click there minimizes it' ($a.WindowState -eq 'Minimized' -and (Last 'bar 1:') -match 'm') (Last 'bar 1:')
  Check 'its key stays there' (@(Names (Side)).Count -eq $there + 1)
  Click-Key (Side) $mine 'FrameSideBar'; Check 'and brings it back' ($a.WindowState -eq 'Normal' -and [W]::GetForegroundWindow() -eq $a.Handle)

  Point-At (Side) 'Characters' 'FrameSideBar'; Pump 700; $t = [W]::Rect([W]::FindWindowW('FrameTip', [NullString]::Value)); $x, $y = Key-Of (Side) 'Characters'
  Check 'names stand over the side bar' ([W]::IsWindowVisible([W]::FindWindowW('FrameTip', [NullString]::Value)) -and [Math]::Abs(($t.l + $t.r) / 2 - $x) -le 2) "$t"
  Point-At (Get-Bar) 'Characters' 'FrameBar'; Pump 300; $t = [W]::Rect([W]::FindWindowW('FrameTip', [NullString]::Value)); $x, $y = Key-Of (Get-Bar) 'Characters'
  Check 'and follow the mouse to the main one' ([W]::IsWindowVisible([W]::FindWindowW('FrameTip', [NullString]::Value)) -and [Math]::Abs(($t.l + $t.r) / 2 - $x) -le 2) "$t"
  $menu = { [W]::FindWindowW('FramePopup', [NullString]::Value) }
  Point-At (Side) $mine 'FrameSideBar'; [W]::RightDown(); [W]::RightUp(); Pump 450; $q = [W]::Rect((& $menu)); $x, $y = Key-Of (Side) $mine
  Check 'a menu opens over the side bar' ([W]::IsWindowVisible((& $menu)) -and $q.l -lt $x -and $q.r -gt $x -and $q.l -ge $half) "$q"
  if ([W]::GetForegroundWindow() -eq (& $menu)) { [W]::Key(0x1B) }; Pump 250; Check 'Esc gives the keyboard back' ([W]::GetForegroundWindow() -eq $a.Handle)
  if ([W]::GetForegroundWindow() -ne $a.Handle) { throw 'our window is not in front' }
  [W]::Hold(0x12); [W]::Key(0x42); [W]::Release(0x12); Pump 250; $on = ((Get-Log) -match 'keyboard on ')[-1]
  Check 'Alt + B goes to the bar where the person works' ([W]::GetForegroundWindow() -eq (Side) -and $on -match 'of bar 1') ($on -replace '.*keyboard', 'keyboard')
  if ([W]::GetForegroundWindow() -eq (Side)) { [W]::Key(0x1B) }; Pump 250; Check 'and Esc leaves it' ([W]::GetForegroundWindow() -eq $a.Handle)

  # An app that is open elsewhere only.
  Drag $a ([int]($half * 0.5)); Click-Key (Get-Bar) 'Characters' 'FrameBar'
  [void](Wait-Until { [Windows.Forms.Application]::DoEvents(); [W]::FindWindowW([NullString]::Value, 'Character Map') -ne [IntPtr]::Zero } 4000); Pump 400
  $map = [W]::FindWindowW([NullString]::Value, 'Character Map'); [W]::Move($map, 80, 380); Pump 100; Click-Form $a; Pump 300
  $other = if ((Last 'bar 1:') -match '^\d+ \S+ r') { $true }; Check 'a pinned app is lit on both bars' ($other -and (Last 'row') -match '^\d+ \S+ r') "$(Last 'row') and $(Last 'bar 1:')"
  Click-Key (Side) 'Characters' 'FrameSideBar'; Check 'its key on the other bar brings it forward and starts no second one' ([W]::GetForegroundWindow() -eq $map -and @(Get-Process charmap).Count -eq 1)
  Click-Key (Side) 'Characters' 'FrameSideBar'; Check 'and does not minimize it from afar' ([W]::GetForegroundWindow() -eq $map)
  Get-Process charmap | Where-Object { $_.StartTime -gt $script:Began } | Stop-Process; Pump 700

  $f = New-Object Windows.Forms.Form -Property @{ Text = 'film'; FormBorderStyle = 'None'; StartPosition = 'Manual'; TopMost = $false }; $f.Bounds = New-Object Drawing.Rectangle $half, 0, ($s.Width - $half), $s.Height
  $f.Show(); Pump 100; Click-Form $f; Pump 500; Check 'a film on one half hides only the bar there' (![W]::IsWindowVisible((Side)) -and [W]::IsWindowVisible((Get-Bar)))
  Click-Form $a; Pump 400; Check 'also while the person works on the other' (![W]::IsWindowVisible((Side)) -and [W]::IsWindowVisible((Get-Bar)))
  $f.Close(); Pump 400; Click-Form $a; Pump 400; Check 'and it comes back' ([W]::IsWindowVisible((Side)))

  # The other half goes away while a menu is open and the keyboard is on its bar.
  Drag $a ([int]($half * 1.5)); $mine = @(Names (Side) | Where-Object { $_ -match 'in front' })[0] -replace ',.*', ''; $keys = (Names (Get-Bar)).Count
  Point-At (Side) $mine 'FrameSideBar'; [W]::RightDown(); [W]::RightUp(); Pump 400
  Remove-Item $env:FRAME_SPLIT; Displays
  Check 'its bar goes with its monitor' ((Side) -eq [IntPtr]::Zero -and !$p.HasExited)
  Check 'the menu too, and the keyboard is back' (![W]::IsWindowVisible((& $menu)) -and [W]::GetForegroundWindow() -eq $a.Handle)
  Check 'the main bar takes over its apps, in the middle' ((Names (Get-Bar)).Count -gt $keys -and [Math]::Abs((([W]::Rect((Get-Bar))).l + ([W]::Rect((Get-Bar))).r) / 2 - $s.Width / 2) -le 2) (Last 'row')
  Set-Content $env:FRAME_SPLIT 'x'; Displays; Check 'and it comes back with it' ((Side) -ne [IntPtr]::Zero -and [W]::IsWindowVisible((Side)) -and (Last 'bar 1:') -match 'A') (Last 'bar 1:')
  if ([W]::GetForegroundWindow() -ne $a.Handle) { Click-Form $a; Pump 200 }
  [W]::Hold(0x12); [W]::Key(0x42); [W]::Release(0x12); Pump 250; Remove-Item $env:FRAME_SPLIT; Displays
  Check 'the keyboard does not stay on a bar that is gone' (!$p.HasExited -and [W]::GetForegroundWindow() -eq $a.Handle)
  Set-Content $env:FRAME_SPLIT 'x'; 1..6 | ForEach-Object { Displays; if ($_ % 2) { Remove-Item $env:FRAME_SPLIT } else { Set-Content $env:FRAME_SPLIT 'x' } }; Displays
  $mb = (Get-CimInstance Win32_PerfFormattedData_PerfProc_Process -Filter "IDProcess=$($p.Id)").WorkingSetPrivate / 1MB
  Check 'coming and going often leaves nothing behind' (!$p.HasExited -and (Side) -ne [IntPtr]::Zero -and $mb -lt 25) ('{0:n1} MB' -f $mb)
  Check 'no error was logged' (!((Get-Log) -match 'ERROR')) (((Get-Log) -match 'ERROR')[0])
  Stop-Frame; [void]$p.WaitForExit(3000); Check 'quits' $p.HasExited

  Set-Config "every_monitor = false`n$base"; $p = Start-Frame; Pump 1200; Check 'one bar if the person wants only one' ((Side) -eq [IntPtr]::Zero -and [W]::IsWindowVisible((Get-Bar)))
  Stop-Frame; [void]$p.WaitForExit(3000)
} finally { [W]::Release(0x12); [W]::Up(); Get-Process charmap -ErrorAction SilentlyContinue | Where-Object { $_.StartTime -gt $script:Began } | Stop-Process; $a, $f | Where-Object { $_ } | ForEach-Object { $_.Close() }; Remove-Item Env:FRAME_SPLIT; [void][W]::SetCursorPos($mouse.x, $mouse.y); Complete-Test }
