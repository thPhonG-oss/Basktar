//! Which apps are on the bar, which of their windows are open, and what a click on a key means.
use crate::{config::Pin, model::menu::WindowState};
use std::collections::{HashMap, HashSet};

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
    /// Its middle on the desktop. Decides which screen it is on.
    pub middle: (i32, i32),
}

/// A monitor's place on the desktop.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Screen {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Screen {
    /// How far a point is outside, squared. 0 inside.
    fn distance(&self, (x, y): (i32, i32)) -> i64 {
        let out = |v: i32, from: i32, to: i32| i64::from((from - v).max(v - (to - 1)).max(0));
        out(x, self.left, self.right).pow(2) + out(y, self.top, self.bottom).pow(2)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    /// Also sent again when a window we know has changed what it is known by.
    Opened(Window),
    Closed(WindowId),
    Front(Option<WindowId>),
    Minimized(WindowId, bool),
    /// Holds the new middle of the window.
    Moved(WindowId, (i32, i32)),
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
    /// Where its last window was. The key waits there once that is gone.
    last_on: usize,
}

/// The keys of the bar in order, and the windows behind each.
pub struct Apps {
    list: Vec<App>,
    front: Option<WindowId>,
    minimized: HashSet<WindowId>,
    /// Those with a bar, the main one first.
    screens: Vec<Screen>,
    middles: HashMap<WindowId, (i32, i32)>,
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
                last_on: 0,
            }
        };
        Self {
            list: pins.iter().enumerate().map(app).collect(),
            front: None,
            minimized: HashSet::new(),
            screens: vec![],
            middles: HashMap::new(),
            next: pins.len(),
        }
    }

    /// Says where the bars are.
    pub fn set_screens(&mut self, screens: Vec<Screen>) {
        self.screens = screens;
    }

    /// The screen a window is on, or the nearest one that has a bar.
    pub fn screen_of(&self, id: WindowId) -> usize {
        let Some(middle) = self.middles.get(&id) else { return 0 };
        let near = self.screens.iter().enumerate().min_by_key(|(_, s)| s.distance(*middle));
        near.map_or(0, |(i, _)| i)
    }

    /// The screen the person works on.
    pub fn front_screen(&self) -> usize {
        self.front.map_or(0, |f| self.screen_of(f))
    }

    /// Returns whether a key may have come or gone.
    pub fn on(&mut self, c: Change) -> bool {
        match c {
            Change::Opened(w) => {
                if w.minimized {
                    self.minimized.insert(w.id)
                } else {
                    self.minimized.remove(&w.id)
                };
                let moved = self.moved(w.id, w.middle);
                let ids = grouping(&w.ids);
                let old = self.app_of(w.id);
                if old.is_some_and(|a| self.list[a].is(&ids)) {
                    return moved;
                }
                self.remove(w.id);
                match self.list.iter_mut().find(|a| a.is(&ids)) {
                    Some(a) => {
                        a.windows.push(w.id);
                        // On another screen it may be the first.
                        self.screens.len() > 1
                    }
                    None => {
                        let pin = Pin { name: w.name, path: w.path };
                        let key = Key { id: KeyId(self.next), pin };
                        self.next += 1;
                        self.list.push(App { key, pinned: false, ids, windows: vec![w.id], last_on: 0 });
                        true
                    }
                }
            }
            Change::Closed(id) => {
                self.minimized.remove(&id);
                if self.front == Some(id) {
                    self.front = None;
                }
                if let Some(a) = self.app_of(id) {
                    self.list[a].last_on = self.screen_of(id);
                }
                self.remove(id);
                let gone = self.middles.remove(&id).is_some();
                gone && self.screens.len() > 1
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
            Change::Moved(id, middle) => self.app_of(id).is_some() && self.moved(id, middle),
        }
    }

    fn moved(&mut self, id: WindowId, middle: (i32, i32)) -> bool {
        let old = self.screen_of(id);
        self.middles.insert(id, middle).is_some() && old != self.screen_of(id)
    }

    /// The keys of one bar: the pinned apps, and the others that have a window on its screen.
    pub fn keys_on(&self, screen: usize) -> impl Iterator<Item = &Key> {
        let here = move |a: &&App| {
            let empty = a.windows.is_empty() && a.last_on == screen;
            a.pinned || empty || a.windows.iter().any(|w| self.screen_of(*w) == screen)
        };
        self.list.iter().filter(here).map(|a| &a.key)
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
        let app = self.list.iter().find(|a| a.key.id == id);
        app.map(|a| a.windows.iter().map(|w| (*w, self.state(*w))).collect()).unwrap_or_default()
    }

    /// Those that its key means on this screen: the ones there, or all if there are none.
    pub fn windows_on(&self, id: KeyId, screen: usize) -> Vec<(WindowId, WindowState)> {
        let app = self.list.iter().find(|a| a.key.id == id);
        app.map(|a| self.meant(a, screen).into_iter().map(|w| (w, self.state(w))).collect()).unwrap_or_default()
    }

    fn meant(&self, a: &App, screen: usize) -> Vec<WindowId> {
        let here: Vec<WindowId> = a.windows.iter().copied().filter(|w| self.screen_of(*w) == screen).collect();
        if here.is_empty() { a.windows.clone() } else { here }
    }

    fn state(&self, w: WindowId) -> WindowState {
        match (self.minimized.contains(&w), self.front == Some(w)) {
            (true, _) => WindowState::Minimized,
            (_, true) => WindowState::Front,
            _ => WindowState::Open,
        }
    }

    /// Every window on a key.
    pub fn windows(&self) -> impl Iterator<Item = WindowId> + '_ {
        self.list.iter().flat_map(|a| a.windows.iter().copied())
    }

    pub fn is_running(&self, id: KeyId) -> bool {
        self.list.iter().any(|a| a.key.id == id && !a.windows.is_empty())
    }

    /// What the light on this screen's bar says.
    pub fn light(&self, key: usize, screen: usize) -> Light {
        let Some(a) = self.list.get(key).filter(|a| !a.windows.is_empty()) else { return Light::Off };
        if self.in_front(a, screen).is_some() {
            Light::Active
        } else if self.meant(a, screen).iter().all(|w| self.minimized.contains(w)) {
            Light::Minimized
        } else {
            Light::Running
        }
    }

    pub fn click(&self, key: usize, screen: usize) -> Action {
        let Some(a) = self.list.get(key) else { return Action::Launch };
        match (self.in_front(a, screen), self.meant(a, screen).as_slice()) {
            (_, []) => Action::Launch,
            (Some(only), [_]) => Action::Minimize(only),
            (None, [only]) => Action::Raise(*only),
            (_, [_, _, ..]) => Action::List,
        }
    }

    pub fn key_of(&self, id: WindowId) -> Option<usize> {
        self.app_of(id)
    }

    /// The window in front, if it is one of this app's, on this screen.
    fn in_front(&self, a: &App, screen: usize) -> Option<WindowId> {
        let here = |f: &WindowId| a.windows.contains(f) && self.screen_of(*f) == screen;
        self.front.filter(|f| here(f) && !self.minimized.contains(f))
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
            middle: (0, 0),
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
        assert_eq!((a.light(1, 0), names(&a)), (Light::Running, PINNED.map(String::from).to_vec()));
    }

    #[test]
    fn a_packaged_pin_matches_by_id_without_regard_to_case() {
        let mut a = bar();
        open(&mut a, 1, &[&TERMINAL.to_uppercase(), r"C:\Program Files\WindowsApps\x\WindowsTerminal.exe"]);
        assert_eq!(a.light(3, 0), Light::Running);
    }

    #[test]
    fn a_desktop_app_pinned_by_id_matches_by_the_exe_behind_it() {
        let mut a = bar();
        open(&mut a, 1, &["MSEdge.UserData.Profile1", EDGE]);
        assert_eq!(a.light(2, 0), Light::Running);
    }

    #[test]
    fn an_installed_web_app_does_not_join_its_browser() {
        let mut a = bar();
        assert!(open(&mut a, 1, &["Chrome._crx_abcdef", EDGE]));
        assert_eq!((a.light(2, 0), a.light(4, 0)), (Light::Off, Light::Running));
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
        assert_eq!((a.light(4, 0), a.click(4, 0)), (Light::Off, Action::Launch));
        assert!(!open(&mut a, 3, &[r"C:\slow.exe"]));
        assert!(!a.sweep());
        assert_eq!((names(&a)[4..].to_vec(), a.light(4, 0)), (vec!["App 1".into(), "App 2".into()], Light::Running));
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
            assert_eq!(a.click(a.position(id).unwrap(), 0), Action::Raise(WindowId(w)));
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
        assert_eq!((a.light(0, 0), names(&a)), (Light::Off, PINNED.map(String::from).to_vec()));
    }

    #[test]
    fn light_tells_minimized_and_active_apart() {
        let mut a = bar();
        open(&mut a, 1, &[EXPLORER]);
        open(&mut a, 2, &[EXPLORER]);
        a.on(Change::Minimized(WindowId(1), true));
        assert_eq!(a.light(0, 0), Light::Running, "one is still showing");
        a.on(Change::Minimized(WindowId(2), true));
        assert_eq!(a.light(0, 0), Light::Minimized);
        a.on(Change::Minimized(WindowId(1), false));
        front(&mut a, 1);
        assert_eq!(a.light(0, 0), Light::Active);
    }

    #[test]
    fn nothing_is_active_when_the_front_belongs_to_no_app() {
        let mut a = bar();
        open(&mut a, 1, &[EXPLORER]);
        front(&mut a, 1);
        front(&mut a, 99);
        assert_eq!(a.light(0, 0), Light::Running);
        front(&mut a, 1);
        a.on(Change::Front(None));
        assert_eq!(a.light(0, 0), Light::Running);
    }

    #[test]
    fn a_click_launches_raises_restores_and_minimizes() {
        let mut a = bar();
        assert_eq!(a.click(0, 0), Action::Launch);
        open(&mut a, 1, &[EXPLORER]);
        assert_eq!(a.click(0, 0), Action::Raise(WindowId(1)));
        front(&mut a, 1);
        assert_eq!(a.click(0, 0), Action::Minimize(WindowId(1)));
        a.on(Change::Minimized(WindowId(1), true));
        assert_eq!(a.click(0, 0), Action::Raise(WindowId(1)), "minimized, though Windows named no new front yet");
    }

    #[test]
    fn with_several_windows_a_click_lets_the_person_choose() {
        let mut a = bar();
        open(&mut a, 1, &[EXPLORER]);
        open(&mut a, 2, &[EXPLORER]);
        assert_eq!(a.click(0, 0), Action::List);
        front(&mut a, 2);
        assert_eq!(a.click(0, 0), Action::List);
        a.on(Change::Closed(WindowId(1)));
        assert_eq!(a.click(0, 0), Action::Minimize(WindowId(2)));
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
        assert_eq!((names(&a), a.light(3, 0)), (PINNED.map(String::from).to_vec(), Light::Running));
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
        assert_eq!((names(&a).last().unwrap().as_str(), a.light(3, 0)), ("File Explorer", Light::Running));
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
        assert_eq!((bar().light(50, 0), bar().click(50, 0)), (Light::Off, Action::Launch));
    }

    /// Two screens side by side: 0 is the main one on the left, 1 is on the right.
    fn two_screens() -> Apps {
        let mut a = bar();
        let screen = |left| Screen { left, top: 0, right: left + 1920, bottom: 1080 };
        a.set_screens(vec![screen(0), screen(1920)]);
        a
    }

    fn open_at(a: &mut Apps, id: isize, path: &str, x: i32) -> bool {
        a.on(Change::Opened(Window { middle: (x, 500), ..window(id, &[path]) }))
    }

    const ON_LEFT: i32 = 900;
    const ON_RIGHT: i32 = 2500;

    #[test]
    fn an_app_is_on_the_bar_of_the_screen_that_holds_its_window() {
        let mut a = two_screens();
        assert!(open_at(&mut a, 1, r"C:\x\notes.exe", ON_RIGHT));
        assert_eq!((a.keys_on(0).count(), a.keys_on(1).count()), (4, 5), "pinned apps are on both");
        assert!(a.on(Change::Moved(WindowId(1), (ON_LEFT, 500))), "it was dragged over");
        assert_eq!((a.keys_on(0).count(), a.keys_on(1).count()), (5, 4));
        assert!(!a.on(Change::Moved(WindowId(1), (ON_LEFT + 50, 500))), "a move on one screen changes no row");
        assert!(open_at(&mut a, 2, r"C:\x\notes.exe", ON_RIGHT), "a second window makes the first key there");
        assert_eq!((a.keys_on(0).count(), a.keys_on(1).count()), (5, 5));
    }

    #[test]
    fn a_window_between_the_screens_belongs_to_the_nearest() {
        let mut a = two_screens();
        for (x, y, on) in [(1919, 0, 0), (1920, 0, 1), (-400, 500, 0), (5000, 2000, 1), (1500, 9000, 0)] {
            a.on(Change::Opened(Window { middle: (x, y), ..window(1, &[FIREFOX]) }));
            assert_eq!(a.screen_of(WindowId(1)), on, "{x}, {y}");
        }
        a.set_screens(vec![]);
        assert_eq!(a.screen_of(WindowId(1)), 0, "without any bar there is only one answer");
        assert_eq!(a.screen_of(WindowId(99)), 0);
    }

    #[test]
    fn only_the_bar_under_the_front_window_has_the_ring() {
        let mut a = two_screens();
        open_at(&mut a, 1, FIREFOX, ON_RIGHT);
        a.on(Change::Front(Some(WindowId(1))));
        assert_eq!((a.light(1, 0), a.light(1, 1)), (Light::Running, Light::Active));
        assert_eq!(a.front_screen(), 1);
        a.on(Change::Minimized(WindowId(1), true));
        assert_eq!((a.light(1, 0), a.light(1, 1)), (Light::Minimized, Light::Minimized));
    }

    #[test]
    fn a_click_means_the_windows_on_that_screen_first() {
        let mut a = two_screens();
        open_at(&mut a, 1, FIREFOX, ON_LEFT);
        open_at(&mut a, 2, FIREFOX, ON_RIGHT);
        a.on(Change::Front(Some(WindowId(2))));
        assert_eq!((a.click(1, 0), a.click(1, 1)), (Action::Raise(WindowId(1)), Action::Minimize(WindowId(2))));
        let firefox = a.keys().nth(1).unwrap().id;
        assert_eq!(a.windows_on(firefox, 0).len(), 1);
        assert_eq!(a.windows_of(firefox).len(), 2);
        a.on(Change::Closed(WindowId(1)));
        assert_eq!(a.click(1, 0), Action::Raise(WindowId(2)), "not a second copy, and not minimized from afar");
        assert_eq!(a.windows_on(firefox, 0).len(), 1);
    }

    #[test]
    fn the_key_of_a_closed_app_waits_where_its_window_was() {
        let mut a = two_screens();
        open_at(&mut a, 1, r"C:\x\splash.exe", ON_RIGHT);
        a.on(Change::Closed(WindowId(1)));
        assert_eq!((a.keys_on(0).count(), a.keys_on(1).count()), (4, 5));
        assert!(a.sweep());
        assert_eq!(a.keys_on(1).count(), 4);
    }
}
