$x="$PSScriptRoot\target\native\release\frame-spike.exe"; $o="$PSScriptRoot\shots\fb.txt"; $r=@()
1..7|%{ $p=Start-Process $x '--monitor 1 --secs 1' -PassThru -NoNewWindow -RedirectStandardOutput $o; $p.WaitForExit(); $r+=[int]((Get-Content $o|sls 'ready_ms=(\d+)').Matches[0].Groups[1].Value) }
$p=Start-Process $x '--monitor 1 --secs 25' -PassThru -NoNewWindow -RedirectStandardOutput $o; Start-Sleep 4; $p.Refresh(); $c=$p.TotalProcessorTime.TotalMilliseconds; Start-Sleep 15; $p.Refresh()
$q=Get-CimInstance Win32_PerfRawData_PerfProc_Process -Filter "IDProcess=$($p.Id)"
"ready ms: $($r -join ' ') median $(($r|sort)[3])"; "private WS {0:n1} MB, WS {1:n1} MB, commit {2:n1} MB, threads {3}, cpu over 15 s idle {4} ms, exe {5:n2} MB" -f ($q.WorkingSetPrivate/1MB),($p.WorkingSet64/1MB),($p.PrivateMemorySize64/1MB),$p.Threads.Count,($p.TotalProcessorTime.TotalMilliseconds-$c),((Get-Item $x).Length/1MB)
Stop-Process -Id $p.Id
