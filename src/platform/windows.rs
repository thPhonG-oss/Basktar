//! Other apps' windows: which there are, what they are, when that changes, and moving them forward or away.
use crate::{
    app::Event,
    model::apps::{Window, WindowId},
    platform::window::Sender,
};
use std::{path::Path, sync::OnceLock};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::Dwm::*,
        Storage::{EnhancedStorage::*, Packaging::Appx::*},
        System::{Com::*, Threading::*},
        UI::{
            Accessibility::*,
            Shell::{PropertiesSystem::*, *},
            WindowsAndMessaging::*,
        },
    },
    core::*,
};

/// Something happened to a window. What it means is looked up when the notice is handled, not when it is sent.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Notice {
    /// It showed up.
    Shown(WindowId),
    /// It has another title. Some apps only get one after they show.
    Named(WindowId),
    Gone(WindowId),
    /// This one came to the front. For a moment after, Windows may still name the previous one if asked.
    Front(WindowId),
    Minimized(WindowId, bool),
    /// It may be on another monitor now.
    Moved(WindowId),
}

/// The hooks have no other way to know whom to tell. Set once; there is one bar in a process.
static LISTENER: OnceLock<Sender> = OnceLock::new();

/// While held, sends `Event::Window` for every change.
pub struct Tracker {
    hooks: Vec<HWINEVENTHOOK>,
}

impl Tracker {
    pub fn start(listener: Sender) -> Result<Self> {
        LISTENER.get_or_init(|| listener);
        let mut me = Self { hooks: vec![] };
        for (first, last) in [
            (EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND),
            (EVENT_SYSTEM_MOVESIZEEND, EVENT_SYSTEM_MOVESIZEEND),
            (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND),
            (EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE), // and SHOW, in between
            (EVENT_OBJECT_NAMECHANGE, EVENT_OBJECT_NAMECHANGE),
            (EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED),
        ] {
            let how = WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS;
            // SAFETY: out-of-context hooks call back on this thread, through its message loop, until unhooked in drop.
            let hook = unsafe { SetWinEventHook(first, last, None, Some(happened), 0, 0, how) };
            if hook.is_invalid() {
                return Err(Error::from_thread());
            }
            me.hooks.push(hook);
        }
        Ok(me)
    }
}

impl Drop for Tracker {
    fn drop(&mut self) {
        for h in &self.hooks {
            // SAFETY: our own hooks, each removed once, on the thread that set them.
            if !unsafe { UnhookWinEvent(*h) }.as_bool() {
                tracing::warn!("a window hook could not be removed");
            }
        }
    }
}

extern "system" fn happened(_: HWINEVENTHOOK, event: u32, h: HWND, object: i32, child: i32, _: u32, _: u32) {
    if object != OBJID_WINDOW.0 || child != 0 {
        return;
    }
    let id = WindowId(h.0 as isize);
    let notice = match event {
        EVENT_SYSTEM_FOREGROUND => Notice::Front(id),
        EVENT_SYSTEM_MOVESIZEEND => Notice::Moved(id),
        EVENT_SYSTEM_MINIMIZESTART => Notice::Minimized(id, true),
        EVENT_SYSTEM_MINIMIZEEND => Notice::Minimized(id, false),
        EVENT_OBJECT_DESTROY | EVENT_OBJECT_HIDE | EVENT_OBJECT_CLOAKED => Notice::Gone(id),
        // Controls and hidden windows make most of the noise, and never matter here.
        _ if !is_visible_root(h) => return,
        EVENT_OBJECT_NAMECHANGE => Notice::Named(id),
        _ => Notice::Shown(id),
    };
    if let Some(to) = LISTENER.get() {
        to.send(Event::Window(notice));
    }
}

/// Every window a person could switch to now, probably oldest first.
pub fn snapshot() -> Vec<Window> {
    extern "system" fn each(h: HWND, out: LPARAM) -> BOOL {
        // SAFETY: `out` is the vector below, alive and not otherwise used while the enumeration runs.
        unsafe { (*(out.0 as *mut Vec<WindowId>)).push(WindowId(h.0 as isize)) };
        true.into()
    }
    let mut all: Vec<WindowId> = vec![];
    // SAFETY: see `each`. The call returns only after the last callback.
    if let Err(e) = unsafe { EnumWindows(Some(each), LPARAM(&raw mut all as isize)) } {
        tracing::error!("open windows could not be listed: {e}");
    }
    // Windows lists them from front to back, and what is further back was usually opened earlier.
    all.into_iter().rev().filter_map(describe).collect()
}

