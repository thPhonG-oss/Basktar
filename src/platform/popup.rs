//! The window for menus and lists. Unlike the bar it takes the focus, as every menu does, so a click anywhere else or
//! Esc closes it and nothing has to watch the whole desktop for that.
use crate::{app::Event, model::menu::Key, platform::window::Sender, ui::layout::RectI};
use windows::{
    Win32::{
        Foundation::*,
        UI::{Controls::WM_MOUSELEAVE, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
    core::*,
};

/// What the person did in the menu. Positions are inside its window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Input {
    Move(i32, i32),
    Leave,
    Down(i32, i32),
    Up(i32, i32),
    Key(Key),
    /// Wheel movement, down is positive. A full notch is `NOTCH`; a touchpad sends less at a time.
    Wheel(i32),
    /// Esc, or something else that asks it to close.
    Close,
    /// Another window has the focus now.
    Lost,
}

pub const NOTCH: i32 = WHEEL_DELTA as i32;

/// Menus and lists of windows, or the launcher.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Which {
    Menu,
    Launcher,
}

extern "system" fn popup_proc<const LAUNCHER: bool>(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let at = || (i32::from(l.0 as i16), i32::from((l.0 >> 16) as i16));
    let input = match m {
        // SAFETY: forwards exactly what Windows passed in.
        WM_GETOBJECT => {
            return crate::platform::access::answer(h, w, l).unwrap_or_else(|| unsafe { DefWindowProcW(h, m, w, l) });
        }
        WM_MOUSEMOVE => {
            crate::platform::window::track_leave(h);
            let (x, y) = at();
            Input::Move(x, y)
        }
        WM_MOUSELEAVE => Input::Leave,
        WM_LBUTTONDOWN | WM_RBUTTONDOWN => {
            let (x, y) = at();
            Input::Down(x, y)
        }
        WM_LBUTTONUP | WM_RBUTTONUP => {
            let (x, y) = at();
            Input::Up(x, y)
        }
        WM_MOUSEWHEEL => Input::Wheel(-i32::from((w.0 >> 16) as i16)),
        WM_KEYDOWN => match VIRTUAL_KEY(w.0 as u16) {
            VK_UP => Input::Key(Key::Up),
            VK_TAB if shift() => Input::Key(Key::Up),
            VK_DOWN | VK_TAB => Input::Key(Key::Down),
            VK_HOME => Input::Key(Key::Home),
            VK_END => Input::Key(Key::End),
            // Held down since before the menu opened, it would choose something nobody has seen yet.
            VK_RETURN | VK_SPACE if crate::platform::window::is_repeat(l) => return LRESULT(0),
            VK_RETURN | VK_SPACE => Input::Key(Key::Enter),
            VK_DELETE => Input::Key(Key::Delete),
            VK_ESCAPE => Input::Close,
            _ => return LRESULT(0),
        },
        WM_SYSCOMMAND if w.0 as u32 & 0xFFF0 == SC_KEYMENU => return LRESULT(0),
        // The text field inside does the typing.
        WM_SETFOCUS if LAUNCHER => {
            // SAFETY: our own windows, on their own thread. Without a child the focus stays here.
            unsafe {
                if let Ok(field) = GetWindow(h, GW_CHILD) {
                    let _ = SetFocus(Some(field));
                }
            }
            return LRESULT(0);
        }
        WM_CLOSE => Input::Close,
        WM_ACTIVATE if w.0 as u32 & 0xFFFF == WA_INACTIVE => Input::Lost,
        // SAFETY: forwards exactly what Windows passed in.
        _ => return unsafe { DefWindowProcW(h, m, w, l) },
    };
    // SAFETY: reads the number stored by `create`.
    let listener = Sender::new(HWND(unsafe { GetWindowLongPtrW(h, GWLP_USERDATA) } as _));
    listener.send(if LAUNCHER { Event::Launcher(input) } else { Event::Popup(input) });
    LRESULT(0)
}

fn shift() -> bool {
    // SAFETY: no preconditions. The state is the one at the time of this message.
    unsafe { GetKeyState(i32::from(VK_SHIFT.0)) < 0 }
}

/// Hidden until `open`.
pub fn create(inst: HINSTANCE, listener: HWND, which: Which) -> Result<HWND> {
    let (class, name, proc): (_, _, WNDPROC) = match which {
        Which::Menu => (w!("FramePopup"), w!("Frame menu"), Some(popup_proc::<false>)),
        Which::Launcher => (w!("FrameLauncher"), w!("Frame search"), Some(popup_proc::<true>)),
    };
    // SAFETY: the class lasts as long as the process. The listener's handle is stored as a plain number.
    unsafe {
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: proc,
            hInstance: inst,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            lpszClassName: class,
            ..Default::default()
        });
        let style = WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOREDIRECTIONBITMAP;
        let h = CreateWindowExW(style, class, name, WS_POPUP, 0, 0, 0, 0, None, None, Some(inst), None)?;
        SetWindowLongPtrW(h, GWLP_USERDATA, listener.0 as isize);
        Ok(h)
    }
}

/// Shows it at this place on the screen and gives it the focus.
pub fn open(h: HWND, at: RectI, region: &[RectI]) -> Result<()> {
    crate::platform::window::put(h, at, region)?;
    crate::platform::window::show(h);
    // SAFETY: our own window. Allowed, because the click that opened it was ours.
    if !unsafe { SetForegroundWindow(h) }.as_bool() {
        tracing::info!("the menu did not get the focus");
    }
    Ok(())
}
