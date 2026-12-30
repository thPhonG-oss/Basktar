//! Owns everything and routes events. Runs only on the UI thread.
mod launcher;

use crate::{
    config::{self, Config},
    home::Home,
    model::{
        apps::{self, Action, Apps, Change, Key, KeyId, Light, Window, WindowId},
        focus::{Do, Focus, Press},
        menu::{Command, Glyph, Menu},
        pointer::{Input, Look, Pointer},
        search::Entry,
    },
    platform::{
        access::{Access, Ask, Item, Kind},
        appbar::{self, AppBar},
        icons,
        launch::{self, Outcome},
        monitor::{self, Monitor},
        popup,
        status::{self, BatteryNotice},
        taskbar::Guard,
        typing,
        window::{self, Mouse, Sender},
        windows::{self, Notice, Tracker},
    },
    ui::{
        layout::{Layout, PopupLayout, RectI},
        raster,
        scene::{
            Canvas, Scene,
            gfx::Gfx,
            popup::{self as popup_scene, PopupScene},
        },
        tokens::{self, Palette},
    },
};
use ::windows::{
    Win32::{
        Foundation::HWND,
        UI::Shell::{ABN_FULLSCREENAPP, ABN_POSCHANGED, ABN_STATECHANGE},
    },
    core::Result,
};
use launcher::{Launcher, LauncherParts};
use std::{
    collections::{HashMap, HashSet},
    ops::ControlFlow,
    path::PathBuf,
    time::{Duration, Instant},
};

/// Everything that can happen to Frame. Sent through the UI thread's own Windows queue.
#[derive(Debug)]
pub enum Event {
    Quit,
    DisplayChanged,
    /// A notice about reserved space: one of the `ABN_` codes.
    AppBar {
        code: u32,
    },
    /// Alt + B.
    Hotkey,
    /// Alt + Space.
    LauncherHotkey,
    /// What the person did in the launcher, other than typing.
    Launcher(popup::Input),
    /// The installed apps.
    Installed(Vec<Entry>),
    /// The text in the launcher may have changed. It is not carried along, so that it cannot end up in the log.
    Typed,
    LauncherKey(typing::Key),
    /// A screen reader wants something done with a key of the bar, or a row of a menu.
    Reader {
        kind: Kind,
        id: i32,
        ask: Ask,
    },
    /// A key press while the bar has the keyboard.
    Press(Press),
    /// Another window has the keyboard now.
    KeyboardLost,
    ShellRestarted,
    /// The program file behind each pinned app, where there is one.
    Targets(Vec<Option<String>>),
    /// Something happened to another app's window.
    Window(Notice),
    TimeChanged,
    BatteryChanged,
    /// Some Windows setting. There is no telling which.
    SettingChanged,
    /// A Windows taskbar moved. Holds its window handle.
    TaskbarMoved(isize),
    Timer(usize),
    /// Position inside the bar's window, and the time of the message.
    Mouse {
        kind: Mouse,
        x: i32,
        y: i32,
        at: u32,
        /// Asks for another window of the app.
        extra: bool,
    },
    Launched {
        path: String,
        outcome: Outcome,
    },
    /// What the person did in the open menu.
    Popup(popup::Input),
    /// What an app calls itself.
    Name {
        path: String,
        name: String,
    },
    /// Premultiplied BGRA, or why there is none.
    Icon {
        path: String,
        px: i32,
        result: std::result::Result<Vec<u8>, String>,
    },
}

const TIMER_SETTLE: usize = 1;
const TIMER_MINUTE: usize = 2;
const TIMER_SPACE: usize = 3;
/// A timer only fires once the queue is empty, so cached icons come first however short this is.
const SPACE_MS: u32 = 50;
const TIMER_LAUNCH: usize = 4;
const TIMER_ROW: usize = 5;
const TIMER_SWEEP: usize = 6;
const TIMER_NAME: usize = 7;
const TIMER_LIST: usize = 8;
const TIMER_HUNG: usize = 9;
/// How often to look whether a hidden window that hung has recovered.
const HUNG_MS: u32 = 2000;
/// Two clicks within this time are one double click.
const DOUBLE_CLICK: Duration = Duration::from_millis(400);
/// How long the mouse rests on a key before its name appears.
const NAME_MS: u32 = 400;
/// After a name was showing, the next key shows its own at once, even across the gap between them.
const NAME_AGAIN: Duration = Duration::from_millis(300);
/// How long a clicked app may take to open before its light goes out.
const LAUNCH_MS: u32 = 8000;
/// Windows that come and go faster than this never change the row.
const ROW_MS: u32 = 30;
/// How long the key of an app without windows waits for the next one, as after a splash screen.
const SWEEP_MS: u32 = 400;
/// Height of the strip that keeps the mouse off the hidden Windows taskbar.
const EDGE: f32 = 2.0;
/// Displays arrive one message at a time. Wait until they stop.
const SETTLE_MS: u32 = 300;

/// The bar as it is drawn now, and what it was drawn for.
struct View {
    monitor: Monitor,
    layout: Layout,
    style: Style,
    scene: Scene,
    /// The visible part of the window.
    region: Vec<RectI>,
    keys: Vec<Key>,
    /// More apps are open than fit.
    full: bool,
}

/// The name above a key. Its window and canvas are kept, since it comes and goes all the time.
#[derive(Default)]
struct Tip {
    window: Option<HWND>,
    canvas: Option<Canvas>,
    /// The key whose name is showing.
    on: Option<usize>,
    /// The key under the mouse, while its name may show.
    over: Option<usize>,
    hidden: Option<Instant>,
}

/// An open menu or list of windows.
struct Popup {
    of: Key,
    /// The windows of the app, rather than its menu.
    list: bool,
    menu: Menu,
    layout: PopupLayout,
    scene: PopupScene,
    canvas: Canvas,
    /// What had the focus before: the very window, which may be a dialog.
    back: Option<WindowId>,
    opened: Instant,
    /// The windows of the app when it opened. "Close all" must not mean one that came later.
    windows: Vec<WindowId>,
    /// What the mouse button went down on. It counts only if it comes up on the same.
    pressed: Option<Command>,
    /// When a close button was last used, and windows whose rows wait to go. Rows that slid under the mouse at once
    /// would take the second half of a double click.
    closed: Option<Instant>,
    going: Vec<WindowId>,
    /// Wheel movement that did not make a full row yet.
    wheel: i32,
    /// Opened with the keyboard, so Esc goes back to the key and not to the window from before.
    by_keys: bool,
}

impl Popup {
    fn target(&self, x: i32, y: i32) -> Option<Command> {
        let row = self.layout.row_at(x, y)?;
        let command = self.menu.command(row)?;
        match command {
            Command::Show(w) if self.going.contains(&w) => None,
            Command::Show(w) if self.layout.close_at(x, y, row) => Some(Command::CloseOne(w)),
            other => Some(other),
        }
    }

    fn just_closed_one(&self) -> bool {
        self.closed.is_some_and(|c| c.elapsed() < DOUBLE_CLICK)
    }
}

