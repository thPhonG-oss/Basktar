# The first run asks two questions, waits for the answer, and never asks again.
. "$PSScriptRoot\common.ps1" @args
function Get-Question { [W]::FindWindowW('#32770', 'Frame') }
try {
  $p = Start-Frame
  Check 'asks before the bar appears' ((Wait-Until { (Get-Question) -ne [IntPtr]::Zero } 3000) -and (Get-Bar) -eq [IntPtr]::Zero)
  # Choose No, each time. Repeated, because a box ignores it until it is ready.
  $shown = Wait-Until { $q = Get-Question; if ($q -ne [IntPtr]::Zero) { [void][W]::PostMessageW($q, 0x111, [IntPtr]7, [IntPtr]0) }; [bool]((Get-Log) -match 'visible_ms') } 5000
  Check 'then shows the bar' ($shown -and (Get-Question) -eq [IntPtr]::Zero)
  $saved = if (Test-Path "$env:FRAME_HOME\config.toml") { Get-Content "$env:FRAME_HOME\config.toml" -Raw } else { '' }
  Check 'remembers both answers' ($saved -match 'hide_windows_taskbar = false' -and $saved -match 'alt_space = false')
  Check 'and leaves a file worth editing' ($saved -match 'Notepad' -and $saved -match 'monitor = "primary"')
  Stop-Frame; [void]$p.WaitForExit(3000)
  Remove-Item "$env:FRAME_HOME\frame.log"; $p = Start-Frame
  Check 'does not ask again' ((Wait-Until { (Get-Log) -match 'visible_ms' } 3000) -and (Get-Question) -eq [IntPtr]::Zero)
  Stop-Frame; [void]$p.WaitForExit(3000)
  Set-Config 'scene = '; Remove-Item "$env:FRAME_HOME\frame.log"; $p = Start-Frame
  Check 'a broken file is reported, not replaced, and nothing is asked' ((Wait-Until { (Get-Log) -match 'visible_ms' } 3000) -and (Get-Log) -match 'settings not used' -and (Get-Content "$env:FRAME_HOME\config.toml" -Raw) -eq 'scene = ')
  Stop-Frame; [void]$p.WaitForExit(3000)
} finally { Complete-Test }
