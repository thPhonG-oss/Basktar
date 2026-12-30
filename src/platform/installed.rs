//! The apps that Windows shows in Start.
use crate::{app::Event, model::search::Entry, platform::window::Sender};
use std::{fs, io, path::PathBuf, thread::JoinHandle};
use windows::{
    Win32::{Storage::EnhancedStorage::*, System::Com::*, UI::Shell::*},
    core::*,
};

/// Sends the installed apps as `Event::Installed`: at once as they were last time, and again if that has changed.
/// Asking Windows takes over half a second. Returns the worker, so that a second one need not start meanwhile.
pub fn load(file: PathBuf, to: Sender) -> Option<JoinHandle<()>> {
    let work = move || {
        let old = fs::read_to_string(&file).map(|t| parse(&t)).unwrap_or_default();
        if !old.is_empty() {
            to.send(Event::Installed(old.clone()));
        }
        // SAFETY: paired with CoUninitialize; every shell object is dropped before that.
        let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        match ask() {
            Ok(new) if new == old || new.is_empty() => {}
            Ok(new) => {
                if let Err(e) = save(&file, &new) {
                    tracing::warn!("the list of apps was not kept: {e}");
                }
                to.send(Event::Installed(new));
            }
            Err(e) => tracing::error!("no list of installed apps: {e}"),
        }
        if com.is_ok() {
            // SAFETY: see above.
            unsafe { CoUninitialize() };
        }
    };
    let started = std::thread::Builder::new().name("installed".into()).spawn(work);
    started.inspect_err(|e| tracing::error!("no list of installed apps: {e}")).ok()
}

/// One app per line, with tabs between: its ID, its name, and its program file or nothing.
fn parse(text: &str) -> Vec<Entry> {
    let entry = |line: &str| {
        let mut parts = line.split('\t');
        let (id, name) = (parts.next()?.to_owned(), parts.next()?.to_owned());
        Some(Entry { id, name, target: parts.next().filter(|t| !t.is_empty()).map(str::to_owned) })
    };
    text.lines().filter_map(entry).collect()
}

fn save(file: &PathBuf, apps: &[Entry]) -> io::Result<()> {
    let clean = |s: &str| s.replace(['\t', '\r', '\n'], " ");
    let target = |a: &Entry| clean(a.target.as_deref().unwrap_or_default());
    let line = |a: &Entry| format!("{}\t{}\t{}\n", clean(&a.id), clean(&a.name), target(a));
    let text: String = apps.iter().map(line).collect();
    let next = file.with_extension("tmp");
    fs::write(&next, text)?;
    fs::rename(next, file)
}

/// The program file behind an entry, and whether it is started with arguments.
fn target(item: &IShellItem) -> Option<(String, bool)> {
    let item: IShellItem2 = item.cast().ok()?;
    let read = |key| {
        // SAFETY: COM is ready on this thread. The string is ours, and is freed once.
        unsafe {
            let raw = item.GetString(key).ok()?;
            let text = raw.to_string().ok();
            CoTaskMemFree(Some(raw.0.cast()));
            text.filter(|t| !t.is_empty())
        }
    };
    Some((read(&PKEY_Link_TargetParsingPath)?, read(&PKEY_Link_Arguments).is_some()))
}

/// Whether a shortcut was left behind by a program that is no longer here. Only asks for files on a drive: a network
/// may take long to answer.
fn is_gone(target: &str) -> bool {
    let on_drive = matches!(target.as_bytes(), [d, b':', b'\\', ..] if d.is_ascii_alphabetic());
    on_drive && fs::metadata(target).is_err_and(|e| e.kind() == io::ErrorKind::NotFound)
}

fn ask() -> Result<Vec<Entry>> {
    let mut apps = vec![];
    // SAFETY: COM is ready on this thread; each string is ours and is freed once.
    unsafe {
        let text = |item: &IShellItem, kind: SIGDN| -> Option<String> {
            let raw = item.GetDisplayName(kind).ok()?;
            let text = raw.to_string().ok();
            CoTaskMemFree(Some(raw.0.cast()));
            text
        };
        let folder: IShellItem = SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None)?;
        let all: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems)?;
        loop {
            let (mut items, mut n) = ([const { None }; 32], 0);
            // Fewer than asked for at the end is not an error. A real one must not pass for a short list.
            all.Next(&mut items, Some(&mut n))?;
            if n == 0 {
                break;
            }
            for item in items.iter().flatten() {
                let (Some(id), Some(name)) = (text(item, SIGDN_PARENTRELATIVEPARSING), text(item, SIGDN_NORMALDISPLAY))
                else {
                    continue;
                };
                // Links to web pages are in the same folder.
                if id.starts_with("http") || name.trim().is_empty() {
                    continue;
                }
                let target = target(item);
                if target.as_ref().is_some_and(|(file, _)| is_gone(file)) {
                    continue;
                }
                let target = target.filter(|(_, arguments)| !arguments).map(|(file, _)| file);
                apps.push(Entry { id, name, target });
            }
        }
    }
    apps.sort_by_cached_key(|a| (a.name.to_lowercase(), a.id.clone()));
    Ok(apps)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_reads_back_the_same() {
        let file = std::env::temp_dir().join(format!("frame-apps-{}.tsv", std::process::id()));
        let app = |id: &str, name: &str| Entry { id: id.into(), name: name.into(), target: None };
        let with = |a: Entry| Entry { target: Some(r"C:\x y.exe".into()), ..a };
        let apps = [app("A!B", "Ghi chú"), with(app(r"{1AC1}\x y.exe", "X\tY"))];
        save(&file, &apps).unwrap();
        let back = parse(&fs::read_to_string(&file).unwrap());
        assert_eq!(back, [app("A!B", "Ghi chú"), with(app(r"{1AC1}\x y.exe", "X Y"))]);
        fs::remove_file(file).unwrap();
    }

    #[test]
    fn only_a_missing_file_on_a_drive_is_gone() {
        assert!(is_gone(r"C:\nowhere\gone.exe"));
        let here = std::env::current_exe().unwrap();
        for there in [here.to_str().unwrap(), r"\\server\share\app.exe", "::{5399E694-6CE5}", "app.exe", ""] {
            assert!(!is_gone(there), "{there}");
        }
    }

    #[test]
    fn a_damaged_list_loses_only_the_damaged_lines() {
        assert_eq!(parse("A\tB\nnonsense\n\nC\tD").len(), 2);
    }
}
