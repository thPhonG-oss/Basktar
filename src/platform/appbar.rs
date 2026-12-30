//! Space reserved at the bottom of the screen, so that maximized windows stop at the bar.
use windows::Win32::{
    Foundation::*,
    UI::{Shell::*, WindowsAndMessaging::*},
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

/// The window that covers all of `screen`, such as a film or a game. `front` is the window in front, `before` the last
/// answer.
///
/// Usually that is the window in front. A film also stays full screen while the person works on another monitor.
pub fn full_screen_on(screen: &RECT, front: HWND, before: Option<HWND>) -> Option<HWND> {
    // SAFETY: plain queries; a stale handle only makes them fail.
    unsafe {
        if hides(front, screen) {
            return Some(front);
        }
        let mut r = RECT::default();
        let known = GetWindowRect(front, &mut r).is_ok();
        let elsewhere = known && !holds(screen, (r.left + r.right) / 2, (r.top + r.bottom) / 2);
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

fn holds(screen: &RECT, x: i32, y: i32) -> bool {
    (screen.left..screen.right).contains(&x) && (screen.top..screen.bottom).contains(&y)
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
