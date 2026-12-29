# Frame starts once, says so in its log, and quits cleanly.
. "$PSScriptRoot\common.ps1" @args
Set-Config "hide_windows_taskbar = false`n"
try {
  $a = Start-Frame
  Check 'starts and shows its window' ((Wait-Until { (Get-Bar) -ne [IntPtr]::Zero }) -and !$a.HasExited)
  $b = Start-Frame
  $done = $b.WaitForExit(2000)
  Check 'a second copy leaves at once' ($done -and $b.ExitCode -eq 0 -and !$a.HasExited) "exit $($b.ExitCode)"
  Stop-Frame
  $done = $a.WaitForExit(2000)
  Check '--quit ends it' ($done -and $a.ExitCode -eq 0) "exit $($a.ExitCode)"
  $log = (Get-Log) -join "`n"
  Check 'the log tells the story' ($log -match 'started' -and $log -match 'already running' -and $log -match 'stopped')
} finally { Complete-Test }
