//! Window classes, the window procedure and the message loop.
use crate::{
    app::{App, Event},
    home::Home,
    model::{apps::WindowId, focus::Press},
    platform::{access, appbar::WM_APPBAR, taskbar, windows::Notice},
    ui::layout::RectI,
};
use std::{ops::ControlFlow, sync::OnceLock};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::{Dwm::DwmFlush, Gdi::*},
        System::{LibraryLoader::GetModuleHandleW, SystemServices::MK_SHIFT, Threading::*},
        UI::{Controls::WM_MOUSELEAVE, HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
    core::*,
};

const BAR_CLASS: PCWSTR = w!("FrameBar");
/// A bar on another monitor than the main one.
const SIDE_CLASS: PCWSTR = w!("FrameSideBar");
const EDGE_CLASS: PCWSTR = w!("FrameEdge");
const TIP_CLASS: PCWSTR = w!("FrameTip");
const WM_EVENT: u32 = WM_APP + 1;

/// Marks a `WM_EVENT` as ours. Any program may post any message to any window, and this one carries a pointer.
static MARK: u8 = 0;
fn mark() -> LPARAM {
    LPARAM(&raw const MARK as isize)
}

/// Posts events to the UI thread. `Copy + Send`, so worker threads can hold one.
#[derive(Clone, Copy, Debug)]
pub struct Sender(isize);

impl Sender {
    pub fn new(window: HWND) -> Self {
        Self(window.0 as isize)
    }

    pub fn send(self, e: Event) {
        let raw = Box::into_raw(Box::new(e));
        // SAFETY: ownership of the box travels with the message; if it was not posted, take it back.
        unsafe {
            if let Err(err) = PostMessageW(Some(HWND(self.0 as _)), WM_EVENT, WPARAM(raw as usize), mark()) {
                tracing::warn!("event not delivered: {err}, {:?}", Box::from_raw(raw));
            }
        }
    }
}

/// What the mouse did, before anyone knows which key it is on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mouse {
    Move,
    Leave,
    Down,
    Up,
    Cancel,
    /// The right button.
    MenuDown,
    MenuUp,
}

/// What a key means on the bar.
///
/// A key that is held down repeats, and by then the keyboard may have moved on. So only a fresh Enter counts.
fn press(w: WPARAM, l: LPARAM, with_alt: bool) -> Option<Press> {
    let key = VIRTUAL_KEY(w.0 as u16);
    if (with_alt && key != VK_F10) || (is_repeat(l) && matches!(key, VK_RETURN | VK_SPACE)) {
        return None;
    }
    // SAFETY: no preconditions. The state is the one at the time of this message.
    let shift = unsafe { GetKeyState(i32::from(VK_SHIFT.0)) } < 0;
    Some(match key {
        VK_LEFT => Press::Left,
        VK_RIGHT => Press::Right,
        VK_TAB => {
            if shift {
                Press::Left
            } else {
                Press::Right
            }
        }
        VK_HOME => Press::Home,
        VK_END => Press::End,
        VK_RETURN | VK_SPACE => {
            if shift {
                Press::Extra
            } else {
                Press::Enter
            }
        }
        VK_APPS => Press::Menu,
        VK_F10 if shift => Press::Menu,
        VK_UP => Press::Up,
        VK_ESCAPE => Press::Escape,
        _ => return None,
    })
}

/// Whether a key press is the repeat of one that is held down.
pub fn is_repeat(l: LPARAM) -> bool {
    l.0 & (1 << 30) != 0
}

/// Makes Alt + B reach the bar from anywhere.
pub fn take_hotkey(bar: HWND) -> Result<()> {
    // SAFETY: our own window. Windows releases the key when that window goes.
    unsafe { RegisterHotKey(Some(bar), 1, MOD_ALT | MOD_NOREPEAT, u32::from(b'B')) }
}

const LAUNCHER_KEY: i32 = 2;

/// Makes Alt + Space open the launcher. Windows itself uses it for the menu of a window.
pub fn take_launcher_hotkey(bar: HWND) -> Result<()> {
    // SAFETY: as in `take_hotkey`.
    unsafe { RegisterHotKey(Some(bar), LAUNCHER_KEY, MOD_ALT | MOD_NOREPEAT, u32::from(VK_SPACE.0)) }
}

