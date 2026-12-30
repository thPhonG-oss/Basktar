//! The launcher: opens, listens to typing, and starts what was chosen.
use super::{App, LAUNCH_MS, Launching};
use crate::{
    model::{
        apps::{Key, KeyId, WindowId},
        search::{self, Entry, Search, Step},
    },
    platform::{
        access::{Access, Ask, Item, Kind},
        icons, installed, launch, popup,
        typing::{self, Text, Typing},
        window::{self, Sender},
        windows,
    },
    ui::{
        layout::{LauncherLayout, RectI},
        raster,
        scene::{
            Canvas,
            launcher::{LauncherScene, Shown},
        },
    },
};
use ::windows::{Win32::Foundation::HWND, core::Result};
use std::{
    collections::{HashMap, HashSet},
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    thread::JoinHandle,
    time::{Duration, Instant},
};

/// While it is open.
pub struct Launcher {
    layout: LauncherLayout,
    scene: LauncherScene,
    canvas: Canvas,
    text: Text,
    /// Places in the list of installed apps, best first, and the chosen one among them.
    found: Vec<usize>,
    over: usize,
    /// Icons by ID. None for an app without one. They go when it closes, because they are large.
    icons: HashMap<String, Option<Vec<u8>>>,
    /// IDs whose icon is here or on its way, so that quick typing asks for each only once.
    asked: HashSet<String>,
    /// Where the mouse was last seen. It only chooses once it has moved.
    mouse: Option<(i32, i32)>,
    /// The app under the button that is held.
    pressed: Option<usize>,
    pub opened: Instant,
    /// What had the keyboard before.
    pub back: Option<WindowId>,
}

/// What stays between two uses.
#[derive(Default)]
pub struct LauncherParts {
    pub window: Option<HWND>,
    typing: Option<Typing>,
    access: Option<Access>,
    search: Option<Search>,
    /// The worker that asks for the installed apps.
    loading: Option<JoinHandle<()>>,
    /// IDs of the last used apps. None until read from disk.
    recent: Option<Vec<String>>,
}

/// For screen readers: the same for an app wherever it stands in the list.
fn number(id: &str) -> i32 {
    let mut h = DefaultHasher::new();
    id.hash(&mut h);
    h.finish() as i32
}

/// As `icons` and `launch` know an app by its ID.
pub fn path_of(id: &str) -> String {
    format!(r"shell:AppsFolder\{id}")
}

impl App {
    pub(super) fn toggle_launcher(&mut self) {
        if self.launcher.is_some() {
            return self.close_launcher(true);
        }
        if self.bars[0].full_screen.is_some() || self.bars[0].view.is_none() {
            return;
        }
        let back = self.menu_back();
        self.hide_name();
        // It takes the keyboard before the others hide: Windows lets us pass it on only while we have it.
        let popup = self.popup.take();
        self.focus.leave();
        self.show_focus();
        if let Err(e) = self.open_launcher(back) {
            if self.launcher.is_some() {
                self.close_launcher(true);
            } else {
                window::keep_others_back(false);
                windows::give_back(back);
                if let Some(w) = self.launcher_parts.window {
                    window::hide(w);
                }
            }
            self.popup = popup;
            if let Err(e) = self.start_over(e) {
                tracing::error!("the bar was not drawn again: {e}");
            }
            return;
        }
        self.popup = popup;
        self.close_popup(false);
        self.show_lights();
    }

