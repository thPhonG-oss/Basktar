//! Starting apps.
use crate::{app::Event, platform::window::Sender};
use windows::{
    Win32::{System::Com::*, UI::Shell::*, UI::WindowsAndMessaging::SW_SHOWNORMAL},
    core::*,
};

/// Starts the app at `path` and reports with `Event::Launched`. Has its own thread, because the shell may take long.
pub fn start(key: usize, path: String, to: Sender) {
    let work = move || {
        // SAFETY: paired with CoUninitialize. Shell extensions may need COM.
        let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };
        let error = open(&path).err().map(|e| e.message());
        to.send(Event::Launched { key, error });
        if com.is_ok() {
            // SAFETY: see above.
            unsafe { CoUninitialize() };
        }
    };
    if let Err(e) = std::thread::Builder::new().name("launch".into()).spawn(work) {
        to.send(Event::Launched { key, error: Some(e.to_string()) });
    }
}

fn open(path: &str) -> Result<()> {
    let file = HSTRING::from(path);
    // Not our own folder, which would otherwise be locked for as long as the app runs.
    let folder = HSTRING::from(std::env::var("USERPROFILE").unwrap_or_default());
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        // Finish on this thread, and leave messages to us.
        fMask: SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
        lpFile: PCWSTR(file.as_ptr()),
        lpDirectory: PCWSTR(folder.as_ptr()),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    // SAFETY: both strings outlive the call.
    unsafe { ShellExecuteExW(&mut info) }
}
