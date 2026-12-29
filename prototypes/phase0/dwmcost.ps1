# DWM cost of blur when content behind the bar moves. Interleaved A/B so desktop noise hits both arms.
$exe="$PSScriptRoot\target\native\release\native-bar.exe"; $dwm=(Get-Process dwm).Id
function Cpu { (Get-CimInstance Win32_PerfRawData_PerfProc_Process -Filter "IDProcess=$dwm").PercentProcessorTime/1e4 }
$r=foreach($round in 1..3){ foreach($g in 'solid','host'){
  $p=Start-Process $exe "--glass $g --pattern --animate" -PassThru -WindowStyle Hidden; Start-Sleep 1
  $c0=Cpu; $sw=[Diagnostics.Stopwatch]::StartNew(); $gpu=@()
  while($sw.Elapsed.TotalSeconds -lt 6){ $gpu+=((Get-Counter "\GPU Engine(pid_${dwm}_*engtype_3D)\Utilization Percentage" -EA SilentlyContinue).CounterSamples|measure CookedValue -Sum).Sum }
  $ms=((Cpu)-$c0)/$sw.Elapsed.TotalSeconds; $p.Kill(); Start-Sleep -Milliseconds 400
  [pscustomobject]@{round=$round;glass=$g;'dwm cpu % of one core'=[math]::Round($ms/10,2);'dwm gpu %'=[math]::Round(($gpu|measure -Average).Average,2)} } }
$r|Format-Table -Auto|Out-String