    fn open_launcher(&mut self, back: Option<WindowId>) -> Result<()> {
        let Some(v) = &self.bars[0].view else { return Ok(()) };
        let window = match self.launcher_parts.window {
            Some(w) => w,
            None => popup::create(window::instance()?, self.host, popup::Which::Launcher)?,
        };
        self.launcher_parts.window = Some(window);
        if self.launcher_parts.typing.is_none() {
            self.launcher_parts.typing = Some(Typing::new(window::instance()?, window, self.host)?);
            self.launcher_parts.access = Access::new(window, Kind::Results, Sender::new(self.host))
                .inspect_err(|e| tracing::error!("screen readers cannot read the launcher: {e}"))
                .ok();
        }
        // The keyboard before anything else: letters may follow at once, and must not reach the window from before.
        // Once one has, Windows no longer lets us have it. Then it is better not to open than to open deaf.
        if !window::take_keyboard(window) {
            tracing::info!("the launcher did not get the keyboard");
            return Ok(());
        }
        // An app that was started a moment ago would otherwise take it away in the middle of a word.
        window::keep_others_back(true);
        if let Some(t) = &self.launcher_parts.typing {
            t.clear();
            t.take_focus();
        }
        // Shows what is known, and learns meanwhile what has been installed since.
        if self.launcher_parts.loading.as_ref().is_none_or(JoinHandle::is_finished) {
            self.launcher_parts.loading = installed::load(self.data_dir.join("apps.tsv"), Sender::new(self.host));
        }

        let found = self.find("");
        let layout = LauncherLayout::new(&v.layout, v.monitor.width(), found.len());
        let (place, region) = self.launcher_place(&layout);
        window::put(window, place, &region)?;
        window::show(window);
        let canvas = Canvas::new(&self.gfx, window)?;
        let bar = RectI { x: v.layout.body.x - layout.x, y: v.layout.body.y - layout.y, ..v.layout.body };
        let scene = LauncherScene::new(&self.gfx, &canvas, &layout, &bar, v.style.animate, true)?;
        let (text, icons, asked) = (Text::default(), HashMap::new(), HashSet::new());
        self.launcher = Some(Launcher {
            layout,
            scene,
            canvas,
            text,
            found,
            over: 0,
            icons,
            asked,
            mouse: None,
            pressed: None,
            opened: Instant::now(),
            back,
        });
        self.show_found();
        self.show_typed();
        Ok(())
    }

    /// Where it goes on the screen, and its shape: all but the inside of the bar.
    fn launcher_place(&self, l: &LauncherLayout) -> (RectI, Vec<RectI>) {
        let Some(v) = &self.bars[0].view else { return Default::default() };
        let (x, y) = window::origin(self.host);
        let region = raster::region_around(&raster::launcher(l), &raster::bar(&v.layout), (-l.x, -l.y));
        (RectI { x: x + l.x, y: y + l.y, w: l.w, h: l.h }, region)
    }

    /// `give_back` returns the keyboard to where it was. Not when another window has just taken it.
    pub(super) fn close_launcher(&mut self, give_back: bool) {
        let Some(l) = self.launcher.take() else { return };
        window::keep_others_back(false);
        if give_back {
            windows::give_back(l.back);
        }
        if let Some(w) = self.launcher_parts.window {
            window::hide(w);
        }
        if let Some(t) = &self.launcher_parts.typing {
            t.clear();
        }
        if let Some(a) = &self.launcher_parts.access {
            a.show(vec![], None);
        }
        self.show_lights();
    }

    /// The bar has changed under it.
    pub(super) fn move_launcher(&mut self) {
        let (Some(l), Some(v), Some(window)) = (&mut self.launcher, &self.bars[0].view, self.launcher_parts.window)
        else {
            return;
        };
        l.layout = LauncherLayout::new(&v.layout, v.monitor.width(), l.found.len());
        match LauncherScene::new(&self.gfx, &l.canvas, &l.layout, &RectI::default(), false, false) {
            Ok(scene) => l.scene = scene,
            Err(e) => tracing::error!("the launcher was not redrawn: {e}"),
        }
        self.show_found();
        self.show_typed();
        let Some(l) = &self.launcher else { return };
        let (place, region) = self.launcher_place(&l.layout);
        if let Err(e) = window::put(window, place, &region) {
            tracing::error!("the launcher could not be moved: {e}");
        }
    }

    fn find(&self, text: &str) -> Vec<usize> {
        self.launcher_parts.search.as_ref().map(|s| s.find(text)).unwrap_or_default()
    }

    pub(super) fn installed(&mut self, apps: Vec<Entry>) {
        let recent = self.recent().clone();
        let chosen = self.chosen().map(|a| a.id.clone());
        self.launcher_parts.search = Some(Search::new(apps, recent));
        // The places in the list have changed, so look again, but stay on the chosen app if it is still there.
        if let Some(l) = &self.launcher {
            let text = l.text.text.clone();
            let found = self.find(&text);
            if let (Some(l), Some(s)) = (&mut self.launcher, &self.launcher_parts.search) {
                l.over = search::follow(s.entries(), &found, chosen.as_deref());
                l.found = found;
            }
            self.show_found();
        }
    }

