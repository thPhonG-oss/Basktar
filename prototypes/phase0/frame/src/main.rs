//! THROWAWAY spike for the black Frame design. No blur, no UI framework.
//! The bar sits on the screen edge; there is no border around the screen.
//! Checks: a shape that grows with a clip animation run by DWM,
//! coloured edges on other processes' windows, exact gaps, space reserved at the bottom.
//! --autohide turns on auto-hide for the Windows taskbar and restores it on exit, or on the next start after a crash.
//! --guard keeps the auto-hidden Windows taskbar from popping up over the bar.
//! frame-spike [--guard] [--monitor N] [--backdrop FILE] [--demo] [--reserve] [--paint TITLE]... [--secs N]
//! frame-spike --dummy TITLE        a plain window in its own process, to paint and arrange
use std::{cell::RefCell, mem::size_of};
use windows::{
    Graphics::{DirectX::{DirectXAlphaMode, DirectXPixelFormat}, SizeInt32},
    UI::{Color, Composition::{*, Desktop::DesktopWindowTarget}},
    Win32::{
        Foundation::*,
        Graphics::{Direct2D::{Common::*, *}, Direct3D::*, Direct3D11::*, DirectWrite::*, Dwm::*, Dxgi::{Common::*, *}, Gdi::*},
        System::{Com::*, LibraryLoader::GetModuleHandleW, SystemInformation::*, Threading::*, WinRT::{*, Composition::*}},
        UI::{Accessibility::*, HiDpi::*, Shell::*, WindowsAndMessaging::*},
    },
    core::*,
};
use windows_numerics::{Vector2, Vector3};

const GUARD_H: f32 = 2.0; // invisible strip that keeps the mouse off the hidden Windows taskbar
const JOINT: f32 = 22.0; // concave joint between the bar and the screen edge
const BAR_W: f32 = 860.0;
const REST: f32 = 56.0;
const OPEN: f32 = 364.0;
const KEY: (f32, f32, f32) = (48.0, 44.0, 6.0); // width, height, gap
const GLOW: [f32; 3] = [255.0, 210.0, 168.0];
const KEYS: [&str; 7] = [
    r"C:\Windows\explorer.exe", r"shell:AppsFolder\Microsoft.WindowsNotepad_8wekyb3d8bbwe!App",
    r"shell:AppsFolder\Microsoft.WindowsTerminal_8wekyb3d8bbwe!App", r"shell:AppsFolder\Microsoft.WindowsCalculator_8wekyb3d8bbwe!App",
    r"shell:AppsFolder\Microsoft.WindowsStore_8wekyb3d8bbwe!App", r"shell:AppsFolder\Microsoft.WindowsAlarms_8wekyb3d8bbwe!App",
    r"shell:AppsFolder\windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel",
];

fn args(name: &str) -> Vec<String> { let a: Vec<String> = std::env::args().collect(); a.windows(2).filter(|w| w[0] == name).map(|w| w[1].clone()).collect() }
fn flag(name: &str) -> bool { std::env::args().any(|x| x == name) }
fn v2(x: f32, y: f32) -> Vector2 { Vector2 { x, y } }
fn v3(x: f32, y: f32) -> Vector3 { Vector3 { x, y, z: 0.0 } }

/// Distance from a point to a rounded rectangle centred at (cx, cy). Negative is inside.
fn sdf(x: f32, y: f32, cx: f32, cy: f32, hw: f32, hh: f32, r: f32) -> f32 {
    let (qx, qy) = ((x - cx).abs() - hw + r, (y - cy).abs() - hh + r);
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
}
/// Draw by formula into premultiplied BGRA. `f` returns straight r, g, b (0..255) and alpha (0..1).
fn raster(w: i32, h: i32, f: impl Fn(f32, f32) -> [f32; 4]) -> Vec<u8> {
    (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).flat_map(|(x, y)| { let c = f(x as f32 + 0.5, y as f32 + 0.5); let a = c[3].clamp(0.0, 1.0); [c[2] * a, c[1] * a, c[0] * a, 255.0 * a].map(|v| v.round() as u8) }).collect()
}

