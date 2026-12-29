//! Starting apps.
use crate::{app::Event, platform::window::Sender};
use windows::{
    Win32::{Foundation::*, System::Com::*, UI::Shell::*, UI::WindowsAndMessaging::SW_SHOWNORMAL},
    core::*,
};

/// How a launch ended.
#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    Started,
    /// The person said no, for example to running as administrator.
    Cancelled,
    Failed(String),
}

fn outcome(r: Result<()>) -> Outcome {
    match r {
        Ok(()) => Outcome::Started,
        Err(e) if e.code() == ERROR_CANCELLED.to_hresult() => Outcome::Cancelled,
        Err(e) => Outcome::Failed(e.message()),
    }
}

/// Starts the app at `path` and reports with `Event::Launched`. Has its own thread, because the shell may take long.
pub fn start(path: String, to: Sender) {
    let again = path.clone();
    let work = move || {
        // SAFETY: paired with CoUninitialize. Shell extensions may need COM.
        let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };
        let outcome = outcome(open(&path));
        to.send(Event::Launched { path, outcome });
        if com.is_ok() {
            // SAFETY: see above.
            unsafe { CoUninitialize() };
        }
    };
    if let Err(e) = std::thread::Builder::new().name("launch".into()).spawn(work) {
        to.send(Event::Launched { path: again, outcome: Outcome::Failed(e.to_string()) });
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saying_no_to_windows_is_not_a_failure() {
        assert_eq!(outcome(Err(ERROR_CANCELLED.into())), Outcome::Cancelled);
        assert_eq!(outcome(Ok(())), Outcome::Started);
        assert!(matches!(outcome(Err(ERROR_FILE_NOT_FOUND.into())), Outcome::Failed(_)));
    }
}