    fn chosen(&self) -> Option<&Entry> {
        let (l, s) = (self.launcher.as_ref()?, self.launcher_parts.search.as_ref()?);
        l.found.get(l.over).map(|i| &s.entries()[*i])
    }

    fn recent(&mut self) -> &mut Vec<String> {
        let file = self.data_dir.join("recent.txt");
        self.launcher_parts.recent.get_or_insert_with(|| {
            fs::read_to_string(file).map(|t| t.lines().map(str::to_owned).collect()).unwrap_or_default()
        })
    }

    /// The text or its caret may have changed.
    pub(super) fn typed(&mut self) {
        let Some(mut now) = self.launcher_parts.typing.as_ref().map(Typing::state) else { return };
        let Some(l) = &mut self.launcher else { return };
        now.caret = search::caret((l.text.from, l.text.to, l.text.caret), (now.from, now.to));
        if now == l.text {
            return;
        }
        let other_text = l.text.text != now.text;
        l.text = now;
        if other_text {
            let text = l.text.text.clone();
            let found = self.find(&text);
            if let Some(l) = &mut self.launcher {
                (l.found, l.over) = (found, 0);
            }
            self.show_found();
        }
        self.show_typed();
    }

    fn show_typed(&mut self) {
        if let Some(l) = &self.launcher
            && let Err(e) = l.scene.show_text(&self.gfx, &l.layout, &l.text)
        {
            tracing::error!("the text is not shown: {e}");
        }
    }

    /// Draws the results, and asks for icons that are not here yet.
    fn show_found(&mut self) {
        let (Some(l), Some(v), Some(s)) = (&mut self.launcher, &self.bars[0].view, &self.launcher_parts.search) else {
            return;
        };
        l.layout = LauncherLayout::new(&v.layout, v.monitor.width(), l.found.len());
        let apps: Vec<&Entry> = l.found.iter().map(|i| &s.entries()[*i]).collect();
        let shown: Vec<Shown> =
            apps.iter().map(|a| Shown { name: &a.name, icon: l.icons.get(&a.id).map(Option::as_deref) }).collect();
        if let Err(e) = l.scene.show_results(&self.gfx, &l.layout, &shown, l.over) {
            tracing::error!("the results are not shown: {e}");
        }
        let missing: Vec<String> =
            apps.iter().filter(|a| l.asked.insert(a.id.clone())).map(|a| path_of(&a.id)).collect();
        if !missing.is_empty() {
            icons::load(
                missing,
                l.layout.icon_px(),
                self.icon_cache.clone(),
                icons::Again::Weekly,
                Sender::new(self.host),
            );
        }
        self.tell_launcher();
    }

    /// Takes an icon, if it is one of the launcher's.
    pub(super) fn launcher_icon(&mut self, path: &str, px: i32, icon: Option<Vec<u8>>) {
        let (Some(l), Some(s)) = (&mut self.launcher, &self.launcher_parts.search) else { return };
        let Some(id) = path.strip_prefix(&path_of("")) else { return };
        if l.layout.icon_px() != px {
            return;
        }
        let old = l.icons.get(id);
        if old.is_some_and(|old| *old == icon || icon.is_none()) {
            return; // nothing new, or nothing better than what the cache held
        }
        if old.is_some() {
            l.icons.insert(id.to_owned(), icon);
            return self.show_found(); // it stands on the old one
        }
        if let Some(cell) = l.found.iter().position(|i| s.entries()[*i].id == id)
            && let Err(e) =
                l.scene.add_icon(&self.gfx, &l.layout, cell, icon.as_deref(), &s.entries()[l.found[cell]].name)
        {
            tracing::error!("an icon is not shown: {e}");
        }
        l.icons.insert(id.to_owned(), icon);
    }

    fn tell_launcher(&self) {
        let (Some(a), Some(l), Some(s)) = (&self.launcher_parts.access, &self.launcher, &self.launcher_parts.search)
        else {
            return;
        };
        let (x, y) = window::origin(self.host);
        let (x, y) = (x + l.layout.x, y + l.layout.y);
        let item = |(i, c): (&usize, &RectI)| {
            let name = s.entries()[*i].name.clone();
            Item { id: number(&s.entries()[*i].id), name, at: RectI { x: c.x + x, y: c.y + y, ..*c }, note: false }
        };
        let over = self.chosen().map(|a| number(&a.id));
        a.show(l.found.iter().zip(&l.layout.cells).map(item).collect(), over);
    }