/// Shell icon as premultiplied BGRA. Slow (tens of ms), so it runs on the worker thread.
fn icon_pixels(path: &str, px: i32) -> Result<Vec<u8>> {
    unsafe {
        let f: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(path), None)?;
        let bmp = f.GetImage(SIZE { cx: px, cy: px }, SIIGBF_ICONONLY)?;
        let mut bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: px, biHeight: -px, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        let mut buf = vec![0u8; (px * px * 4) as usize];
        let dc = GetDC(None);
        GetDIBits(dc, bmp, 0, px as u32, Some(buf.as_mut_ptr().cast()), &mut bi, DIB_RGB_COLORS);
        ReleaseDC(None, dc);
        let _ = DeleteObject(bmp.into());
        // Some icons come back with straight alpha. A colour brighter than its alpha proves it.
        if buf.chunks_exact(4).any(|p| p[..3].iter().any(|c| *c > p[3])) {
            for p in buf.chunks_exact_mut(4) { let a = p[3] as u32; for c in &mut p[..3] { *c = (*c as u32 * a / 255) as u8; } }
        }
        Ok(buf)
    }
}
type IconPair = (usize, Result<Vec<u8>>, Result<Vec<u8>>);
const WM_ICON: u32 = WM_APP + 2;

struct Draw { c: Compositor, gfx: CompositionGraphicsDevice, dw: IDWriteFactory }
impl Draw {
    fn new(c: &Compositor) -> Result<Self> {
        unsafe {
            let mut dev = None; // software device: one-time uploads only, DWM still composites on the GPU
            D3D11CreateDevice(None, D3D_DRIVER_TYPE_WARP, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut dev), None, None)?;
            let f: ID2D1Factory1 = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let d = f.CreateDevice(&dev.unwrap().cast::<IDXGIDevice>()?)?;
            Ok(Self { c: c.clone(), gfx: c.cast::<ICompositorInterop>()?.CreateGraphicsDevice(&d)?, dw: DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)? })
        }
    }
    fn surface(&self, w: i32, h: i32, f: impl FnOnce(&ID2D1DeviceContext, f32, f32) -> Result<()>) -> Result<SpriteVisual> {
        unsafe {
            let s = self.gfx.CreateDrawingSurface2(SizeInt32 { Width: w, Height: h }, DirectXPixelFormat::B8G8R8A8UIntNormalized, DirectXAlphaMode::Premultiplied)?;
            let i: ICompositionDrawingSurfaceInterop = s.cast()?;
            let mut o = POINT::default();
            let dc: ID2D1DeviceContext = i.BeginDraw(None, &mut o)?;
            dc.Clear(None);
            let r = f(&dc, o.x as f32, o.y as f32);
            i.EndDraw()?;
            r?;
            let v = self.c.CreateSpriteVisual()?;
            v.SetSize(v2(w as f32, h as f32))?;
            v.SetBrush(&self.c.CreateSurfaceBrushWithSurface(&s)?)?;
            Ok(v)
        }
    }
    fn pixels(&self, w: i32, h: i32, px: &[u8]) -> Result<SpriteVisual> {
        self.surface(w, h, |dc, x, y| unsafe {
            let p = D2D1_BITMAP_PROPERTIES1 { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96.0, dpiY: 96.0, ..Default::default() };
            let b = dc.CreateBitmap(D2D_SIZE_U { width: w as u32, height: h as u32 }, Some(px.as_ptr().cast()), w as u32 * 4, &p)?;
            dc.DrawBitmap(&b, Some(&D2D_RECT_F { left: x, top: y, right: x + w as f32, bottom: y + h as f32 }), 1.0, D2D1_INTERPOLATION_MODE_LINEAR, None, None);
            Ok(())
        })
    }
    fn text(&self, t: &str, size: f32, weight: i32, color: [f32; 3], w: i32, h: i32) -> Result<SpriteVisual> {
        self.surface(w, h, |dc, x, y| unsafe {
            let f = self.dw.CreateTextFormat(w!("Segoe UI Variable Text"), None, DWRITE_FONT_WEIGHT(weight), DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size, w!("en-us"))?;
            f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            let b = dc.CreateSolidColorBrush(&D2D1_COLOR_F { r: color[0], g: color[1], b: color[2], a: 1.0 }, None)?;
            let s: Vec<u16> = t.encode_utf16().collect();
            dc.DrawText(&s, &f, &D2D_RECT_F { left: x, top: y, right: x + w as f32, bottom: y + h as f32 }, &b, D2D1_DRAW_TEXT_OPTIONS_NONE, DWRITE_MEASURING_MODE_NATURAL);
            Ok(())
        })
    }
    fn black(&self, w: f32, h: f32) -> Result<SpriteVisual> { let v = self.c.CreateSpriteVisual()?; v.SetSize(v2(w, h))?; v.SetBrush(&self.c.CreateColorBrushWithColor(Color { A: 255, R: 0, G: 0, B: 0 })?)?; Ok(v) }
}

