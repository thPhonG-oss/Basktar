//! THROWAWAY Phase 0 spike: Win32 window + Windows.UI.Composition, no UI framework.
//! native-bar [--glass host|dwm|dwm-active|solid] [--device hw|warp|none] [--drop-device]
//!            [--radius N] [--monitor N] [--pattern [--animate]] [--secs N] [--hover CELL]
use std::{cell::RefCell, mem::size_of};
use windows::{
    Graphics::{DirectX::{DirectXAlphaMode, DirectXPixelFormat}, SizeInt32},
    System::DispatcherQueueController,
    UI::{Color, Composition::{*, Desktop::DesktopWindowTarget}},
    Win32::{
        Foundation::*,
        Graphics::{Direct2D::{Common::*, *}, Direct3D::*, Direct3D11::*, Dwm::*, Dxgi::{Common::*, *}, Gdi::*},
        System::{Com::*, LibraryLoader::GetModuleHandleW, SystemInformation::*, Threading::*, WinRT::{*, Composition::*}},
        UI::{Controls::*, HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
    },
    core::*,
};
use windows_numerics::{Vector2, Vector3};

const BAR_H: f32 = 60.0;
const CELL: f32 = 52.0;
const ICON: f32 = 32.0;
const PAD: f32 = 6.0;
const APPS: [&str; 6] = [
    r"C:\Windows\explorer.exe", r"C:\Windows\System32\notepad.exe", r"C:\Windows\System32\cmd.exe",
    r"C:\Windows\regedit.exe", r"C:\Windows\System32\charmap.exe", r"C:\Windows\System32\mmc.exe",
];

struct Ui { hover: SpriteVisual, scale: f32, over: Option<usize>, force_active: bool, _target: DesktopWindowTarget }
thread_local!(static SHIFT: std::cell::Cell<i32> = const { std::cell::Cell::new(0) });
thread_local!(static UI: RefCell<Option<Ui>> = const { RefCell::new(None) });

fn arg(name: &str) -> Option<String> { let mut a = std::env::args(); a.find(|x| x == name)?; a.next() }
fn flag(name: &str) -> bool { std::env::args().any(|x| x == name) }
fn argb(a: u8, r: u8, g: u8, b: u8) -> Color { Color { A: a, R: r, G: g, B: b } }

extern "system" fn wndproc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match m {
            WM_MOUSEMOVE => {
                let x = (l.0 & 0xffff) as i16 as f32;
                UI.with_borrow_mut(|u| if let Some(u) = u {
                    let i = (((x / u.scale - PAD) / CELL).max(0.0) as usize).min(APPS.len() - 1);
                    if u.over != Some(i) {
                        if u.over.is_none() {
                            let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
                            let _ = TrackMouseEvent(&mut t);
                        }
                        u.over = Some(i);
                        let _ = u.hover.SetOffset(Vector3 { x: (PAD + CELL * i as f32) * u.scale, y: PAD * u.scale, z: 0.0 });
                        let _ = u.hover.SetOpacity(1.0);
                    }
                });
                LRESULT(0)
            }
            WM_MOUSELEAVE => {
                UI.with_borrow_mut(|u| if let Some(u) = u { u.over = None; let _ = u.hover.SetOpacity(0.0); });
                LRESULT(0)
            }
            WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
            WM_NCACTIVATE if UI.with_borrow(|u| u.as_ref().is_some_and(|u| u.force_active)) => DefWindowProcW(h, m, WPARAM(1), LPARAM(-1)),
            WM_TIMER | WM_DESTROY => { PostQuitMessage(0); LRESULT(0) }
            _ => DefWindowProcW(h, m, w, l),
        }
    }
}

/// Striped test card behind the bar, so captures never contain the real desktop.
extern "system" fn pattern_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        if m == WM_TIMER { SHIFT.set(SHIFT.get() + 3); let _ = InvalidateRect(Some(h), None, false); return LRESULT(0); }
        if m == WM_PAINT {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(h, &mut ps);
            let mut r = RECT::default();
            let _ = GetClientRect(h, &mut r);
            let cols = [0x00d8f0u32, 0xc86428, 0x5030d0, 0xf0f0f0, 0x202020, 0x50b43c];
            let off = SHIFT.get() % 216;
            for (n, x) in (-off..r.right).step_by(36).enumerate() {
                let b = CreateSolidBrush(COLORREF(cols[n % 6]));
                FillRect(dc, &RECT { left: x, top: 0, right: x + 36, bottom: r.bottom }, b);
                let _ = DeleteObject(b.into());
            }
            let _ = EndPaint(h, &ps);
            return LRESULT(0);
        }
        DefWindowProcW(h, m, w, l)
    }
}

