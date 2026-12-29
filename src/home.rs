//! Where Frame keeps its files, and its log.
use std::{
    ffi::OsString,
    fs::{self, File, OpenOptions},
    io,
    path::{Path, PathBuf},
    sync::Mutex,
};

const LOG_LIMIT: u64 = 1024 * 1024;

/// `config` holds what a person may edit, `data` what Frame can rebuild.
#[derive(Clone, Debug, PartialEq)]
pub struct Home {
    pub config: PathBuf,
    pub data: PathBuf,
}

impl Home {
    pub fn find() -> io::Result<Self> {
        let var = |name| std::env::var_os(name);
        let home = Self::pick(var("FRAME_HOME"), var("APPDATA"), var("LOCALAPPDATA"))
            .ok_or_else(|| io::Error::other("APPDATA or LOCALAPPDATA is not set"))?;
        fs::create_dir_all(&home.config)?;
        fs::create_dir_all(&home.data)?;
        Ok(home)
    }

    /// Exists while Frame has changed the Windows taskbar's setting, and holds what it was.
    pub fn taskbar_note(&self) -> PathBuf {
        self.data.join("taskbar.txt")
    }

    fn pick(own: Option<OsString>, roaming: Option<OsString>, local: Option<OsString>) -> Option<Self> {
        match own.filter(|v| !v.is_empty()) {
            Some(dir) => Some(Self { config: dir.clone().into(), data: dir.into() }),
            None => Some(Self { config: Path::new(&roaming?).join("Frame"), data: Path::new(&local?).join("Frame") }),
        }
    }
}

/// Moves a large log aside so it never grows without limit. Keeps one old file.
fn open_log(dir: &Path) -> io::Result<File> {
    let log = dir.join("frame.log");
    if fs::metadata(&log).is_ok_and(|m| m.len() > LOG_LIMIT) {
        fs::rename(&log, dir.join("frame.old.log"))?;
    }
    OpenOptions::new().create(true).append(true).open(log)
}

pub fn start_log(home: &Home) -> io::Result<()> {
    let file = open_log(&home.data)?;
    // FRAME_LOG=debug also logs what changes all the time, such as the clock.
    let level = std::env::var("FRAME_LOG").ok().and_then(|l| l.parse().ok()).unwrap_or(tracing::Level::INFO);
    tracing_subscriber::fmt()
        .with_writer(Mutex::new(file))
        .with_ansi(false)
        .with_max_level(level)
        .with_target(false)
        .init();
    // Release builds abort on a panic, so this is the only trace one leaves.
    std::panic::set_hook(Box::new(|info| tracing::error!("panic: {info}")));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_home_wins_and_holds_everything() {
        let h = Home::pick(Some("X:/f".into()), Some("R".into()), Some("L".into())).unwrap();
        assert_eq!((h.config, h.data), ("X:/f".into(), "X:/f".into()));
    }

    #[test]
    fn otherwise_settings_roam_and_the_rest_stays_local() {
        let h = Home::pick(None, Some("R".into()), Some("L".into())).unwrap();
        assert_eq!((h.config, h.data), (Path::new("R").join("Frame"), Path::new("L").join("Frame")));
    }

    #[test]
    fn a_large_log_is_moved_aside() {
        let dir = std::env::temp_dir().join(format!("frame-log-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("frame.log"), vec![b'x'; LOG_LIMIT as usize + 1]).unwrap();
        drop(open_log(&dir).unwrap());
        assert_eq!(fs::metadata(dir.join("frame.log")).unwrap().len(), 0);
        assert_eq!(fs::metadata(dir.join("frame.old.log")).unwrap().len(), LOG_LIMIT + 1);
        fs::remove_dir_all(dir).unwrap();
    }
}
