# Samples taskbar position, stacking and work area over time while Frame manages auto-hide itself.
param([string]$FrameArgs='--monitor 1 --autohide --reserve --guard --secs 7',[int]$Ms=6500,[int]$At=2800)
$src=Get-Content "$PSScriptRoot\autohide-test.ps1" -Raw; Invoke-Expression ([regex]::Match($src,"(?s)Add-Type -TypeDefinition @'.*?\n'@").Value)
[void][T]::SetProcessDpiAwarenessContext([IntPtr](-4)); $S='Shell_SecondaryTrayWnd'; $was=[T]::Get(); $c=New-Object T+P; [void][T]::GetCursorPos([ref]$c); $o="$PSScriptRoot\shots\tr.txt"
try { $p=Start-Process "$PSScriptRoot\target\native\release\frame-spike.exe" $FrameArgs -PassThru -NoNewWindow -RedirectStandardOutput $o; $w=[Diagnostics.Stopwatch]::StartNew(); $last=''; $moved=0
  while($w.ElapsedMilliseconds -lt $Ms){ $e=$w.ElapsedMilliseconds
    if($moved -eq 0 -and $e -gt $At){ [T]::Go(2100,1079); $moved=1; "$e  -- mouse to the edge" } elseif($moved -eq 1 -and $e -gt ($At+1800)){ [T]::Go(2880,500); $moved=2; "$e  -- mouse away" }
    $m=New-Object T+P; [void][T]::GetCursorPos([ref]$m); $l="tray=$([T]::Bar($S)) work=$([T]::Work(2500)) edge=$([T]::At(2100,1079)) order=$([T]::Order())"; if($l -ne $last){ "$e  $l  cursor=$($m.x),$($m.y)"; $last=$l }; Start-Sleep -Milliseconds 40 }
} finally { [void]$p.WaitForExit(4000); [T]::Set($was); [void][T]::SetCursorPos($c.x,$c.y); Remove-Item "$env:TEMP\frame-spike-taskbar.txt" -EA 0; Start-Sleep -Milliseconds 700; "end state=$([T]::Get()) work=$([T]::Work(2500))"; Get-Content $o | sls 'edge 3|work|autohide|guard' | % Line }
