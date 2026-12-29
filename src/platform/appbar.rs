//! Space reserved at the bottom of the screen, so that maximized windows stop at the bar.
use crate::{app::Event, platform::window::Sender};
use std::sync::OnceLock;
use windows::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        UI::{Accessibility::*, Shell::*, WindowsAndMessaging::*},
    },
    core::*,
};

/// Windows sends this to the bar's window when something about reserved space changes.
pub const WM_APPBAR: u32 = WM_APP + 2;

/// A reservation with the shell. Dropping it gives the space back.
pub struct AppBar {
    window: HWND,
    held: Option<RECT>,
}

impl AppBar {
    pub fn register(window: HWND) -> Self {
        let me = Self { window, held: None };
        let mut data = me.data();
        data.uCallbackMessage = WM_APPBAR;
        // SAFETY: the struct states its own size, here and below.
        if unsafe { SHAppBarMessage(ABM_NEW, &mut data) } == 0 {
            tracing::warn!("no space reserved: the shell refused");
        }
        me
    }

    /// Reserves `height` at the bottom of `screen`. Returns where the reserved space ends, which is above
    /// the Windows taskbar while that is showing.
    pub fn update(&mut self, screen: RECT, height: i32) -> i32 {
        let mut data = self.data();
        data.uEdge = ABE_BOTTOM;
        data.rc = RECT { top: screen.bottom - height, ..screen };
        // SAFETY: as above.
        unsafe { SHAppBarMessage(ABM_QUERYPOS, &mut data) };
        data.rc.top = data.rc.bottom - height;
        // Setting the same place again would only make every other bar move again.
        if self.held != Some(data.rc) {
            // SAFETY: as above.
            unsafe { SHAppBarMessage(ABM_SETPOS, &mut data) };
            self.held = Some(data.rc);
        }
        data.rc.bottom
    }

    fn data(&self) -> APPBARDATA {
        APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: self.window, ..Default::default() }
    }
}

impl Drop for AppBar {
    fn drop(&mut self) {
        // SAFETY: as above.
        unsafe { SHAppBarMessage(ABM_REMOVE, &mut self.data()) };
    }
}

/// The window that covers all of `screen`, such as a film or a game. `before` is the last answer.
///
/// Usually that is the window in front. A film also stays full screen while the person works on another monitor.
pub fn full_screen_on(screen: &RECT, before: Option<HWND>) -> Option<HWND> {
    // SAFETY: plain queries; a stale handle only makes them fail.
    unsafe {
        let front = GetForegroundWindow();
        if hides(front, screen) {
            return Some(front);
        }
        let here = MonitorFromRect(screen, MONITOR_DEFAULTTONEAREST);
        let elsewhere = MonitorFromWindow(front, MONITOR_DEFAULTTONEAREST) != here;
        before.filter(|b| elsewhere && hides(*b, screen))
    }
}

fn hides(h: HWND, screen: &RECT) -> bool {
    let (mut r, mut name) = (RECT::default(), [0u16; 32]);
    // SAFETY: as above; the buffer carries its length.
    let (shown, n) = unsafe {
        let shown = IsWindowVisible(h).as_bool() && !IsIconic(h).as_bool() && GetWindowRect(h, &mut r).is_ok();
        (shown, GetClassNameW(h, &mut name) as usize)
    };
    // The desktop covers the screen too, but nobody means that by full screen.
    let desktop = matches!(String::from_utf16_lossy(&name[..n]).as_str(), "Progman" | "WorkerW");
    shown && !desktop && covers(&r, screen)
}

/// The hook below has no other way to know whom to tell. Set once; there is one bar in a process.
static LISTENER: OnceLock<Sender> = OnceLock::new();

extern "system" fn front_changed(_: HWINEVENTHOOK, _: u32, _: HWND, _: i32, _: i32, _: u32, _: u32) {
    if let Some(to) = LISTENER.get() {
        to.send(Event::FrontChanged);
    }
}

/// While held, sends `Event::FrontChanged` whenever another window comes to the front.
///
/// The shell announces full screen windows, but not the end of one that was there before we registered.
pub struct FrontWatch(HWINEVENTHOOK);

impl FrontWatch {
    pub fn new(to: Sender) -> Result<Self> {
        LISTENER.get_or_init(|| to);
        let (event, how) = (EVENT_SYSTEM_FOREGROUND, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS);
        // SAFETY: out-of-context hooks call back on this thread, through its message loop, until unhooked in drop.
        let hook = unsafe { SetWinEventHook(event, event, None, Some(front_changed), 0, 0, how) };
        if hook.is_invalid() { Err(Error::from_thread()) } else { Ok(Self(hook)) }
    }
}

impl Drop for FrontWatch {
    fn drop(&mut self) {
        // SAFETY: our own hook, removed once, on the thread that set it.
        if !unsafe { UnhookWinEvent(self.0) }.as_bool() {
            tracing::warn!("the hook on the front window could not be removed");
        }
    }
}

fn covers(window: &RECT, screen: &RECT) -> bool {
    window.left <= screen.left
        && window.top <= screen.top
        && window.right >= screen.right
        && window.bottom >= screen.bottom
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: RECT = RECT { left: 1920, top: 0, right: 3840, bottom: 1080 };

    fn grown(by: i32) -> RECT {
        RECT { left: SCREEN.left - by, top: SCREEN.top - by, right: SCREEN.right + by, bottom: SCREEN.bottom + by }
    }

    #[test]
    fn a_full_screen_window_covers_its_monitor() {
        assert!(covers(&SCREEN, &SCREEN) && covers(&grown(8), &SCREEN));
    }

    #[test]
    fn a_maximized_window_does_not() {
        assert!(!covers(&RECT { bottom: 1080 - 56 + 8, ..grown(8) }, &SCREEN));
    }

    #[test]
    fn nor_does_a_full_screen_window_elsewhere() {
        assert!(!covers(&RECT { left: 0, top: 0, right: 1920, bottom: 1080 }, &SCREEN));
    }
}
