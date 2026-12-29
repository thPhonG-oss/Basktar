# Turns on auto-hide for the Windows taskbar for a few seconds, checks how it shares the bottom edge
# with Frame, and always restores the previous state. Reads window positions only; takes no captures.
param([string]$Extra='',[switch]$PreShow)
Add-Type -TypeDefinition @'
using System; using System.Collections.Generic; using System.Runtime.InteropServices; using System.Text;
public static class T {
 [StructLayout(LayoutKind.Sequential)] public struct R { public int l,t,r,b; public override string ToString(){ return l+","+t+" "+(r-l)+"x"+(b-t);} }
 [StructLayout(LayoutKind.Sequential)] public struct P { public int x,y; }
 [StructLayout(LayoutKind.Sequential)] struct A { public uint cb; public IntPtr h; public uint m,e; public R rc; public IntPtr l; }
 [StructLayout(LayoutKind.Sequential)] struct M { public uint cb; public R mon,work; public uint f; }
 [DllImport("shell32.dll")] static extern UIntPtr SHAppBarMessage(uint m,ref A a);
 [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr v);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern IntPtr FindWindowW(string c,string t);
 [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h,out R r);
 [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(P p);
 [DllImport("user32.dll")] static extern IntPtr GetAncestor(IntPtr h,uint f);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern int GetClassNameW(IntPtr h,StringBuilder s,int n);
 [DllImport("user32.dll")] public static extern bool GetCursorPos(out P p); [DllImport("user32.dll")] public static extern bool SetCursorPos(int x,int y);
 [DllImport("user32.dll")] static extern void mouse_event(uint f,int x,int y,uint d,UIntPtr e);
 [DllImport("user32.dll")] static extern IntPtr GetTopWindow(IntPtr h); [DllImport("user32.dll")] static extern IntPtr GetWindow(IntPtr h,uint c);
 [DllImport("user32.dll")] static extern IntPtr MonitorFromPoint(P p,uint f); [DllImport("user32.dll")] static extern bool GetMonitorInfoW(IntPtr m,ref M i);
 static A a(){ var x=new A(); x.cb=(uint)Marshal.SizeOf(typeof(A)); return x; }
 public static int Get(){ var x=a(); return (int)SHAppBarMessage(4,ref x); }
 public static void Set(int s){ var x=a(); x.h=FindWindowW("Shell_TrayWnd",null); x.l=(IntPtr)s; SHAppBarMessage(10,ref x); }
 public static string Bar(string c){ R r; var h=FindWindowW(c,null); return h==IntPtr.Zero?"none":(GetWindowRect(h,out r)?r.ToString():"?"); }
 public static string At(int x,int y){ P p; p.x=x;p.y=y; var h=GetAncestor(WindowFromPoint(p),2); var s=new StringBuilder(64); GetClassNameW(h,s,64); return s.ToString(); }
 public static string Work(int x){ P p; p.x=x;p.y=500; var i=new M(); i.cb=(uint)Marshal.SizeOf(typeof(M)); GetMonitorInfoW(MonitorFromPoint(p,2),ref i); return i.work.ToString(); }
 public static void Go(int x,int y){ SetCursorPos(x,y); mouse_event(1,1,0,0,UIntPtr.Zero); mouse_event(1,-1,0,0,UIntPtr.Zero); }
 public static string Order(){ var o=new List<string>(); for(var h=GetTopWindow(IntPtr.Zero);h!=IntPtr.Zero&&o.Count<3;h=GetWindow(h,2)){ var s=new StringBuilder(64); GetClassNameW(h,s,64); var c=s.ToString(); if(c=="Shell_SecondaryTrayWnd"||c=="FrameShell") o.Add(c); } return string.Join(" > ",o); }
}
'@
[void][T]::SetProcessDpiAwarenessContext([IntPtr](-4))
$was=[T]::Get(); $c=New-Object T+P; [void][T]::GetCursorPos([ref]$c); $p=$null; $S='Shell_SecondaryTrayWnd'
"before: state=$was tray=$([T]::Bar($S)) work=$([T]::Work(2500))"
try {
  [T]::Set($was -bor 1); Start-Sleep -Milliseconds 1500
  "auto-hide on: state=$([T]::Get()) tray=$([T]::Bar($S)) work=$([T]::Work(2500)) main tray=$([T]::Bar('Shell_TrayWnd'))"
  if($PreShow){ [T]::Go(2100,1079); Start-Sleep -Milliseconds 1200; "taskbar called up first: tray=$([T]::Bar($S))" }
  $p=Start-Process "$PSScriptRoot\target\native\release\frame-spike.exe" "--monitor 1 --reserve --secs 9 $Extra" -PassThru -NoNewWindow -RedirectStandardOutput "$PSScriptRoot\shots\ah.txt"; Start-Sleep -Milliseconds 1800
  if($PreShow){ [T]::Go(2880,500); Start-Sleep -Milliseconds 1200 }
  "with Frame: work=$([T]::Work(2500)) tray=$([T]::Bar($S)) order=$([T]::Order())"
  "bottom row: under the bar=$([T]::At(2880,1079)) beside the bar=$([T]::At(2100,1079))"
  [T]::Go(2100,1079); Start-Sleep -Milliseconds 1300; "mouse at the edge, beside the bar: tray=$([T]::Bar($S)) order=$([T]::Order()) at(2100,1060)=$([T]::At(2100,1060)) at(2880,1050)=$([T]::At(2880,1050))"
  [T]::Go(2880,500); Start-Sleep -Milliseconds 1500; "mouse away: tray=$([T]::Bar($S)) order=$([T]::Order())"
  [T]::Go(2880,1079); Start-Sleep -Milliseconds 1300; "mouse at the edge, on the bar: tray=$([T]::Bar($S)) at(2880,1050)=$([T]::At(2880,1050))"
  [T]::Go(2880,500); Start-Sleep -Milliseconds 900; "at the end: tray=$([T]::Bar($S)) order=$([T]::Order())"
} finally {
  if($p -and !$p.HasExited){ [void]$p.WaitForExit(5000); if(!$p.HasExited){ Stop-Process -Id $p.Id } }
  [T]::Set($was); [void][T]::SetCursorPos($c.x,$c.y); Start-Sleep -Milliseconds 1500
  "restored: state=$([T]::Get()) tray=$([T]::Bar($S)) work=$([T]::Work(2500)) main work=$([T]::Work(500))"
}
