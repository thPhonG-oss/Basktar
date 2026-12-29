//! Sharing the bottom edge with the Windows taskbar: auto-hide while Frame runs, and a guard on the edge.
use crate::{app::Event, platform::window::Sender};
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::OnceLock,
    thread::JoinHandle,
};
use windows::{
    Win32::{
        Foundation::*,
        UI::{Accessibility::*, Shell::*, WindowsAndMessaging::*},
    },
    core::*,
};

fn setting(message: u32, state: u32) -> u32 {
    // SAFETY: the struct states its own size. Without a taskbar the call does nothing.
    unsafe {
        let mut a = APPBARDATA {
            cbSize: size_of::<APPBARDATA>() as u32,
            hWnd: FindWindowW(w!("Shell_TrayWnd"), None).unwrap_or_default(),
            lParam: LPARAM(state as isize),
            ..Default::default()
        };
        SHAppBarMessage(message, &mut a) as u32
    }
}

fn taskbar_exists() -> bool {
    // SAFETY: no preconditions.
    unsafe { FindWindowW(w!("Shell_TrayWnd"), None) }.is_ok()
}

/// Whether the setting really is what it was. Windows reports success even when nobody was there to take it.
fn is_back(taskbar_exists: bool, now: u32, wanted: u32) -> bool {
    taskbar_exists && now & ABS_AUTOHIDE == wanted & ABS_AUTOHIDE
}

/// The setting to go back to. A note left behind means the last run never restored it, so it beats what is set now.
fn original(note: Option<&str>, current: u32) -> u32 {
    note.and_then(|n| n.trim().parse().ok()).unwrap_or(current)
}

/// Keeps the Windows taskbar on auto-hide, and remembers in a file what it was before.
pub struct AutoHide {
    note: PathBuf,
    work: Option<JoinHandle<()>>,
}

impl AutoHide {
    /// Windows takes about two seconds to accept the change, so it happens on a thread of its own.
    pub fn start(note: PathBuf) -> io::Result<Self> {
        let at = note.clone();
        let work = std::thread::Builder::new().name("taskbar".into()).spawn(move || {
            if !taskbar_exists() {
                tracing::error!("there is no Windows taskbar to hide");
                return;
            }
            let was = original(fs::read_to_string(&at).ok().as_deref(), setting(ABM_GETSTATE, 0));
            // Write first, change second: a crash in between must not lose the setting.
            if let Err(e) = fs::write(&at, was.to_string()) {
                tracing::error!("the Windows taskbar is left alone, its setting could not be noted: {e}");
                return;
            }
            setting(ABM_SETSTATE, was | ABS_AUTOHIDE);
            tracing::info!("the Windows taskbar hides itself, its setting was {was}");
        })?;
        Ok(Self { note, work: Some(work) })
    }

    pub fn finish(mut self) {
        // Otherwise the change could land after we have undone it.
        if self.work.take().is_some_and(|w| w.join().is_err()) {
            tracing::error!("the taskbar thread failed");
        }
        restore_from_note(&self.note);
    }
}

/// Puts the setting back, if a note says that we changed it.
pub fn restore_from_note(note: &Path) {
    let Ok(text) = fs::read_to_string(note) else { return };
    let was = original(Some(&text), 0);
    setting(ABM_SETSTATE, was);
    if !is_back(taskbar_exists(), setting(ABM_GETSTATE, 0), was) {
        // Keep the note: the next run tries again.
        tracing::error!("the Windows taskbar did not take its setting back");
        return;
    }
    match fs::remove_file(note) {
        Ok(()) => tracing::info!("the Windows taskbar has its setting back"),
        Err(e) => tracing::error!("the note about the taskbar could not be removed: {e}"),
    }
}

/// Whether a taskbar at `bar` has slid down on this screen. Hidden, it leaves two pixels showing.
fn hidden_on(bar: &RECT, screen: &RECT) -> bool {
    bar.left < screen.right && bar.right > screen.left && bar.top >= screen.bottom - 4
}

/// The hook below has no other way to know whom to tell. Set once; there is one bar in a process.
static LISTENER: OnceLock<Sender> = OnceLock::new();

