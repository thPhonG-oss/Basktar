//! Space reserved at the bottom of the screen, so that maximized windows stop at the bar.
use windows::Win32::{Foundation::*, UI::Shell::*, UI::WindowsAndMessaging::*};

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

/// Whether the window in front hides all of `screen`.
pub fn front_covers(screen: &RECT) -> bool {
    let mut r = RECT::default();
    // SAFETY: a stale handle only makes the call fail.
    unsafe { GetWindowRect(GetForegroundWindow(), &mut r) }.is_ok() && covers(&r, screen)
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
