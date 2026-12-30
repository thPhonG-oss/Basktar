# Shared helpers. Dot-source this. Each script gets its own FRAME_HOME and stops only what it started.
param([string]$Exe = "$PSScriptRoot\..\..\target\release\frame.exe")
$ErrorActionPreference = 'Stop'
$Exe = [IO.Path]::GetFullPath($Exe)
Add-Type -TypeDefinition @'
using System; using System.Runtime.InteropServices; using System.Text;
public static class W {
  [StructLayout(LayoutKind.Sequential)] public struct R { public int l, t, r, b; public int w { get { return r - l; } } public int h { get { return b - t; } } public override string ToString() { return l + "," + t + " " + w + "x" + h; } }
  [StructLayout(LayoutKind.Sequential)] public struct P { public int x, y; }
  [StructLayout(LayoutKind.Sequential)] struct M { public uint cb; public R mon, work; public uint f; }
  [StructLayout(LayoutKind.Sequential)] struct A { public uint cb; public IntPtr h; public uint m, e; public R rc; public IntPtr l; }
  [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr v);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string t);
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out R r);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int w, int t, uint f);
  public static void Move(IntPtr h, int x, int y) { SetWindowPos(h, IntPtr.Zero, x, y, 0, 0, 0x15); }
  public static void Under(IntPtr h, IntPtr above) { SetWindowPos(h, above, 0, 0, 0, 0, 0x13); }
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(P p);
  [DllImport("user32.dll")] static extern IntPtr GetAncestor(IntPtr h, uint f);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] public static extern bool GetCursorPos(out P p);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] static extern void mouse_event(uint f, int x, int y, uint d, UIntPtr e);
  [DllImport("user32.dll")] static extern IntPtr MonitorFromPoint(P p, uint f);
  [DllImport("user32.dll")] static extern bool GetMonitorInfoW(IntPtr m, ref M i);
  [DllImport("user32.dll")] public static extern IntPtr PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern IntPtr SendMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern IntPtr GetDC(IntPtr h);
  [DllImport("gdi32.dll")] public static extern uint GetPixel(IntPtr dc, int x, int y);
  [DllImport("shell32.dll")] static extern UIntPtr SHAppBarMessage(uint m, ref A a);
  [DllImport("shcore.dll")] static extern int GetDpiForMonitor(IntPtr m, int t, out uint x, out uint y);
  [DllImport("user32.dll")] static extern void keybd_event(byte k, byte s, uint f, UIntPtr e);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern uint RegisterWindowMessageW(string s);
  public static void Hold(byte k) { keybd_event(k, 0, 0, UIntPtr.Zero); }
  public static void Release(byte k) { keybd_event(k, 0, 2, UIntPtr.Zero); }
  public static void Key(byte k) { keybd_event(k, 0, 1, UIntPtr.Zero); keybd_event(k, 0, 3, UIntPtr.Zero); }
  [DllImport("user32.dll")] public static extern bool ShowWindowAsync(IntPtr h, int how);
  [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
  [DllImport("kernel32.dll")] static extern IntPtr OpenProcess(uint a, bool i, int p);
  [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr h);
  [DllImport("ntdll.dll")] static extern int NtSuspendProcess(IntPtr h);
  [DllImport("ntdll.dll")] static extern int NtResumeProcess(IntPtr h);
  public static void Suspend(int p) { var h = OpenProcess(0x800, false, p); NtSuspendProcess(h); CloseHandle(h); }
  public static void Resume(int p) { var h = OpenProcess(0x800, false, p); NtResumeProcess(h); CloseHandle(h); }
  [DllImport("user32.dll")] public static extern bool IsHungAppWindow(IntPtr h);
  static A a() { var x = new A(); x.cb = (uint)Marshal.SizeOf(typeof(A)); return x; }
  static P pt(int x, int y) { P p; p.x = x; p.y = y; return p; }
  public static R Rect(IntPtr h) { R r; GetWindowRect(h, out r); return r; }
  public static string Class(IntPtr h) { var s = new StringBuilder(64); GetClassNameW(h, s, 64); return s.ToString(); }
  public static string At(int x, int y) { return Class(GetAncestor(WindowFromPoint(pt(x, y)), 2)); }
  public static R Work(int x, int y) { var i = new M(); i.cb = (uint)Marshal.SizeOf(typeof(M)); GetMonitorInfoW(MonitorFromPoint(pt(x, y), 2), ref i); return i.work; }
  public static uint Dpi(int x, int y) { uint a, b; GetDpiForMonitor(MonitorFromPoint(pt(x, y), 2), 0, out a, out b); return a; }
  // On a thread of its own: dragging a window of this script keeps the script busy until the button is up.
  public static void Pull(int x, int y, int to) { new System.Threading.Thread(() => { try { Go(x, y); Down(); for (int i = 1; i <= 12; i++) { System.Threading.Thread.Sleep(15); Go(x + (to - x) * i / 12, y); } System.Threading.Thread.Sleep(30); } finally { Up(); } }).Start(); }
  public static void Go(int x, int y) { SetCursorPos(x, y); mouse_event(1, 1, 0, 0, UIntPtr.Zero); mouse_event(1, -1, 0, 0, UIntPtr.Zero); }
  public static void Down() { mouse_event(2, 0, 0, 0, UIntPtr.Zero); }
  public static void Up() { mouse_event(4, 0, 0, 0, UIntPtr.Zero); }
  public static void RightDown() { mouse_event(8, 0, 0, 0, UIntPtr.Zero); }
  public static void RightUp() { mouse_event(16, 0, 0, 0, UIntPtr.Zero); }
  public static int TaskbarState() { var x = a(); return (int)SHAppBarMessage(4, ref x); }
  public static void SetTaskbarState(int s) { var x = a(); x.h = FindWindowW("Shell_TrayWnd", null); x.l = (IntPtr)s; SHAppBarMessage(10, ref x); }
}
'@
[void][W]::SetProcessDpiAwarenessContext([IntPtr](-4))
$script:Failed = 0
$script:Checked = 0
$script:Began = Get-Date
$script:Started = @()
$env:FRAME_HOME = Join-Path $env:TEMP "frame-test-$PID-$([Guid]::NewGuid().ToString('N').Substring(0,6))"
[void](New-Item -ItemType Directory $env:FRAME_HOME)

