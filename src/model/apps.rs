//! Which apps are on the bar, which of their windows are open, and what a click on a key means.
use crate::{config::Pin, model::menu::WindowState};
use std::collections::HashSet;

/// Another app's window. Only a number: the window may be gone at any moment.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct WindowId(pub isize);

/// An open window a person could switch to.
#[derive(Clone, Debug, PartialEq)]
pub struct Window {
    pub id: WindowId,
    /// What its app is known by, best first: an application ID if there is one, and the program file last.
    pub ids: Vec<String>,
    /// Name and launch path, for a key of its own if the app is not pinned.
    pub name: String,
    pub path: String,
    pub minimized: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    /// Also sent again when a window we know has changed what it is known by.
    Opened(Window),
    Closed(WindowId),
    Front(Option<WindowId>),
    Minimized(WindowId, bool),
}

/// What the light says about an app.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Light {
    Off,
    Running,
    /// Running, with every window minimized.
    Minimized,
    Active,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Launch,
    /// Bring forward, and restore if minimized.
    Raise(WindowId),
    Minimize(WindowId),
    /// Several windows are open: let the person choose.
    List,
}

/// Tells keys apart. Two apps can share a program file, such as a browser and a web app installed from it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyId(usize);

impl KeyId {
    /// The key that opens the launcher. It is on the bar, but no app.
    pub const SEARCH: Self = Self(usize::MAX);

    pub fn number(self) -> i32 {
        self.0 as i32
    }
}

/// What one key stands for.
#[derive(Clone, Debug, PartialEq)]
pub struct Key {
    pub id: KeyId,
    pub pin: Pin,
}

/// What a screen reader says for a key.
pub fn say(name: &str, light: Light, windows: usize) -> String {
    let state = match light {
        Light::Off => return name.to_owned(),
        Light::Running => "running",
        Light::Minimized => "minimized",
        Light::Active => "in front",
    };
    if windows > 1 { format!("{name}, {state}, {windows} windows") } else { format!("{name}, {state}") }
}

struct App {
    key: Key,
    pinned: bool,
    /// Lower case.
    ids: Vec<String>,
    /// Last used first.
    windows: Vec<WindowId>,
}

/// The keys of the bar in order, and the windows behind each.
pub struct Apps {
    list: Vec<App>,
    front: Option<WindowId>,
    minimized: HashSet<WindowId>,
    /// For the next key.
    next: usize,
}

const APPS_FOLDER: &str = r"shell:appsfolder\";

/// The identities that count for grouping, in lower case.
///
/// Packaged apps and installed web apps are known by their ID alone. A web app runs in its browser's program, so its
/// path would put it on the browser's key.
fn grouping(ids: &[String]) -> Vec<String> {
    let ids: Vec<_> = ids.iter().map(|i| i.to_lowercase()).collect();
    match ids.first() {
        Some(first) if first.contains('!') || first.contains("_crx_") => vec![first.clone()],
        _ => ids,
    }
}

impl App {
    fn is_empty(&self) -> bool {
        !self.pinned && self.windows.is_empty()
    }

    fn is(&self, ids: &[String]) -> bool {
        ids.iter().any(|i| self.ids.contains(i))
    }
}

impl Apps {
    /// `targets` holds, for each pin, the program file behind an application ID, where there is one.
    pub fn new(pins: &[Pin], targets: &[Option<String>]) -> Self {
        let app = |(i, pin): (usize, &Pin)| {
            let path = pin.path.to_lowercase();
            let own = path.strip_prefix(APPS_FOLDER).unwrap_or(&path).to_owned();
            let target = targets.get(i).cloned().flatten().map(|t| t.to_lowercase());
            App {
                key: Key { id: KeyId(i), pin: pin.clone() },
                pinned: true,
                ids: [Some(own), target].into_iter().flatten().collect(),
                windows: vec![],
            }
        };
        Self {
            list: pins.iter().enumerate().map(app).collect(),
            front: None,
            minimized: HashSet::new(),
            next: pins.len(),
        }
    }

