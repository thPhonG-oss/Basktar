# Phase 0 comparison: startup (time until the window is visible) and idle resources.
param([int]$Runs=7,[int]$IdleSecs=20)
Add-Type -TypeDefinition @'
using System; using System.Diagnostics; using System.Runtime.InteropServices;
public static class B {
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern IntPtr FindWindowW(string c,string t);
 [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
 [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h,out uint p);
 public static double Launch(string exe,string args,string title,out Process p){
  var i=new ProcessStartInfo(exe,args){UseShellExecute=false,RedirectStandardOutput=true,RedirectStandardError=true,CreateNoWindow=true};
  var s=Stopwatch.StartNew(); p=Process.Start(i);
  while(s.ElapsedMilliseconds<8000){ var h=FindWindowW(null,title); uint q; if(h!=IntPtr.Zero&&IsWindowVisible(h)){GetWindowThreadProcessId(h,out q); if(q==p.Id) return s.Elapsed.TotalMilliseconds;} System.Threading.Thread.Sleep(1);} return -1; } }
'@
$t="$PSScriptRoot\target"
$cfg=@(
 @('native glass, iGPU device','native\release\native-bar.exe','--glass host --device hw','Spike bar'),
 @('native glass, iGPU then freed','native\release\native-bar.exe','--glass host --device hw --drop-device','Spike bar'),
 @('native glass, WARP device','native\release\native-bar.exe','--glass host --device warp','Spike bar'),
 @('native glass, no icons','native\release\native-bar.exe','--glass host --device none','Spike bar'),
 @('slint femtovg','slint\release\slint-bar.exe','','Slint spike bar'),
 @('slint software','slint-sw\release\slint-bar.exe','','Slint spike bar'),
 @('egui glow','egui\release\egui-bar.exe','','egui spike bar'))
$rows=foreach($c in $cfg){
  $ms=@(); for($i=0;$i -lt $Runs;$i++){ $p=$null; $ms+=[B]::Launch("$t\$($c[1])",$c[2],$c[3],[ref]$p); Start-Sleep -Milliseconds 250; if(!$p.HasExited){$p.Kill(); $p.WaitForExit()} }
  $p=$null; [void][B]::Launch("$t\$($c[1])",$c[2],$c[3],[ref]$p)
  [pscustomobject]@{Name=$c[0];First=$ms[0];Median=($ms|sort)[[int][math]::Floor($Runs/2)];P=$p;Exe=(Get-Item "$t\$($c[1])").Length}
}
Start-Sleep 5
$rows|%{ $_.P.Refresh(); $_|Add-Member T0 $_.P.TotalProcessorTime.TotalMilliseconds }
Start-Sleep $IdleSecs
$perf=Get-CimInstance Win32_PerfRawData_PerfProc_Process | group IDProcess -AsHashTable
$rows|%{ $_.P.Refresh(); $q=$_.P; [pscustomobject]@{Variant=$_.Name;'first ms'=[int]$_.First;'median ms'=[int]$_.Median;'priv WS MB'=[math]::Round($perf[[uint32]$q.Id][0].WorkingSetPrivate/1MB,1);'WS MB'=[math]::Round($q.WorkingSet64/1MB,1);'commit MB'=[math]::Round($q.PrivateMemorySize64/1MB,1);threads=$q.Threads.Count;"cpu ms/${IdleSecs}s"=[math]::Round($q.TotalProcessorTime.TotalMilliseconds-$_.T0,1);'exe MB'=[math]::Round($_.Exe/1MB,2)} }|Format-Table -AutoSize|Out-String -Width 200
$rows|%{ if(!$_.P.HasExited){$_.P.Kill()} }