/// Gives one of our own windows the keyboard. Windows allows that right after a hotkey or a click of ours.
pub fn take_keyboard(window: HWND) -> bool {
    // SAFETY: our own window.
    unsafe { SetForegroundWindow(window) }.as_bool()
}

/// While the keyboard is ours, stops programs from putting their windows in front. A click or Alt + Tab still does.
pub fn keep_others_back(on: bool) {
    // SAFETY: no preconditions. Windows lifts the lock by itself as soon as the person switches windows.
    if let Err(e) = unsafe { LockSetForegroundWindow(if on { LSFW_LOCK } else { LSFW_UNLOCK }) } {
        // Unlocking is refused when another window has come to the front, which has lifted the lock already.
        tracing::debug!("the lock on the front window was not changed: {e}");
    }
}

/// Asks for a WM_MOUSELEAVE.
pub fn track_leave(h: HWND) {
    let size = size_of::<TRACKMOUSEEVENT>() as u32;
    let mut track = TRACKMOUSEEVENT { cbSize: size, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
    // SAFETY: our own window. Asking again while already tracking changes nothing.
    if let Err(e) = unsafe { TrackMouseEvent(&mut track) } {
        tracing::warn!("mouse tracking: {e}");
    }
}

/// Who gets the events of a bar's window. A bar on the side names the main one; that one has no such note.
fn listener(h: HWND) -> HWND {
    // SAFETY: our own window; the note is a window handle or 0.
    let main = unsafe { GetWindowLongPtrW(h, GWLP_USERDATA) };
    if main == 0 { h } else { HWND(main as _) }
}

fn send_mouse(h: HWND, kind: Mouse, l: LPARAM, extra: bool) {
    // The position is two signed 16-bit numbers: a captured mouse can be left of or above the window.
    let (x, y) = (i32::from(l.0 as i16), i32::from((l.0 >> 16) as i16));
    // SAFETY: no preconditions.
    let at = unsafe { GetMessageTime() } as u32;
    Sender::new(listener(h)).send(Event::Mouse { bar: h.0 as isize, kind, x, y, at, extra });
}

/// Takes the event out of a message, if it carries one of ours.
fn event_in(message: u32, w: WPARAM, l: LPARAM) -> Option<Event> {
    // SAFETY: the mark shows that `Sender::send` made this message, and each message is taken once.
    (message == WM_EVENT && l == mark()).then(|| unsafe { *Box::from_raw(w.0 as *mut Event) })
}

/// The message Explorer broadcasts when it has started again. Its number is the same for the whole session.
fn shell_restarted() -> u32 {
    static ID: OnceLock<u32> = OnceLock::new();
    // SAFETY: no preconditions.
    *ID.get_or_init(|| unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) })
}

/// The message with news from the shell, for windows that asked for it.
fn shell_hook() -> u32 {
    static ID: OnceLock<u32> = OnceLock::new();
    // SAFETY: no preconditions.
    *ID.get_or_init(|| unsafe { RegisterWindowMessageW(w!("SHELLHOOK")) })
}

/// Asks the shell to tell this window when others go to another monitor, as with Win + Shift + arrow.
pub fn hear_of_monitors(bar: HWND) {
    // SAFETY: our own window. Windows forgets it when that window goes.
    if !unsafe { RegisterShellHookWindow(bar) }.as_bool() {
        tracing::warn!("windows that Win + Shift + arrow moves are noticed late: {}", Error::from_thread());
    }
}