/// An app that was clicked and has not shown a window yet.
struct Launching {
    /// The key it was clicked on, or none if it is not on the bar.
    key: Option<KeyId>,
    /// What the launcher knows it by, in lower case.
    ids: Vec<String>,
    until: Instant,
    /// What was in front at the click. If something else is by now, the person has moved on.
    front: Option<WindowId>,
}

/// What the bar takes from Windows settings.
#[derive(Clone, Copy, PartialEq)]
struct Style {
    palette: Palette,
    animate: bool,
}

/// For the log: the search key comes first, and the apps count from 0.
fn key_label(key: usize) -> String {
    key.checked_sub(1).map_or("search".into(), |app| app.to_string())
}

pub struct App {
    config: Config,
    bar: HWND,
    gfx: Gfx,
    canvas: Option<Canvas>,
    view: Option<View>,
    apps: Apps,
    _tracker: Option<Tracker>,
    /// The row of keys is out of date, and a timer is running to redo it.
    row_due: bool,
    launching: Vec<Launching>,
    /// Apps that could not be started, by path.
    failed: HashSet<String>,
    /// Icons by path, at the size in use. None for an app without one.
    icons: HashMap<String, Option<Vec<u8>>>,
    icons_px: i32,
    /// Apps whose icon has been asked for at this size.
    icons_asked: HashSet<String>,
    icons_ready: bool,
    space: Option<AppBar>,
    /// Where the space reserved for the bar ends.
    granted: Option<i32>,
    /// The strip on the screen edge. Only when the Windows taskbar hides itself.
    edge: Option<HWND>,
    guard: Option<Guard>,
    _battery: Option<BatteryNotice>,
    /// The window that covers the whole monitor. The bar stays out of its way.
    full_screen: Option<HWND>,
    launcher: Option<Launcher>,
    launcher_parts: LauncherParts,
    /// For what Frame keeps between runs.
    data_dir: PathBuf,
    pointer: Pointer,
    /// Where the keyboard is, while the bar has it.
    focus: Focus,
    /// The window that had the keyboard before the bar.
    focus_back: Option<WindowId>,
    /// What a screen reader sees of the bar and of the menu.
    bar_access: Option<Access>,
    popup_access: Option<Access>,
    /// How many menus have opened, to tell them apart.
    menus_opened: i32,
    tip: Tip,
    popup: Option<Popup>,
    /// Windows that Windows hid because they hang.
    hung: Vec<WindowId>,
    /// The window for menus. Made when first needed.
    popup_window: Option<HWND>,
    /// The menu that this press of a mouse button closed. Its release must not open it again.
    just_closed: Option<(KeyId, bool)>,
    launcher_just_closed: bool,
    /// What apps call themselves, by path.
    names: HashMap<String, String>,
    config_dir: PathBuf,
    icon_cache: PathBuf,
}

impl App {
    /// With an `edge` window the bar takes the very edge of the screen. Without one it sits above the Windows taskbar.
    pub fn new(home: &Home, config: Config, bar: HWND, edge: Option<HWND>) -> Result<Self> {
        let apps = Apps::new(&config.pinned, &[]);
        let mut app = Self {
            config,
            bar,
            gfx: Gfx::new()?,
            canvas: None,
            view: None,
            apps,
            _tracker: None,
            row_due: false,
            launching: vec![],
            failed: HashSet::new(),
            icons: HashMap::new(),
            icons_px: 0,
            icons_asked: HashSet::new(),
            icons_ready: false,
            space: None,
            granted: None,
            edge,
            guard: None,
            _battery: BatteryNotice::new(bar)
                .inspect_err(|e| tracing::error!("the battery level will not be updated: {e}"))
                .ok(),
            full_screen: None,
            launcher: None,
            launcher_parts: LauncherParts::default(),
            data_dir: home.data.clone(),
            pointer: Pointer::default(),
            focus: Focus::default(),
            focus_back: None,
            bar_access: Access::new(bar, Kind::Bar, Sender::new(bar))
                .inspect_err(|e| tracing::error!("screen readers cannot read the bar: {e}"))
                .ok(),
            popup_access: None,
            menus_opened: 0,
            tip: Tip::default(),
            popup: None,
            hung: vec![],
            popup_window: None,
            just_closed: None,
            launcher_just_closed: false,
            names: HashMap::new(),
            config_dir: home.config.clone(),
            icon_cache: home.data.join("icons"),
        };
        // Listen first, look second, so that nothing falls in between.
        app._tracker = Tracker::start(Sender::new(bar))
            .inspect_err(|e| tracing::error!("open windows are not followed: {e}"))
            .ok();
        app.look_around(&[]);
        if let Err(e) = window::take_hotkey(bar) {
            tracing::warn!("Alt + B belongs to another program: {e}");
        }
        if app.config.alt_space == Some(true)
            && let Err(e) = window::take_launcher_hotkey(bar)
        {
            tracing::warn!("Alt + Space belongs to another program: {e}");
        }
        app.rebuild()?;
        window::wait_for_frame();
        tracing::info!("visible_ms={}", status::age_ms());
        windows::find_targets(app.config.pinned.iter().map(|p| p.path.clone()).collect(), Sender::new(bar));
        Ok(app)
    }