fn is_switchable(h: HWND) -> bool {
    // "Ghost" is what Windows shows in place of a window that hangs.
    if !is_visible_root(h) || is_cloaked(h) || class_of(h) == "Ghost" {
        return false;
    }
    // SAFETY: plain queries; a stale handle only makes them fail.
    unsafe {
        let style = WINDOW_EX_STYLE(GetWindowLongPtrW(h, GWL_EXSTYLE) as u32);
        let owned = GetWindow(h, GW_OWNER).is_ok_and(|o| !o.is_invalid());
        let side = style.contains(WS_EX_TOOLWINDOW) || style.contains(WS_EX_NOACTIVATE) || owned;
        (!side || style.contains(WS_EX_APPWINDOW)) && GetWindowTextLengthW(h) > 0
    }
}

/// None unless a person could switch to it. Never waits for the other app.
pub fn describe(id: WindowId) -> Option<Window> {
    let h = HWND(id.0 as _);
    if !is_switchable(h) {
        return None;
    }
    let process = app_process(h);
    if process == std::process::id() {
        return None;
    }
    let (app, path) = program(process);
    let apps: Vec<String> = own_id(h).into_iter().chain(app).collect();
    // These are not started by their program file: that would open the browser, or nothing.
    let by_id = apps.iter().find(|i| i.contains('!') || i.contains("_crx_"));
    let by_id = by_id.map(|i| format!(r"shell:AppsFolder\{i}"));
    let ids = apps.into_iter().chain(path.clone()).collect();
    let name = path.as_deref().and_then(|p| Path::new(p).file_stem()).unwrap_or_default().to_string_lossy().into();
    // SAFETY: as above.
    let minimized = unsafe { IsIconic(h) }.as_bool();
    Some(Window { id, ids, name, path: by_id.or(path)?, minimized, middle: middle(id) })
}

/// The middle of a window on the desktop. For a minimized one, where it would come back.
pub fn middle(id: WindowId) -> (i32, i32) {
    let h = HWND(id.0 as _);
    let mut place = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
    // SAFETY: plain queries into our own structs; a stale handle leaves them as they are.
    let r = unsafe {
        if IsIconic(h).as_bool() && GetWindowPlacement(h, &mut place).is_ok() {
            place.rcNormalPosition
        } else {
            let _ = GetWindowRect(h, &mut place.rcNormalPosition);
            place.rcNormalPosition
        }
    };
    ((r.left + r.right) / 2, (r.top + r.bottom) / 2)
}

/// The window in front.
pub fn front() -> Option<WindowId> {
    // SAFETY: no preconditions.
    let h = unsafe { GetForegroundWindow() };
    (!h.is_invalid()).then_some(WindowId(h.0 as isize))
}

/// The window that a dialog belongs to, or the window itself.
pub fn main_of(id: WindowId) -> WindowId {
    let mut h = HWND(id.0 as _);
    // Owners can own each other in a chain. The limit only guards against a loop.
    for _ in 0..16 {
        if is_switchable(h) {
            return WindowId(h.0 as isize);
        }
        // SAFETY: a stale handle only gives an error.
        match unsafe { GetWindow(h, GW_OWNER) } {
            Ok(owner) if !owner.is_invalid() => h = owner,
            _ => break,
        }
    }
    id
}

pub fn exists(id: WindowId) -> bool {
    // SAFETY: made for handles that may be stale.
    unsafe { IsWindow(Some(HWND(id.0 as _))) }.as_bool()
}

/// Brings a window forward, and restores it if it is minimized. Windows allows that right after a click on the bar.
pub fn raise(id: WindowId) {
    let h = HWND(id.0 as _);
    // SAFETY: neither call waits for the other app; a stale handle only makes them fail.
    unsafe {
        if IsIconic(h).as_bool() {
            let _ = ShowWindowAsync(h, SW_RESTORE);
        }
        // A dialog may be open in front of its window. That is the one to work in.
        let target = GetLastActivePopup(h);
        if !SetForegroundWindow(if target.is_invalid() { h } else { target }).as_bool() {
            tracing::info!("Windows did not bring a window forward");
        }
    }
}