extern "system" fn bar_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if let Some(e) = event_in(m, w, l) {
        // Only a modal loop dispatches these. We run none while the bar exists.
        tracing::warn!("event lost in a modal loop: {e:?}");
        return LRESULT(0);
    }
    let (main, from) = (listener(h), h.0 as isize);
    let to = Sender::new(main);
    // Windows tells every window about these. Once is enough.
    let for_all = matches!(m, WM_DISPLAYCHANGE | WM_TIMECHANGE | WM_SETTINGCHANGE | WM_POWERBROADCAST | WM_ENDSESSION);
    if main != h && (for_all || m == shell_restarted()) {
        // SAFETY: forwards exactly what Windows passed in.
        return unsafe { DefWindowProcW(h, m, w, l) };
    }
    match m {
        WM_APPBAR => to.send(Event::AppBar { code: w.0 as u32 }),
        _ if m == shell_restarted() => to.send(Event::ShellRestarted),
        _ if m == shell_hook() => {
            if w.0 as u32 == HSHELL_MONITORCHANGED {
                to.send(Event::Window(Notice::Moved(WindowId(l.0))));
            }
        }
        WM_CLOSE => to.send(Event::Quit),
        WM_DISPLAYCHANGE | WM_DPICHANGED => to.send(Event::DisplayChanged),
        WM_MOUSEMOVE => {
            track_leave(h);
            send_mouse(h, Mouse::Move, l, false);
        }
        WM_MOUSELEAVE => send_mouse(h, Mouse::Leave, LPARAM(0), false),
        WM_LBUTTONDOWN | WM_MBUTTONDOWN => {
            // SAFETY: our own window. Capture delivers the release even outside the bar.
            unsafe { SetCapture(h) };
            send_mouse(h, Mouse::Down, l, false);
        }
        WM_LBUTTONUP | WM_MBUTTONUP => {
            // Middle click and Shift + click ask for another window.
            send_mouse(h, Mouse::Up, l, m == WM_MBUTTONUP || w.0 & MK_SHIFT.0 as usize != 0);
            // SAFETY: gives back what the press took.
            if let Err(e) = unsafe { ReleaseCapture() } {
                tracing::warn!("mouse capture: {e}");
            }
        }
        WM_RBUTTONDOWN => send_mouse(h, Mouse::MenuDown, l, false),
        WM_RBUTTONUP => send_mouse(h, Mouse::MenuUp, l, false),
        WM_CAPTURECHANGED => send_mouse(h, Mouse::Cancel, LPARAM(0), false),
        WM_GETOBJECT => {
            // SAFETY: forwards exactly what Windows passed in.
            return access::answer(h, w, l).unwrap_or_else(|| unsafe { DefWindowProcW(h, m, w, l) });
        }
        WM_HOTKEY if w.0 == LAUNCHER_KEY as usize => to.send(Event::LauncherHotkey),
        WM_HOTKEY => to.send(Event::Hotkey),
        // Alt + F4 is meant for the app the person was in, and must not take the whole bar away. The window menu and
        // the menu mode after Alt or F10 have nothing to show here.
        WM_SYSCOMMAND if w.0 as u32 & 0xFFF0 == SC_CLOSE => to.send(Event::Press(Press::Escape)),
        WM_SYSCOMMAND if w.0 as u32 & 0xFFF0 == SC_KEYMENU => {}
        WM_KEYDOWN | WM_SYSKEYDOWN => match press(w, l, m == WM_SYSKEYDOWN) {
            Some(p) => to.send(Event::Press(p)),
            // Others keep their usual meaning, such as Alt + F4 and the keys of Windows itself.
            // SAFETY: forwards exactly what Windows passed in.
            None => return unsafe { DefWindowProcW(h, m, w, l) },
        },
        WM_ACTIVATE if w.0 as u32 & 0xFFFF == WA_INACTIVE => to.send(Event::KeyboardLost(from)),
        WM_TIMECHANGE => to.send(Event::TimeChanged),
        WM_SETTINGCHANGE => to.send(Event::SettingChanged),
        WM_POWERBROADCAST => {
            match w.0 as u32 {
                PBT_POWERSETTINGCHANGE => to.send(Event::BatteryChanged),
                PBT_APMRESUMEAUTOMATIC => to.send(Event::TimeChanged),
                _ => {}
            }
            return LRESULT(1);
        }
        WM_TIMER => {
            // Every timer is one-shot. SAFETY: our own window and timer.
            if let Err(e) = unsafe { KillTimer(Some(h), w.0) } {
                tracing::warn!("timer {}: {e}", w.0);
            }
            to.send(Event::Timer(w.0));
        }
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        // Windows may end the process as soon as this returns, so there is no time for the queue.
        WM_ENDSESSION if w.0 != 0 => match Home::find() {
            Ok(home) => taskbar::restore_from_note(&home.taskbar_note()),
            Err(e) => tracing::error!("the taskbar setting could not be put back: {e}"),
        },
        // SAFETY: forwards exactly what Windows passed in.
        _ => return unsafe { DefWindowProcW(h, m, w, l) },
    }
    LRESULT(0)
}