    pub fn handle(&mut self, e: Event) -> ControlFlow<Result<()>> {
        match e {
            Event::Quit => return ControlFlow::Break(Ok(())),
            Event::Popup(input) => self.popup_input(input),
            Event::Hotkey => self.hotkey(),
            Event::LauncherHotkey => self.toggle_launcher(),
            Event::Launcher(input) => self.launcher_input(input),
            Event::Installed(apps) => self.installed(apps),
            Event::Typed => self.typed(),
            Event::LauncherKey(key) => self.launcher_key(key),
            Event::Reader { kind: Kind::Results, id, ask } => self.launcher_asked(id, ask),
            Event::Reader { kind: Kind::Bar, id, ask } => self.reader_asks(id, ask),
            Event::Reader { kind: Kind::Menu, id, ask } => {
                let Some(p) = &mut self.popup else { return ControlFlow::Continue(()) };
                let Some(row) = p.menu.row_of(id) else { return ControlFlow::Continue(()) };
                p.menu.point(Some(row));
                match (ask, p.menu.command(row)) {
                    (Ask::Invoke, Some(c)) => self.choose(c),
                    _ => self.mark_popup(),
                }
            }
            Event::Press(p) => self.press(p),
            Event::KeyboardLost => self.leave(false),
            Event::Name { path, name } => {
                self.names.insert(path, name);
            }
            Event::DisplayChanged => {
                self.leave(true);
                self.close_launcher(true);
                self.close_popup(true);
                self.hide_name();
                if self.wanted_monitor() != self.view.as_ref().map(|v| v.monitor.clone()) {
                    window::hide(self.bar);
                }
                self.pointer.on(Input::Cancel, 0);
                self.show_looks();
                window::after(self.bar, TIMER_SETTLE, SETTLE_MS);
            }
            Event::Targets(targets) => self.look_around(&targets),
            Event::Window(n) => self.window(n),
            Event::AppBar { code: ABN_FULLSCREENAPP } => self.reveal(),
            Event::AppBar { code: ABN_POSCHANGED | ABN_STATECHANGE } => self.reserve(),
            Event::AppBar { .. } => {}
            Event::ShellRestarted => {
                tracing::info!("the Windows shell has restarted");
                self.space = None;
                self.guard = None;
                self.reveal();
                self.reserve();
            }
            Event::TaskbarMoved(taskbar) => {
                if let Some(g) = &self.guard {
                    g.taskbar_moved(taskbar);
                }
            }
            Event::Timer(TIMER_SPACE) => self.reserve(),
            Event::Timer(TIMER_MINUTE) | Event::TimeChanged => self.show_clock(),
            Event::BatteryChanged => self.show_battery(),
            Event::SettingChanged => {
                self.show_clock();
                if self.view.as_ref().is_some_and(|v| v.style != self.style()) {
                    window::after(self.bar, TIMER_SETTLE, SETTLE_MS);
                }
            }
            Event::Timer(TIMER_SETTLE) => {
                if let Err(e) = self.settle() {
                    return ControlFlow::Break(Err(e));
                }
            }
            Event::Timer(TIMER_LAUNCH) => {
                self.launching.retain(|l| l.until > Instant::now());
                self.show_lights();
                self.wait_for_launches();
            }
            Event::Timer(TIMER_ROW) => {
                self.row_due = false;
                if let Err(e) = self.show_row().or_else(|e| self.start_over(e)) {
                    return ControlFlow::Break(Err(e));
                }
            }
            Event::Timer(TIMER_NAME) => self.show_name(),
            Event::Timer(TIMER_LIST) => {
                let going = self.popup.as_mut().map(|p| std::mem::take(&mut p.going)).unwrap_or_default();
                going.into_iter().for_each(|w| self.listed_window_gone(w));
            }
            Event::Timer(TIMER_HUNG) => {
                for w in std::mem::take(&mut self.hung) {
                    // Hidden for another reason than the hang, or still hanging, or back.
                    if !windows::exists(w) || windows::is_hung(w) || windows::describe(w).is_none() {
                        self.window(Notice::Gone(w));
                    }
                }
            }
            Event::Timer(TIMER_SWEEP) => {
                if self.apps.sweep() {
                    self.redo_row();
                }
            }
            Event::Mouse { kind, x, y, at, extra } => self.mouse(kind, x, y, at, extra),
            Event::Launched { path, outcome } => self.launched(&path, outcome),
            Event::Icon { path, px, result } if px == self.icons_px => {
                if let Err(e) = &result {
                    tracing::warn!("no icon for {path}: {e}");
                }
                self.icons.insert(path.clone(), result.ok());
                self.dress(Some(&path));
            }
            // Of the launcher's size, or of one that is no longer shown.
            Event::Icon { path, px, result } => {
                if let Err(e) = &result {
                    tracing::warn!("no icon for {path}: {e}");
                }
                self.launcher_icon(&path, px, result.ok());
            }
            Event::Timer(id) => tracing::warn!("unknown timer {id}"),
        }
        ControlFlow::Continue(())
    }

    fn style(&self) -> Style {
        Style {
            palette: tokens::palette(self.config.scene, status::windows_is_light()),
            animate: status::animations_on(),
        }
    }

    /// Shows the time and wakes up again when it changes.
    fn show_clock(&mut self) {
        let (text, ms) = status::clock();
        tracing::debug!("clock {text}");
        self.draw(|s, g| s.set_clock(g, &text));
        window::after(self.bar, TIMER_MINUTE, ms);
    }

    fn show_battery(&mut self) {
        let level = status::battery();
        tracing::debug!("battery {}", level.map_or("none".into(), |p| format!("{p}%")));
        self.draw(|s, g| s.set_battery(g, level));
    }

    /// Reserves space under the bar and moves to where it was given.
    ///
    /// Windows holds up every window on the desktop for about half a second when the work area changes, so this
    /// waits until the bar and its icons are on screen.
    fn reserve(&mut self) {
        let Some(v) = &self.view else { return };
        let space = self.space.get_or_insert_with(|| AppBar::register(self.bar));
        self.granted = Some(space.update(v.monitor.rect, v.layout.body.h));
        self.place();
    }

    fn place(&mut self) {
        let Some(v) = &self.view else { return };
        let screen = v.monitor.rect;
        // Before anything is reserved, the end of the work area is where it will be.
        let bottom = match self.edge {
            Some(_) => screen.bottom,
            None => self.granted.unwrap_or_else(|| monitor::work_bottom(&screen)),
        };
        if let Err(e) = window::place(self.bar, v.layout.w, v.layout.h, &v.region, &v.monitor.rect, bottom) {
            tracing::error!("the bar could not be moved: {e}");
        }
        if let Some(edge) = self.edge {
            if let Err(e) = window::place_edge(edge, self.bar, &screen, (EDGE * v.layout.scale).round() as i32) {
                tracing::error!("the edge could not be moved: {e}");
            }
            if self.guard.is_none() {
                self.guard = Guard::new(self.bar, edge, screen)
                    .inspect_err(|e| tracing::error!("the screen edge is not guarded: {e}"))
                    .ok();
            }
        }
        // Only now is it known where the keys are.
        self.tell_bar();
    }

    /// Shows the bar, unless something is full screen on its monitor. Called whenever that may have changed.
    fn reveal(&mut self) {
        self.reveal_under(windows::front());
    }

    fn reveal_under(&mut self, front: Option<WindowId>) {
        let front = HWND(front.map_or(0, |f| f.0) as _);
        self.full_screen =
            self.view.as_ref().and_then(|v| appbar::full_screen_on(&v.monitor.rect, front, self.full_screen));
        if self.full_screen.is_some() {
            self.close_launcher(false);
            self.leave(false);
            self.close_popup(false);
            self.hide_name();
        }
        let change = if self.full_screen.is_some() || self.view.is_none() { window::hide } else { window::show };
        change(self.bar);
        if let Some(edge) = self.edge {
            change(edge);
        }
    }

    /// Finds out what is open now.
    fn look_around(&mut self, targets: &[Option<String>]) {
        self.apps = Apps::new(&self.config.pinned, targets);
        for w in windows::snapshot() {
            self.apps.on(Change::Opened(w));
        }
        self.apps.on(Change::Front(self.front()));
        if let Err(e) = self.show_row() {
            tracing::error!("the open apps are not shown: {e}");
        }
    }

