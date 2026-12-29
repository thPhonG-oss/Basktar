# Runs the Frame spike over its own backdrop and captures only the monitor that backdrop covers.
param([int]$Monitor=1,[string]$Name='frame',[int]$Secs=5,[string]$Extra='')
$x="$PSScriptRoot\target\native\release\frame-spike.exe"; $shots="$PSScriptRoot\shots"
Add-Type -Namespace W -Name D -MemberDefinition '[DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr v);'
[void][W.D]::SetProcessDpiAwarenessContext([IntPtr](-4)); Add-Type -AssemblyName System.Drawing
$kids=@(); foreach($t in 'Frame test A','Frame test B'){ $kids+=Start-Process $x "--dummy `"$t`"" -PassThru -NoNewWindow }
$kids+=Start-Process C:\Windows\System32\charmap.exe -PassThru; Start-Sleep -Milliseconds 900
$out="$shots\$Name.txt"
$p=Start-Process $x "--monitor $Monitor --backdrop `"$shots\wall\ember.bgra`" --demo --secs $Secs --paint `"Character Map`" --paint `"Frame test A`" --paint `"Frame test B`" $Extra" -PassThru -NoNewWindow -RedirectStandardOutput $out -RedirectStandardError "$shots\$Name.err.txt"
$sw=[Diagnostics.Stopwatch]::StartNew(); $r=$null
while(!$r -and $sw.ElapsedMilliseconds -lt 3000){ Start-Sleep -Milliseconds 40; $l=Get-Content $out -EA 0 | ? {$_ -match 'screen=(-?\d+),(-?\d+) (\d+)x(\d+)'}; if($l){ $r=1..4|%{[int]$matches[$_]} } }
$t0=$sw.ElapsedMilliseconds
function Shot($n){ $b=[Drawing.Bitmap]::new($r[2],$r[3]); $g=[Drawing.Graphics]::FromImage($b); $g.CopyFromScreen($r[0],$r[1],0,0,$b.Size); $b.Save("$shots\$Name-$n.png"); $g.Dispose(); $b.Dispose() }
foreach($s in @(@('rest',900),@('growing',1590),@('open',2250),@('moved',3100),@('closed',4200))){ $d=$s[1]-($sw.ElapsedMilliseconds-$t0); if($d -gt 0){Start-Sleep -Milliseconds $d}; Shot $s[0] }
$p.WaitForExit(6000)|Out-Null; $kids|%{ if(!$_.HasExited){ Stop-Process -Id $_.Id } }
Get-Content $out,"$shots\$Name.err.txt"