fn make_device(kind: &str) -> Result<ID3D11Device> {
    unsafe {
        let mut dev = None;
        let flags = D3D11_CREATE_DEVICE_BGRA_SUPPORT;
        if kind == "warp" {
            D3D11CreateDevice(None, D3D_DRIVER_TYPE_WARP, HMODULE::default(), flags, None, D3D11_SDK_VERSION, Some(&mut dev), None, None)?;
        } else {
            let f: IDXGIFactory6 = CreateDXGIFactory2(DXGI_CREATE_FACTORY_FLAGS(0))?;
            let a: IDXGIAdapter1 = f.EnumAdapterByGpuPreference(0, DXGI_GPU_PREFERENCE_MINIMUM_POWER)?;
            let d = a.GetDesc1()?;
            eprintln!("adapter: {}", String::from_utf16_lossy(&d.Description).trim_end_matches('\0'));
            D3D11CreateDevice(&a, D3D_DRIVER_TYPE_UNKNOWN, HMODULE::default(), flags, None, D3D11_SDK_VERSION, Some(&mut dev), None, None)?;
        }
        Ok(dev.unwrap())
    }
}

/// Real shell icon -> premultiplied BGRA pixels.
fn icon_pixels(path: &str, px: i32) -> Result<(Vec<u8>, i32, i32)> {
    unsafe {
        let f: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(path), None)?;
        let bmp = f.GetImage(SIZE { cx: px, cy: px }, SIIGBF_ICONONLY)?;
        let mut bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: px, biHeight: -px, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        let mut buf = vec![0u8; (px * px * 4) as usize];
        let dc = GetDC(None);
        GetDIBits(dc, bmp, 0, px as u32, Some(buf.as_mut_ptr().cast()), &mut bi, DIB_RGB_COLORS);
        ReleaseDC(None, dc);
        let _ = DeleteObject(bmp.into());
        Ok((buf, px, px))
    }
}

fn rounded(c: &Compositor, w: f32, h: f32, r: f32) -> Result<CompositionClip> {
    let v = Vector2 { x: r, y: r };
    c.CreateRectangleClipWithSidesAndRadius(0.0, 0.0, w, h, v, v, v, v)?.cast()
}