    fn window(&mut self, n: Notice) {
        let changed = match n {
            Notice::Shown(id) => windows::describe(id).is_some_and(|w| self.opened(w)),
            Notice::Named(id) if self.apps.key_of(id).is_none() => {
                windows::describe(id).is_some_and(|w| self.opened(w))
            }
            // The frame of a store app can show up before the app inside it is known.
            Notice::Named(id) if self.is_bare_frame(id) => windows::describe(id).is_some_and(|w| self.opened(w)),
            Notice::Named(_) => return,
            // Windows hides a window that hangs, and shows a stand-in. The app is still there.
            Notice::Gone(id) if self.apps.key_of(id).is_some() && windows::exists(id) && windows::is_hung(id) => {
                self.hung.push(id);
                window::after(self.bar, TIMER_HUNG, HUNG_MS);
                return;
            }
            Notice::Gone(id) => {
                self.listed_window_gone(id);
                self.apps.on(Change::Closed(id))
            }
            Notice::Minimized(id, on) => self.apps.on(Change::Minimized(id, on)),
            Notice::Front(id) => {
                self.reveal_under(Some(id));
                // If Windows did not give the menu the focus, it cannot notice this by itself.
                if self.popup.as_ref().is_some_and(|p| p.back != Some(id)) {
                    self.close_popup(false);
                }
                let front = windows::main_of(id);
                // Looked at again, because some apps name themselves only after they show.
                let changed = windows::describe(front).is_some_and(|w| self.opened(w));
                self.apps.on(Change::Front(Some(front))) || changed
            }
        };
        if self.apps.has_empty() {
            window::after(self.bar, TIMER_SWEEP, SWEEP_MS);
        }
        if changed {
            self.redo_row();
        }
        self.show_lights();
    }

    /// Redraws the row soon, once for all changes that come together.
    fn redo_row(&mut self) {
        if !self.row_due {
            self.row_due = true;
            window::after(self.bar, TIMER_ROW, ROW_MS);
        }
    }

    fn is_bare_frame(&self, id: WindowId) -> bool {
        let key = self.apps.key_of(id).and_then(|k| self.apps.keys().nth(k));
        key.is_some_and(|k| k.pin.path.to_lowercase().ends_with("applicationframehost.exe"))
    }

    fn opened(&mut self, w: Window) -> bool {
        let (id, known) = (w.id, self.apps.key_of(w.id).is_some());
        let changed = self.apps.on(Change::Opened(w));
        let Some(key) = self.apps.key_of(id).and_then(|k| self.apps.keys().nth(k)).cloned() else { return changed };
        // It runs, however it was started. A failed attempt before no longer matters.
        if self.failed.remove(&key.pin.path) {
            self.dim();
        }
        let waiting = self.launching.iter().position(|l| {
            let same = l.key == Some(key.id) || l.ids.iter().any(|id| self.apps.find(id) == Some(key.id));
            !known && same
        });
        if let Some(i) = waiting {
            let l = self.launching.remove(i);
            // Windows leaves an app behind if the mouse was clicked again since, as in a double click.
            let front = self.front();
            // Someone who types in the launcher by now keeps the keyboard.
            if self.launcher.is_none() && front != Some(id) && front == l.front {
                windows::raise(id);
            }
        }
        changed
    }

    fn launch(&mut self, key: &Key) {
        self.launching.retain(|l| l.key != Some(key.id));
        let until = Instant::now() + Duration::from_millis(LAUNCH_MS.into());
        self.launching.push(Launching { key: Some(key.id), ids: vec![], until, front: self.front() });
        self.show_lights();
        self.wait_for_launches();
        launch::start(key.pin.path.clone(), Sender::new(self.bar));
    }

    fn wait_for_launches(&self) {
        if let Some(next) = self.launching.iter().map(|l| l.until).min() {
            let ms = next.saturating_duration_since(Instant::now()).as_millis() as u32;
            window::after(self.bar, TIMER_LAUNCH, ms + 10);
        }
    }

    fn launched(&mut self, path: &str, outcome: Outcome) {
        match outcome {
            Outcome::Started => {
                self.failed.remove(path);
            }
            Outcome::Cancelled => self.forget_launch(path),
            Outcome::Failed(e) => {
                tracing::warn!("{path} did not launch: {e}");
                self.forget_launch(path);
                self.failed.insert(path.to_owned());
            }
        }
        self.dim();
        self.show_lights();
    }

    fn forget_launch(&mut self, path: &str) {
        let of_path: Vec<KeyId> = self.apps.keys().filter(|k| k.pin.path == path).map(|k| k.id).collect();
        self.launching.retain(|l| {
            let same = l.ids.iter().any(|id| path.to_lowercase() == launcher::path_of(id).to_lowercase());
            !same && l.key.is_none_or(|k| !of_path.contains(&k))
        });
    }

    /// Dims the keys that would do nothing: the app is missing or did not start, and is not running either.
    fn dim(&mut self) {
        let Some(v) = &mut self.view else { return };
        for (key, k) in v.keys.iter().enumerate() {
            let useless = self.failed.contains(&k.pin.path) || matches!(self.icons.get(&k.pin.path), Some(None));
            let running = self.apps.position(k.id).is_some_and(|i| self.apps.light(i) != Light::Off);
            let off = useless && !running;
            if let Err(e) = v.scene.set_dimmed(key, off) {
                tracing::error!("key {key} not drawn: {e}");
            }
        }
    }

    /// Lets every key say whether its app is running, minimized or in front.
    fn show_lights(&mut self) {
        // The row may be about to change. Then the lights belong to other keys, and are set with the new row.
        let Some(v) = self.view.as_mut().filter(|_| !self.row_due) else { return };
        let light = |k: &Key| match self.apps.position(k.id).map_or(Light::Off, |i| self.apps.light(i)) {
            Light::Off if self.launching.iter().any(|l| l.key == Some(k.id)) => Light::Running,
            other => other,
        };
        let lights: Vec<Light> = v.keys.iter().map(light).collect();
        let open = self.launcher.is_some().then(|| v.keys.iter().position(|k| k.id == KeyId::SEARCH)).flatten();
        // While the launcher is open, that is where the person is.
        let active = open.or_else(|| lights.iter().position(|l| *l == Light::Active));
        let letters = |l: &Light| match l {
            Light::Off => 'o',
            Light::Running => 'r',
            Light::Minimized => 'm',
            Light::Active => 'A',
        };
        tracing::debug!(
            "row {} {} {}",
            lights.len().saturating_sub(1),
            active.map_or("-".into(), key_label),
            lights.iter().skip(1).map(letters).collect::<String>()
        );
        let done = lights
            .iter()
            .enumerate()
            .try_for_each(|(key, l)| v.scene.set_light(&self.gfx, key, *l))
            .and_then(|()| v.scene.set_active(&self.gfx, active));
        if let Err(e) = done {
            tracing::error!("the lights are not right: {e}");
        }
        self.tell_bar();
    }

    /// Follows the mouse from key to key.
    fn name_follows(&mut self, over: Option<usize>) {
        if over == self.tip.over {
            return;
        }
        self.tip.over = over;
        let was_showing = self.tip.on.is_some() || self.tip.hidden.is_some_and(|at| at.elapsed() < NAME_AGAIN);
        match over {
            None => self.hide_name(),
            Some(_) if was_showing => self.show_name(),
            Some(_) => window::after(self.bar, TIMER_NAME, NAME_MS),
        }
    }

    fn hide_name(&mut self) {
        window::cancel(self.bar, TIMER_NAME);
        if self.tip.on.take().is_some() {
            self.tip.hidden = Some(Instant::now());
            if let Some(w) = self.tip.window {
                window::hide(w);
            }
        }
    }