/// Watches Explorer's windows, and passes on only when a taskbar moves.
extern "system" fn moved(_: HWINEVENTHOOK, _: u32, h: HWND, object: i32, child: i32, _: u32, _: u32) {
    if object != OBJID_WINDOW.0 || child != 0 {
        return;
    }
    let mut name = [0u16; 32];
    // SAFETY: the buffer carries its length; a stale handle only gives an empty name.
    let n = unsafe { GetClassNameW(h, &mut name) } as usize;
    if matches!(String::from_utf16_lossy(&name[..n]).as_str(), "Shell_TrayWnd" | "Shell_SecondaryTrayWnd")
        && let Some(to) = LISTENER.get()
    {
        to.send(Event::TaskbarMoved(h.0 as isize));
    }
}

/// Keeps the hidden taskbar from coming up over the bar whenever the mouse touches the screen edge.
///
/// An empty strip along the edge takes the mouse instead, and a hook tells when the taskbar was up all the same.
pub struct Guard {
    bar: HWND,
    strip: HWND,
    hook: HWINEVENTHOOK,
    screen: RECT,
}

impl Guard {
    pub fn new(bar: HWND, strip: HWND, screen: RECT) -> Result<Self> {
        LISTENER.get_or_init(|| Sender::new(bar));
        // SAFETY: out-of-context hooks call back on this thread, through its message loop, until unhooked in drop.
        let hook = unsafe {
            let mut process = 0;
            GetWindowThreadProcessId(FindWindowW(w!("Shell_TrayWnd"), None)?, Some(&mut process));
            let event = EVENT_OBJECT_LOCATIONCHANGE;
            SetWinEventHook(event, event, None, Some(moved), process, 0, WINEVENT_OUTOFCONTEXT)
        };
        if hook.is_invalid() {
            return Err(Error::from_thread());
        }
        Ok(Self { bar, strip, hook, screen })
    }

    /// Windows raises its taskbar above us each time it comes up. Once it is down, go above it again.
    pub fn taskbar_moved(&self, taskbar: isize) {
        let mut r = RECT::default();
        // SAFETY: plain window calls; a stale handle only makes them fail.
        unsafe {
            if GetWindowRect(HWND(taskbar as _), &mut r).is_err() || !hidden_on(&r, &self.screen) {
                return; // still showing: the person asked for it
            }
            for w in [self.strip, self.bar] {
                let keep = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
                if let Err(e) = SetWindowPos(w, Some(HWND_TOPMOST), 0, 0, 0, 0, keep) {
                    tracing::warn!("not back on top: {e}");
                }
            }
        }
    }
}

impl Drop for Guard {
    fn drop(&mut self) {
        // SAFETY: our own hook, removed once, on the thread that set it.
        unsafe {
            if !UnhookWinEvent(self.hook).as_bool() {
                tracing::warn!("the taskbar hook could not be removed");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_from_a_crashed_run_wins() {
        assert_eq!((original(Some("0"), 1), original(Some(" 1\r\n"), 0)), (0, 1));
    }

    #[test]
    fn otherwise_the_setting_as_it_is_now() {
        assert_eq!((original(None, 1), original(Some("what"), 1)), (1, 1));
    }

    #[test]
    fn the_note_goes_only_when_the_setting_is_back() {
        assert!(is_back(true, 0, 0) && is_back(true, 1, 1));
        assert!(is_back(true, 2, 0), "only the auto-hide part is ours");
        assert!(!is_back(true, 1, 0), "Windows did not take it");
        assert!(!is_back(false, 0, 0), "without a taskbar nobody was there to take it");
    }

    #[test]
    fn a_taskbar_counts_as_hidden_only_when_it_is_down() {
        let screen = RECT { left: 1920, top: 0, right: 3840, bottom: 1080 };
        let bar = |left, top| RECT { left, top, right: left + 1920, bottom: top + 48 };
        assert!(hidden_on(&bar(1920, 1078), &screen));
        assert!(!hidden_on(&bar(1920, 1050), &screen), "still sliding");
        assert!(!hidden_on(&bar(0, 1078), &screen), "on another monitor");
    }
}