struct Ui { bar: HWND, screen: RECT, s: f32, w: i32, h: i32, clip: RectangleClip, glow: SpriteVisual, comp: Compositor, ease: CubicBezierEasingFunction, x0: f32, draw: Draw, kids: VisualCollection, small: i32, large: i32, slots: Vec<(usize, i32, Vector3)>, left: usize, _t: Vec<DesktopWindowTarget> }
thread_local!(static UI: RefCell<Option<Ui>> = const { RefCell::new(None) }; static GUARD: RefCell<Option<Guard>> = const { RefCell::new(None) }; static BACK: RefCell<Vec<u8>> = const { RefCell::new(vec![]) });

/// Remembers the taskbar's own setting in a file, so a crash cannot lose it.
struct AutoHide { was: usize, note: std::path::PathBuf }
impl AutoHide {
    fn call(msg: u32, state: usize) -> usize { unsafe { let mut a = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: FindWindowW(w!("Shell_TrayWnd"), None).unwrap_or_default(), lParam: LPARAM(state as isize), ..Default::default() }; SHAppBarMessage(msg, &mut a) } }
    fn start() -> std::io::Result<Self> {
        let note = std::env::temp_dir().join("frame-spike-taskbar.txt");
        // A note left behind means the last run never restored the setting. Trust it over the current state.
        let left = std::fs::read_to_string(&note).ok().and_then(|t| t.trim().parse().ok());
        let was = left.unwrap_or_else(|| Self::call(ABM_GETSTATE, 0));
        println!("autohide: original state {was}{}", if left.is_some() { ", recovered after a crash" } else { "" });
        std::fs::write(&note, was.to_string())?; // write first, change second
        Self::call(ABM_SETSTATE, was | ABS_AUTOHIDE as usize);
        Ok(Self { was, note })
    }
}
impl Drop for AutoHide { fn drop(&mut self) { Self::call(ABM_SETSTATE, self.was); let _ = std::fs::remove_file(&self.note); println!("autohide: restored to {}", self.was); } }

/// Windows raises its taskbar above us each time it slides up. When it has slid back down, go above it again.
struct Guard { tray: HWND, ours: Vec<HWND>, bottom: i32, raised: u32, hook: HWINEVENTHOOK }
impl Drop for Guard { fn drop(&mut self) { unsafe { let _ = UnhookWinEvent(self.hook); } println!("guard: went back on top {} times", self.raised); } }
extern "system" fn tray_moved(_: HWINEVENTHOOK, _: u32, h: HWND, obj: i32, _: i32, _: u32, _: u32) {
    if obj != 0 { return }
    GUARD.with_borrow_mut(|g| if let Some(g) = g.as_mut().filter(|g| g.tray == h) { unsafe {
        let mut r = RECT::default();
        let _ = GetWindowRect(h, &mut r);
        if r.top < g.bottom - 4 { return } // still showing: the person asked for it, leave it alone
        for w in &g.ours { let _ = SetWindowPos(*w, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); }
        g.raised += 1;
    } });
}

impl Ui {
    /// Only the visible shape takes clicks. The window itself never moves or resizes.
    fn hit(&self, height: f32) { unsafe { let r = CreateRectRgn(0, self.h - (height * self.s) as i32, self.w, self.h); SetWindowRgn(self.bar, Some(r), false); } }
    fn grow(&self, height: f32, ms: u64) -> Result<()> {
        let a = self.comp.CreateScalarKeyFrameAnimation()?;
        a.InsertKeyFrameWithEasingFunction(1.0, (OPEN - height) * self.s, &self.ease)?;
        a.SetDuration(std::time::Duration::from_millis(ms).try_into().unwrap())?;
        self.clip.StartAnimation(h!("Top"), &a)
    }
    fn select(&self, i: usize) -> Result<()> { self.glow.SetOffset(v3(self.x0 + i as f32 * (KEY.0 + KEY.2) * self.s, self.glow.Offset()?.y)) }
    fn under(&self, name: &str, x: i32, y: i32) {
        unsafe { let h = WindowFromPoint(POINT { x, y }); let mut b = [0u16; 64]; let n = GetClassNameW(h, &mut b) as usize; println!("hit {name}: {}", String::from_utf16_lossy(&b[..n])); }
    }
    fn probe(&self, when: &str) {
        let (r, s) = (self.screen, self.s); let cx = (r.left + r.right) / 2;
        self.under(&format!("[{when}] left screen edge"), r.left, (r.top + r.bottom) / 2);
        self.under(&format!("[{when}] desktop beside the bar"), r.left + 60, r.bottom - 6);
        self.under(&format!("[{when}] on the bar"), cx, r.bottom - (30.0 * s) as i32);
        self.under(&format!("[{when}] above the bar"), cx, r.bottom - (200.0 * s) as i32);
    }
}

