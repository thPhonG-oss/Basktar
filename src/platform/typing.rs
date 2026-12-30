//! Text input. An edit control of Windows holds the text and has the focus, but is never shown: Frame draws what is in
//! it. So input methods, among them those that delete and retype letters, meet what they are made for.
use crate::{app::Event, platform::window::Sender};
use windows::{
    Win32::{
        Foundation::*,
        System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance},
        UI::{
            Accessibility::{CAccPropServices, IAccPropServices, Name_Property_GUID},
            Controls::{EM_SETLIMITTEXT, EM_SETSEL},
            Input::KeyboardAndMouse::*,
            Shell::{DefSubclassProc, SetWindowSubclass},
            WindowsAndMessaging::*,
        },
    },
    core::*,
};

/// A key that means something to the launcher rather than to the text.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Key {
    Left,
    Right,
    Up,
    Down,
    Next,
    Previous,
    Enter,
    Escape,
}

/// What is in the field. Positions count UTF-16 units, as Windows does.
#[derive(Clone, Default, PartialEq)]
pub struct Text {
    pub text: String,
    /// The selected part. Both are the same without a selection, and then are where the caret stands.
    pub from: usize,
    pub to: usize,
    /// The end of it that moves. `state` does not know it.
    pub caret: usize,
}

const LONGEST: usize = 100;
const EM_GETSEL: u32 = 0x00B0;

pub struct Typing(HWND);

/// Tells screen readers what the field is for. An edit control has no name of its own.
///
/// # Safety
/// `h` must be a window of this thread, which has COM ready.
unsafe fn name(h: HWND) -> Result<()> {
    unsafe {
        let props: IAccPropServices = CoCreateInstance(&CAccPropServices, None, CLSCTX_INPROC_SERVER)?;
        props.SetHwndPropStr(h, OBJID_CLIENT.0 as u32, CHILDID_SELF, Name_Property_GUID, w!("Search apps"))
    }
}

impl Typing {
    /// Lives as long as `parent`.
    pub fn new(inst: HINSTANCE, parent: HWND, listener: HWND) -> Result<Self> {
        // SAFETY: the control belongs to this thread. The listener's handle is passed as a plain number.
        unsafe {
            let style = WS_CHILD | WINDOW_STYLE(ES_AUTOHSCROLL as u32);
            let none = WINDOW_EX_STYLE(0);
            let h = CreateWindowExW(none, w!("EDIT"), None, style, 0, 0, 1, 1, Some(parent), None, Some(inst), None)?;
            SendMessageW(h, EM_SETLIMITTEXT, Some(WPARAM(LONGEST)), None);
            if !SetWindowSubclass(h, Some(typed), 1, listener.0 as usize).as_bool() {
                return Err(Error::from_thread());
            }
            if let Err(e) = name(h) {
                tracing::warn!("screen readers do not know what the search field is for: {e}");
            }
            Ok(Self(h))
        }
    }

    pub fn take_focus(&self) {
        // SAFETY: our own window, on its own thread.
        if let Err(e) = unsafe { SetFocus(Some(self.0)) } {
            tracing::warn!("the search field did not get the focus: {e}");
        }
    }

    pub fn state(&self) -> Text {
        let mut text = [0u16; LONGEST + 1];
        // SAFETY: the buffer carries its length; the selection comes back as two 16-bit numbers.
        let (n, sel) = unsafe {
            (GetWindowTextW(self.0, &mut text) as usize, SendMessageW(self.0, EM_GETSEL, None, None).0 as usize)
        };
        let (from, to) = (sel & 0xFFFF, sel >> 16 & 0xFFFF);
        Text { text: String::from_utf16_lossy(&text[..n]), from, to, caret: to }
    }

    pub fn clear(&self) {
        // SAFETY: our own window.
        unsafe {
            if let Err(e) = SetWindowTextW(self.0, None) {
                tracing::warn!("the search field was not cleared: {e}");
            }
            SendMessageW(self.0, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(0)));
        }
    }
}

extern "system" fn typed(h: HWND, m: u32, w: WPARAM, l: LPARAM, _: usize, listener: usize) -> LRESULT {
    let to = Sender::new(HWND(listener as _));
    // SAFETY: forwards exactly what Windows passed in.
    let usual = || unsafe { DefSubclassProc(h, m, w, l) };
    match m {
        WM_KEYDOWN => {
            // SAFETY: no preconditions. The state is the one at the time of this message.
            let held = |k: VIRTUAL_KEY| unsafe { GetKeyState(i32::from(k.0)) } < 0;
            let (shift, ctrl) = (held(VK_SHIFT), held(VK_CONTROL));
            let key = match VIRTUAL_KEY(w.0 as u16) {
                VK_UP => Key::Up,
                VK_DOWN => Key::Down,
                VK_TAB => {
                    if shift {
                        Key::Previous
                    } else {
                        Key::Next
                    }
                }
                // With Shift or Ctrl they are about the text.
                VK_LEFT if !shift && !ctrl => Key::Left,
                VK_RIGHT if !shift && !ctrl => Key::Right,
                VK_RETURN if crate::platform::window::is_repeat(l) => return LRESULT(0),
                VK_RETURN => Key::Enter,
                VK_ESCAPE => Key::Escape,
                _ => {
                    let r = usual();
                    to.send(Event::Typed);
                    return r;
                }
            };
            to.send(Event::LauncherKey(key));
            LRESULT(0)
        }
        // Its menu would run a loop of its own, and events for the bar would be lost meanwhile.
        WM_CONTEXTMENU => LRESULT(0),
        // Their key presses were handled above. The control would only beep. 0x7F is Ctrl + Backspace.
        WM_CHAR if matches!(w.0, 0x09 | 0x0D | 0x1B | 0x7F) => LRESULT(0),
        WM_CHAR
        | WM_UNICHAR
        | WM_IME_CHAR
        | WM_IME_COMPOSITION
        | WM_IME_ENDCOMPOSITION
        | WM_PASTE
        | WM_CUT
        | WM_UNDO
        | WM_SETTEXT => {
            let r = usual();
            to.send(Event::Typed);
            r
        }
        _ => usual(),
    }
}
