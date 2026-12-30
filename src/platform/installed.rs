//! The apps that Windows shows in Start.
use crate::{app::Event, model::search::Entry, platform::window::Sender};
use std::{fs, io, path::PathBuf};
use windows::{
    Win32::{System::Com::*, UI::Shell::*},
    core::*,
};

/// Sends the installed apps as `Event::Installed`: at once as they were last time, and again if that has changed.
/// Asking Windows takes over half a second.
pub fn load(file: PathBuf, to: Sender) {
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
    if let Err(e) = std::thread::Builder::new().name("installed".into()).spawn(work) {
        tracing::error!("no list of installed apps: {e}");
    }
}

/// One app per line: its ID, a tab, its name.
fn parse(text: &str) -> Vec<Entry> {
    let entry = |line: &str| line.split_once('\t').map(|(id, name)| Entry { id: id.into(), name: name.into() });
    text.lines().filter_map(entry).collect()
}

fn save(file: &PathBuf, apps: &[Entry]) -> io::Result<()> {
    let clean = |s: &str| s.replace(['\t', '\r', '\n'], " ");
    let text: String = apps.iter().map(|a| format!("{}\t{}\n", clean(&a.id), clean(&a.name))).collect();
    let next = file.with_extension("tmp");
    fs::write(&next, text)?;
    fs::rename(next, file)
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
            // Reports "fewer than asked" at the end, which is not an error.
            let _ = all.Next(&mut items, Some(&mut n));
            if n == 0 {
                break;
            }
            for item in items.iter().flatten() {
                let (Some(id), Some(name)) = (text(item, SIGDN_PARENTRELATIVEPARSING), text(item, SIGDN_NORMALDISPLAY))
                else {
                    continue;
                };
                // Links to web pages are in the same folder.
                if !id.starts_with("http") && !name.trim().is_empty() {
                    apps.push(Entry { id, name });
                }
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
        let app = |id: &str, name: &str| Entry { id: id.into(), name: name.into() };
        let apps = [app("A!B", "Ghi chú"), app(r"C:\x y.exe", "X\tY")];
        save(&file, &apps).unwrap();
        let back = parse(&fs::read_to_string(&file).unwrap());
        assert_eq!(back, [app("A!B", "Ghi chú"), app(r"C:\x y.exe", "X Y")]);
        fs::remove_file(file).unwrap();
    }

    #[test]
    fn a_damaged_list_loses_only_the_damaged_lines() {
        assert_eq!(parse("A\tB\nnonsense\n\nC\tD").len(), 2);
    }
}
