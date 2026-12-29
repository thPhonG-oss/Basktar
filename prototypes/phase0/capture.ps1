# Captures only the area covered by the spike's own test card, never the rest of the desktop.
param([string]$Name,[string]$BarArgs,[double]$Wait=1.5)
$dir=Join-Path $PSScriptRoot 'shots'; New-Item -ItemType Directory -Force $dir | Out-Null
Add-Type -Namespace W -Name D -MemberDefinition '[DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr v);'
[void][W.D]::SetProcessDpiAwarenessContext([IntPtr](-4))
Add-Type -AssemblyName System.Drawing
$out=[IO.Path]::GetTempFileName(); $err=[IO.Path]::GetTempFileName()
$p=Start-Process (Join-Path $PSScriptRoot 'target\native\release\native-bar.exe') -ArgumentList (($BarArgs -split ',')+@('--pattern','--secs','6')) -PassThru -NoNewWindow -RedirectStandardOutput $out -RedirectStandardError $err
Start-Sleep $Wait
$line=Get-Content $out; "$Name | $line | $(Get-Content $err)"
if($line -match 'rect=(-?\d+),(-?\d+),(\d+),(\d+) dpi=(\d+)'){
  $s=[int]$matches[5]/96; $m=[int](40*$s)-2; $b=[int](12*$s)-2
  $w=[int]$matches[3]+2*$m; $h=[int]$matches[4]+$m+$b
  $bmp=[Drawing.Bitmap]::new($w,$h); $g=[Drawing.Graphics]::FromImage($bmp)
  $g.CopyFromScreen([int]$matches[1]-$m,[int]$matches[2]-$m,0,0,$bmp.Size); $bmp.Save((Join-Path $dir "$Name.png")); $g.Dispose()
}
if(!$p.HasExited){ Stop-Process -Id $p.Id }
