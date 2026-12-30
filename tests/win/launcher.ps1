# The launcher with real clicks and keys. Opens only Character Map, and reads the results the way a screen reader does.
. "$PSScriptRoot\common.ps1" @args
Add-Type -AssemblyName System.Windows.Forms, UIAutomationClient, UIAutomationTypes
$env:FRAME_LOG = 'debug'; $mouse = New-Object W+P; [void][W]::GetCursorPos([ref]$mouse)
$AE = [Windows.Automation.AutomationElement]; $any = [Windows.Automation.Condition]::TrueCondition
function Pump([int]$Ms) { $sw = [Diagnostics.Stopwatch]::StartNew(); while ($sw.ElapsedMilliseconds -lt $Ms) { [Windows.Forms.Application]::DoEvents(); Start-Sleep -Milliseconds 10 } }
function Launcher { [W]::FindWindowW('FrameLauncher', [NullString]::Value) }
function Is-Open { [W]::IsWindowVisible((Launcher)) }
function Has-Keys { [W]::GetForegroundWindow() -eq (Launcher) }
function Results { @($AE::FromHandle((Launcher)).FindAll('Children', $any) | Where-Object { $_.Current.ControlType.ProgrammaticName -eq 'ControlType.ListItem' }) }
function Names { @(Results | ForEach-Object { $_.Current.Name }) }
function Chosen { @(Results | Where-Object { $_.Current.HasKeyboardFocus } | ForEach-Object { $_.Current.Name }) -join '|' }
function Map { [W]::FindWindowW([NullString]::Value, 'Character Map') }
# Letters go only to the launcher.
function Enter-Text([string]$Text) { foreach ($c in $Text.ToUpper().ToCharArray()) { if (!(Has-Keys)) { throw 'the launcher does not have the keyboard' }; [W]::Key([byte]$c); Start-Sleep -Milliseconds 12 }; Pump 150 }
function Press([byte]$Key) { if (!(Has-Keys)) { throw 'the launcher does not have the keyboard' }; [W]::Key($Key); Pump 180 }
function Click-Search { $r = [W]::Rect((Get-Bar)); $s = [W]::Dpi($r.l + 50, $r.t) / 96; $x = [int]($r.l + 140 * $s); $y = $r.b - [int](28 * $s); [W]::Go($x, $y); Pump 80; if ([W]::At($x, $y) -ne 'FrameBar') { throw 'the bar is not under the mouse' }; [W]::Down(); [W]::Up(); Pump 550 }
$enter = 0x0D; $esc = 0x1B; $right = 0x27; $down = 0x28; $back = 8
try {
  if (Get-Process charmap -ErrorAction SilentlyContinue) { 'SKIP  Character Map is already open'; return }
  $a = New-Object Windows.Forms.Form -Property @{ Text = 'secret'; StartPosition = 'Manual'; Left = 900; Top = 100; Width = 460; Height = 200 }; $a.Show(); $a.WindowState = 'Normal'; Pump 150; Click-Form $a; Pump 200
  Set-Config "hide_windows_taskbar = false`nalt_space = true`npinned = [{ name = 'Gone', path = 'C:\nowhere\gone.exe' }]"
  $p = Start-Frame; [void](Wait-Until { (Get-Log) -match 'row ' } 4000); Pump 900
  Click-Search; Check 'the search key opens it, with the keyboard' ((Is-Open) -and (Has-Keys))
  $r = [W]::Rect((Launcher)); $b = [W]::Rect((Get-Bar)); $s = [W]::Dpi($b.l + 50, $b.t) / 96
  Check 'it stands on the edge around the bar' ($r.b -eq $b.b -and [Math]::Abs(($r.l + $r.r) - ($b.l + $b.r)) -le 2 -and $r.w -ge 640 * $s) "$r around $b"
  Check 'the keys of the bar stay in reach' ([W]::At([int]($b.l + 140 * $s), $b.b - [int](28 * $s)) -eq 'FrameBar')
  Pump 900; Check 'no name covers the field' (![W]::IsWindowVisible([W]::FindWindowW('FrameTip', [NullString]::Value)))
  Check 'it lists apps' (Wait-Until { [Windows.Forms.Application]::DoEvents(); (Results).Count -eq 12 } 4000) "$((Results).Count)"
  Enter-Text 'chara'; Check 'typing finds' (@(Names)[0] -eq 'Character Map' -and (Chosen) -eq 'Character Map') ((Names) -join '|')
  Press $back; Press $back; Press $back; Press $back; $many = Names; Press $right; Check 'arrows choose' ((Chosen) -eq $many[1]) (Chosen)
  Press $esc; Check 'Esc clears the text first' ((Is-Open) -and (Results).Count -eq 12)
  Enter-Text 'zzqxj'; Check 'nothing found is said' ((Results).Count -eq 0)
  Press $esc; Press $esc; Check 'then closes and gives the keyboard back' (!(Is-Open) -and [W]::GetForegroundWindow() -eq $a.Handle)
  Click-Search; Click-Search; Check 'the search key closes it too' (!(Is-Open))

  # Typing starts at once after the shortcut, while it is still growing.
  if ([W]::GetForegroundWindow() -ne $a.Handle) { throw 'our window is not in front' }
  [W]::Hold(0x12); [W]::Key(0x20); [W]::Release(0x12); [void](Wait-Until { Has-Keys } 1000); Enter-Text 'character map'
  Check 'Alt + Space opens it, and no letter is lost' ((Names) -join '|' -eq 'Character Map') ((Names) -join '|')
  Press $enter; Check 'Enter opens the app in front' (Wait-Until { [Windows.Forms.Application]::DoEvents(); (Map) -ne [IntPtr]::Zero -and [W]::GetForegroundWindow() -eq (Map) } 5000)
  Check 'and closes the launcher' (!(Is-Open)); Pump 700
  Click-Form $a; Pump 300; Click-Search; Check 'the last used app comes first' (@(Names)[0] -eq 'Character Map') ((Names)[0..2] -join '|')
  Press $enter; Pump 400; $n = @(Get-Process charmap).Count; Check 'a running app is brought forward, not started again' ([W]::GetForegroundWindow() -eq (Map) -and $n -eq 1) "$n running"
  Click-Form $a; Pump 300; Click-Search; Get-Process charmap | Stop-Process; Pump 1200
  Check 'it stays when an app closes meanwhile' ((Is-Open) -and (Has-Keys)); $b = [W]::Rect((Get-Bar)); $r = [W]::Rect((Launcher))
  Check 'and stays around the bar' ([Math]::Abs(($r.l + $r.r) - ($b.l + $b.r)) -le 2) "$r around $b"
  Click-Form $a; Pump 300; Check 'a click elsewhere closes it' (!(Is-Open) -and [W]::GetForegroundWindow() -eq $a.Handle)
  Pump 5000; $mb = (Get-CimInstance Win32_PerfFormattedData_PerfProc_Process -Filter "IDProcess=$($p.Id)").WorkingSetPrivate / 1MB
  Check 'memory settles inside the budget' ($mb -lt 25) ('{0:n1} MB' -f $mb)
  Check 'what was typed is nowhere in the files' (!(Get-ChildItem $env:FRAME_HOME -File -Recurse -Include *.log, *.txt, *.toml | Select-String 'chara|zzqxj' | Where-Object { $_.Line -notmatch 'charmap' -and $_.Path -notmatch 'apps\.tsv|recent' }))
  Stop-Frame; [void]$p.WaitForExit(3000)
} finally { [W]::Release(0x12); Get-Process charmap -ErrorAction SilentlyContinue | Where-Object { $_.StartTime -gt $script:Began } | Stop-Process; if ($a) { $a.Close() }; [void][W]::SetCursorPos($mouse.x, $mouse.y); Complete-Test }
