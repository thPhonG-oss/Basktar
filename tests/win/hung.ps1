# An app that hangs: its key stays, the menu says so, and Force close ends it. The app is a window of our own that stops working.
. "$PSScriptRoot\common.ps1" @args
Add-Type -AssemblyName System.Windows.Forms
$env:FRAME_LOG = 'debug'
function Pump([int]$Ms) { $sw = [Diagnostics.Stopwatch]::StartNew(); while ($sw.ElapsedMilliseconds -lt $Ms) { [Windows.Forms.Application]::DoEvents(); Start-Sleep -Milliseconds 10 } }
$mouse = New-Object W+P; [void][W]::GetCursorPos([ref]$mouse)
function Popup { [W]::FindWindowW('FramePopup', [NullString]::Value) }
function Lights { $l = (Get-Log) -match 'row (\d+) (\S+) (\S+)' | Select-Object -Last 1; $l -replace '.*row \d+ \S+ (\S+).*', '$1' }
function Right-Key([int]$k) { $r = [W]::Rect((Get-Bar)); $s = [W]::Dpi($r.l + 50, $r.t) / 96; $x = [int]($r.l + (116 + 54 * $k + 24) * $s); $y = $r.b - [int](28 * $s); [W]::Go($x, $y); Start-Sleep -Milliseconds 100; if ([W]::At($x, $y) -ne 'FrameBar') { throw 'covered' }; [W]::RightDown(); [W]::RightUp(); Start-Sleep -Milliseconds 500 }
try {
  $body = 'Add-Type -AssemblyName System.Windows.Forms; $f = New-Object Windows.Forms.Form -Property @{ Text = "frame hang test" }; $f.Show(); $f.WindowState = "Normal"; $f.Activate(); foreach ($i in 1..420) { [Windows.Forms.Application]::DoEvents(); Start-Sleep -Milliseconds 20 }; $e = [DateTime]::Now.AddSeconds(40); while ([DateTime]::Now -lt $e) { }'
  $c = Start-Process pwsh -ArgumentList '-NoProfile', '-EncodedCommand', ([Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($body))) -PassThru -WindowStyle Hidden; $script:Started += $c
  $h = [IntPtr]::Zero; [void](Wait-Until { $script:h = [W]::FindWindowW([NullString]::Value, 'frame hang test'); $script:h -ne [IntPtr]::Zero } 5000)
  [void][W]::ShowWindowAsync($h, 5); Start-Sleep -Milliseconds 300   # a hidden console hides its first window too
  Set-Config "hide_windows_taskbar = false`npinned = []"
  $p = Start-Frame; [void](Wait-Until { (Get-Log) -match 'row ' } 4000); Start-Sleep -Milliseconds 500
  $n = (Lights).Length; $k = -1
  # Another window goes in front. While a hung one is there, clicks made by a script reach no window at all, not even
  # ordinary ones, so that case can only be tried with a real mouse.
  $f = New-Object Windows.Forms.Form -Property @{ Text = 'front'; StartPosition = 'Manual'; Left = 200; Top = 60; Width = 460; Height = 200 }; $f.Show(); $f.WindowState = 'Normal'
  Click-Form $f; Pump 300; $n = (Lights).Length
  # Find our key by asking each menu whose it is. Nothing is chosen on the way.
  foreach ($i in 0..($n - 1)) { Right-Key $i; $of = (Get-Log) -match 'menu of ' | Select-Object -Last 1; if ([W]::GetForegroundWindow() -eq (Popup)) { [W]::Key(0x1B) }; Start-Sleep -Milliseconds 150; if ($of -match 'pwsh\.exe$') { $k = $i } }
  if ($k -lt 0) { throw 'our window has no key' }
  if (!(Wait-Until { [Windows.Forms.Application]::DoEvents(); [W]::IsHungAppWindow($h) } 25000)) { throw 'Windows does not call it hung' }
  Check 'a hung app keeps its key and its light' ((Lights).Length -eq $n -and (Lights)[$k] -cne 'o') (Lights)
  Right-Key $k
  $of = (Get-Log) -match 'menu of ' | Select-Object -Last 1
  Check 'its menu says that it hangs' ($of -match 'hung menu of') $of.Substring(28)
  if ([W]::GetForegroundWindow() -ne (Popup) -or $of -notmatch 'hung menu of .*pwsh\.exe$') { throw "not the menu we expect: $of" }
  [W]::Key(0x23); Start-Sleep -Milliseconds 80; [W]::Key(0x0D)   # End, Enter
  Check 'Force close ends it' ($c.WaitForExit(3000))
  Check 'and its light goes' (Wait-Until { [Windows.Forms.Application]::DoEvents(); (Lights).Length -eq $n - 1 -or (Lights)[$k] -cin 'o', 'A' } 2500) (Lights)
  Stop-Frame; [void]$p.WaitForExit(3000)
} finally { if ($f) { $f.Close() }; if ($c -and !$c.HasExited) { Stop-Process -Id $c.Id -Force }; [void][W]::SetCursorPos($mouse.x, $mouse.y); Complete-Test }