    fn choose_result(&mut self, over: usize) {
        let Some(l) = self.launcher.as_mut().filter(|l| l.over != over && over < l.found.len()) else { return };
        l.over = over;
        if let Err(e) = l.scene.set_over(&l.layout, over) {
            tracing::error!("the chosen app is not marked: {e}");
        }
        self.tell_launcher();
    }

    pub(super) fn launcher_key(&mut self, key: typing::Key) {
        // The last letters may still be on their way.
        self.typed();
        let Some(l) = &self.launcher else { return };
        let step = match key {
            typing::Key::Enter => return self.open_result(),
            typing::Key::Escape if l.text.text.is_empty() => return self.close_launcher(true),
            typing::Key::Escape => {
                if let Some(t) = &self.launcher_parts.typing {
                    t.clear();
                }
                return self.typed();
            }
            typing::Key::Left | typing::Key::Previous => Step::Left,
            typing::Key::Right | typing::Key::Next => Step::Right,
            typing::Key::Up => Step::Up,
            typing::Key::Down => Step::Down,
        };
        let to = search::walk(l.over, step, l.found.len());
        self.choose_result(to);
    }

    pub(super) fn launcher_input(&mut self, input: popup::Input) {
        let Some(l) = &mut self.launcher else { return };
        match input {
            popup::Input::Move(x, y) => {
                // Windows also reports a mouse that rests where the launcher appears.
                let moved = l.mouse.replace((x, y)).is_some_and(|old| old != (x, y));
                if let Some(cell) = l.layout.cell_at(x, y).filter(|_| moved) {
                    self.choose_result(cell);
                }
            }
            popup::Input::Down(x, y) => l.pressed = l.layout.cell_at(x, y),
            popup::Input::Up(x, y) => {
                let pressed = l.pressed.take();
                if let Some(cell) = l.layout.cell_at(x, y).filter(|c| Some(*c) == pressed) {
                    self.choose_result(cell);
                    self.open_result();
                }
            }
            popup::Input::Close => self.close_launcher(true),
            popup::Input::Lost => self.close_launcher(false),
            _ => {}
        }
    }

    pub(super) fn launcher_asked(&mut self, id: i32, ask: Ask) {
        let (Some(l), Some(s)) = (&self.launcher, &self.launcher_parts.search) else { return };
        let Some(cell) = l.found.iter().position(|i| number(&s.entries()[*i].id) == id) else { return };
        self.choose_result(cell);
        if ask == Ask::Invoke {
            self.open_result();
        }
    }

    /// Opens the chosen app, or brings it forward if it runs already.
    fn open_result(&mut self) {
        let Some(app) = self.chosen().cloned() else { return };
        search::remember(self.recent(), &app.id);
        let recent = self.recent().clone();
        if let Err(e) = fs::write(self.data_dir.join("recent.txt"), recent.join("\n")) {
            tracing::warn!("the last used apps were not kept: {e}");
        }
        if let Some(s) = self.launcher_parts.search.take() {
            self.launcher_parts.search = Some(Search::new(s.entries().to_vec(), recent));
        }
        self.close_launcher(true);

        let key = app.identities().find_map(|id| self.apps.find(id));
        if let Some((window, _)) = key.and_then(|k| self.apps.windows_of(k).into_iter().next()) {
            return windows::raise(window);
        }
        let until = Instant::now() + Duration::from_millis(LAUNCH_MS.into());
        self.launching.push(Launching {
            key,
            ids: app.identities().map(|i| i.to_lowercase()).collect(),
            until,
            front: self.front(),
        });
        self.show_lights();
        self.wait_for_launches();
        launch::start(path_of(&app.id), Sender::new(self.host));
    }

    /// The key that opens it, as it stands on the bar.
    pub(super) fn search_key() -> Key {
        Key { id: KeyId::SEARCH, pin: crate::config::Pin { name: "Search".into(), path: String::new() } }
    }
}
