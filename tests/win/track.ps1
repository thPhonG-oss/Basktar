# The bar knows which windows are open: one key per app, none for tool windows, nothing left behind, no titles in the log.
. "$PSScriptRoot\common.ps1" @args
Add-Type -AssemblyName System.Windows.Forms
$mouse = New-Object W+P; [void][W]::GetCursorPos([ref]$mouse)
$env:FRAME_LOG = 'debug'
$before = @(Get-Process charmap -ErrorAction SilentlyContinue | ForEach-Object Id)
function New-Charmap { @(Get-Process charmap -ErrorAction SilentlyContinue | Where-Object { $before -notcontains $_.Id }) }
function Pump([int]$Ms) { $sw = [Diagnostics.Stopwatch]::StartNew(); while ($sw.ElapsedMilliseconds -lt $Ms) { [Windows.Forms.Application]::DoEvents(); Start-Sleep -Milliseconds 10 } }
# Last reported state: number of keys, active key or -, lights as letters (o off, r running, m minimized, A active).
function Row { $l = (Get-Log) -match 'row (\d+) (\S+) (\S+)' | Select-Object -Last 1; if ($l -match 'row (\d+) (\S+) (\S+)') { @{ n = [int]$matches[1]; front = $matches[2]; lights = $matches[3] } } else { @{ n = 0; front = '?'; lights = '' } } }
try {
  if ($before.Count) { 'SKIP  Character Map is already open'; return }
  Set-Config "hide_windows_taskbar = false`npinned = [{ name = 'Character Map', path = 'C:\Windows\System32\charmap.exe' }]"
  $p = Start-Frame; Check 'lists the open windows at start' (Wait-Until { (Row).n -ge 1 } 4000) "$((Row).n) keys"
  Pump 300; $n = (Row).n
  Check 'a closed app is dark' ((Row).lights[0] -ceq 'o')
  $c = Start-Process charmap.exe -PassThru; $script:Started += $c
  Check 'opening it lights the pinned key, without a new one' ((Wait-Until { (Row).lights[0] -cin 'r', 'A' } 5000) -and (Row).n -eq $n) (Row).lights
  $h = [W]::FindWindowW([NullString]::Value, 'Character Map')
  [void][W]::ShowWindowAsync($h, 6); Check 'minimizing shows' (Wait-Until { (Row).lights[0] -ceq 'm' } 2000) (Row).lights
  [void][W]::ShowWindowAsync($h, 9); Check 'restoring shows' (Wait-Until { (Row).lights[0] -cin 'r', 'A' } 2000) (Row).lights
  Stop-Process -Id $c.Id; Check 'closing darkens it, and the key stays' ((Wait-Until { (Row).lights[0] -ceq 'o' } 2000) -and (Row).n -eq $n)

  $f = New-Object Windows.Forms.Form -Property @{ Text = 'secret title 4711'; StartPosition = 'Manual'; Left = 300; Top = 200 }
  $f.Show(); Pump 500; $with = (Row).n
  Check 'an app that is not pinned gets a key' ($with -eq $n + 1) "$n -> $with"
  $t = New-Object Windows.Forms.Form -Property @{ Text = 'tool'; FormBorderStyle = 'SizableToolWindow'; ShowInTaskbar = $false }; $t.Show(); Pump 300
  $o = New-Object Windows.Forms.Form -Property @{ Text = 'owned'; ShowInTaskbar = $false; StartPosition = 'Manual'; Left = 1100; Top = 500 }; $o.Show($f); Pump 300
  Check 'tool windows and dialogs do not' ((Row).n -eq $with) "$((Row).n)"
  Click-Form $o; Pump 400
  Check 'a dialog in front still counts as its app' ([W]::GetForegroundWindow() -eq $o.Handle -and (Row).lights[$with - 1] -ceq 'A') "dialog in front: $([W]::GetForegroundWindow() -eq $o.Handle), $((Row).lights)"
  $o.Close(); $t.Close(); $f.Text = 'secret title 4712'; Pump 200
  $f.Close(); Pump 900; Check 'its key leaves with its last window' ((Row).n -eq $n) "$((Row).n)"
  foreach ($i in 1..20) { $f = New-Object Windows.Forms.Form -Property @{ Text = "secret $i" }; $f.Show(); Pump 40; $f.Close(); Pump 20 }
  Pump 900; Check 'twenty quick windows leave nothing behind' ((Row).n -eq $n) "$((Row).n)"
  # A splash screen: one window goes, the real one comes a little later. The key must not blink.
  $f = New-Object Windows.Forms.Form -Property @{ Text = 'secret splash' }; $f.Show(); Pump 400; $lines = @(Get-Log).Count; $f.Close(); Pump 150
  $f = New-Object Windows.Forms.Form -Property @{ Text = 'secret main' }; $f.Show(); Pump 900
  $fewer = Get-Log | Select-Object -Skip $lines | Where-Object { $_ -match 'row (\d+)' -and [int]$matches[1] -lt $with }
  Check 'a splash screen does not make the key blink' (!$fewer); $f.Close(); Pump 300
  Check 'no title was logged' (!((Get-Log) -match 'secret'))
  Stop-Frame; [void]$p.WaitForExit(3000)
} finally { New-Charmap | Stop-Process; [void][W]::SetCursorPos($mouse.x, $mouse.y); Complete-Test }
