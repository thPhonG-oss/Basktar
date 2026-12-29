# From the mouse arriving on a key to the key looking different on screen. Includes one poll of one pixel.
param([int]$Times = 20)
. "$PSScriptRoot\common.ps1"
$mouse = New-Object W+P; [void][W]::GetCursorPos([ref]$mouse)
Add-Type -AssemblyName System.Windows.Forms
try {
  Set-Config "hide_windows_taskbar = false`n"
  $p = Start-Frame; [void](Wait-Until { (Get-Log) -match 'visible_ms' } 3000)
  $ids = @{}; Get-Log | ForEach-Object { if ($_ -match 'monitor (\S+) \S+ at (-?\d+),') { $ids[[int]$matches[2]] = $matches[1] } }
  Stop-Frame; [void]$p.WaitForExit(3000)
  $dc = [W]::GetDC([IntPtr]::Zero); $hz = @{ 0 = 0 }
  foreach ($m in [Windows.Forms.Screen]::AllScreens) {
    Set-Config "hide_windows_taskbar = false`nmonitor = '$($ids[$m.Bounds.X])'`n"
    Remove-Item "$env:FRAME_HOME\frame.log"
    $p = Start-Frame; [void](Wait-Until { (Get-Log) -match 'icons_ms' } 8000)
    $r = [W]::Rect((Get-Bar)); $s = [W]::Dpi($r.l + 50, $r.t) / 96
    $y = $r.b - [int](28 * $s); $key = [int]($r.l + (116 + 54) * $s); $x = $key + [int](24 * $s); $px = $key + [int](5 * $s)
    $sw = [Diagnostics.Stopwatch]::StartNew(); foreach ($i in 1..50) { [void][W]::GetPixel($dc, $px, $y) }; $poll = $sw.Elapsed.TotalMilliseconds / 50
    $all = foreach ($i in 1..$Times) {
      [W]::Go($x, $r.t - 200); Start-Sleep -Milliseconds (230 + 7 * $i % 17)
      $was = [W]::GetPixel($dc, $px, $y); $sw.Restart(); [W]::Go($x, $y)
      while ([W]::GetPixel($dc, $px, $y) -eq $was -and $sw.ElapsedMilliseconds -lt 500) { }
      [Math]::Round($sw.Elapsed.TotalMilliseconds, 1)
    }
    $sorted = $all | Sort-Object; $mid = $sorted[[int]($Times / 2)]
    "$([int]($s * 100))% monitor at $($m.Bounds.X): median $mid ms, worst $($sorted[-1]) ms, one poll $([Math]::Round($poll, 1)) ms"
    Check "answers within two frames at 60 Hz" ($mid -le 33 + $poll)
    Stop-Frame; [void]$p.WaitForExit(3000)
  }
} finally { [void][W]::SetCursorPos($mouse.x, $mouse.y); Complete-Test }