    fn show_name(&mut self) {
        let Some((v, key)) =
            self.view.as_ref().zip(self.tip.over).filter(|_| self.popup.is_none() && self.launcher.is_none())
        else {
            return;
        };
        let (Some(k), Some(place)) = (v.keys.get(key), v.layout.keys.get(key)) else { return };
        let (name, layout, animate) = (self.name_of(k), &v.layout, v.style.animate && self.tip.on.is_none());
        let shown = (|| {
            let window = match self.tip.window {
                Some(w) => w,
                None => window::create_tip(window::instance()?)?,
            };
            self.tip.window = Some(window);
            if self.tip.canvas.is_none() {
                self.tip.canvas = Some(Canvas::new(&self.gfx, window)?);
            }
            let Some(canvas) = &self.tip.canvas else { return Ok(()) };
            let (w, h) = popup_scene::tip(&self.gfx, canvas, &name, layout.scale, animate)?;
            let (x, y) = window::origin(self.bar);
            let screen = v.monitor.rect;
            let left = (x + place.x + place.w / 2 - w / 2).clamp(screen.left, (screen.right - w).max(screen.left));
            let gap = (tokens::FLOAT_GAP * layout.scale).round() as i32;
            let at = RectI { x: left, y: y + layout.pad - gap - h + layout.pad, w, h };
            window::put(window, at, &[RectI { x: 0, y: 0, w, h }])?;
            window::show(window);
            Ok::<(), ::windows::core::Error>(())
        })();
        match shown {
            Ok(()) => self.tip.on = Some(key),
            Err(e) => tracing::error!("the name was not shown: {e}"),
        }
    }

    /// The window the person works in. While a menu of ours has the focus, that is the one from before.
    fn front(&self) -> Option<WindowId> {
        let front = windows::front();
        match &self.popup {
            Some(p) if front.map(|f| f.0) == self.popup_window.map(|w| w.0 as isize) => p.back.map(windows::main_of),
            _ if self.launcher.is_some() && front.map(|f| f.0) == self.launcher_parts.window.map(|w| w.0 as isize) => {
                self.launcher.as_ref().and_then(|l| l.back).map(windows::main_of)
            }
            _ if front.map(|f| f.0) == Some(self.bar.0 as isize) => self.focus_back.map(windows::main_of),
            _ => front.map(windows::main_of),
        }
    }

    fn name_of(&self, key: &Key) -> String {
        // A person may have given a pinned app a name of their own.
        let own = self.names.get(&key.pin.path).filter(|_| !self.apps.is_pinned(key.id));
        own.unwrap_or(&key.pin.name).clone()
    }

    /// Tells a screen reader what is on the bar.
    fn tell_bar(&self) {
        let (Some(a), Some(v)) = (&self.bar_access, &self.view) else { return };
        let (x, y) = window::origin(self.bar);
        let item = |(k, r): (&Key, &RectI)| {
            let light = self.apps.position(k.id).map_or(Light::Off, |i| self.apps.light(i));
            let name = apps::say(&self.name_of(k), light, self.apps.windows_of(k.id).len());
            Item { id: k.id.number(), name, at: RectI { x: r.x + x, y: r.y + y, ..*r }, note: false }
        };
        let focus = self.focus.at().and_then(|at| v.keys.get(at)).map(|k| k.id.number());
        a.show(v.keys.iter().zip(&v.layout.keys).map(item).collect(), focus);
    }

    /// Tells a screen reader what is in the menu.
    fn tell_popup(&self) {
        if let Some(a) = &self.bar_access {
            a.set_open(self.popup.as_ref().map(|p| p.of.id.number()));
        }
        let Some(a) = &self.popup_access else { return };
        let Some(p) = &self.popup else { return a.show(vec![], None) };
        let (x, y) = window::origin(self.bar);
        let (x, y) = (x + p.layout.x, y + p.layout.y);
        let rows = p.menu.rows.iter().enumerate().skip(p.layout.first).zip(&p.layout.rows);
        let items = rows.filter_map(|((i, row), r)| {
            let note = p.menu.command(i).is_none();
            let name = row.say();
            // A line has nothing to say.
            (!name.is_empty()).then(|| Item {
                id: p.menu.id_of(i),
                name,
                at: RectI { x: r.x + x, y: r.y + y, ..*r },
                note,
            })
        });
        a.show(items.collect(), p.menu.over.map(|o| p.menu.id_of(o)));
    }

    fn key_ids(&self) -> Vec<KeyId> {
        self.view.as_ref().map(|v| v.keys.iter().map(|k| k.id).collect()).unwrap_or_default()
    }

    /// A screen reader stands in for the keyboard, so it gets what the keyboard gets.
    fn reader_asks(&mut self, id: i32, ask: Ask) {
        let Some((at, key)) = self
            .view
            .as_ref()
            .and_then(|v| v.keys.iter().enumerate().find(|(_, k)| k.id.number() == id).map(|(at, k)| (at, k.clone())))
        else {
            return;
        };
        if key.id == KeyId::SEARCH && ask != Ask::Focus {
            // It has no menu, and passes the keyboard on by itself.
            return if ask == Ask::Invoke {
                self.toggle_launcher()
            };
        }
        let back = self.menu_back();
        match ask {
            Ask::Invoke => {
                self.close_popup(false);
                self.leave(true);
                self.focus_back = back;
                self.click(key, false, true);
            }
            Ask::Expand => {
                self.leave(false);
                self.open_popup(key, false, back, true);
            }
            Ask::Collapse if self.popup.as_ref().is_some_and(|p| p.of.id == key.id) => self.close_menu(),
            Ask::Collapse => {}
            Ask::Focus => {
                self.close_popup(false);
                self.enter(back, Some(at));
            }
        }
    }

    /// Alt + B: gives the bar the keyboard, or takes it away again.
    fn hotkey(&mut self) {
        if self.focus.at().is_some() {
            return self.leave(true);
        }
        let back = self.menu_back();
        // The bar takes the keyboard before the others hide: Windows lets us pass it on only while we have it.
        let (popup, launcher) = (self.popup.take(), self.launcher.take());
        let ids = self.key_ids();
        let active =
            ids.iter().position(|id| self.apps.position(*id).is_some_and(|i| self.apps.light(i) == Light::Active));
        window::keep_others_back(false);
        self.enter(back, active);
        (self.popup, self.launcher) = (popup, launcher);
        self.close_popup(false);
        self.close_launcher(false);
    }

    /// Gives the bar the keyboard, on this key.
    fn enter(&mut self, back: Option<WindowId>, at: Option<usize>) {
        if self.full_screen.is_some() || !self.focus.enter(&self.key_ids(), at) {
            return;
        }
        self.focus_back = back;
        if window::take_keyboard(self.bar) {
            self.show_focus();
        } else {
            tracing::info!("the bar did not get the keyboard");
            self.leave(false);
        }
    }

    /// `give_back` returns the keyboard to where it was. Not when another window has just taken it.
    fn leave(&mut self, give_back: bool) {
        if self.focus.at().is_none() {
            return;
        }
        self.focus.leave();
        self.show_focus();
        if give_back {
            windows::give_back(self.focus_back);
        }
    }

    fn show_focus(&mut self) {
        let at = self.focus.at();
        tracing::debug!("keyboard on {}", at.map_or("-".into(), key_label));
        self.draw(|s, _| s.set_focus(at));
        self.tell_bar();
        // The name helps here as much as with the mouse, and there is nothing to wait for.
        self.hide_name();
        self.tip.over = at;
        if at.is_some() {
            self.show_name();
        }
    }

