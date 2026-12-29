# Frame turns auto-hide on and off by itself: normal exit, then a kill followed by a normal run. Always restores.
$src=Get-Content "$PSScriptRoot\autohide-test.ps1" -Raw; $code=[regex]::Match($src,"(?s)Add-Type -TypeDefinition @'.*?\n'@").Value; Invoke-Expression $code
[void][T]::SetProcessDpiAwarenessContext([IntPtr](-4)); $x="$PSScriptRoot\target\native\release\frame-spike.exe"; $o="$PSScriptRoot\shots\sh.txt"; $S='Shell_SecondaryTrayWnd'
$was=[T]::Get(); $c=New-Object T+P; [void][T]::GetCursorPos([ref]$c); "before: state=$was"
function Run($n){ Start-Process $x "--monitor 1 --autohide --reserve --guard --secs $n" -PassThru -NoNewWindow -RedirectStandardOutput $o }
try {
  $p=Run 7; Start-Sleep -Milliseconds 2600
  "running: state=$([T]::Get()) tray=$([T]::Bar($S)) work=$([T]::Work(2500))"
  foreach($at in 2100,2880){ [T]::Go($at,1079); Start-Sleep -Milliseconds 1000; "mouse at $at,1079: tray=$([T]::Bar($S)) over=$([T]::At($at,1079))"; [T]::Go(2880,500); Start-Sleep -Milliseconds 300 }
  [void]$p.WaitForExit(6000); Start-Sleep -Milliseconds 700; "after a normal exit: state=$([T]::Get())"; Get-Content $o | sls autohide,guard | % Line
  $p=Run 20; Start-Sleep -Milliseconds 1800; Stop-Process -Id $p.Id; Start-Sleep -Milliseconds 700; "after a kill: state=$([T]::Get()) work=$([T]::Work(2500))"
  [T]::Go(2100,1079); Start-Sleep -Milliseconds 1100; "after a kill, mouse at the edge: tray=$([T]::Bar($S))"; [T]::Go(2880,500)
  $p=Run 2; [void]$p.WaitForExit(6000); Start-Sleep -Milliseconds 700; "after the next run: state=$([T]::Get())"; Get-Content $o | sls autohide | % Line
} finally { if($p -and !$p.HasExited){ Stop-Process -Id $p.Id }; [T]::Set($was); [void][T]::SetCursorPos($c.x,$c.y); Remove-Item "$env:TEMP\frame-spike-taskbar.txt" -EA 0; Start-Sleep -Milliseconds 900; "end: state=$([T]::Get()) tray=$([T]::Bar($S)) work=$([T]::Work(2500)) main=$([T]::Work(500))" }