fn mark(what: &str) { println!("  {:>5.0} ms  {what}", age_ms()); }
fn cpu_ms() -> f64 { unsafe { let (mut a, mut b, mut k, mut u) = Default::default(); let _ = GetProcessTimes(GetCurrentProcess(), &mut a, &mut b, &mut k, &mut u); let t = |f: FILETIME| ((f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64) as f64 / 1e4; t(k) + t(u) } }
fn age_ms() -> f64 { unsafe { let (mut a, mut b, mut k, mut u) = Default::default(); let _ = GetProcessTimes(GetCurrentProcess(), &mut a, &mut b, &mut k, &mut u); let t = |f: FILETIME| (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64; (t(GetSystemTimePreciseAsFileTime()) - t(a)) as f64 / 1e4 } }

extern "system" fn wndproc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match m {
            WM_ICON => {
                let (i, small, large) = *Box::from_raw(w.0 as *mut IconPair); // the worker gave up ownership when it posted
                UI.with_borrow_mut(|u| if let Some(u) = u {
                    for (px, bits) in [(u.small, small), (u.large, large)] {
                        match bits {
                            Ok(b) => if let Ok(v) = u.draw.pixels(px, px, &b) { for (n, at) in u.slots.iter().filter(|s| s.0 == i && s.1 == px).map(|s| s.2).enumerate() { let v = if n == 0 { v.clone() } else { let c = u.comp.CreateSpriteVisual().unwrap(); let _ = c.SetSize(v.Size().unwrap()); let _ = c.SetBrush(&v.Brush().unwrap()); c }; let _ = v.SetOffset(at); let _ = u.kids.InsertAtTop(&v); } },
                            Err(e) => println!("icon {i}: {e}"),
                        }
                    }
                    u.left -= 1;
                    if u.left == 0 { mark("all icons shown"); }
                });
                return LRESULT(0);
            }
            WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
            WM_TIMER => {
                let _ = KillTimer(Some(h), w.0);
                UI.with_borrow(|u| if let Some(u) = u {
                    match w.0 {
                        2 => { u.probe("rest"); println!("cpu before opening {:.1} ms", cpu_ms()); u.hit(OPEN); let _ = u.grow(OPEN, 340); }
                        3 => { println!("cpu after opening {:.1} ms", cpu_ms()); u.probe("open"); let _ = u.select(4); }
                        4 => { let _ = u.grow(REST, 260); SetTimer(Some(h), 5, 280, None); }
                        5 => { u.hit(REST); u.probe("closed"); println!("cpu after closing {:.1} ms", cpu_ms()); }
                        _ => PostQuitMessage(0),
                    }
                });
                return LRESULT(0);
            }
            _ => {}
        }
        DefWindowProcW(h, m, w, l)
    }
}
extern "system" fn backproc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        if m == WM_PAINT {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(h, &mut ps);
            let mut r = RECT::default();
            let _ = GetClientRect(h, &mut r);
            BACK.with_borrow(|b| {
                let bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: 1920, biHeight: -1080, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
                if b.len() == 1920 * 1080 * 4 { SetDIBitsToDevice(dc, 0, 0, 1920, 1080, 0, 0, 0, 1080, b.as_ptr().cast(), &bi, DIB_RGB_COLORS); }
            });
            let _ = EndPaint(h, &ps);
            return LRESULT(0);
        }
        if m == WM_DESTROY && flag("--dummy") { PostQuitMessage(0); }
        DefWindowProcW(h, m, w, l)
    }
}

