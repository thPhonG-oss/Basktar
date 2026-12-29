# Start time over seven launches with a warm icon cache, then one idle run. Compares with docs/PERFORMANCE_BUDGET.md.
param([int]$Settle = 35, [int]$Idle = 20)
. "$PSScriptRoot\common.ps1"
function Get-Ms($What) { [int](((Get-Log) -match "$What=(\d+)" | Select-Object -Last 1) -replace ".*$What=(\d+).*", '$1') }
function Median($v) { ($v | Sort-Object)[[int][Math]::Floor($v.Count / 2)] }
try {
  Set-Config "hide_windows_taskbar = false`n"
  $p = Start-Frame; [void](Wait-Until { (Get-Log) -match 'icons_ms' } 8000); Start-Sleep -Milliseconds 800; Stop-Frame; [void]$p.WaitForExit(3000)
  $bar = @(); $icons = @()
  foreach ($i in 1..7) {
    Remove-Item "$env:FRAME_HOME\frame.log"
    $p = Start-Frame; [void](Wait-Until { (Get-Log) -match 'icons_ms' } 8000)
    $bar += Get-Ms 'visible_ms'; $icons += Get-Ms 'icons_ms'; Stop-Frame; [void]$p.WaitForExit(3000); Start-Sleep -Milliseconds 250
  }
  "visible ms: $($bar -join ' ')   icons ms: $($icons -join ' ')"
  Check 'visible within 400 ms' ((Median $bar) -lt 400) "median $(Median $bar)"
  $late = 0..6 | ForEach-Object { $icons[$_] - $bar[$_] }
  Check 'cached icons at most 100 ms after the bar, every time' (($late | Measure-Object -Maximum).Maximum -le 100) "$($late -join ' ')"
  $p = Start-Frame; Start-Sleep -Seconds $Settle; $p.Refresh()
  $cpu = $p.TotalProcessorTime.TotalMilliseconds; Start-Sleep -Seconds $Idle; $p.Refresh()
  $used = $p.TotalProcessorTime.TotalMilliseconds - $cpu
  $private = (Get-CimInstance Win32_PerfFormattedData_PerfProc_Process -Filter "IDProcess=$($p.Id)").WorkingSetPrivate / 1MB
  Check "idle CPU under 16 ms in $Idle s" ($used -lt 16) "$used ms"
  Check 'private working set under 25 MB' ($private -lt 25) ('{0:n1} MB' -f $private)
  Check 'commit under 40 MB' ($p.PrivateMemorySize64 / 1MB -lt 40) ('{0:n1} MB' -f ($p.PrivateMemorySize64 / 1MB))
  Check 'at most 20 threads' ($p.Threads.Count -le 20) "$($p.Threads.Count)"
  "INFO  working set {0:n1} MB, exe {1:n2} MB" -f ($p.WorkingSet64 / 1MB), ((Get-Item $Exe).Length / 1MB)
  Stop-Frame; [void]$p.WaitForExit(3000)
} finally { Complete-Test }
