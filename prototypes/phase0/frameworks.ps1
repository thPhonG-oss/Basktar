# Moves each framework window over the test card and captures only the card.
Add-Type -Namespace W -Name D -MemberDefinition '[DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr v);[DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern IntPtr FindWindowW(string c,string t);[DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h,IntPtr a,int x,int y,int w,int hh,uint f);'
[void][W.D]::SetProcessDpiAwarenessContext([IntPtr](-4)); Add-Type -AssemblyName System.Drawing
$t="$PSScriptRoot\target"
foreach($c in @(@('slint-femtovg','slint\release\slint-bar.exe','Slint spike bar'),@('slint-software','slint-sw\release\slint-bar.exe','Slint spike bar'),@('egui','egui\release\egui-bar.exe','egui spike bar'))){
  $n=Start-Process "$t\native\release\native-bar.exe" '--glass solid --device none --pattern --secs 8' -PassThru -WindowStyle Hidden
  $p=Start-Process "$t\$($c[1])" -PassThru -WindowStyle Hidden; Start-Sleep 1.5
  $h=[W.D]::FindWindowW([NullString]::Value,$c[2]); $card=[W.D]::FindWindowW('SpikePattern',[NullString]::Value); $bar=[W.D]::FindWindowW('SpikeBar',[NullString]::Value)
  [void][W.D]::SetWindowPos($bar,[IntPtr]0,0,0,0,0,0x97)   # hide native bar, keep the card
  [void][W.D]::SetWindowPos($h,[IntPtr](-1),757,930,0,0,0x51); Start-Sleep 1
  "$($c[0]) hwnd=$h bar=$bar card=$card"
  $b=[Drawing.Bitmap]::new(500,136); $g=[Drawing.Graphics]::FromImage($b); $g.CopyFromScreen(709,882,0,0,$b.Size); $b.Save("$PSScriptRoot\shots\$($c[0]).png")
  $p,$n|%{ if(!$_.HasExited){$_.Kill()} }
}
