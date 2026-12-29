# Memory DWM holds on our behalf (it is not in our own process numbers).
$exe="$PSScriptRoot\target\native\release\native-bar.exe"; $dwm=(Get-Process dwm).Id
function M { [math]::Round((Get-CimInstance Win32_PerfRawData_PerfProc_Process -Filter "IDProcess=$dwm").WorkingSetPrivate/1MB,1) }
1..3|%{ $a=M; $p=Start-Process $exe '--glass host --device warp' -PassThru -WindowStyle Hidden; Start-Sleep 2; $b=M; $p.Kill(); Start-Sleep 2; "without=$a with=$b after=$(M)" }
