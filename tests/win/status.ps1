# The clock follows Windows, and the battery matches what Windows reports. Reads both from the log.
. "$PSScriptRoot\common.ps1" @args
$env:FRAME_LOG = 'debug'
try {
  Set-Config "hide_windows_taskbar = false`npinned = []`n"
  $p = Start-Frame; [void](Wait-Until { (Get-Log) -match 'visible_ms' } 3000)
  $shown = { ((Get-Log) -match 'clock ' | Select-Object -Last 1) -replace '.*clock (\S+).*', '$1' }
  $now = { $t = Get-Date; @($t.ToString('H:mm'), $t.ToString('HH:mm'), $t.ToString('h:mm'), $t.ToString('hh:mm')) }
  Check 'shows the time' ((& $now) -contains (& $shown)) (& $shown)
  $charge = (Get-CimInstance Win32_Battery -ErrorAction SilentlyContinue | Select-Object -First 1).EstimatedChargeRemaining
  $level = ((Get-Log) -match 'battery ' | Select-Object -Last 1) -replace '.*battery (\S+).*', '$1'
  if ($null -eq $charge) { Check 'no battery, nothing shown' ($level -eq 'none') $level }
  else { Check 'shows the battery level' ([Math]::Abs([int]($level -replace '\D') - $charge) -le 1) "Frame $level, Windows $charge%" }
  $before = @((Get-Log) -match 'clock ').Count
  [void][W]::PostMessageW((Get-Bar), 0x1E, [IntPtr]0, [IntPtr]0)   # WM_TIMECHANGE
  Check 'reads the time again when it is set' (Wait-Until { @((Get-Log) -match 'clock ').Count -gt $before } 1000)
  $wait = 61 - (Get-Date).Second
  $changed = Wait-Until { (Get-Date).Second -le 2 -and (& $now) -contains (& $shown) } (($wait + 2) * 1000)
  Check 'changes with the minute' $changed "$(& $shown) at $((Get-Date).ToString('H:mm:ss.f'))"
  Stop-Frame; [void]$p.WaitForExit(3000)
} finally { Complete-Test }