/// Gives the keyboard back to a window, without restoring it. False if it cannot take it.
fn focus(id: WindowId) -> bool {
    let h = HWND(id.0 as _);
    // SAFETY: as in `raise`.
    unsafe { is_visible_root(h) && !IsIconic(h).as_bool() && SetForegroundWindow(h).as_bool() }
}

/// Gives the keyboard back to where it was. If that window is gone or minimized by now, the next one gets it, or the
/// desktop. Whatever happens, it must not stay with a window of ours that shows nothing.
pub fn give_back(to: Option<WindowId>) {
    // SAFETY: no preconditions; the handles come from the last list and may be stale, which `focus` allows for.
    let shell = unsafe { GetShellWindow() };
    let next = || snapshot().into_iter().rev().any(|w| !w.minimized && focus(w.id));
    if !(to.is_some_and(focus) || next() || unsafe { SetForegroundWindow(shell) }.as_bool()) {
        tracing::warn!("nobody took the keyboard back");
    }
}

/// The window in front, unless it is one of ours.
pub fn front_of_others() -> Option<WindowId> {
    front().filter(|f| process_of(HWND(f.0 as _)) != std::process::id())
}

pub fn minimize(id: WindowId) {
    // SAFETY: as in `raise`.
    if !unsafe { ShowWindowAsync(HWND(id.0 as _), SW_MINIMIZE) }.as_bool() {
        // For example a window that runs as administrator.
        tracing::info!("Windows did not minimize a window");
    }
}

/// The title, as Windows has it. Does not ask the other app. Never log it: it can hold private text.
pub fn title(id: WindowId) -> String {
    let mut text = [0u16; 256];
    // SAFETY: the buffer carries its length.
    let n = unsafe { InternalGetWindowText(HWND(id.0 as _), &mut text) } as usize;
    one_line(&String::from_utf16_lossy(&text[..n]))
}

fn one_line(text: &str) -> String {
    text.chars().map(|c| if c.is_control() || matches!(c, '\u{2028}' | '\u{2029}') { ' ' } else { c }).collect()
}

/// Asks a window to close, like its own close button. The app may ask back, so let it come forward for that.
pub fn close(id: WindowId) {
    // SAFETY: posting does not wait; a stale handle only makes it fail.
    unsafe {
        if let Err(e) = AllowSetForegroundWindow(process_of(HWND(id.0 as _))) {
            tracing::debug!("front not passed on: {e}");
        }
        if let Err(e) = PostMessageW(Some(HWND(id.0 as _)), WM_CLOSE, WPARAM(0), LPARAM(0)) {
            tracing::info!("a window could not be asked to close: {e}");
        }
    }
}

pub fn is_hung(id: WindowId) -> bool {
    // SAFETY: Windows answers from what it knows; a stale handle is not hung.
    unsafe { IsHungAppWindow(HWND(id.0 as _)) }.as_bool()
}

/// Whether ending the program of a hung window ends that app and nothing else. The desktop, the Windows taskbar and
/// all folder windows share one program.
pub fn can_force_close(id: WindowId) -> bool {
    // SAFETY: no preconditions.
    let shell = process_of(unsafe { GetShellWindow() });
    is_hung(id) && app_process(HWND(id.0 as _)) != shell
}

/// Ends the program of a window, if that still hangs. Unsaved work is lost, so nothing but a hang justifies it.
pub fn force_close(id: WindowId) {
    if !can_force_close(id) {
        tracing::info!("the app answers again and is left alone");
        return;
    }
    // SAFETY: the handle is closed once.
    let ended = unsafe {
        OpenProcess(PROCESS_TERMINATE, false, app_process(HWND(id.0 as _))).and_then(|p| {
            let ended = TerminateProcess(p, 1);
            CloseHandle(p)?;
            ended
        })
    };
    match ended {
        Ok(()) => tracing::info!("an app that hung was ended"),
        Err(e) => tracing::warn!("an app that hangs could not be ended: {e}"),
    }
}

