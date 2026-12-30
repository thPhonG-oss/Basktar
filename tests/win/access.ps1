# What a screen reader sees, asked for the way one does. Invoking a button here is what a screen reader does for its user.
. "$PSScriptRoot\common.ps1" @args
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$AE = [Windows.Automation.AutomationElement]; $all = [Windows.Automation.Condition]::TrueCondition
function Parts($e) { @($e.FindAll('Children', $all)) }
function Name-Of($e) { $e.Current.Name }
$mouse = New-Object W+P; [void][W]::GetCursorPos([ref]$mouse)
try {
  if (Get-Process charmap -ErrorAction SilentlyContinue) { 'SKIP  Character Map is already open'; return }
  Set-Config "hide_windows_taskbar = false`npinned = [{ name = 'Character Map', path = 'C:\Windows\System32\charmap.exe' }, { name = 'Gone', path = 'C:\nowhere\gone.exe' }]"
  $p = Start-Frame; [void](Wait-Until { (Get-Log) -match 'visible_ms' } 3000); Start-Sleep -Milliseconds 700
  $bar = $AE::FromHandle((Get-Bar))
  Check 'the bar is a toolbar called Frame' ($bar.Current.Name -eq 'Frame' -and $bar.Current.ControlType.ProgrammaticName -eq 'ControlType.ToolBar') "$($bar.Current.Name), $($bar.Current.ControlType.ProgrammaticName)"
  $keys = @(Parts $bar | Select-Object -Skip 1)   # the first is Search
  Check 'the first key is Search' ((Name-Of (Parts $bar)[0]) -eq 'Search')
  Check 'with a button for each key' ($keys.Count -ge 2 -and (Name-Of $keys[0]) -eq 'Character Map' -and (Name-Of $keys[1]) -eq 'Gone' -and $keys[0].Current.ControlType.ProgrammaticName -eq 'ControlType.Button') "$($keys.Count) buttons"
  $r = $keys[0].Current.BoundingRectangle; $b = [W]::Rect((Get-Bar)); $s = [W]::Dpi($b.l + 50, $b.t) / 96
  Check 'each knows its place' ([Math]::Abs($r.Left - ($b.l + 170 * $s)) -le 1 -and [Math]::Abs($r.Width - 48 * $s) -le 1 -and $r.Top -gt $b.t) "$r"
  $hit = $AE::FromPoint((New-Object Windows.Point (($r.Left + $r.Right) / 2), (($r.Top + $r.Bottom) / 2)))
  Check 'and is found by its place' ((Name-Of $hit) -eq 'Character Map') (Name-Of $hit)
  $keys[0].GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
  Check 'invoking opens the app' (Wait-Until { Get-Process charmap -ErrorAction SilentlyContinue } 4000)
  Check 'and its state is told' (Wait-Until { (Name-Of (Parts $bar)[1]) -match '^Character Map, (running|in front)$' } 3000) (Name-Of (Parts $bar)[1])
  Check 'invoking brings it to the front' (Wait-Until { [W]::GetForegroundWindow() -eq [W]::FindWindowW([NullString]::Value, 'Character Map') } 2000)
  Get-Process charmap | Stop-Process; Check 'also when it ends' (Wait-Until { (Name-Of (Parts $bar)[1]) -eq 'Character Map' } 2000)
  $menuOf = { [W]::FindWindowW('FramePopup', [NullString]::Value) }
  try { $e = (Parts $bar)[1].GetCurrentPattern([Windows.Automation.ExpandCollapsePattern]::Pattern); $e.Expand(); $opened = Wait-Until { [W]::IsWindowVisible((& $menuOf)) } 1500 } catch { $opened = $false }
  Check 'expanding a key opens its menu' $opened
  if ($opened) { Check 'and says so' ($e.Current.ExpandCollapseState -eq 'Expanded'); $e.Collapse(); Check 'collapsing closes it' (Wait-Until { ![W]::IsWindowVisible((& $menuOf)) } 1500) }
  if ([W]::GetForegroundWindow() -eq (Get-Bar)) { [W]::Key(0x1B) }; Start-Sleep -Milliseconds 200
  $x = [int](($r.Left + $r.Right) / 2); $y = [int](($r.Top + $r.Bottom) / 2); [W]::Go($x, $y); Start-Sleep -Milliseconds 100
  if ([W]::At($x, $y) -ne 'FrameBar') { throw 'covered' }; [W]::RightDown(); [W]::RightUp(); Start-Sleep -Milliseconds 500
  $h = [W]::FindWindowW('FramePopup', [NullString]::Value); $menu = $AE::FromHandle($h); $items = Parts $menu
  Check 'the menu is a menu with its commands' ($menu.Current.ControlType.ProgrammaticName -eq 'ControlType.Menu' -and (($items | ForEach-Object { Name-Of $_ }) -join '|') -eq 'Open|Unpin from the bar') (($items | ForEach-Object { Name-Of $_ }) -join '|')
  if ([W]::GetForegroundWindow() -eq $h) { [W]::Key(0x28); Start-Sleep -Milliseconds 150; $f = $AE::FocusedElement; Check 'the focus is told' ((Name-Of $f) -eq 'Open') (Name-Of $f); [W]::Key(0x1B) }
  Start-Sleep -Milliseconds 200; Check 'Frame is still well' (!$p.HasExited)
  Stop-Frame; Check 'and quits with a reader attached' ($p.WaitForExit(4000) -and $p.ExitCode -eq 0)
} finally { Get-Process charmap -ErrorAction SilentlyContinue | Where-Object { $_.StartTime -gt $script:Began } | Stop-Process; [void][W]::SetCursorPos($mouse.x, $mouse.y); Complete-Test }
