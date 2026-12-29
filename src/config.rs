//! The settings file. A person may edit it, so a mistake in it must never cost them their work.
use serde::{Deserialize, Serialize};
use std::{fs, io, path::Path};

const FILE: &str = "config.toml";

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SceneChoice {
    /// Follows Windows: Sky when it is light, Ember when it is dark.
    #[default]
    Auto,
    Sky,
    Dune,
    Tide,
    Ember,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SizeChoice {
    /// Follows the height of the monitor.
    #[default]
    Auto,
    Compact,
    Regular,
    Large,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pin {
    pub name: String,
    /// A file, or `shell:AppsFolder\` followed by an application ID.
    pub path: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    /// "primary", or a monitor id as listed in the log.
    pub monitor: String,
    pub scene: SceneChoice,
    pub size: SizeChoice,
    /// Absent until the person has answered.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hide_windows_taskbar: Option<bool>,
    pub pinned: Vec<Pin>,
}

impl Default for Config {
    fn default() -> Self {
        let pin = |name: &str, path: &str| Pin { name: name.into(), path: path.into() };
        Self {
            monitor: "primary".into(),
            scene: SceneChoice::Auto,
            size: SizeChoice::Auto,
            hide_windows_taskbar: None,
            pinned: vec![
                pin("File Explorer", r"C:\Windows\explorer.exe"),
                pin("Microsoft Edge", r"shell:AppsFolder\MSEdge"),
                pin("Terminal", r"shell:AppsFolder\Microsoft.WindowsTerminal_8wekyb3d8bbwe!App"),
                pin("Notepad", r"shell:AppsFolder\Microsoft.WindowsNotepad_8wekyb3d8bbwe!App"),
                pin(
                    "Settings",
                    r"shell:AppsFolder\windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel",
                ),
            ],
        }
    }
}

#[derive(Debug, PartialEq)]
pub struct Loaded {
    pub config: Config,
    /// Why the file could not be used, if so.
    pub problem: Option<String>,
    /// False when saving would overwrite a file we could not read.
    pub may_save: bool,
}

pub fn parse(text: &str) -> Result<Config, String> {
    toml::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| e.to_string())
}

pub fn load(dir: &Path) -> Loaded {
    let fallback = |problem, may_save| Loaded { config: Config::default(), problem, may_save };
    match fs::read_to_string(dir.join(FILE)) {
        Ok(text) => match parse(&text) {
            Ok(config) => Loaded { config, problem: None, may_save: true },
            Err(e) => fallback(Some(e), false),
        },
        Err(e) if e.kind() == io::ErrorKind::NotFound => fallback(None, true),
        Err(e) => fallback(Some(e.to_string()), false),
    }
}

/// Writes beside the old file and swaps, so a crash cannot leave half a file.
pub fn save(dir: &Path, c: &Config) -> io::Result<()> {
    let text = toml::to_string(c).map_err(io::Error::other)?;
    let next = dir.join("config.toml.tmp");
    fs::write(&next, text)?;
    fs::rename(next, dir.join(FILE))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, path::PathBuf};

    fn folder(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("frame-config-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn empty_file_gives_defaults() {
        let c = parse("").unwrap();
        assert_eq!(
            (c.monitor.as_str(), c.scene, c.size, c.hide_windows_taskbar),
            ("primary", SceneChoice::Auto, SizeChoice::Auto, None)
        );
        assert_eq!(
            c.pinned.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(),
            ["File Explorer", "Microsoft Edge", "Terminal", "Notepad", "Settings"]
        );
    }

    #[test]
    fn an_empty_pin_list_is_respected() {
        assert!(parse("pinned = []").unwrap().pinned.is_empty());
    }

    #[test]
    fn a_byte_order_mark_is_ignored() {
        assert_eq!(parse("\u{feff}scene = \"tide\"").unwrap().scene, SceneChoice::Tide);
    }

    #[test]
    fn unknown_scene_is_an_error_that_names_it() {
        assert!(parse("scene = \"blue\"").unwrap_err().contains("blue"));
    }

    #[test]
    fn save_then_load_is_the_same() {
        let d = folder("same");
        let c = Config {
            monitor: r"\\?\DISPLAY#X".into(),
            scene: SceneChoice::Dune,
            size: SizeChoice::Large,
            hide_windows_taskbar: Some(true),
            pinned: vec![Pin { name: "Sổ tay".into(), path: r"C:\a b\n.exe".into() }],
        };
        save(&d, &c).unwrap();
        assert_eq!(load(&d), Loaded { config: c, problem: None, may_save: true });
        assert_eq!(fs::read_dir(&d).unwrap().count(), 1, "no temporary file left behind");
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_broken_file_is_kept() {
        let d = folder("broken");
        fs::write(d.join("config.toml"), "scene = ").unwrap();
        let l = load(&d);
        assert_eq!((l.config, l.problem.is_some(), l.may_save), (Config::default(), true, false));
        assert_eq!(fs::read_to_string(d.join("config.toml")).unwrap(), "scene = ");
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_missing_file_may_be_saved() {
        let d = folder("missing");
        assert_eq!(load(&d), Loaded { config: Config::default(), problem: None, may_save: true });
        fs::remove_dir_all(d).unwrap();
    }
}