    /// Returns whether a key came or went.
    pub fn on(&mut self, c: Change) -> bool {
        match c {
            Change::Opened(w) => {
                if w.minimized {
                    self.minimized.insert(w.id)
                } else {
                    self.minimized.remove(&w.id)
                };
                let ids = grouping(&w.ids);
                let old = self.app_of(w.id);
                if old.is_some_and(|a| self.list[a].is(&ids)) {
                    return false;
                }
                self.remove(w.id);
                match self.list.iter_mut().find(|a| a.is(&ids)) {
                    Some(a) => {
                        a.windows.push(w.id);
                        false
                    }
                    None => {
                        let pin = Pin { name: w.name, path: w.path };
                        let key = Key { id: KeyId(self.next), pin };
                        self.next += 1;
                        self.list.push(App { key, pinned: false, ids, windows: vec![w.id] });
                        true
                    }
                }
            }
            Change::Closed(id) => {
                self.minimized.remove(&id);
                if self.front == Some(id) {
                    self.front = None;
                }
                self.remove(id);
                false
            }
            Change::Front(id) => {
                self.front = id;
                if let Some((id, a)) = id.and_then(|id| Some((id, self.app_of(id)?))) {
                    let windows = &mut self.list[a].windows;
                    windows.retain(|w| *w != id);
                    windows.insert(0, id);
                }
                false
            }
            Change::Minimized(id, on) => {
                if !on {
                    self.minimized.remove(&id);
                } else if self.app_of(id).is_some() {
                    self.minimized.insert(id);
                }
                false
            }
        }
    }

    /// The pinned apps, then the others, oldest first.
    pub fn keys(&self) -> impl Iterator<Item = &Key> {
        self.list.iter().map(|a| &a.key)
    }

    pub fn position(&self, id: KeyId) -> Option<usize> {
        self.list.iter().position(|a| a.key.id == id)
    }

    /// Whether an app that is not pinned has no window left. Its key waits a moment, because a splash screen closes
    /// before the window it announced opens.
    pub fn has_empty(&self) -> bool {
        self.list.iter().any(App::is_empty)
    }

    /// Takes the empty keys away. Returns whether there were any.
    pub fn sweep(&mut self) -> bool {
        let before = self.list.len();
        self.list.retain(|a| !a.is_empty());
        self.list.len() < before
    }

    /// The key of the app with this identity.
    pub fn find(&self, identity: &str) -> Option<KeyId> {
        let identity = identity.to_lowercase();
        self.list.iter().find(|a| a.ids.contains(&identity)).map(|a| a.key.id)
    }

    pub fn is_pinned(&self, id: KeyId) -> bool {
        self.list.iter().any(|a| a.key.id == id && a.pinned)
    }

    pub fn rename(&mut self, id: KeyId, name: String) {
        if let Some(a) = self.list.iter_mut().find(|a| a.key.id == id) {
            a.key.pin.name = name;
        }
    }

    /// Pins or unpins an app. Returns the pinned apps in their new order.
    pub fn pin(&mut self, id: KeyId, on: bool) -> Vec<Pin> {
        if let Some(i) = self.position(id) {
            let mut app = self.list.remove(i);
            app.pinned = on;
            // Behind the last pin, either way: as the newest pin, or as the nearest of the others.
            let to = self.list.iter().take_while(|a| a.pinned).count();
            self.list.insert(to, app);
        }
        self.list.iter().filter(|a| a.pinned).map(|a| a.key.pin.clone()).collect()
    }

    /// The windows of one app, last used first.
    pub fn windows_of(&self, id: KeyId) -> Vec<(WindowId, WindowState)> {
        let Some(a) = self.list.iter().find(|a| a.key.id == id) else { return vec![] };
        let state = |w: &WindowId| match (self.minimized.contains(w), self.front == Some(*w)) {
            (true, _) => WindowState::Minimized,
            (_, true) => WindowState::Front,
            _ => WindowState::Open,
        };
        a.windows.iter().map(|w| (*w, state(w))).collect()
    }