/// Finds the program file behind each pin and sends them as `Event::Targets`. The shell takes a while to answer.
pub fn find_targets(paths: Vec<String>, to: Sender) {
    let work = move || {
        // SAFETY: paired with CoUninitialize; every shell object is dropped before that.
        let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        to.send(Event::Targets(paths.iter().map(|p| target(p)).collect()));
        if com.is_ok() {
            // SAFETY: see above.
            unsafe { CoUninitialize() };
        }
    };
    if let Err(e) = std::thread::Builder::new().name("targets".into()).spawn(work) {
        tracing::error!("pinned apps may not be recognised: {e}");
    }
}

/// The program file behind an application ID, if it is an ordinary desktop app.
fn target(path: &str) -> Option<String> {
    if !path.to_lowercase().starts_with("shell:") {
        return None;
    }
    // SAFETY: COM is ready on this thread. The string is ours, and is freed once.
    unsafe {
        let item: IShellItem2 = SHCreateItemFromParsingName(&HSTRING::from(path), None).ok()?;
        let raw = item.GetString(&PKEY_Link_TargetParsingPath).ok()?;
        let text = raw.to_string().ok();
        CoTaskMemFree(Some(raw.0.cast()));
        text.filter(|t| !t.is_empty())
    }
}

fn is_visible_root(h: HWND) -> bool {
    // SAFETY: a stale handle only gives a null ancestor.
    unsafe { !h.is_invalid() && GetAncestor(h, GA_ROOT) == h && IsWindowVisible(h).as_bool() }
}

/// Windows hides suspended store apps and other virtual desktops this way.
fn is_cloaked(h: HWND) -> bool {
    let mut why = 0u32;
    // SAFETY: the attribute is a u32 and the size says so.
    let asked = unsafe { DwmGetWindowAttribute(h, DWMWA_CLOAKED, (&raw mut why).cast(), size_of::<u32>() as u32) };
    asked.is_ok() && why != 0
}

fn class_of(h: HWND) -> String {
    let mut name = [0u16; 64];
    // SAFETY: the buffer carries its length.
    let n = unsafe { GetClassNameW(h, &mut name) } as usize;
    String::from_utf16_lossy(&name[..n])
}

fn process_of(h: HWND) -> u32 {
    let mut id = 0;
    // SAFETY: out parameter only.
    unsafe { GetWindowThreadProcessId(h, Some(&mut id)) };
    id
}

/// The process that an app runs in. The frame around a store app belongs to Windows; the app is the window inside it.
fn app_process(h: HWND) -> u32 {
    if class_of(h) == "ApplicationFrameWindow" {
        // SAFETY: a stale handle only gives an error.
        let inside = unsafe { FindWindowExW(Some(h), None, w!("Windows.UI.Core.CoreWindow"), None) };
        if let Ok(inside) = inside {
            return process_of(inside);
        }
    }
    process_of(h)
}

/// The application ID the window declares for itself.
fn own_id(h: HWND) -> Option<String> {
    // SAFETY: the shell reads a property kept with the window; the other app is not asked.
    unsafe {
        let store: IPropertyStore = SHGetPropertyStoreForWindow(h).ok()?;
        Some(store.GetValue(&PKEY_AppUserModel_ID).ok()?.to_string()).filter(|s| !s.is_empty())
    }
}

/// Application ID and program file of a process. Works for elevated ones too, since it asks for very little.
fn program(process: u32) -> (Option<String>, Option<String>) {
    // SAFETY: buffers carry their lengths, and the handle is closed once.
    unsafe {
        let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process) else { return (None, None) };
        let (mut path, mut n) = ([0u16; 1024], 1024);
        let path = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(path.as_mut_ptr()), &mut n)
            .ok()
            .map(|()| String::from_utf16_lossy(&path[..n as usize]));
        let (mut id, mut m) = ([0u16; 256], 256);
        let known = GetApplicationUserModelId(p, &mut m, Some(PWSTR(id.as_mut_ptr()))) == ERROR_SUCCESS;
        let id = known.then(|| String::from_utf16_lossy(&id[..(m as usize).saturating_sub(1)]));
        if let Err(e) = CloseHandle(p) {
            tracing::warn!("process handle: {e}");
        }
        (id, path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_title_is_always_one_line() {
        assert_eq!(one_line("a\r\nb\tc\u{2028}d\u{2029}e \u{1F98A}"), "a  b c d e \u{1F98A}");
    }
}