fn pump() { unsafe { let mut m = MSG::default(); while GetMessageW(&mut m, None, 0, 0).as_bool() { let _ = TranslateMessage(&m); DispatchMessageW(&m); } } }
fn work(m: HMONITOR) -> RECT { unsafe { let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() }; let _ = GetMonitorInfoW(m, &mut i); i.rcWork } }

fn main() -> Result<()> {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)?;
        let inst: HINSTANCE = GetModuleHandleW(None)?.into();
        let arrow = LoadCursorW(None, IDC_ARROW)?;
        if let Some(t) = args("--dummy").pop() {
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(backproc), hInstance: inst, hCursor: arrow, hbrBackground: HBRUSH(GetStockObject(BLACK_BRUSH).0), lpszClassName: w!("FrameDummy"), ..Default::default() });
            let h = CreateWindowExW(WS_EX_NOACTIVATE, w!("FrameDummy"), &HSTRING::from(t), WS_OVERLAPPEDWINDOW, 2100, 200, 600, 400, None, None, Some(inst), None)?;
            DwmSetWindowAttribute(h, DWMWA_USE_IMMERSIVE_DARK_MODE, (&1i32 as *const i32).cast(), 4)?;
            // The first ShowWindow obeys the launcher's start-up flags, so ask twice.
            let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
            let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
            pump();
            return Ok(());
        }
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let _q = CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_NONE })?;

        let mut mons: Vec<HMONITOR> = vec![];
        extern "system" fn each(m: HMONITOR, _: HDC, _: *mut RECT, l: LPARAM) -> BOOL { unsafe { (*(l.0 as *mut Vec<HMONITOR>)).push(m) }; true.into() }
        let _ = EnumDisplayMonitors(None, None, Some(each), LPARAM(&mut mons as *mut _ as isize));
        let info = |m: HMONITOR| { let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() }; let _ = GetMonitorInfoW(m, &mut i); i };
        mons.sort_by_key(|m| info(*m).dwFlags & 1 == 0);
        let mon = mons[args("--monitor").pop().and_then(|v| v.parse::<usize>().ok()).unwrap_or(0).min(mons.len() - 1)];
        let r = info(mon).rcMonitor;
        let (mut dpi, mut dy) = (96, 96);
        GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dpi, &mut dy)?;
        let s = dpi as f32 / 96.0;
        let (sw, sh) = (r.right - r.left, r.bottom - r.top);
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: inst, hCursor: arrow, lpszClassName: w!("FrameShell"), ..Default::default() });
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(backproc), hInstance: inst, hCursor: arrow, lpszClassName: w!("FrameBackdrop"), ..Default::default() });
        let base = WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE;
        let mut back = None;
        if let Some(f) = args("--backdrop").pop() {
            BACK.set(std::fs::read(f).unwrap_or_default());
            let b = CreateWindowExW(base, w!("FrameBackdrop"), w!(""), WS_POPUP, r.left, r.top, sw, sh, None, None, Some(inst), None)?;
            let _ = ShowWindow(b, SW_SHOWNOACTIVATE);
            let _ = UpdateWindow(b);
            back = Some(b);
        }

        // Other processes' windows: colour the edge, then place them with exact 14 px gaps.
        let titles = args("--paint");
        let mut above = HWND_TOPMOST; // a background process cannot raise a window, but it can put one under another
        for (i, t) in titles.iter().enumerate() {
            let Ok(h) = FindWindowW(None, &HSTRING::from(t.as_str())) else { println!("paint {t}: not found"); continue };
            let c: u32 = if i == 0 { 0x00A8D2FF } else { 0x00302C2B }; // COLORREF is 0x00BBGGRR
            let hr = DwmSetWindowAttribute(h, DWMWA_BORDER_COLOR, (&c as *const u32).cast(), 4);
            let (mut wr, mut fr) = (RECT::default(), RECT::default());
            let _ = GetWindowRect(h, &mut wr);
            let _ = DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, (&mut fr as *mut RECT).cast(), size_of::<RECT>() as u32);
            let n = titles.len() as i32; let gap = (14.0 * s) as i32; let m = (120.0 * s) as i32;
            let cw = (sw - 2 * m - gap * (n - 1)) / n; let (x, y) = (r.left + m + i as i32 * (cw + gap), r.top + (100.0 * s) as i32); let ch = (560.0 * s) as i32;
            // Windows adds invisible resize borders, so grow the request by the difference.
            let pos = SetWindowPos(h, Some(above), x - (fr.left - wr.left), y - (fr.top - wr.top), cw + (fr.left - wr.left) + (wr.right - fr.right), ch + (fr.top - wr.top) + (wr.bottom - fr.bottom), SWP_NOACTIVATE);
            above = h;
            if let Some(b) = back { let _ = SetWindowPos(b, Some(h), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); }
            let _ = DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, (&mut fr as *mut RECT).cast(), size_of::<RECT>() as u32);
            println!("paint {t}: colour {hr:?}, move {pos:?}, asked {x},{y} {cw}x{ch}, got {},{} {}x{}", fr.left, fr.top, fr.right - fr.left, fr.bottom - fr.top);
        }

        mark("before compositor");
        let c = Compositor::new()?;
        mark("compositor");
        let d = Draw::new(&c)?;
        mark("software device, fonts");
        let di: ICompositorDesktopInterop = c.cast()?;
        let px = |v: f32| (v * s).round();
        let attach = |h: HWND, w: f32, hh: f32| -> Result<(DesktopWindowTarget, VisualCollection)> {
            let t: DesktopWindowTarget = di.CreateDesktopWindowTarget(h, false)?;
            let root = c.CreateContainerVisual()?;
            root.SetSize(v2(w, hh))?;
            t.SetRoot(&root)?;
            Ok((t, root.Children()?))
        };

        let joint = |rad: f32, ox: f32, oy: f32| d.pixels(rad as i32, rad as i32, &raster(rad as i32, rad as i32, |x, y| [0.0, 0.0, 0.0, (x - ox * rad).hypot(y - oy * rad) - rad + 0.5]));
        // The bar: always as tall as the open launcher; a clip decides how much shows.
        let (jw, bw, bh) = (px(JOINT), px(BAR_W), px(OPEN));
        let ww = bw + 2.0 * jw;
        let bar = CreateWindowExW(base | WS_EX_NOREDIRECTIONBITMAP, w!("FrameShell"), w!("Frame bar"), WS_POPUP, r.left + (sw - ww as i32) / 2, r.bottom - bh as i32, ww as i32, bh as i32, None, None, Some(inst), None)?;
        let (t1, k1) = attach(bar, ww, bh)?;
        for (x, ox) in [(0.0, 0.0), (jw + bw, 1.0)] { let v = joint(jw, ox, 0.0)?; v.SetOffset(v3(x, bh - jw))?; k1.InsertAtTop(&v)?; }
        let body = c.CreateContainerVisual()?;
        body.SetSize(v2(bw, bh))?;
        body.SetOffset(v3(jw, 0.0))?;
        let (rr, zz) = (v2(px(24.0), px(24.0)), v2(0.0, 0.0));
        let clip = c.CreateRectangleClipWithSidesAndRadius(0.0, bh - px(REST), bw, bh, rr, rr, zz, zz)?;
        body.SetClip(&clip)?;
        k1.InsertAtTop(&body)?;
        let kids = body.Children()?;
        kids.InsertAtTop(&d.black(bw, bh)?)?;
        let put = |v: &SpriteVisual, x: f32, y: f32| -> Result<()> { v.SetOffset(v3(x.round(), y.round()))?; kids.InsertAtTop(v) };

        let (kw, kh, gap) = (px(KEY.0), px(KEY.1), px(KEY.2));
        let key = |hot: bool| raster(kw as i32, kh as i32, |x, y| { let k = sdf(x, y, kw / 2.0, kh / 2.0, kw / 2.0, kh / 2.0, 11.0 * s); let g = 42.0 - 18.0 * y / kh; let top = if y < 1.0 * s { 26.0 } else { 0.0 }; let q = if hot { 16.0 } else { 0.0 }; [g + top + q, g + 2.0 + top + q, g + 6.0 + top + q, 0.5 - k] });
        let x0 = ((bw - (KEYS.len() as f32 * (kw + gap) - gap)) / 2.0).round();
        let ky = bh - px(REST) + px(6.0);
        for i in 0..KEYS.len() { put(&d.pixels(kw as i32, kh as i32, &key(false))?, x0 + i as f32 * (kw + gap), ky)?; }
        // Light leaking from under the keys of running apps.
        let (lw, lh) = (px(34.0) as i32, px(8.0) as i32);
        for i in [0usize, 2, 4] { let v = d.pixels(lw, lh, &raster(lw, lh, |x, y| { let k = sdf(x, y, lw as f32 / 2.0, 1.0 * s, 14.0 * s, 0.6 * s, 0.6 * s).max(0.0) / s; [GLOW[0], GLOW[1], GLOW[2], (-k * k / 3.0).exp()] }))?; put(&v, x0 + i as f32 * (kw + gap) + (kw - lw as f32) / 2.0, ky + kh)?; }
        // One light for the whole bar. It slides; the keys stay.
        let pad = px(18.0);
        let (gw, gh) = ((kw + 2.0 * pad) as i32, (kh + 2.0 * pad) as i32);
        let glow = d.pixels(gw, gh, &raster(gw, gh, |x, y| { let k = sdf(x, y, gw as f32 / 2.0, gh as f32 / 2.0, kw / 2.0, kh / 2.0, 11.0 * s) / s; let line = 1.0 - (k - 0.6).abs().min(1.0); let halo = if k > 0.0 { 0.55 * (-k * k / 42.0).exp() } else { 0.0 }; [GLOW[0], GLOW[1] - 40.0 * (1.0 - line), GLOW[2] - 90.0 * (1.0 - line), line.max(halo)] }))?;
        put(&glow, x0 + 2.0 * (kw + gap) - pad, ky - pad)?;
        let ease = c.CreateCubicBezierEasingFunction(v2(0.22, 1.0), v2(0.36, 1.0))?;
        let slide = c.CreateVector3KeyFrameAnimation()?;
        slide.InsertExpressionKeyFrameWithEasingFunction(1.0, h!("this.FinalValue"), &ease)?;
        slide.SetTarget(h!("Offset"))?;
        slide.SetDuration(std::time::Duration::from_millis(180).try_into().unwrap())?;
        let set = c.CreateImplicitAnimationCollection()?;
        set.Insert(h!("Offset"), &slide.cast::<ICompositionAnimationBase>()?)?;
        glow.SetImplicitAnimations(&set)?;

        mark("shapes and light");
        let (i30, i52) = (px(30.0), px(52.0));
        let mut slots = vec![];
        for i in 0..KEYS.len() { slots.push((i, i30 as i32, v3((x0 + i as f32 * (kw + gap) + (kw - i30) / 2.0).round(), (ky + (kh - i30) / 2.0).round()))); }
        let cell = (bw - px(48.0)) / 6.0;
        for i in 0..12usize { slots.push((i % KEYS.len(), i52 as i32, v3((px(24.0) + cell * (i % 6) as f32 + (cell - i52) / 2.0).round(), px(38.0) + (i / 6) as f32 * px(108.0)))); }
        let (fw, fh) = (bw - px(48.0), px(50.0));
        let fy = bh - px(REST) - px(10.0) - fh;
        put(&d.pixels(fw as i32, fh as i32, &raster(fw as i32, fh as i32, |x, y| [30.0, 31.0, 34.0, 0.5 - sdf(x, y, fw / 2.0, fh / 2.0, fw / 2.0, fh / 2.0, 16.0 * s)]))?, px(24.0), fy)?;
        put(&d.text("Search apps", 17.0 * s, 400, [0.61, 0.62, 0.64], px(200.0) as i32, fh as i32)?, px(44.0), fy)?;
        put(&d.text("64%   9:41", 14.0 * s, 600, [1.0; 3], px(90.0) as i32, kh as i32)?, bw - px(112.0), ky)?;
        for i in 0..4 { let hot = i == 0; let pw = px(if hot { 28.0 } else { 8.0 }); let ph = px(8.0); let col = if hot { GLOW } else { [91.0, 93.0, 99.0] }; put(&d.pixels(pw as i32, ph as i32, &raster(pw as i32, ph as i32, |x, y| [col[0], col[1], col[2], 0.5 - sdf(x, y, pw / 2.0, ph / 2.0, pw / 2.0, ph / 2.0, ph / 2.0)]))?, px(26.0) + if hot { 0.0 } else { px(20.0 + 14.0 * i as f32) }, ky + (kh - ph) / 2.0)?; }

        mark("text and field");
        // Our own window sits above whatever was just arranged.
        let _ = SetWindowPos(bar, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        let _ = ShowWindow(bar, SW_SHOWNOACTIVATE);
        let ui = Ui { bar, screen: r, s, w: ww as i32, h: bh as i32, clip, glow, comp: c.clone(), ease, x0: x0 - pad, draw: d, kids: kids.clone(), small: i30 as i32, large: i52 as i32, slots, left: KEYS.len(), _t: vec![t1] };
        ui.hit(REST);
        UI.set(Some(ui));
        let _ = DwmFlush();
        if flag("--guard") {
            // An empty window along the bottom edge takes the mouse, so the taskbar's strip never feels it.
            let e = px(GUARD_H);
            let strip = CreateWindowExW(base | WS_EX_NOREDIRECTIONBITMAP, w!("FrameShell"), w!("Frame edge"), WS_POPUP, r.left, r.bottom - e as i32, sw, e as i32, None, None, Some(inst), None)?;
            let _ = ShowWindow(strip, SW_SHOWNOACTIVATE);
            let _ = SetWindowPos(bar, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            let class = if info(mon).dwFlags & 1 == 1 { w!("Shell_TrayWnd") } else { w!("Shell_SecondaryTrayWnd") };
            if let Ok(tray) = FindWindowW(class, None) {
                let mut pid = 0;
                GetWindowThreadProcessId(tray, Some(&mut pid));
                let hook = SetWinEventHook(EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_LOCATIONCHANGE, None, Some(tray_moved), pid, 0, WINEVENT_OUTOFCONTEXT);
                GUARD.set(Some(Guard { tray, ours: vec![strip, bar], bottom: r.bottom, raised: 0, hook }));
            }
        }
        // HWND is not Send, so pass the number. The thread ends when the icons are done.
        let (to, a, b) = (bar.0 as isize, i30 as i32, i52 as i32);
        std::thread::spawn(move || {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            for (i, p) in KEYS.iter().enumerate() {
                let m: Box<IconPair> = Box::new((i, icon_pixels(p, a), icon_pixels(p, b)));
                let _ = PostMessageW(Some(HWND(to as *mut _)), WM_ICON, WPARAM(Box::into_raw(m) as usize), LPARAM(0));
            }
            CoUninitialize();
        });
        println!("ready_ms={:.0} dpi={dpi} screen={},{} {sw}x{sh}", age_ms(), r.left, r.top);

        let _hide = if flag("--autohide") { let a = AutoHide::start().map_err(|e| Error::new(E_FAIL, e.to_string()))?; Sleep(600); Some(a) } else { None };
        // Reserve room at the bottom, so maximized windows stop at the bar.
        let mut bars = vec![];
        if flag("--reserve") {
            println!("work before {:?}", work(mon));
            for (edge, size) in [(ABE_BOTTOM, REST)] {
                let hw = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("FrameBackdrop"), w!(""), WS_POPUP, 0, 0, 0, 0, None, None, Some(inst), None)?;
                let mut a = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: hw, uCallbackMessage: WM_APP + 1, uEdge: edge, rc: r, ..Default::default() };
                let new = SHAppBarMessage(ABM_NEW, &mut a);
                SHAppBarMessage(ABM_QUERYPOS, &mut a);
                let z = px(size) as i32;
                match edge { ABE_LEFT => a.rc.right = a.rc.left + z, ABE_TOP => a.rc.bottom = a.rc.top + z, ABE_RIGHT => a.rc.left = a.rc.right - z, _ => a.rc.top = a.rc.bottom - z }
                SHAppBarMessage(ABM_SETPOS, &mut a);
                println!("edge {edge}: registered {new}, got {:?}", a.rc);
                bars.push(a);
            }
            println!("work reserved {:?}", work(mon));
        }
        if flag("--demo") { for (id, ms) in [(2, 1500), (3, 2500), (4, 3500)] { SetTimer(Some(bar), id, ms, None); } }
        if let Some(n) = args("--secs").pop().and_then(|v| v.parse::<u32>().ok()) { SetTimer(Some(bar), 1, n * 1000, None); }
        pump();
        for a in &mut bars { SHAppBarMessage(ABM_REMOVE, a); }
        if !bars.is_empty() { Sleep(300); println!("work after {:?}", work(mon)); }
        GUARD.set(None);
        UI.set(None);
        println!("cpu at exit {:.1} ms", cpu_ms());
        Ok(())
    }
}