extern "system" fn edge_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if m == WM_MOUSEACTIVATE {
        return LRESULT(MA_NOACTIVATE as isize);
    }
    // SAFETY: forwards exactly what Windows passed in.
    unsafe { DefWindowProcW(h, m, w, l) }
}

const EX_STYLE: WINDOW_EX_STYLE =
    WINDOW_EX_STYLE(WS_EX_TOOLWINDOW.0 | WS_EX_TOPMOST.0 | WS_EX_NOACTIVATE.0 | WS_EX_NOREDIRECTIONBITMAP.0);

/// The empty window that keeps the mouse off the hidden Windows taskbar.
pub fn create_edge(inst: HINSTANCE) -> Result<HWND> {
    create_quiet(inst, EDGE_CLASS)
}

/// The window for the name of an app.
pub fn create_tip(inst: HINSTANCE) -> Result<HWND> {
    create_quiet(inst, TIP_CLASS)
}

/// A window that never takes the focus and does nothing with the mouse.
fn create_quiet(inst: HINSTANCE, class: PCWSTR) -> Result<HWND> {
    // SAFETY: as in `create_bar`.
    unsafe {
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(edge_proc),
            hInstance: inst,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            lpszClassName: class,
            ..Default::default()
        });
        CreateWindowExW(EX_STYLE, class, w!("Frame"), WS_POPUP, 0, 0, 0, 0, None, None, Some(inst), None)
    }
}

/// Lays the edge window along the bottom of `screen`, just under the bar in the stacking order.
pub fn place_edge(edge: HWND, bar: HWND, screen: &RECT, height: i32) -> Result<()> {
    // SAFETY: our own windows.
    unsafe {
        let w = screen.right - screen.left;
        SetWindowPos(edge, Some(bar), screen.left, screen.bottom - height, w, height, SWP_NOACTIVATE)
    }
}

/// A yes or no question in a plain Windows box.
pub fn ask(title: &str, text: &str) -> bool {
    let style = MB_YESNO | MB_ICONQUESTION | MB_SETFOREGROUND;
    // SAFETY: both strings outlive the call.
    unsafe { MessageBoxW(None, &HSTRING::from(text), &HSTRING::from(title), style) == IDYES }
}

pub fn instance() -> Result<HINSTANCE> {
    // SAFETY: a null name asks for this executable's own handle.
    Ok(unsafe { GetModuleHandleW(None)? }.into())
}

/// Before any window exists: sizes and positions are physical pixels on every monitor.
pub fn use_physical_pixels() -> Result<()> {
    // SAFETY: no preconditions.
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) }
}

pub fn create_bar(inst: HINSTANCE) -> Result<HWND> {
    create_bar_as(inst, BAR_CLASS)
}

/// A bar for another monitor. Its events go to the main one.
pub fn create_side_bar(main: HWND) -> Result<HWND> {
    let h = create_bar_as(instance()?, SIDE_CLASS)?;
    // SAFETY: our own window; `listener` reads the note back.
    unsafe { SetWindowLongPtrW(h, GWLP_USERDATA, main.0 as isize) };
    Ok(h)
}

/// Removes one of our own windows.
pub fn destroy(window: HWND) {
    // SAFETY: our own window, on its own thread. Whoever calls this forgets the handle.
    if let Err(e) = unsafe { DestroyWindow(window) } {
        tracing::warn!("a window was not removed: {e}");
    }
}

fn create_bar_as(inst: HINSTANCE, class: PCWSTR) -> Result<HWND> {
    // SAFETY: the class lasts as long as the process. Registering it again changes nothing.
    unsafe {
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(bar_proc),
            hInstance: inst,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            lpszClassName: class,
            ..Default::default()
        });
        CreateWindowExW(EX_STYLE, class, w!("Frame"), WS_POPUP, 0, 0, 0, 0, None, None, Some(inst), None)
    }
}

/// Sends `Event::Timer(id)` once. Setting it again starts it over.
pub fn after(window: HWND, id: usize, ms: u32) {
    // SAFETY: our own window; without a callback it arrives as WM_TIMER.
    if unsafe { SetTimer(Some(window), id, ms, None) } == 0 {
        tracing::error!("timer {id} not set: {}", Error::from_thread());
    }
}