function Check([string]$What, [bool]$Ok, [string]$Detail = '') {
  $script:Checked++
  if (!$Ok) { $script:Failed++ }
  "$(if ($Ok) { 'PASS' } else { 'FAIL' })  $What$(if ($Detail) { "  [$Detail]" })"
}
# Polls because these are other processes; every wait has a limit.
function Wait-Until([scriptblock]$Test, [int]$Ms = 2000) {
  $sw = [Diagnostics.Stopwatch]::StartNew()
  while ($sw.ElapsedMilliseconds -lt $Ms) { if (& $Test) { return $true }; Start-Sleep -Milliseconds 25 }
  [bool](& $Test)
}
# Clicks the title bar of one of our own test windows, and nothing else.
function Click-Form($f) {
  [W]::Under($f.Handle, [IntPtr](-1)); [Windows.Forms.Application]::DoEvents()
  $x = $f.Left + 100; $y = $f.Top + 12
  if (!([W]::At($x, $y) -like 'WindowsForms*')) { throw 'a test window is covered' }
  [W]::Go($x, $y); [W]::Down(); [W]::Up(); [Windows.Forms.Application]::DoEvents()
  [W]::Under($f.Handle, [IntPtr](-2))
}
# Answers the question about Alt + Space too, unless the script does so itself.
function Set-Config([string]$Text) { if ($Text -match 'hide_windows_taskbar' -and $Text -notmatch 'alt_space') { $Text = "alt_space = false`n$Text" }; [IO.File]::WriteAllText("$env:FRAME_HOME\config.toml", $Text) }
function Get-Bar { [W]::FindWindowW('FrameBar', [NullString]::Value) }
function Get-Log { if (Test-Path "$env:FRAME_HOME\frame.log") { Get-Content "$env:FRAME_HOME\frame.log" } else { @() } }
function Start-Frame([string[]]$With = @()) {
  $p = if ($With) { Start-Process $Exe $With -PassThru } else { Start-Process $Exe -PassThru }
  [void]$p.Handle   # keeps ExitCode readable
  $script:Started += $p
  $p
}
function Stop-Frame { $q = Start-Frame '--quit'; [void]$q.WaitForExit(3000) }
function Complete-Test {
  foreach ($p in $script:Started) { if (!$p.HasExited) { Stop-Process -Id $p.Id -Force } }
  Remove-Item -LiteralPath $env:FRAME_HOME -Recurse -Force -ErrorAction SilentlyContinue
  "$($script:Checked) checks, $($script:Failed) failed"
  if ($script:Failed) { exit 1 }
}
