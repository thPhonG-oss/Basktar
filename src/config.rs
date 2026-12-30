//! The settings file. A person may edit it, so a mistake in it must never cost them their work.
use serde::{Deserialize, Serialize};
use std::{fs, io, path::Path};
use toml_edit::{Array, ArrayOfTables, DocumentMut, InlineTable, Item, RawString, Table, Value, value};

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
    /// A bar on each monitor. The one above has the main bar.
    pub every_monitor: bool,
    pub scene: SceneChoice,
    pub size: SizeChoice,
    /// Absent until the person has answered.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hide_windows_taskbar: Option<bool>,
    /// Whether Alt + Space opens the launcher. Absent until the person has answered.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alt_space: Option<bool>,
    pub pinned: Vec<Pin>,
}

impl Default for Config {
    fn default() -> Self {
        let pin = |name: &str, path: &str| Pin { name: name.into(), path: path.into() };
        Self {
            monitor: "primary".into(),
            every_monitor: true,
            scene: SceneChoice::Auto,
            size: SizeChoice::Auto,
            hide_windows_taskbar: None,
            alt_space: None,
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

pub fn save(dir: &Path, c: &Config) -> io::Result<()> {
    replace(dir, &toml::to_string(c).map_err(io::Error::other)?)
}

/// Writes beside the old file and swaps, so a crash cannot leave half a file.
fn replace(dir: &Path, text: &str) -> io::Result<()> {
    let next = dir.join("config.toml.tmp");
    fs::write(&next, text)?;
    fs::rename(next, dir.join(FILE))
}

/// Adds an answer that `c` holds by now, under its name in the file. A file that a person wrote keeps everything else
/// as it is.
pub fn save_answer(dir: &Path, c: &Config, name: &str, answer: bool) -> io::Result<()> {
    match fs::read_to_string(dir.join(FILE)) {
        Ok(text) => {
            // The first line, because further down it could end up inside a pin.
            let rest = text.trim_start_matches('\u{feff}');
            replace(dir, &format!("{name} = {answer}\n{rest}"))
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => save(dir, c),
        Err(e) => Err(e),
    }
}

/// Adds one app to the pinned ones in the file, or takes it out. Everything else stays as it is: comments, order, and
/// what the person has changed since we read it.
pub fn change_pin(dir: &Path, pin: &Pin, on: bool) -> io::Result<()> {
    let text = match fs::read_to_string(dir.join(FILE)) {
        Ok(t) => t,
        Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e),
    };
    // A file that we could not use may still hold pins that matter to someone. Do not write what we did not read.
    let now = parse(&text).map_err(io::Error::other)?;
    let mut file: DocumentMut = text.trim_start_matches('\u{feff}').parse().map_err(io::Error::other)?;
    // Without a list the default pins apply. Write them out, so that there is something to change.
    if !file.contains_key("pinned") {
        let list = now.pinned.iter().map(table).collect::<ArrayOfTables>();
        file.insert("pinned", Item::ArrayOfTables(list));
    }
    let same = |path: Option<&str>| path.is_some_and(|p| p.eq_ignore_ascii_case(&pin.path));
    match &mut file["pinned"] {
        Item::ArrayOfTables(list) => {
            if on {
                list.push(table(pin));
            }
            let mut left = String::new();
            loop {
                let at = list.iter().position(|t| same(t.get("path").and_then(Item::as_str)));
                let Some(i) = at.filter(|_| !on) else { break };
                left += comments(list.get(i).and_then(|t| t.decor().prefix()));
                list.remove(i);
                if let Some(next) = list.get_mut(i) {
                    let own = next.decor().prefix().and_then(|p| p.as_str()).unwrap_or_default().to_owned();
                    next.decor_mut().set_prefix(std::mem::take(&mut left) + &own);
                }
            }
            if list.is_empty() {
                // An absent list would bring the default pins back, so an empty one has to be written out.
                file.insert("pinned", value(Array::new()));
            }
            if !left.is_empty() {
                let end = file.trailing().as_str().unwrap_or_default().to_owned();
                file.set_trailing(format!("{end}\n{}", left.trim_start_matches('\n')));
            }
        }
        Item::Value(Value::Array(list)) => {
            let path = |v: &Value| v.as_inline_table().and_then(|t| t.get("path")?.as_str().map(str::to_owned));
            if on {
                let mut t = InlineTable::new();
                t.insert("name", (&pin.name).into());
                t.insert("path", (&pin.path).into());
                list.push(t);
            }
            loop {
                let at = list.iter().position(|v| same(path(v).as_deref()));
                let Some(i) = at.filter(|_| !on) else { break };
                list.remove(i);
            }
        }
        _ => return Err(io::Error::other("pinned is not a list")),
    }
    replace(dir, &file.to_string())
}

fn table(p: &Pin) -> Table {
    let mut t = Table::new();
    t["name"] = value(&p.name);
    t["path"] = value(&p.path);
    t.decor_mut().set_prefix("\n");
    t
}

/// The text in front of a table, if it holds more than empty lines.
fn comments(prefix: Option<&RawString>) -> &str {
    prefix.and_then(RawString::as_str).filter(|p| p.contains('#')).unwrap_or_default()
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
            every_monitor: false,
            scene: SceneChoice::Dune,
            size: SizeChoice::Large,
            hide_windows_taskbar: Some(true),
            alt_space: Some(false),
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
    fn an_answer_leaves_a_hand_written_file_as_it_was() {
        let d = folder("answer");
        let mine = "\u{feff}# my bar\r\nscene = \"tide\" # the green one\r\n\r\n[[pinned]]\r\nname = \"A\"\r\npath = 'C:\\a.exe'\r\n";
        fs::write(d.join("config.toml"), mine).unwrap();
        save_answer(&d, &load(&d).config, "hide_windows_taskbar", true).unwrap();
        save_answer(&d, &load(&d).config, "alt_space", false).unwrap();
        let now = fs::read_to_string(d.join("config.toml")).unwrap();
        assert!(now.ends_with(mine.trim_start_matches('\u{feff}')), "{now}");
        let c = load(&d).config;
        assert_eq!((c.hide_windows_taskbar, c.alt_space), (Some(true), Some(false)));
        assert_eq!((c.scene, c.pinned.len()), (SceneChoice::Tide, 1));
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn an_answer_without_a_file_writes_a_complete_one() {
        let d = folder("fresh");
        let c = Config { hide_windows_taskbar: Some(false), ..Config::default() };
        save_answer(&d, &c, "hide_windows_taskbar", false).unwrap();
        assert_eq!(load(&d).config, c);
        fs::remove_dir_all(d).unwrap();
    }

    fn pin(name: &str, path: &str) -> Pin {
        Pin { name: name.into(), path: path.into() }
    }

    fn read(d: &Path) -> String {
        fs::read_to_string(d.join("config.toml")).unwrap()
    }

    const MINE: &str = r#"# my bar
scene = "tide"   # the green one

# work
[[pinned]] # first
name = "A"
path = 'C:\a.exe'

# play
[[pinned]]
name = "B"
path = 'C:\b.exe'
"#;

    #[test]
    fn pinning_keeps_everything_a_person_wrote() {
        let d = folder("pins");
        fs::write(d.join("config.toml"), MINE).unwrap();
        change_pin(&d, &pin("Sổ", r"C:\c.exe"), true).unwrap();
        assert!(read(&d).starts_with(MINE.trim_end()), "{}", read(&d));
        assert_eq!(load(&d).config.pinned.len(), 3);
        change_pin(&d, &pin("?", r"C:\A.EXE"), false).unwrap();
        let now = read(&d);
        for kept in ["# my bar", "# the green one", "# work", "# play"] {
            assert!(now.contains(kept), "{kept}: {now}");
        }
        assert_eq!(load(&d).config.pinned, [pin("B", r"C:\b.exe"), pin("Sổ", r"C:\c.exe")]);
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn what_a_person_added_meanwhile_stays() {
        let d = folder("meanwhile");
        fs::write(d.join("config.toml"), MINE).unwrap();
        let old = load(&d).config;
        let more = format!("{MINE}\n[[pinned]]\nname = 'By hand'\npath = 'hand'\n");
        fs::write(d.join("config.toml"), more).unwrap();
        change_pin(&d, &old.pinned[0], false).unwrap();
        let names: Vec<_> = load(&d).config.pinned.into_iter().map(|p| p.name).collect();
        assert_eq!(names, ["B", "By hand"]);
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn the_last_pin_can_go_and_stays_gone() {
        let d = folder("nopins");
        fs::write(d.join("config.toml"), "# only one\n[[pinned]]\nname = 'A'\npath = 'a'\n").unwrap();
        change_pin(&d, &pin("A", "a"), false).unwrap();
        assert!(load(&d).config.pinned.is_empty(), "an absent list would mean the default pins");
        assert!(read(&d).contains("# only one"), "{}", read(&d));
        change_pin(&d, &pin("A", "a"), true).unwrap();
        assert_eq!(load(&d).config.pinned, [pin("A", "a")]);
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn pins_written_on_one_line_work_too() {
        let d = folder("inline");
        let text = "size = 'large'\npinned = [\n  # the first\n  { name = 'A', path = 'a' },\n  { name = 'C', path = 'c' },\n]\n";
        fs::write(d.join("config.toml"), text).unwrap();
        change_pin(&d, &pin("B", "b"), true).unwrap();
        change_pin(&d, &pin("C", "c"), false).unwrap();
        let c = load(&d).config;
        assert_eq!((c.pinned, c.size), (vec![pin("A", "a"), pin("B", "b")], SizeChoice::Large));
        assert!(read(&d).contains("# the first"), "{}", read(&d));
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn without_a_list_the_default_pins_are_what_changes() {
        for (name, text) in [("nolist", Some("scene = 'sky'\n")), ("nofile", None)] {
            let d = folder(name);
            if let Some(t) = text {
                fs::write(d.join("config.toml"), t).unwrap();
            }
            let first = Config::default().pinned[0].clone();
            change_pin(&d, &first, false).unwrap();
            assert_eq!(load(&d).config.pinned, Config::default().pinned[1..]);
            fs::remove_dir_all(d).unwrap();
        }
    }

    #[test]
    fn a_file_we_do_not_understand_is_not_touched_by_pinning() {
        for (name, text) in [
            ("syntax", "scene = ".to_owned()),
            ("scene", MINE.replace("tide", "blue")),
            ("field", MINE.replace("scene", "scen")),
        ] {
            let d = folder(name);
            fs::write(d.join("config.toml"), &text).unwrap();
            assert!(change_pin(&d, &pin("X", "x"), true).is_err(), "{name}");
            assert_eq!(read(&d), text);
            fs::remove_dir_all(d).unwrap();
        }
    }

    #[test]
    fn a_missing_file_may_be_saved() {
        let d = folder("missing");
        assert_eq!(load(&d), Loaded { config: Config::default(), problem: None, may_save: true });
        fs::remove_dir_all(d).unwrap();
    }
}