    /// Puts the outline back after the row was drawn anew.
    fn keep_focus(&mut self) {
        if self.focus.at().is_some() {
            self.focus.follow(&self.key_ids());
            self.show_focus();
        }
    }

    fn press(&mut self, p: Press) {
        let ids = self.key_ids();
        let Some(what) = self.focus.press(&ids, p) else { return self.show_focus() };
        let key = |id| self.view.as_ref()?.keys.iter().find(|k| k.id == id).cloned();
        match what {
            // Passes the keyboard on by itself, without giving it back in between.
            Do::Click(KeyId::SEARCH) | Do::NewWindow(KeyId::SEARCH) => self.toggle_launcher(),
            Do::Menu(KeyId::SEARCH) => {} // it has none
            Do::Leave => self.leave(true),
            Do::Click(id) | Do::NewWindow(id) => {
                let Some(key) = key(id) else { return };
                self.leave(true);
                self.click(key, what == Do::NewWindow(id), true);
            }
            Do::Menu(id) => {
                let Some(key) = key(id) else { return };
                let back = self.focus_back;
                self.leave(false);
                self.open_popup(key, false, back, true);
            }
        }
    }

    /// Opens the menu of a key, or the list of its windows.
    /// `back` is the window that had the keyboard before, and `by_keys` whether the keyboard opened it.
    fn open_popup(&mut self, of: Key, list: bool, back: Option<WindowId>, by_keys: bool) {
        if of.id == KeyId::SEARCH {
            return; // it has none
        }
        self.close_popup(false);
        self.hide_name();
        let windows = self.apps.windows_of(of.id);
        let mut hung = false;
        let mut menu = if list {
            let rows = windows.into_iter().map(|(id, state)| (id, windows::title(id), state)).collect();
            Menu::list(&self.name_of(&of), rows)
        } else {
            hung = windows.iter().any(|(w, _)| windows::can_force_close(*w));
            Menu::app(self.apps.is_pinned(of.id), windows.len(), hung)
        };
        let what = if list {
            "windows"
        } else if hung {
            "hung menu"
        } else {
            "menu"
        };
        tracing::debug!("{what} of {}", of.pin.path);
        self.menus_opened += 1;
        menu.serial = self.menus_opened;
        if by_keys {
            menu.key(crate::model::menu::Key::Down);
        }
        if let Err(e) = self.try_open(of, list, menu, back, by_keys) {
            self.popup = None;
            if let Err(e) = self.start_over(e) {
                tracing::error!("Frame cannot draw any more: {e}");
                Sender::new(self.bar).send(Event::Quit);
            }
        }
        self.show_looks();
    }

    fn try_open(&mut self, of: Key, list: bool, menu: Menu, back: Option<WindowId>, by_keys: bool) -> Result<()> {
        let Some((v, at)) = self.view.as_ref().and_then(|v| Some((v, v.keys.iter().position(|k| k.id == of.id)?)))
        else {
            return Ok(());
        };
        let window = match self.popup_window {
            Some(w) => w,
            None => popup::create(window::instance()?, self.bar, popup::Which::Menu)?,
        };
        self.popup_window = Some(window);
        let layout = PopupLayout::new(&v.layout, at, &menu, if list { tokens::LIST_W } else { tokens::MENU_W });
        let canvas = Canvas::new(&self.gfx, window)?;
        let (palette, animate) = (&v.style.palette, v.style.animate);
        let scene = PopupScene::new(&self.gfx, &canvas, &layout, &menu, palette, animate, true)?;
        let (place, region) = self.popup_place(&layout);
        let windows = self.apps.windows_of(of.id).into_iter().map(|(w, _)| w).collect();
        let (opened, pressed, closed, going, wheel) = (Instant::now(), None, None, vec![], 0);
        self.popup = Some(Popup {
            of,
            list,
            menu,
            layout,
            scene,
            canvas,
            back,
            opened,
            windows,
            pressed,
            closed,
            going,
            wheel,
            by_keys,
        });
        if self.popup_access.is_none() {
            self.popup_access = Access::new(window, Kind::Menu, Sender::new(self.bar))
                .inspect_err(|e| tracing::error!("screen readers cannot read menus: {e}"))
                .ok();
        }
        self.tell_popup();
        let opened = popup::open(window, place, &region);
        if let Some(a) = &self.popup_access {
            a.tell_menu(true);
        }
        opened
    }

    /// Where the menu goes on the screen, and its shape.
    fn popup_place(&self, l: &PopupLayout) -> (RectI, Vec<RectI>) {
        let (x, y) = window::origin(self.bar);
        (RectI { x: x + l.x, y: y + l.y, w: l.w, h: l.h }, raster::region(&raster::popup(l)))
    }

    /// `give_back` returns the focus to where it was. Not when another window has just taken it.
    fn close_popup(&mut self, give_back: bool) {
        let Some(p) = self.popup.take() else { return };
        // Before hiding: Windows lets us pass on the focus only while we have it.
        if give_back {
            windows::give_back(p.back);
        }
        if let Some(w) = self.popup_window {
            window::hide(w);
        }
        self.tell_popup();
        if let Some(a) = &self.popup_access {
            a.tell_menu(false);
        }
        self.show_looks();
    }

    /// Closes a menu because the person is done with it, and goes back to where they came from: the key, if the keyboard
    /// opened it.
    fn close_menu(&mut self) {
        let Some(p) = &self.popup else { return };
        if !p.by_keys {
            return self.close_popup(true);
        }
        let (id, back) = (p.of.id, p.back);
        // An app that has just gone has no key any more. Then the first one will do.
        let at = self.key_ids().iter().position(|k| *k == id);
        // First the bar, then hide: Windows lets us pass the keyboard on only while we have it.
        let popup = self.popup.take();
        self.enter(back, at);
        self.popup = popup;
        self.close_popup(false);
    }

    /// Draws an open menu again after its rows changed.
    fn redraw_popup(&mut self) {
        let (Some(p), Some(v), Some(window)) = (&mut self.popup, &self.view, self.popup_window) else { return };
        let Some(at) = v.keys.iter().position(|k| k.id == p.of.id) else { return };
        let width = if p.list { tokens::LIST_W } else { tokens::MENU_W };
        p.layout = PopupLayout::new(&v.layout, at, &p.menu, width);
        match PopupScene::new(&self.gfx, &p.canvas, &p.layout, &p.menu, &v.style.palette, false, false) {
            Ok(scene) => p.scene = scene,
            Err(e) => tracing::error!("the menu was not redrawn: {e}"),
        }
        let layout = p.layout.clone();
        let (place, region) = self.popup_place(&layout);
        if let Err(e) = window::put(window, place, &region) {
            tracing::error!("the menu could not be moved: {e}");
        }
        self.tell_popup();
    }

