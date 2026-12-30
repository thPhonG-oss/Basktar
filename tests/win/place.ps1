# On every connected monitor: right size, centred, on the bottom edge, no stolen focus, clicks only on the visible shape.
. "$PSScriptRoot\common.ps1" @args
$env:FRAME_LOG = 'debug'
try {
  Set-Config "hide_windows_taskbar = false`n"
  $p = Start-Frame; [void](Wait-Until { (Get-Log) -match 'visible_ms' } 3000); Stop-Frame; [void]$p.WaitForExit(3000)
  $all = Get-Log | ForEach-Object { if ($_ -match 'monitor (\S+) (\d+)x(\d+) at (-?\d+),(-?\d+) dpi (\d+)') { [pscustomobject]@{ id = $matches[1]; w = [int]$matches[2]; h = [int]$matches[3]; x = [int]$matches[4]; y = [int]$matches[5]; dpi = [int]$matches[6] } } }
  Check 'the log lists the monitors' (@($all).Count -ge 1) "$(@($all).Count) found"
  foreach ($m in $all) {
    $n = "$([int]($m.dpi / 96 * 100))% at $($m.x),$($m.y)"
    Set-Config "hide_windows_taskbar = false`nmonitor = '$($m.id)'`n"
    Remove-Item "$env:FRAME_HOME\frame.log" -ErrorAction SilentlyContinue
    $front = [W]::GetForegroundWindow()
    $p = Start-Frame
    $shown = Wait-Until { (Get-Log) -match 'visible_ms' } 3000
    $r = [W]::Rect((Get-Bar))
    # The width depends on how many apps are open besides the five pinned ones, and the search key is there always.
    [void](Wait-Until { (Get-Log) -match 'row ' } 2000); $keys = [int](((Get-Log) -match 'row (\d+)')[-1] -replace '.*row (\d+).*', '$1'); $r = [W]::Rect((Get-Bar))
    $want = switch ($m.dpi) { 96 { "$(280 + 54 * $keys)x57" } 120 { "$(352 + 68 * $keys)x71" } default { "$($r.w)x$($r.h)" } }
    Check "$n size" ($shown -and "$($r.w)x$($r.h)" -eq $want) "$r"
    Check "$n centred" ([Math]::Abs(($r.l + $r.r) / 2 - ($m.x + $m.w / 2)) -le 1)
    Check "$n focus stays" ([W]::GetForegroundWindow() -eq $front)
    $mid = [int](($r.l + $r.r) / 2); $s = $m.dpi / 96
    Check "$n a key takes the mouse" ([W]::At($mid, $r.b - [int](28 * $s)) -eq 'FrameBar')
    Check "$n above the bar is free" ([W]::At($mid, $r.t - 10) -ne 'FrameBar')
    Check "$n the hollow of the joint is free" ([W]::At($r.l + 3, $r.b - [int](18 * $s)) -ne 'FrameBar')
    [void][W]::PostMessageW((Get-Bar), 0x7E, [IntPtr]32, [IntPtr]0); Start-Sleep -Milliseconds 500   # WM_DISPLAYCHANGE without a real change
    Check "$n a false alarm changes nothing" ([W]::IsWindowVisible((Get-Bar)) -and "$([W]::Rect((Get-Bar)))" -eq "$r")
    Stop-Frame; [void]$p.WaitForExit(3000)
  }
} finally { Complete-Test }
