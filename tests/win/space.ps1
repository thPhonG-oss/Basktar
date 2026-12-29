# Reserved space on each monitor, and stepping aside for full screen windows.
. "$PSScriptRoot\common.ps1" @args
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$mouse = New-Object W+P; [void][W]::GetCursorPos([ref]$mouse)
$screens = [Windows.Forms.Screen]::AllScreens
function Pause-Ui([int]$Ms) { $sw = [Diagnostics.Stopwatch]::StartNew(); while ($sw.ElapsedMilliseconds -lt $Ms) { [Windows.Forms.Application]::DoEvents(); Start-Sleep -Milliseconds 15 } }
# A borderless window over a whole monitor, brought to the front by clicking it.
function Show-Full($b) {
  $f = New-Object Windows.Forms.Form -Property @{ FormBorderStyle = 'None'; StartPosition = 'Manual'; Bounds = $b; BackColor = 'Black'; ShowInTaskbar = $false }
  $f.Show(); Pause-Ui 100; $f.Activate(); $x = $b.X + 40; $y = $b.Y + 300
  if ([W]::GetForegroundWindow() -ne $f.Handle -and [W]::At($x, $y) -like 'WindowsForms*') { [W]::Go($x, $y); [W]::Down(); [W]::Up() }
  Pause-Ui 500; $f
}
try {
  Set-Config "hide_windows_taskbar = false`n"
  $p = Start-Frame; [void](Wait-Until { (Get-Log) -match 'visible_ms' } 3000); Stop-Frame; [void]$p.WaitForExit(3000)
  $ids = @{}; Get-Log | ForEach-Object { if ($_ -match 'monitor (\S+) \S+ at (-?\d+),') { $ids[[int]$matches[2]] = $matches[1] } }
  foreach ($s in $screens) {
    $b = $s.Bounds; $dpi = [W]::Dpi($b.X + 5, $b.Y + 5); $n = "$([int]($dpi / 96 * 100))%"
    $was = [W]::Work($b.X + 5, $b.Y + 5)
    Set-Config "hide_windows_taskbar = false`nmonitor = '$($ids[$b.X])'`npinned = []`n"
    Remove-Item "$env:FRAME_HOME\frame.log" -ErrorAction SilentlyContinue
    $p = Start-Frame; [void](Wait-Until { (Get-Log) -match 'visible_ms' } 3000)
    $want = [int][Math]::Round(56 * $dpi / 96, [MidpointRounding]::AwayFromZero)
    $ok = Wait-Until { ($was.b - [W]::Work($b.X + 5, $b.Y + 5).b) -eq $want } 1500
    Check "$n reserves $want" $ok "$was -> $([W]::Work($b.X + 5, $b.Y + 5))"
    Check "$n sits on the space it got" ([W]::Rect((Get-Bar)).b -eq $was.b) "$([W]::Rect((Get-Bar)))"
    $f = Show-Full $b
    Check "$n steps aside for full screen" (![W]::IsWindowVisible((Get-Bar))) "front is ours: $([W]::GetForegroundWindow() -eq $f.Handle)"
    $f.Close(); Pause-Ui 500
    Check "$n comes back" ([W]::IsWindowVisible((Get-Bar)))
    $other = $screens | Where-Object { $_.Bounds.X -ne $b.X } | Select-Object -First 1
    if ($other) { $f = Show-Full $other.Bounds; Check "$n ignores full screen elsewhere" ([W]::IsWindowVisible((Get-Bar))) "front is ours: $([W]::GetForegroundWindow() -eq $f.Handle)"; $f.Close(); Pause-Ui 300 }
    Stop-Frame; [void]$p.WaitForExit(3000)
    Check "$n gives the space back" (Wait-Until { "$([W]::Work($b.X + 5, $b.Y + 5))" -eq "$was" } 1500)
  }
  # Frame starts while something is already full screen: no notice announces that.
  $f = Show-Full $b; $p = Start-Frame; [void](Wait-Until { (Get-Log) -match 'started' } 3000); Pause-Ui 900
  Check 'starting under a full screen window stays out of the way' (![W]::IsWindowVisible((Get-Bar))) "front is ours: $([W]::GetForegroundWindow() -eq $f.Handle)"
  [void][W]::SendMessageW((Get-Bar), [W]::RegisterWindowMessageW('TaskbarCreated'), [IntPtr]0, [IntPtr]0); Pause-Ui 700
  Check 'also after Explorer restarts' (![W]::IsWindowVisible((Get-Bar)))
  $f.Close(); Pause-Ui 900
  Check 'and appears once that is gone' ([W]::IsWindowVisible((Get-Bar)))
  Stop-Frame; [void]$p.WaitForExit(3000); [void](Wait-Until { "$([W]::Work($b.X + 5, $b.Y + 5))" -eq "$was" } 1500)
  Remove-Item "$env:FRAME_HOME\frame.log"
  $p = Start-Frame; [void](Wait-Until { (Get-Log) -match 'visible_ms' } 3000); Start-Sleep -Milliseconds 400
  $held = [W]::Work($b.X + 5, $b.Y + 5); Stop-Process -Id $p.Id -Force
  $back = Wait-Until { "$([W]::Work($b.X + 5, $b.Y + 5))" -eq "$was" } 4000
  "INFO  after a kill the space comes back by itself: $back  [$held -> $([W]::Work($b.X + 5, $b.Y + 5))]"
} finally { [void][W]::SetCursorPos($mouse.x, $mouse.y); Complete-Test }