    fn popup_input(&mut self, input: popup::Input) {
        let Some(p) = &mut self.popup else { return };
        let mut chosen = None;
        match input {
            popup::Input::Move(x, y) => {
                if !p.menu.point(p.layout.row_at(x, y)) {
                    return;
                }
            }
            popup::Input::Leave => {
                p.menu.point(None);
            }
            popup::Input::Down(x, y) => {
                p.menu.point(p.layout.row_at(x, y));
                p.pressed = p.target(x, y);
            }
            popup::Input::Up(x, y) => {
                p.menu.point(p.layout.row_at(x, y));
                let pressed = p.pressed.take();
                chosen = p.target(x, y).filter(|t| pressed == Some(*t));
                if matches!(chosen, Some(Command::CloseOne(_))) {
                    chosen = chosen.filter(|_| !p.just_closed_one());
                    p.closed = Some(Instant::now());
                }
            }
            popup::Input::Key(k) => {
                let first = p.menu.first;
                chosen = p.menu.key(k);
                if p.menu.first != first {
                    self.redraw_popup();
                }
            }
            popup::Input::Wheel(by) => {
                p.wheel += by;
                let rows = p.wheel / popup::NOTCH;
                p.wheel %= popup::NOTCH;
                if rows == 0 {
                    return;
                }
                p.menu.scroll(rows);
                p.menu.point(None);
                self.redraw_popup();
            }
            popup::Input::Close => return self.close_menu(),
            popup::Input::Lost => return self.close_popup(false),
        }
        self.mark_popup();
        if let Some(c) = chosen {
            self.choose(c);
        }
    }

    /// Shows and tells which row is marked.
    fn mark_popup(&mut self) {
        if let Some(p) = &mut self.popup
            && let Err(e) = p.scene.mark(&p.menu)
        {
            tracing::error!("the menu is not right: {e}");
        }
        self.tell_popup();
    }

    fn choose(&mut self, c: Command) {
        let Some(of) = self.popup.as_ref().map(|p| p.of.clone()) else { return };
        let mut windows = self.popup.as_ref().map(|p| p.windows.clone()).unwrap_or_default();
        windows.retain(|w| self.apps.key_of(*w).is_some_and(|k| Some(k) == self.apps.position(of.id)));
        match c {
            Command::CloseOne(w) => return windows::close(w), // the list stays, and the row goes with the window
            Command::Show(w) => {
                self.close_popup(false);
                return windows::raise(w);
            }
            _ => self.close_popup(true),
        }
        match c {
            Command::NewWindow => self.launch(&of),
            Command::CloseAll => windows.into_iter().for_each(windows::close),
            Command::ForceClose => {
                if let Some(w) = windows.into_iter().find(|w| windows::can_force_close(*w)) {
                    windows::force_close(w);
                }
            }
            Command::Pin | Command::Unpin => self.pin(&of, c == Command::Pin),
            Command::CloseOne(_) | Command::Show(_) => {}
        }
    }

    fn pin(&mut self, key: &Key, on: bool) {
        self.apps.rename(key.id, self.name_of(key));
        self.config.pinned = self.apps.pin(key.id, on);
        self.apps.sweep();
        let pin = config::Pin { name: self.name_of(key), path: key.pin.path.clone() };
        if let Err(e) = config::change_pin(&self.config_dir, &pin, on) {
            tracing::error!("the pinned apps were not saved, so this lasts only until Frame quits: {e}");
        }
        self.redo_row();
    }

    fn listed_window_gone(&mut self, id: WindowId) {
        let Some(p) = &mut self.popup else { return };
        if p.just_closed_one() && p.menu.rows.len() > 1 {
            p.going.push(id);
            window::after(self.bar, TIMER_LIST, DOUBLE_CLICK.as_millis() as u32);
            return;
        }
        if p.list && p.menu.gone(id) {
            if p.menu.rows.is_empty() { self.close_menu() } else { self.redraw_popup() }
        }
    }

    fn mouse(&mut self, kind: Mouse, x: i32, y: i32, at: u32, extra: bool) {
        // A press on the bar closes an open menu, like a press anywhere else. The bar never takes the focus, so the
        // menu does not notice by itself.
        if matches!(kind, Mouse::Down | Mouse::MenuDown) {
            let on = self.view.as_ref().and_then(|v| Some(v.keys.get(v.layout.key_at(x, y)?)?.id));
            // The second half of the double click that opened it leaves it open.
            let again =
                on == Some(KeyId::SEARCH) && self.launcher.as_ref().is_some_and(|l| l.opened.elapsed() < DOUBLE_CLICK);
            self.launcher_just_closed = self.launcher.is_some();
            if !again {
                self.close_launcher(true);
            }
            let again = self.popup.as_ref().is_some_and(|p| {
                Some(p.of.id) == on && p.list == (kind == Mouse::Down) && p.opened.elapsed() < DOUBLE_CLICK
            });
            if !again {
                self.just_closed = self.popup.as_ref().map(|p| (p.of.id, p.list));
                self.close_popup(true);
            }
        }
        let Some(v) = &self.view else { return };
        let key = v.layout.key_at(x, y);
        if kind == Mouse::MenuUp {
            let closed = self.just_closed.take();
            if let Some(key) = key.and_then(|k| v.keys.get(k)).cloned()
                && closed != Some((key.id, false))
                && self.popup.is_none()
            {
                let back = self.menu_back();
                self.open_popup(key, false, back, false);
            }
            return;
        }
        let clicked = self.pointer.on(
            match kind {
                Mouse::Move => Input::Move(key),
                Mouse::Leave => Input::Leave,
                Mouse::Down => Input::Down(key),
                Mouse::Up => Input::Up(key),
                Mouse::Cancel | Mouse::MenuDown | Mouse::MenuUp => Input::Cancel,
            },
            at,
        );
        self.show_looks();
        match kind {
            Mouse::Move => self.name_follows(key),
            Mouse::Leave => self.name_follows(None),
            // It has done its work once the person presses. It comes back on the next key.
            _ => self.hide_name(),
        }
        // While the row is about to change, the model is ahead of what the person sees. Go by what they see.
        let Some(key) = clicked.and_then(|k| self.view.as_ref()?.keys.get(k)).cloned() else { return };
        self.click(key, extra, false);
    }

    /// What has the keyboard, for giving it back after a menu. Another menu passes on what it was told.
    fn menu_back(&self) -> Option<WindowId> {
        match &self.popup {
            Some(p) => p.back,
            None if self.launcher.is_some() => self.launcher.as_ref().and_then(|l| l.back),
            None if self.focus.at().is_some() => self.focus_back,
            None => windows::front_of_others(),
        }
    }

    /// Does what a click on a key means now. `extra` asks for another window of the app.
    fn click(&mut self, key: Key, extra: bool, by_keys: bool) {
        if key.id == KeyId::SEARCH {
            // The press that closed it must not open it again.
            if !std::mem::take(&mut self.launcher_just_closed) || by_keys {
                self.toggle_launcher();
            }
            return;
        }
        // That depends on what is open and in front, so make sure of both.
        let dead: Vec<WindowId> = self.apps.windows().filter(|w| !windows::exists(*w)).collect();
        for w in dead {
            self.window(Notice::Gone(w));
        }
        let front = if by_keys { self.focus_back.map(windows::main_of) } else { self.front() };
        self.apps.on(Change::Front(front));
        let action = self.apps.position(key.id).map_or(Action::Launch, |i| self.apps.click(i));
        match action {
            Action::Raise(id) if !extra => windows::raise(id),
            Action::Minimize(id) if !extra => windows::minimize(id),
            Action::List if !extra => {
                if self.just_closed.take() != Some((key.id, true)) || by_keys {
                    let back = if by_keys { self.focus_back } else { self.menu_back() };
                    self.open_popup(key, true, back, by_keys);
                }
            }
            _ => self.launch(&key),
        }
    }