/// Puts the window centred on the monitor with its lower edge at `bottom`, above other topmost windows.
pub fn place(window: HWND, w: i32, h: i32, region: &[RectI], screen: &RECT, bottom: i32) -> Result<()> {
    let x = screen.left + (screen.right - screen.left - w) / 2;
    put(window, RectI { x, y: bottom - h, w, h }, region)
}

/// Puts the window somewhere on the screen, above other topmost windows.
/// `region` is the part that is visible and takes the mouse.
pub fn put(window: HWND, at: RectI, region: &[RectI]) -> Result<()> {
    // SAFETY: our own window. The region belongs to Windows once it is set.
    unsafe {
        let all = CreateRectRgn(0, 0, 0, 0);
        for r in region {
            let part = CreateRectRgn(r.x, r.y, r.x + r.w, r.y + r.h);
            CombineRgn(Some(all), Some(all), Some(part), RGN_OR);
            let _ = DeleteObject(part.into());
        }
        if SetWindowRgn(window, Some(all), false) == 0 {
            let _ = DeleteObject(all.into());
            return Err(Error::from_thread());
        }
        SetWindowPos(window, Some(HWND_TOPMOST), at.x, at.y, at.w, at.h, SWP_NOACTIVATE)
    }
}

/// Where the window is on the screen.
pub fn origin(window: HWND) -> (i32, i32) {
    let mut r = RECT::default();
    // SAFETY: our own window.
    if let Err(e) = unsafe { GetWindowRect(window, &mut r) } {
        tracing::warn!("where is the bar: {e}");
    }
    (r.left, r.top)
}

/// Forgets a timer that has not fired yet.
pub fn cancel(window: HWND, id: usize) {
    // SAFETY: our own window. An error only means that there was no such timer.
    let _ = unsafe { KillTimer(Some(window), id) };
}

pub fn show(window: HWND) {
    // SAFETY: our own window. ShowWindow returns the previous state, not an error.
    unsafe {
        let _ = ShowWindow(window, SW_SHOWNOACTIVATE);
        // The first call may obey the launcher's start-up flags instead, so ask twice.
        let _ = ShowWindow(window, SW_SHOWNOACTIVATE);
    }
}

/// Waits until what was drawn is on the screen.
pub fn wait_for_frame() {
    // SAFETY: no preconditions.
    if let Err(e) = unsafe { DwmFlush() } {
        tracing::warn!("first frame: {e}");
    }
}

pub fn hide(window: HWND) {
    // SAFETY: as in `show`.
    unsafe {
        let _ = ShowWindow(window, SW_HIDE);
    }
}

pub fn run(app: &mut App) -> Result<()> {
    let mut m = MSG::default();
    // SAFETY: a plain message loop; our own messages are taken out before they reach a window procedure.
    while unsafe { GetMessageW(&mut m, None, 0, 0) }.0 > 0 {
        match event_in(m.message, m.wParam, m.lParam) {
            Some(e) => {
                if let ControlFlow::Break(end) = app.handle(e) {
                    return end;
                }
            }
            None => unsafe {
                let _ = TranslateMessage(&m);
                DispatchMessageW(&m);
            },
        }
    }
    Ok(())
}

/// Asks a running Frame to quit. False if none is running.
pub fn ask_to_quit() -> Result<bool> {
    // SAFETY: a stale handle only makes the post fail.
    unsafe {
        match FindWindowW(BAR_CLASS, None) {
            Ok(h) => PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)).map(|()| true),
            Err(_) => Ok(false),
        }
    }
}

/// Held for as long as Frame runs, so that a second copy can tell.
pub struct Single(HANDLE);

impl Single {
    pub fn claim() -> Result<Option<Self>> {
        // SAFETY: the handle is owned by `Single`. The last error is read right after the call.
        unsafe {
            let h = CreateMutexW(None, false, w!("Local\\Frame.Single"))?;
            let taken = GetLastError() == ERROR_ALREADY_EXISTS;
            let me = Self(h);
            Ok((!taken).then_some(me))
        }
    }
}

impl Drop for Single {
    fn drop(&mut self) {
        // SAFETY: we own this handle and close it once.
        if let Err(e) = unsafe { CloseHandle(self.0) } {
            tracing::warn!("mutex: {e}");
        }
    }
}