    /// Every window on a key.
    pub fn windows(&self) -> impl Iterator<Item = WindowId> + '_ {
        self.list.iter().flat_map(|a| a.windows.iter().copied())
    }

    pub fn light(&self, key: usize) -> Light {
        match self.list.get(key) {
            None => Light::Off,
            Some(a) if a.windows.is_empty() => Light::Off,
            Some(a) if self.in_front(a).is_some() => Light::Active,
            Some(a) if a.windows.iter().all(|w| self.minimized.contains(w)) => Light::Minimized,
            Some(_) => Light::Running,
        }
    }

    pub fn click(&self, key: usize) -> Action {
        let Some(a) = self.list.get(key) else { return Action::Launch };
        match (self.in_front(a), a.windows.as_slice()) {
            (_, []) => Action::Launch,
            (Some(only), [_]) => Action::Minimize(only),
            (None, [only]) => Action::Raise(*only),
            (_, [_, _, ..]) => Action::List,
        }
    }

    pub fn key_of(&self, id: WindowId) -> Option<usize> {
        self.app_of(id)
    }

    fn in_front(&self, a: &App) -> Option<WindowId> {
        self.front.filter(|f| a.windows.contains(f) && !self.minimized.contains(f))
    }

    fn app_of(&self, id: WindowId) -> Option<usize> {
        self.list.iter().position(|a| a.windows.contains(&id))
    }

    fn remove(&mut self, id: WindowId) {
        for a in &mut self.list {
            a.windows.retain(|w| *w != id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXPLORER: &str = r"C:\Windows\explorer.exe";
    const FIREFOX: &str = r"C:\Program Files\Mozilla Firefox\firefox.exe";
    const EDGE: &str = r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe";
    const TERMINAL: &str = "Microsoft.WindowsTerminal_8wekyb3d8bbwe!App";

    fn pin(name: &str, path: &str) -> Pin {
        Pin { name: name.into(), path: path.into() }
    }

    /// Keys: 0 File Explorer, 1 Firefox, 2 Edge, 3 Terminal.
    fn bar() -> Apps {
        let pins = [
            pin("File Explorer", EXPLORER),
            pin("Firefox", FIREFOX),
            pin("Edge", r"shell:AppsFolder\MSEdge"),
            pin("Terminal", &format!(r"shell:AppsFolder\{TERMINAL}")),
        ];
        Apps::new(&pins, &[None, None, Some(EDGE.into()), None])
    }

    fn window(id: isize, ids: &[&str]) -> Window {
        Window {
            id: WindowId(id),
            ids: ids.iter().map(|s| s.to_string()).collect(),
            name: format!("App {id}"),
            path: ids.last().unwrap().to_string(),
            minimized: false,
        }
    }

    fn open(a: &mut Apps, id: isize, ids: &[&str]) -> bool {
        a.on(Change::Opened(window(id, ids)))
    }

    fn front(a: &mut Apps, id: isize) {
        assert!(!a.on(Change::Front(Some(WindowId(id)))));
    }

    fn names(a: &Apps) -> Vec<String> {
        a.keys().map(|k| k.pin.name.clone()).collect()
    }

    const PINNED: [&str; 4] = ["File Explorer", "Firefox", "Edge", "Terminal"];

    #[test]
    fn a_pinned_exe_matches_by_path_when_the_window_has_another_id() {
        let mut a = bar();
        assert!(!open(&mut a, 1, &["308046B0AF4A39CB", FIREFOX]));
        assert_eq!((a.light(1), names(&a)), (Light::Running, PINNED.map(String::from).to_vec()));
    }

    #[test]
    fn a_packaged_pin_matches_by_id_without_regard_to_case() {
        let mut a = bar();
        open(&mut a, 1, &[&TERMINAL.to_uppercase(), r"C:\Program Files\WindowsApps\x\WindowsTerminal.exe"]);
        assert_eq!(a.light(3), Light::Running);
    }

    #[test]
    fn a_desktop_app_pinned_by_id_matches_by_the_exe_behind_it() {
        let mut a = bar();
        open(&mut a, 1, &["MSEdge.UserData.Profile1", EDGE]);
        assert_eq!(a.light(2), Light::Running);
    }

    #[test]
    fn an_installed_web_app_does_not_join_its_browser() {
        let mut a = bar();
        assert!(open(&mut a, 1, &["Chrome._crx_abcdef", EDGE]));
        assert_eq!((a.light(2), a.light(4)), (Light::Off, Light::Running));
    }

    #[test]
    fn unknown_apps_follow_the_pins_in_the_order_they_opened() {
        let mut a = bar();
        assert!(open(&mut a, 1, &[r"C:\b.exe"]) && open(&mut a, 2, &[r"C:\a.exe"]));
        assert!(!open(&mut a, 3, &[r"C:\B.exe"]), "a second window is not a second key");
        assert_eq!(names(&a)[4..], ["App 1", "App 2"]);
    }

    #[test]
    fn the_last_window_takes_an_unpinned_key_with_it() {
        let mut a = bar();
        open(&mut a, 1, &[r"C:\b.exe"]);
        open(&mut a, 2, &[r"C:\b.exe"]);
        a.on(Change::Closed(WindowId(1)));
        assert!(!a.has_empty() && !a.sweep());
        a.on(Change::Closed(WindowId(2)));
        assert!(a.has_empty() && a.sweep() && !a.has_empty());
        assert_eq!(names(&a), PINNED);
    }

    #[test]
    fn a_splash_screen_keeps_the_place_for_the_window_after_it() {
        let mut a = bar();
        open(&mut a, 1, &[r"C:\slow.exe"]);
        open(&mut a, 2, &[r"C:\other.exe"]);
        assert!(!a.on(Change::Closed(WindowId(1))), "the key waits a moment");
        assert_eq!((a.light(4), a.click(4)), (Light::Off, Action::Launch));
        assert!(!open(&mut a, 3, &[r"C:\slow.exe"]));
        assert!(!a.sweep());
        assert_eq!((names(&a)[4..].to_vec(), a.light(4)), (vec!["App 1".into(), "App 2".into()], Light::Running));
    }

    #[test]
    fn keys_that_share_a_program_stay_apart() {
        let mut a = bar();
        open(&mut a, 1, &[EDGE]);
        open(&mut a, 2, &["Chrome._crx_a", EDGE]);
        open(&mut a, 3, &["Chrome._crx_b", EDGE]);
        let of = |a: &Apps, w| a.keys().nth(a.key_of(WindowId(w)).unwrap()).unwrap().id;
        let (browser, first, second) = (of(&a, 1), of(&a, 2), of(&a, 3));
        assert!(browser != first && first != second);
        for (id, w) in [(browser, 1), (first, 2), (second, 3)] {
            assert_eq!(a.click(a.position(id).unwrap()), Action::Raise(WindowId(w)));
        }
        // An id stays with its app when others leave.
        a.on(Change::Closed(WindowId(2)));
        a.sweep();
        assert_eq!((a.position(first), a.position(second)), (None, Some(4)));
    }

    #[test]
    fn a_pinned_key_stays_and_goes_dark() {
        let mut a = bar();
        open(&mut a, 1, &[EXPLORER]);
        assert!(!a.on(Change::Closed(WindowId(1))));
        assert_eq!((a.light(0), names(&a)), (Light::Off, PINNED.map(String::from).to_vec()));
    }

    #[test]
    fn light_tells_minimized_and_active_apart() {
        let mut a = bar();
        open(&mut a, 1, &[EXPLORER]);
        open(&mut a, 2, &[EXPLORER]);
        a.on(Change::Minimized(WindowId(1), true));
        assert_eq!(a.light(0), Light::Running, "one is still showing");
        a.on(Change::Minimized(WindowId(2), true));
        assert_eq!(a.light(0), Light::Minimized);
        a.on(Change::Minimized(WindowId(1), false));
        front(&mut a, 1);
        assert_eq!(a.light(0), Light::Active);
    }

    #[test]
    fn nothing_is_active_when_the_front_belongs_to_no_app() {
        let mut a = bar();
        open(&mut a, 1, &[EXPLORER]);
        front(&mut a, 1);
        front(&mut a, 99);
        assert_eq!(a.light(0), Light::Running);
        front(&mut a, 1);
        a.on(Change::Front(None));
        assert_eq!(a.light(0), Light::Running);
    }

    #[test]
    fn a_click_launches_raises_restores_and_minimizes() {
        let mut a = bar();
        assert_eq!(a.click(0), Action::Launch);
        open(&mut a, 1, &[EXPLORER]);
        assert_eq!(a.click(0), Action::Raise(WindowId(1)));
        front(&mut a, 1);
        assert_eq!(a.click(0), Action::Minimize(WindowId(1)));
        a.on(Change::Minimized(WindowId(1), true));
        assert_eq!(a.click(0), Action::Raise(WindowId(1)), "minimized, though Windows named no new front yet");
    }

    #[test]
    fn with_several_windows_a_click_lets_the_person_choose() {
        let mut a = bar();
        open(&mut a, 1, &[EXPLORER]);
        open(&mut a, 2, &[EXPLORER]);
        assert_eq!(a.click(0), Action::List);
        front(&mut a, 2);
        assert_eq!(a.click(0), Action::List);
        a.on(Change::Closed(WindowId(1)));
        assert_eq!(a.click(0), Action::Minimize(WindowId(2)));
    }

    #[test]
    fn repeated_and_unknown_news_changes_nothing() {
        let mut a = bar();
        open(&mut a, 1, &[r"C:\b.exe"]);
        assert!(!open(&mut a, 1, &[r"C:\b.exe"]));
        assert!(!a.on(Change::Closed(WindowId(9))) && !a.on(Change::Minimized(WindowId(9), true)));
        a.on(Change::Closed(WindowId(1)));
        assert!(a.sweep(), "it was counted once");
    }

    #[test]
    fn a_window_that_changes_its_id_moves_to_the_right_app() {
        // Some apps show a window first and name themselves later.
        let mut a = bar();
        assert!(open(&mut a, 1, &[r"C:\host.exe"]));
        open(&mut a, 1, &[TERMINAL, r"C:\host.exe"]);
        assert!(a.sweep());
        assert_eq!((names(&a), a.light(3)), (PINNED.map(String::from).to_vec(), Light::Running));
    }

    #[test]
    fn pinning_puts_a_key_after_the_other_pins() {
        let mut a = bar();
        open(&mut a, 1, &[r"C:\x.exe"]);
        open(&mut a, 2, &[r"C:\y.exe"]);
        let y = a.keys().nth(5).unwrap().id;
        assert_eq!(a.pin(y, true).iter().map(|p| p.name.as_str()).collect::<Vec<_>>()[3..], ["Terminal", "App 2"]);
        assert_eq!((names(&a)[4..].to_vec(), a.position(y)), (vec!["App 2".to_string(), "App 1".into()], Some(4)));
        a.on(Change::Closed(WindowId(2)));
        assert!(!a.sweep(), "a pinned key stays");
    }

    #[test]
    fn unpinning_moves_a_running_app_behind_the_pins_and_drops_a_closed_one() {
        let mut a = bar();
        open(&mut a, 1, &[EXPLORER]);
        let (files, firefox) = (a.keys().next().unwrap().id, a.keys().nth(1).unwrap().id);
        assert_eq!(a.pin(files, false).len(), 3);
        assert_eq!((names(&a).last().unwrap().as_str(), a.light(3)), ("File Explorer", Light::Running));
        a.pin(firefox, false);
        assert!(a.sweep());
        assert_eq!(names(&a), ["Edge", "Terminal", "File Explorer"]);
    }

    #[test]
    fn windows_of_a_key_come_last_used_first() {
        let mut a = bar();
        for id in 1..=3 {
            open(&mut a, id, &[EXPLORER]);
        }
        front(&mut a, 2);
        a.on(Change::Minimized(WindowId(3), true));
        let id = a.keys().next().unwrap().id;
        use crate::model::menu::WindowState::*;
        assert_eq!(a.windows_of(id), [(WindowId(2), Front), (WindowId(1), Open), (WindowId(3), Minimized)]);
    }

    #[test]
    fn apps_are_found_by_what_they_are_known_by() {
        let mut a = bar();
        open(&mut a, 1, &["308046B0AF4A39CB", r"C:\Other\firefox.exe"]);
        assert_eq!(a.find("308046b0af4a39cb"), a.keys().nth(4).map(|k| k.id));
        assert_eq!(a.find(&TERMINAL.to_uppercase()), a.keys().nth(3).map(|k| k.id));
        assert_eq!(a.find("nobody"), None);
        assert!(a.keys().all(|k| k.id != KeyId::SEARCH));
    }

    #[test]
    fn keys_say_what_they_show() {
        assert_eq!(say("Firefox", Light::Off, 0), "Firefox");
        assert_eq!(say("Firefox", Light::Active, 1), "Firefox, in front");
        assert_eq!(say("Firefox", Light::Minimized, 3), "Firefox, minimized, 3 windows");
    }

    #[test]
    fn keys_past_the_end_are_harmless() {
        assert_eq!((bar().light(50), bar().click(50)), (Light::Off, Action::Launch));
    }
}