fn main() -> Result<()> {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)?;
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let _queue: DispatcherQueueController = CreateDispatcherQueueController(DispatcherQueueOptions {
            dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_NONE })?;

        let glass = arg("--glass").unwrap_or("host".into());
        let device = arg("--device").unwrap_or("hw".into());
        let radius: f32 = arg("--radius").and_then(|r| r.parse().ok()).unwrap_or(20.0);
        let monitor: usize = arg("--monitor").and_then(|r| r.parse().ok()).unwrap_or(0);

        // Monitors, primary first.
        let mut mons: Vec<HMONITOR> = vec![];
        extern "system" fn each(m: HMONITOR, _: HDC, _: *mut RECT, l: LPARAM) -> BOOL { unsafe { (*(l.0 as *mut Vec<HMONITOR>)).push(m) }; true.into() }
        let _ = EnumDisplayMonitors(None, None, Some(each), LPARAM(&mut mons as *mut _ as isize));
        let info = |m: HMONITOR| { let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() }; let _ = GetMonitorInfoW(m, &mut i); i };
        mons.sort_by_key(|m| info(*m).dwFlags & 1 == 0);
        let mon = mons[monitor.min(mons.len() - 1)];
        let work = info(mon).rcWork;
        let (mut dpi, mut dy) = (96u32, 96u32);
        GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dpi, &mut dy)?;
        let s = dpi as f32 / 96.0;

        let (w, h) = (((PAD * 2.0 + CELL * APPS.len() as f32) * s).round(), (BAR_H * s).round());
        let x = work.left + (work.right - work.left - w as i32) / 2;
        let y = work.bottom - h as i32 - (12.0 * s) as i32;
        let inst: HINSTANCE = GetModuleHandleW(None)?.into();
        let cursor = LoadCursorW(None, IDC_ARROW)?;
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: inst, hCursor: cursor, lpszClassName: w!("SpikeBar"), ..Default::default() });

        if flag("--pattern") {
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(pattern_proc), hInstance: inst, lpszClassName: w!("SpikePattern"), ..Default::default() });
            let m = (40.0 * s) as i32;
            let p = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE, w!("SpikePattern"), w!(""), WS_POPUP, x - m, y - m, w as i32 + 2 * m, h as i32 + m + (12.0 * s) as i32, None, None, Some(inst), None)?;
            let _ = ShowWindow(p, SW_SHOWNOACTIVATE);
            let _ = UpdateWindow(p);
            if flag("--animate") { SetTimer(Some(p), 2, 15, None); }
        }

        let hwnd = CreateWindowExW(WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
            w!("SpikeBar"), w!("Spike bar"), WS_POPUP, x, y, w as i32, h as i32, None, None, Some(inst), None)?;
        let set = |a: DWMWINDOWATTRIBUTE, v: i32| DwmSetWindowAttribute(hwnd, a, (&v as *const i32).cast(), 4);

        let c = Compositor::new()?;
        let interop: ICompositorDesktopInterop = c.cast()?;
        let target: DesktopWindowTarget = interop.CreateDesktopWindowTarget(hwnd, false)?;
        let root = c.CreateContainerVisual()?;
        root.SetSize(Vector2 { x: w, y: h })?;
        target.SetRoot(&root)?;
        let kids = root.Children()?;

        let fill = |brush: &CompositionBrush| -> Result<SpriteVisual> {
            let v = c.CreateSpriteVisual()?; v.SetSize(Vector2 { x: w, y: h })?; v.SetBrush(brush)?; kids.InsertAtTop(&v)?; Ok(v)
        };
        match glass.as_str() {
            "host" => {
                set(DWMWA_USE_HOSTBACKDROPBRUSH, 1)?;
                root.SetClip(&rounded(&c, w, h, radius * s)?)?;
                fill(&c.CreateHostBackdropBrush()?.cast()?)?;
                fill(&c.CreateColorBrushWithColor(argb(120, 22, 26, 34))?.cast()?)?;
            }
            "dwm" | "dwm-active" => {
                set(DWMWA_USE_IMMERSIVE_DARK_MODE, 1)?;
                DwmExtendFrameIntoClientArea(hwnd, &MARGINS { cxLeftWidth: -1, cxRightWidth: -1, cyTopHeight: -1, cyBottomHeight: -1 })?;
                set(DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND.0)?;
                set(DWMWA_SYSTEMBACKDROP_TYPE, DWMSBT_TRANSIENTWINDOW.0)?;
            }
            _ => {
                root.SetClip(&rounded(&c, w, h, radius * s)?)?;
                fill(&c.CreateColorBrushWithColor(argb(255, 28, 32, 40))?.cast()?)?;
            }
        }

        // Hover plate: property changes animate inside DWM, this process never repaints.
        let hover = c.CreateSpriteVisual()?;
        let hs = CELL * s; let hh = (BAR_H - 2.0 * PAD) * s;
        hover.SetSize(Vector2 { x: hs, y: hh })?;
        hover.SetBrush(&c.CreateColorBrushWithColor(argb(46, 255, 255, 255))?)?;
        hover.SetClip(&rounded(&c, hs, hh, (radius - PAD).max(4.0) * s)?)?;
        hover.SetOpacity(0.0)?;
        let ease = c.CreateCubicBezierEasingFunction(Vector2 { x: 0.2, y: 0.0 }, Vector2 { x: 0.0, y: 1.0 })?;
        let anims = c.CreateImplicitAnimationCollection()?;
        let fade = c.CreateScalarKeyFrameAnimation()?;
        fade.InsertExpressionKeyFrameWithEasingFunction(1.0, h!("this.FinalValue"), &ease)?;
        fade.SetTarget(h!("Opacity"))?;
        fade.SetDuration(std::time::Duration::from_millis(140).try_into().unwrap())?;
        anims.Insert(h!("Opacity"), &fade.cast::<ICompositionAnimationBase>()?)?;
        hover.SetImplicitAnimations(&anims)?;
        kids.InsertAtTop(&hover)?;

        // Hairline edge.
        if !glass.starts_with("dwm") {
            let g = c.CreateRoundedRectangleGeometry()?;
            g.SetOffset(Vector2 { x: 0.5 * s, y: 0.5 * s })?;
            g.SetSize(Vector2 { x: w - s, y: h - s })?;
            g.SetCornerRadius(Vector2 { x: (radius - 0.5) * s, y: (radius - 0.5) * s })?;
            let sh = c.CreateSpriteShapeWithGeometry(&g)?;
            sh.SetStrokeThickness(s)?;
            sh.SetStrokeBrush(&c.CreateColorBrushWithColor(argb(56, 255, 255, 255))?)?;
            let sv = c.CreateShapeVisual()?;
            sv.SetSize(Vector2 { x: w, y: h })?;
            sv.Shapes()?.Append(&sh)?;
            kids.InsertAtTop(&sv)?;
        }

        // Icons: one upload each, then DWM owns the pixels.
        if device != "none" {
            let d3d = make_device(&device)?;
            let f: ID2D1Factory1 = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let d2d = f.CreateDevice(&d3d.cast::<IDXGIDevice>()?)?;
            let gfx = c.cast::<ICompositorInterop>()?.CreateGraphicsDevice(&d2d)?;
            let px = (ICON * s).round() as i32;
            for (i, app) in APPS.iter().enumerate() {
                let (bits, iw, ih) = match icon_pixels(app, px) { Ok(v) => v, Err(e) => { eprintln!("icon {app}: {e}"); continue } };
                let surf = gfx.CreateDrawingSurface2(SizeInt32 { Width: iw, Height: ih }, DirectXPixelFormat::B8G8R8A8UIntNormalized, DirectXAlphaMode::Premultiplied)?;
                let si: ICompositionDrawingSurfaceInterop = surf.cast()?;
                let mut off = POINT::default();
                let dc: ID2D1DeviceContext = si.BeginDraw(None, &mut off)?;
                dc.Clear(None);
                let props = D2D1_BITMAP_PROPERTIES1 { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96.0, dpiY: 96.0, ..Default::default() };
                let b = dc.CreateBitmap(D2D_SIZE_U { width: iw as u32, height: ih as u32 }, Some(bits.as_ptr().cast()), iw as u32 * 4, &props)?;
                let r = D2D_RECT_F { left: off.x as f32, top: off.y as f32, right: (off.x + iw) as f32, bottom: (off.y + ih) as f32 };
                dc.DrawBitmap(&b, Some(&r), 1.0, D2D1_INTERPOLATION_MODE_LINEAR, None, None);
                si.EndDraw()?;
                let v = c.CreateSpriteVisual()?;
                v.SetSize(Vector2 { x: iw as f32, y: ih as f32 })?;
                v.SetOffset(Vector3 { x: ((PAD + CELL * i as f32 + (CELL - ICON) / 2.0) * s).round(), y: ((BAR_H - ICON) / 2.0 * s).round(), z: 0.0 })?;
                v.SetBrush(&c.CreateSurfaceBrushWithSurface(&surf)?)?;
                kids.InsertAtTop(&v)?;
            }
            if !flag("--drop-device") { std::mem::forget((d3d, f, d2d, gfx)); }
        }

        UI.set(Some(Ui { hover, scale: s, over: None, force_active: glass == "dwm-active", _target: target }));
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        if glass == "dwm-active" { SendMessageW(hwnd, WM_NCACTIVATE, Some(WPARAM(1)), Some(LPARAM(-1))); }
        let _ = DwmFlush();
        if let Some(i) = arg("--hover").and_then(|v| v.parse::<f32>().ok()) {
            UI.with_borrow(|u| if let Some(u) = u { let _ = u.hover.SetOffset(Vector3 { x: (PAD + CELL * i) * s, y: PAD * s, z: 0.0 }); let _ = u.hover.SetOpacity(1.0); });
        }

        let (mut a, mut b, mut d, mut e) = Default::default();
        GetProcessTimes(GetCurrentProcess(), &mut a, &mut b, &mut d, &mut e)?;
        let now = GetSystemTimePreciseAsFileTime();
        let t = |f: FILETIME| (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64;
        println!("startup_ms={:.0} rect={x},{y},{w},{h} dpi={dpi}", (t(now) - t(a)) as f64 / 1e4);
        if let Some(n) = arg("--secs").and_then(|v| v.parse::<u32>().ok()) { SetTimer(Some(hwnd), 1, n * 1000, None); }

        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() { let _ = TranslateMessage(&m); DispatchMessageW(&m); }
        UI.set(None);
        Ok(())
    }
}