    fn show_looks(&mut self) {
        let Some(v) = &mut self.view else { return };
        // The key whose menu is open stays lit.
        let open = self.popup.as_ref().and_then(|p| v.keys.iter().position(|k| k.id == p.of.id));
        let look = |key| match self.pointer.look(key) {
            Look::Normal if open == Some(key) => Look::Hover,
            other => other,
        };
        for key in 0..v.layout.keys.len() {
            if let Err(e) = v.scene.set_look(&self.gfx, key, look(key)) {
                tracing::error!("key {key} not drawn: {e}");
            }
        }
    }

    /// Changes something small on screen. A failure is logged; the next rebuild puts it right.
    fn draw(&mut self, change: impl FnOnce(&mut Scene, &Gfx) -> Result<()>) {
        if let Some(v) = &mut self.view
            && let Err(e) = change(&mut v.scene, &self.gfx)
        {
            tracing::error!("not drawn: {e}");
        }
    }

    /// Puts icons on the keys: those of one app, or all that are here.
    fn dress(&mut self, only: Option<&str>) {
        let Some(v) = &mut self.view else { return };
        for (key, k) in v.keys.iter().enumerate().filter(|(_, k)| only.is_none_or(|o| o == k.pin.path)) {
            let pin = &k.pin;
            let done = if k.id == KeyId::SEARCH {
                v.scene.set_glyph(&self.gfx, key, Glyph::Search)
            } else {
                match self.icons.get(&pin.path) {
                    Some(Some(bits)) => v.scene.set_icon(&self.gfx, key, bits.clone()),
                    Some(None) => v.scene.set_missing(&self.gfx, key, &pin.name),
                    None => Ok(()),
                }
            };
            if let Err(e) = done {
                tracing::error!("icon {key} not shown: {e}");
            }
        }
        if !self.icons_ready && v.keys.iter().skip(1).all(|k| self.icons.contains_key(&k.pin.path)) {
            self.icons_ready = true;
            tracing::info!("icons_ms={}", status::age_ms());
        }
    }

    fn wanted_monitor(&self) -> Option<Monitor> {
        monitor::choose(&monitor::list(), &self.config.monitor).cloned()
    }

    /// After the displays stopped changing. Moving the bar can itself report a change, so do nothing if all is well.
    fn settle(&mut self) -> Result<()> {
        let now = self.wanted_monitor();
        let style = self.style();
        if self.view.as_ref().is_some_and(|v| Some(&v.monitor) == now.as_ref() && v.style == style) {
            self.reveal();
            return Ok(());
        }
        self.rebuild().or_else(|e| self.start_over(e))
    }

    /// The drawing device may be lost. Makes a new one and draws once more; if that fails too, the caller gives up.
    fn start_over(&mut self, e: ::windows::core::Error) -> Result<()> {
        tracing::error!("drawing failed, starting over: {e}");
        self.close_launcher(true);
        self.close_popup(true);
        self.hide_name();
        self.tip.canvas = None;
        self.view = None;
        self.canvas = None;
        self.gfx = Gfx::new()?;
        self.rebuild()
    }

    /// Draws the bar for the monitors as they are now. Without any monitor it stays hidden until one appears.
    fn rebuild(&mut self) -> Result<()> {
        self.guard = None;
        self.granted = None;
        for m in monitor::list() {
            tracing::info!(
                "monitor {} {}x{} at {},{} dpi {}",
                m.id,
                m.width(),
                m.height(),
                m.rect.left,
                m.rect.top,
                m.dpi
            );
        }
        let Some(monitor) = self.wanted_monitor() else {
            tracing::warn!("no monitor connected");
            self.view = None;
            self.space = None;
            window::hide(self.bar);
            return Ok(());
        };
        self.compose(monitor)?;
        self.place();
        self.reveal();
        self.keep_focus();
        window::after(self.bar, TIMER_SPACE, SPACE_MS);
        Ok(())
    }

    /// Redraws the row if other apps are on it than before.
    fn show_row(&mut self) -> Result<()> {
        let Some(v) = &self.view else { return Ok(()) };
        // More apps than fit are left out, so compare only what is shown.
        let shown = v.keys.len().saturating_sub(1);
        let same =
            self.apps.keys().take(shown).eq(v.keys.iter().skip(1)) && (v.full || self.apps.keys().count() == shown);
        if !same {
            let monitor = v.monitor.clone();
            self.hide_name();
            self.tip.over = None;
            self.pointer = Pointer::default();
            self.compose(monitor)?;
            self.place();
            // An open menu moves along with its key, and closes only if that is gone.
            match &self.popup {
                Some(p) if self.key_ids().contains(&p.of.id) => self.redraw_popup(),
                Some(_) => self.close_menu(),
                None => {}
            }
            self.move_launcher();
            self.keep_focus();
        }
        self.show_lights();
        Ok(())
    }

    /// Draws the bar for this monitor and the apps as they are now, in place of what was there.
    fn compose(&mut self, monitor: Monitor) -> Result<()> {
        let scale = monitor.scale();
        let metrics = tokens::metrics(self.config.size, monitor.height() as f32 / scale);
        let mut keys: Vec<Key> = vec![Self::search_key()];
        keys.extend(self.apps.keys().cloned());
        let layout = Layout::new(monitor.width(), scale, metrics, keys.len());
        let left_out = keys.len() - layout.keys.len();
        if left_out > 0 {
            tracing::warn!("{left_out} apps do not fit on this monitor");
        }
        keys.truncate(layout.keys.len());
        if self.icons_px != layout.icon {
            self.icons.clear();
            self.icons_asked.clear();
            self.icons_px = layout.icon;
        }
        let missing: Vec<String> =
            keys.iter().skip(1).map(|k| k.pin.path.clone()).filter(|p| self.icons_asked.insert(p.clone())).collect();

        let shape = raster::bar(&layout);
        let style = self.style();
        if self.canvas.is_none() {
            self.canvas = Some(Canvas::new(&self.gfx, self.bar)?);
        }
        let Some(canvas) = &self.canvas else { return Ok(()) };
        let scene = Scene::new(&self.gfx, canvas, &layout, &shape, &style.palette)?;
        let region = raster::region(&shape);
        self.view = Some(View { monitor, layout, style, scene, region, keys, full: left_out > 0 });
        self.row_due = false;
        self.dress(None);
        self.dim();
        self.show_clock();
        self.show_battery();
        self.show_lights();
        self.draw(|s, _| {
            s.animate(style.animate);
            Ok(())
        });
        if !missing.is_empty() {
            icons::load(missing, self.icons_px, self.icon_cache.clone(), icons::Again::Always, Sender::new(self.bar));
        }
        Ok(())
    }
}
