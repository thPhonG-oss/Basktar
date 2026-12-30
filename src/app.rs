//! Owns everything and routes events. Runs only on the UI thread.
mod bar;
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
        icons,
        launch::{self, Outcome},
        monitor::{self, Monitor},
        popup,
        status::{self, BatteryNotice},
        taskbar::{self, Guard},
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
use bar::Bar;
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
        /// The window it was looking at.
        from: isize,
        kind: Kind,
        id: i32,
        ask: Ask,
    },
    /// A key press while the bar has the keyboard.
    Press(Press),
    /// Another window has the keyboard now. Holds the bar that had it.
    KeyboardLost(isize),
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
    /// Position inside the window of this bar, and the time of the message.
    Mouse {
        bar: isize,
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
    /// The place of the bar it belongs to.
    bar: usize,
    /// The key whose name is showing.
    on: Option<usize>,
    /// The key under the mouse, while its name may show.
    over: Option<usize>,
    hidden: Option<Instant>,
}

/// An open menu or list of windows.
struct Popup {
    of: Key,
    /// The place of the bar it stands on.
    bar: usize,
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

/// For the log: on the main bar the search key comes first, and the apps count from 0.
fn key_label(bar: usize, key: usize) -> String {
    match (bar, key) {
        (0, 0) => "search".into(),
        (0, _) => (key - 1).to_string(),
        _ => format!("{key} of bar {bar}"),
    }
}

pub struct App {
    config: Config,
    /// The window of the main bar, which takes all events and timers.
    host: HWND,
    gfx: Gfx,
    /// The main bar, which is always there, and one for each other monitor.
    bars: Vec<Bar>,
    apps: Apps,
    _tracker: Option<Tracker>,
    /// The row of keys is out of date, and a timer is running to redo it.
    row_due: bool,
    launching: Vec<Launching>,
    /// Apps that could not be started, by path.
    failed: HashSet<String>,
    /// Icons by path and size, since monitors differ in scale. None for an app without one.
    icons: HashMap<(String, i32), Option<Vec<u8>>>,
    /// Those that have been asked for.
    icons_asked: HashSet<(String, i32)>,
    icons_ready: bool,
    guard: Option<Guard>,
    _battery: Option<BatteryNotice>,
    launcher: Option<Launcher>,
    launcher_parts: LauncherParts,
    /// For what Frame keeps between runs.
    data_dir: PathBuf,
    /// Where the keyboard is, while a bar has it, and the place of that bar.
    focus: Focus,
    focus_on: usize,
    /// The window that had the keyboard before the bar.
    focus_back: Option<WindowId>,
    /// What a screen reader sees of the menu.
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
    just_closed: Option<(usize, KeyId, bool)>,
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
            host: bar,
            gfx: Gfx::new()?,
            bars: vec![Bar::main(bar, edge)],
            apps,
            _tracker: None,
            row_due: false,
            launching: vec![],
            failed: HashSet::new(),
            icons: HashMap::new(),
            icons_asked: HashSet::new(),
            icons_ready: false,
            guard: None,
            _battery: BatteryNotice::new(bar)
                .inspect_err(|e| tracing::error!("the battery level will not be updated: {e}"))
                .ok(),
            launcher: None,
            launcher_parts: LauncherParts::default(),
            data_dir: home.data.clone(),
            focus: Focus::default(),
            focus_on: 0,
            focus_back: None,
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
        if app.config.every_monitor {
            window::hear_of_monitors(bar);
        }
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
            Event::Reader { kind: Kind::Results, id, ask, .. } => self.launcher_asked(id, ask),
            Event::Reader { from, kind: Kind::Bar, id, ask } => self.reader_asks(from, id, ask),
            Event::Reader { kind: Kind::Menu, id, ask, .. } => {
                let Some(p) = &mut self.popup else { return ControlFlow::Continue(()) };
                let Some(row) = p.menu.row_of(id) else { return ControlFlow::Continue(()) };
                p.menu.point(Some(row));
                match (ask, p.menu.command(row)) {
                    (Ask::Invoke, Some(c)) => self.choose(c),
                    _ => self.mark_popup(),
                }
            }
            Event::Press(p) => self.press(p),
            // The keyboard may have gone from one bar to another.
            Event::KeyboardLost(from) if self.bar_of(from) == Some(self.focus_on) => self.leave(false),
            Event::KeyboardLost(_) => {}
            Event::Name { path, name } => {
                self.names.insert(path, name);
            }
            Event::DisplayChanged => {
                self.leave(true);
                self.close_launcher(true);
                self.close_popup(true);
                self.hide_name();
                let there = monitor::list();
                for b in &mut self.bars {
                    if b.view.as_ref().is_none_or(|v| !there.contains(&v.monitor)) {
                        b.show(false);
                    }
                    b.pointer.on(Input::Cancel, 0);
                }
                self.show_looks();
                window::after(self.host, TIMER_SETTLE, SETTLE_MS);
            }
            Event::Targets(targets) => self.look_around(&targets),
            Event::Window(n) => self.window(n),
            Event::AppBar { code: ABN_FULLSCREENAPP } => self.reveal(),
            Event::AppBar { code: ABN_POSCHANGED | ABN_STATECHANGE } => self.reserve(),
            Event::AppBar { .. } => {}
            Event::ShellRestarted => {
                tracing::info!("the Windows shell has restarted");
                self.bars.iter_mut().for_each(|b| b.space = None);
                self.guard = None;
                self.watch_taskbar();
                self.reveal();
                self.reserve();
            }
            Event::TaskbarMoved(taskbar) => {
                for b in &self.bars {
                    if let (Some(edge), Some(v)) = (b.edge, &b.view) {
                        taskbar::stay_above(taskbar, edge, b.window, &v.monitor.rect);
                    }
                }
            }
            Event::Timer(TIMER_SPACE) => self.reserve(),
            Event::Timer(TIMER_MINUTE) | Event::TimeChanged => self.show_clock(),
            Event::BatteryChanged => self.show_battery(),
            Event::SettingChanged => {
                self.show_clock();
                if self.bars[0].view.as_ref().is_some_and(|v| v.style != self.style()) {
                    window::after(self.host, TIMER_SETTLE, SETTLE_MS);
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
            Event::Mouse { bar, kind, x, y, at, extra } => {
                // Its bar may have gone with its monitor.
                if let Some(b) = self.bar_of(bar) {
                    self.mouse(b, kind, x, y, at, extra);
                }
            }
            Event::Launched { path, outcome } => self.launched(&path, outcome),
            Event::Icon { path, px, result } => {
                if let Err(e) = &result {
                    tracing::warn!("no icon for {path}: {e}");
                }
                let icon = result.ok();
                let of = (path, px);
                if self.icons_asked.contains(&of) {
                    self.icons.insert(of.clone(), icon.clone());
                    (0..self.bars.len()).for_each(|b| self.dress(b, Some(&of)));
                }
                self.launcher_icon(&of.0, px, icon);
            }
            Event::Timer(id) => tracing::warn!("unknown timer {id}"),
        }
        ControlFlow::Continue(())
    }

    /// The place of the bar with this window.
    fn bar_of(&self, window: isize) -> Option<usize> {
        self.bars.iter().position(|b| b.window.0 as isize == window)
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
        self.bars[0].draw(&self.gfx, |s, g| s.set_clock(g, &text));
        window::after(self.host, TIMER_MINUTE, ms);
    }

    fn show_battery(&mut self) {
        let level = status::battery();
        tracing::debug!("battery {}", level.map_or("none".into(), |p| format!("{p}%")));
        self.bars[0].draw(&self.gfx, |s, g| s.set_battery(g, level));
    }

    /// Reserves space under the bars and moves them to where it was given.
    ///
    /// Windows holds up every window on the desktop for about half a second when the work area changes, so this
    /// waits until the bars and their icons are on screen.
    fn reserve(&mut self) {
        for b in 0..self.bars.len() {
            self.bars[b].reserve();
            // Only now is it known where the keys are.
            self.tell_bar(b);
        }
    }

    /// Keeps the hidden Windows taskbar below the bars.
    fn watch_taskbar(&mut self) {
        if self.bars[0].edge.is_some() && self.guard.is_none() {
            self.guard = Guard::new(Sender::new(self.host))
                .inspect_err(|e| tracing::error!("the screen edge is not guarded: {e}"))
                .ok();
        }
    }

    /// Shows the bars, except where something is full screen. Called whenever that may have changed.
    fn reveal(&mut self) {
        self.reveal_under(windows::front());
    }

    fn reveal_under(&mut self, front: Option<WindowId>) {
        let front = HWND(front.map_or(0, |f| f.0) as _);
        self.bars.iter_mut().for_each(|b| b.reveal(front));
        let covered = |b: usize| self.bars[b].full_screen.is_some();
        let (launcher, focus, tip) = (covered(0), covered(self.focus_on), covered(self.tip.bar));
        let popup = self.popup.as_ref().is_some_and(|p| covered(p.bar));
        if launcher {
            self.close_launcher(false);
        }
        if focus {
            self.leave(false);
        }
        if popup {
            self.close_popup(false);
        }
        if tip {
            self.hide_name();
        }
    }

    /// Finds out what is open now.
    fn look_around(&mut self, targets: &[Option<String>]) {
        self.apps = Apps::new(&self.config.pinned, targets);
        self.apps.set_screens(self.bars.iter().filter_map(|b| Some(b.view.as_ref()?.monitor.screen())).collect());
        for w in windows::snapshot() {
            self.apps.on(Change::Opened(w));
        }
        self.apps.on(Change::Front(self.front()));
        if let Err(e) = self.show_row() {
            tracing::error!("the open apps are not shown: {e}");
        }
    }

    fn window(&mut self, n: Notice) {
        // A film can end while the person works on another monitor. Then no other window comes to the front.
        if let Notice::Gone(id) | Notice::Minimized(id, true) | Notice::Moved(id) = n
            && self.bars.iter().any(|b| b.full_screen.is_some_and(|f| f.0 as isize == id.0))
        {
            self.reveal();
        }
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
                window::after(self.host, TIMER_HUNG, HUNG_MS);
                return;
            }
            Notice::Gone(id) => {
                self.listed_window_gone(id);
                self.apps.on(Change::Closed(id))
            }
            Notice::Minimized(id, on) => self.apps.on(Change::Minimized(id, on)),
            Notice::Moved(id) => self.apps.on(Change::Moved(id, windows::middle(id))),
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
            window::after(self.host, TIMER_SWEEP, SWEEP_MS);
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
            window::after(self.host, TIMER_ROW, ROW_MS);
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
        launch::start(key.pin.path.clone(), Sender::new(self.host));
    }

    fn wait_for_launches(&self) {
        if let Some(next) = self.launching.iter().map(|l| l.until).min() {
            let ms = next.saturating_duration_since(Instant::now()).as_millis() as u32;
            window::after(self.host, TIMER_LAUNCH, ms + 10);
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
        for v in self.bars.iter_mut().filter_map(|b| b.view.as_mut()) {
            for (key, k) in v.keys.iter().enumerate() {
                let icon = self.icons.get(&(k.pin.path.clone(), v.layout.icon));
                let useless = self.failed.contains(&k.pin.path) || matches!(icon, Some(None));
                if let Err(e) = v.scene.set_dimmed(key, useless && !self.apps.is_running(k.id)) {
                    tracing::error!("key {key} not drawn: {e}");
                }
            }
        }
    }

    /// Lets every key say whether its app is running, minimized or in front.
    fn show_lights(&mut self) {
        // The row may be about to change. Then the lights belong to other keys, and are set with the new row.
        if !self.row_due {
            (0..self.bars.len()).for_each(|b| self.show_lights_on(b));
        }
    }

    fn show_lights_on(&mut self, b: usize) {
        let light = |k: &Key| match self.apps.position(k.id).map_or(Light::Off, |i| self.apps.light(i, b)) {
            Light::Off if self.launching.iter().any(|l| l.key == Some(k.id)) => Light::Running,
            other => other,
        };
        let Some(v) = &mut self.bars[b].view else { return };
        let lights: Vec<Light> = v.keys.iter().map(light).collect();
        let search = v.keys.iter().position(|k| k.id == KeyId::SEARCH);
        // While the launcher is open, that is where the person is, and nowhere else.
        let active = if self.launcher.is_some() { search } else { lights.iter().position(|l| *l == Light::Active) };
        let letters = |l: &Light| match l {
            Light::Off => 'o',
            Light::Running => 'r',
            Light::Minimized => 'm',
            Light::Active => 'A',
        };
        let apps = &lights[usize::from(search.is_some())..];
        tracing::debug!(
            "{} {} {} {}",
            if b == 0 { "row".into() } else { format!("bar {b}:") },
            apps.len(),
            active.map_or("-".into(), |a| if b == 0 { key_label(b, a) } else { a.to_string() }),
            apps.iter().map(letters).collect::<String>()
        );
        let done = lights
            .iter()
            .enumerate()
            .try_for_each(|(key, l)| v.scene.set_light(&self.gfx, key, *l))
            .and_then(|()| v.scene.set_active(&self.gfx, active));
        if let Err(e) = done {
            tracing::error!("the lights are not right: {e}");
        }
        self.tell_bar(b);
    }

    /// Follows the mouse from key to key, also to another bar.
    fn name_follows(&mut self, b: usize, over: Option<usize>) {
        // Leaving one bar may be reported after arriving on the next.
        if (b, over) == (self.tip.bar, self.tip.over) || (b != self.tip.bar && over.is_none()) {
            return;
        }
        (self.tip.bar, self.tip.over) = (b, over);
        let was_showing = self.tip.on.is_some() || self.tip.hidden.is_some_and(|at| at.elapsed() < NAME_AGAIN);
        match over {
            None => self.hide_name(),
            Some(_) if was_showing => self.show_name(),
            Some(_) => window::after(self.host, TIMER_NAME, NAME_MS),
        }
    }

    fn hide_name(&mut self) {
        window::cancel(self.host, TIMER_NAME);
        if self.tip.on.take().is_some() {
            self.tip.hidden = Some(Instant::now());
            if let Some(w) = self.tip.window {
                window::hide(w);
            }
        }
    }

    fn show_name(&mut self) {
        let Some((v, key)) = self.bars[self.tip.bar]
            .view
            .as_ref()
            .zip(self.tip.over)
            .filter(|_| self.popup.is_none() && self.launcher.is_none())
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
            let (x, y) = window::origin(self.bars[self.tip.bar].window);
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
            _ if front.is_some_and(|f| self.bar_of(f.0).is_some()) => self.focus_back.map(windows::main_of),
            _ => front.map(windows::main_of),
        }
    }

    fn name_of(&self, key: &Key) -> String {
        // A person may have given a pinned app a name of their own.
        let own = self.names.get(&key.pin.path).filter(|_| !self.apps.is_pinned(key.id));
        own.unwrap_or(&key.pin.name).clone()
    }

    /// Tells a screen reader what is on this bar.
    fn tell_bar(&self, b: usize) {
        let bar = &self.bars[b];
        let (Some(a), Some(v)) = (&bar.access, &bar.view) else { return };
        let (x, y) = window::origin(bar.window);
        let item = |(k, r): (&Key, &RectI)| {
            let light = self.apps.position(k.id).map_or(Light::Off, |i| self.apps.light(i, b));
            let name = apps::say(&self.name_of(k), light, self.apps.windows_on(k.id, b).len());
            Item { id: k.id.number(), name, at: RectI { x: r.x + x, y: r.y + y, ..*r }, note: false }
        };
        let focus = self.focus.at().filter(|_| self.focus_on == b);
        let focus = focus.and_then(|at| v.keys.get(at)).map(|k| k.id.number());
        a.show(v.keys.iter().zip(&v.layout.keys).map(item).collect(), focus);
    }

    fn bar_view(&self, b: usize) -> Option<&View> {
        self.bars.get(b)?.view.as_ref()
    }

    /// Tells a screen reader what is in the menu.
    fn tell_popup(&self) {
        for (b, bar) in self.bars.iter().enumerate() {
            if let Some(a) = &bar.access {
                a.set_open(self.popup.as_ref().filter(|p| p.bar == b).map(|p| p.of.id.number()));
            }
        }
        let Some(a) = &self.popup_access else { return };
        let Some(p) = &self.popup else { return a.show(vec![], None) };
        let (x, y) = window::origin(self.bars[p.bar].window);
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

    /// A screen reader stands in for the keyboard, so it gets what the keyboard gets.
    fn reader_asks(&mut self, from: isize, id: i32, ask: Ask) {
        let Some(b) = self.bar_of(from) else { return };
        let Some(at) = self.bars[b].keys().iter().position(|k| k.id.number() == id) else { return };
        let key = self.bars[b].keys()[at].clone();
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
                self.click(b, key, false, true);
            }
            Ask::Expand => {
                self.leave(false);
                self.open_popup(b, key, false, back, true);
            }
            Ask::Collapse if self.popup.as_ref().is_some_and(|p| p.of.id == key.id) => self.close_menu(),
            Ask::Collapse => {}
            Ask::Focus => {
                self.close_popup(false);
                self.enter(b, back, Some(at));
            }
        }
    }

    /// Alt + B: gives the bar where the person works the keyboard, or takes it away again.
    fn hotkey(&mut self) {
        if self.focus.at().is_some() {
            return self.leave(true);
        }
        let back = self.menu_back();
        // The bar takes the keyboard before the others hide: Windows lets us pass it on only while we have it.
        let (popup, launcher) = (self.popup.take(), self.launcher.take());
        let here = self.apps.front_screen();
        let b = if self.bars.get(here).is_some_and(|b| b.full_screen.is_none()) { here } else { 0 };
        let is_active = |id: &KeyId| self.apps.position(*id).is_some_and(|i| self.apps.light(i, b) == Light::Active);
        let active = self.bars[b].ids().iter().position(is_active);
        window::keep_others_back(false);
        self.enter(b, back, active);
        (self.popup, self.launcher) = (popup, launcher);
        self.close_popup(false);
        self.close_launcher(false);
    }

    /// Gives this bar the keyboard, on this key.
    fn enter(&mut self, b: usize, back: Option<WindowId>, at: Option<usize>) {
        if self.bars[b].full_screen.is_some() || !self.focus.enter(&self.bars[b].ids(), at) {
            return;
        }
        (self.focus_back, self.focus_on) = (back, b);
        if window::take_keyboard(self.bars[b].window) {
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
        let b = self.focus_on;
        tracing::debug!("keyboard on {}", at.map_or("-".into(), |a| key_label(b, a)));
        self.bars[b].draw(&self.gfx, |s, _| s.set_focus(at));
        self.tell_bar(b);
        // The name helps here as much as with the mouse, and there is nothing to wait for.
        self.hide_name();
        (self.tip.bar, self.tip.over) = (b, at);
        if at.is_some() {
            self.show_name();
        }
    }

    /// Puts the outline back after the row was drawn anew.
    fn keep_focus(&mut self) {
        if self.focus.at().is_some() {
            self.focus.follow(&self.bars[self.focus_on].ids());
            self.show_focus();
        }
    }

    fn press(&mut self, p: Press) {
        let b = self.focus_on;
        let Some(what) = self.focus.press(&self.bars[b].ids(), p) else { return self.show_focus() };
        let key = |id| self.bars[b].keys().iter().find(|k| k.id == id).cloned();
        match what {
            // Passes the keyboard on by itself, without giving it back in between.
            Do::Click(KeyId::SEARCH) | Do::NewWindow(KeyId::SEARCH) => self.toggle_launcher(),
            Do::Menu(KeyId::SEARCH) => {} // it has none
            Do::Leave => self.leave(true),
            Do::Click(id) | Do::NewWindow(id) => {
                let Some(key) = key(id) else { return };
                self.leave(true);
                self.click(b, key, what == Do::NewWindow(id), true);
            }
            Do::Menu(id) => {
                let Some(key) = key(id) else { return };
                let back = self.focus_back;
                self.leave(false);
                self.open_popup(b, key, false, back, true);
            }
        }
    }

    /// Opens the menu of a key, or the list of its windows.
    /// `back` is the window that had the keyboard before, and `by_keys` whether the keyboard opened it.
    fn open_popup(&mut self, b: usize, of: Key, list: bool, back: Option<WindowId>, by_keys: bool) {
        if of.id == KeyId::SEARCH {
            return; // it has none
        }
        self.close_popup(false);
        self.hide_name();
        let windows = self.apps.windows_on(of.id, b);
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
        if let Err(e) = self.try_open(b, of, list, menu, back, by_keys) {
            self.popup = None;
            if let Err(e) = self.start_over(e) {
                tracing::error!("Frame cannot draw any more: {e}");
                Sender::new(self.host).send(Event::Quit);
            }
        }
        self.show_looks();
    }

    fn try_open(
        &mut self,
        b: usize,
        of: Key,
        list: bool,
        menu: Menu,
        back: Option<WindowId>,
        by_keys: bool,
    ) -> Result<()> {
        let (Some(v), Some(at)) = (&self.bars[b].view, self.bars[b].position(of.id)) else { return Ok(()) };
        let window = match self.popup_window {
            Some(w) => w,
            None => popup::create(window::instance()?, self.host, popup::Which::Menu)?,
        };
        self.popup_window = Some(window);
        let layout = PopupLayout::new(&v.layout, at, &menu, if list { tokens::LIST_W } else { tokens::MENU_W });
        let canvas = Canvas::new(&self.gfx, window)?;
        let (palette, animate) = (&v.style.palette, v.style.animate);
        let scene = PopupScene::new(&self.gfx, &canvas, &layout, &menu, palette, animate, true)?;
        let (place, region) = self.popup_place(b, &layout);
        let windows = self.apps.windows_on(of.id, b).into_iter().map(|(w, _)| w).collect();
        let (opened, pressed, closed, going, wheel) = (Instant::now(), None, None, vec![], 0);
        self.popup = Some(Popup {
            of,
            bar: b,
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
            self.popup_access = Access::new(window, Kind::Menu, Sender::new(self.host))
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
    fn popup_place(&self, b: usize, l: &PopupLayout) -> (RectI, Vec<RectI>) {
        let (x, y) = window::origin(self.bars[b].window);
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
        let (b, id, back) = (p.bar, p.of.id, p.back);
        // An app that has just gone has no key any more. Then the first one will do.
        let at = self.bars[b].position(id);
        // First the bar, then hide: Windows lets us pass the keyboard on only while we have it.
        let popup = self.popup.take();
        self.enter(b, back, at);
        self.popup = popup;
        self.close_popup(false);
    }

    /// Draws an open menu again after its rows changed.
    fn redraw_popup(&mut self) {
        let (Some(p), Some(window)) = (&mut self.popup, self.popup_window) else { return };
        let bar = &self.bars[p.bar];
        let (Some(v), Some(at)) = (&bar.view, bar.position(p.of.id)) else { return };
        let width = if p.list { tokens::LIST_W } else { tokens::MENU_W };
        p.layout = PopupLayout::new(&v.layout, at, &p.menu, width);
        match PopupScene::new(&self.gfx, &p.canvas, &p.layout, &p.menu, &v.style.palette, false, false) {
            Ok(scene) => p.scene = scene,
            Err(e) => tracing::error!("the menu was not redrawn: {e}"),
        }
        let (b, layout) = (p.bar, p.layout.clone());
        let (place, region) = self.popup_place(b, &layout);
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
            window::after(self.host, TIMER_LIST, DOUBLE_CLICK.as_millis() as u32);
            return;
        }
        if p.list && p.menu.gone(id) {
            if p.menu.rows.is_empty() { self.close_menu() } else { self.redraw_popup() }
        }
    }

    fn mouse(&mut self, b: usize, kind: Mouse, x: i32, y: i32, at: u32, extra: bool) {
        // A press on the bar closes an open menu, like a press anywhere else. The bar never takes the focus, so the
        // menu does not notice by itself.
        if matches!(kind, Mouse::Down | Mouse::MenuDown) {
            let on = self.bar_view(b).and_then(|v| Some(v.keys.get(v.layout.key_at(x, y)?)?.id));
            // The second half of the double click that opened it leaves it open.
            let again =
                on == Some(KeyId::SEARCH) && self.launcher.as_ref().is_some_and(|l| l.opened.elapsed() < DOUBLE_CLICK);
            self.launcher_just_closed = self.launcher.is_some();
            if !again {
                self.close_launcher(true);
            }
            let again = self.popup.as_ref().is_some_and(|p| {
                p.bar == b
                    && Some(p.of.id) == on
                    && p.list == (kind == Mouse::Down)
                    && p.opened.elapsed() < DOUBLE_CLICK
            });
            if !again {
                self.just_closed = self.popup.as_ref().map(|p| (p.bar, p.of.id, p.list));
                self.close_popup(true);
            }
        }
        let Some(v) = self.bar_view(b) else { return };
        let key = v.layout.key_at(x, y);
        if kind == Mouse::MenuUp {
            let key = key.and_then(|k| v.keys.get(k)).cloned();
            let closed = self.just_closed.take();
            if let Some(key) = key
                && closed != Some((b, key.id, false))
                && self.popup.is_none()
            {
                let back = self.menu_back();
                self.open_popup(b, key, false, back, false);
            }
            return;
        }
        let clicked = self.bars[b].pointer.on(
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
            Mouse::Move => self.name_follows(b, key),
            Mouse::Leave => self.name_follows(b, None),
            // It has done its work once the person presses. It comes back on the next key.
            _ => self.hide_name(),
        }
        // While the row is about to change, the model is ahead of what the person sees. Go by what they see.
        let Some(key) = clicked.and_then(|k| self.bars[b].keys().get(k)).cloned() else { return };
        self.click(b, key, extra, false);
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
    fn click(&mut self, b: usize, key: Key, extra: bool, by_keys: bool) {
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
        let action = self.apps.position(key.id).map_or(Action::Launch, |i| self.apps.click(i, b));
        match action {
            Action::Raise(id) if !extra => windows::raise(id),
            Action::Minimize(id) if !extra => windows::minimize(id),
            Action::List if !extra => {
                if self.just_closed.take() != Some((b, key.id, true)) || by_keys {
                    let back = if by_keys { self.focus_back } else { self.menu_back() };
                    self.open_popup(b, key, true, back, by_keys);
                }
            }
            _ => self.launch(&key),
        }
    }

    fn show_looks(&mut self) {
        for (b, bar) in self.bars.iter_mut().enumerate() {
            // The key whose menu is open stays lit.
            let of = self.popup.as_ref().filter(|p| p.bar == b).map(|p| p.of.id);
            let open = of.and_then(|id| bar.position(id));
            let Some(v) = &mut bar.view else { continue };
            for key in 0..v.layout.keys.len() {
                let look = match bar.pointer.look(key) {
                    Look::Normal if open == Some(key) => Look::Hover,
                    other => other,
                };
                if let Err(e) = v.scene.set_look(&self.gfx, key, look) {
                    tracing::error!("key {key} not drawn: {e}");
                }
            }
        }
    }

    /// Puts icons on the keys of a bar: those of one app and size, or all that are here.
    fn dress(&mut self, b: usize, only: Option<&(String, i32)>) {
        let Some(v) = &mut self.bars[b].view else { return };
        for (key, k) in v.keys.iter().enumerate() {
            let of = (k.pin.path.clone(), v.layout.icon);
            if only.is_some_and(|o| *o != of) {
                continue;
            }
            let done = if k.id == KeyId::SEARCH {
                v.scene.set_glyph(&self.gfx, key, Glyph::Search)
            } else {
                match self.icons.get(&of) {
                    Some(Some(bits)) => v.scene.set_icon(&self.gfx, key, bits.clone()),
                    Some(None) => v.scene.set_missing(&self.gfx, key, &k.pin.name),
                    None => Ok(()),
                }
            };
            if let Err(e) = done {
                tracing::error!("icon {key} not shown: {e}");
            }
        }
        let here = |v: &View| {
            let apps = v.keys.iter().filter(|k| k.id != KeyId::SEARCH);
            apps.into_iter().all(|k| self.icons.contains_key(&(k.pin.path.clone(), v.layout.icon)))
        };
        if !self.icons_ready && self.bars.iter().filter_map(|b| b.view.as_ref()).all(here) {
            self.icons_ready = true;
            tracing::info!("icons_ms={}", status::age_ms());
        }
    }

    /// The monitors to have a bar, the main one first.
    fn wanted_monitors(&self) -> Vec<Monitor> {
        monitor::choose(monitor::list(), &self.config.monitor, self.config.every_monitor)
    }

    /// After the displays stopped changing. Moving a bar can itself report a change, so do nothing if all is well.
    fn settle(&mut self) -> Result<()> {
        let (wanted, style) = (self.wanted_monitors(), self.style());
        let views: Vec<&View> = self.bars.iter().filter_map(|b| b.view.as_ref()).collect();
        if !views.is_empty() && views.iter().map(|v| &v.monitor).eq(&wanted) && views.iter().all(|v| v.style == style) {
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
        // The other bars are made again with everything on them.
        self.leave_side_bars();
        self.bars.truncate(1);
        (self.bars[0].view, self.bars[0].canvas) = (None, None);
        self.gfx = Gfx::new()?;
        self.rebuild()
    }

    /// Before the list of bars changes: whatever stands on one of them holds its place in that list.
    fn leave_side_bars(&mut self) {
        self.close_popup(true);
        self.hide_name();
        (self.tip.bar, self.tip.over) = (0, None);
        if self.focus_on > 0 {
            self.leave(true);
            self.focus_on = 0;
        }
    }

    /// Draws the bars for the monitors as they are now. Without any monitor all stay hidden until one appears.
    fn rebuild(&mut self) -> Result<()> {
        let wanted = self.wanted_monitors();
        for m in &wanted {
            let (w, h) = (m.width(), m.height());
            tracing::info!("monitor {} {w}x{h} at {},{} dpi {}", m.id, m.rect.left, m.rect.top, m.dpi);
        }
        self.leave_side_bars();
        // Each keeps its bar, so that its reserved space does not come and go.
        let mut old = self.bars.split_off(1);
        let mut monitors: Vec<Monitor> = vec![];
        for (i, m) in wanted.into_iter().enumerate() {
            if i > 0 {
                let same = old.iter().position(|b| b.view.as_ref().is_some_and(|v| v.monitor.id == m.id));
                match same.map_or_else(|| Bar::side(&self.bars[0]), |i| Ok(old.swap_remove(i))) {
                    Ok(b) => self.bars.push(b),
                    Err(e) => {
                        tracing::error!("no bar on monitor {}: {e}", m.id);
                        continue;
                    }
                }
            }
            monitors.push(m);
        }
        drop(old);
        self.bars.iter_mut().for_each(|b| b.granted = None);
        if monitors.is_empty() {
            tracing::warn!("no monitor connected");
            let main = &mut self.bars[0];
            (main.view, main.space) = (None, None);
            main.show(false);
            return Ok(());
        }
        self.apps.set_screens(monitors.iter().map(Monitor::screen).collect());
        self.row_due = false;
        for (b, m) in monitors.into_iter().enumerate() {
            self.compose(b, m)?;
            self.bars[b].place();
        }
        let sizes: Vec<i32> = self.bars.iter().filter_map(|b| Some(b.view.as_ref()?.layout.icon)).collect();
        self.icons.retain(|(_, px), _| sizes.contains(px));
        self.icons_asked.retain(|(_, px)| sizes.contains(px));
        self.show_lights();
        self.watch_taskbar();
        self.reveal();
        self.keep_focus();
        window::after(self.host, TIMER_SPACE, SPACE_MS);
        Ok(())
    }

    /// Redraws the bars that have other apps on them than before.
    fn show_row(&mut self) -> Result<()> {
        for b in 0..self.bars.len() {
            let Some(v) = &self.bars[b].view else { continue };
            let now = self.keys_for(b);
            // More apps than fit are left out, so compare only what is shown.
            if now.iter().take(v.keys.len()).eq(&v.keys) && (v.full || now.len() == v.keys.len()) {
                continue;
            }
            let (monitor, was_empty) = (v.monitor.clone(), v.keys.is_empty());
            if self.tip.bar == b {
                self.hide_name();
                self.tip.over = None;
            }
            self.bars[b].pointer = Pointer::default();
            self.compose(b, monitor)?;
            self.bars[b].place();
            if was_empty != now.is_empty() {
                self.reveal();
            }
            // An open menu moves along with its key, and closes only if that is gone.
            match &self.popup {
                Some(p) if p.bar == b && self.bars[b].position(p.of.id).is_some() => self.redraw_popup(),
                Some(p) if p.bar == b => self.close_menu(),
                _ => {}
            }
            if b == 0 {
                self.move_launcher();
            }
            if self.focus_on == b {
                self.keep_focus();
            }
        }
        self.show_lights();
        Ok(())
    }

    /// What belongs on a bar now, whether it fits or not. Only the main one has the search key.
    fn keys_for(&self, b: usize) -> Vec<Key> {
        let search = (b == 0).then(Self::search_key);
        search.into_iter().chain(self.apps.keys_on(b).cloned()).collect()
    }

    /// Draws a bar for this monitor and the apps as they are now, in place of what was there.
    fn compose(&mut self, b: usize, monitor: Monitor) -> Result<()> {
        let scale = monitor.scale();
        let metrics = tokens::metrics(self.config.size, monitor.height() as f32 / scale);
        let mut keys = self.keys_for(b);
        let layout = Layout::new(monitor.width(), scale, metrics, keys.len(), b == 0);
        let left_out = keys.len() - layout.keys.len();
        if left_out > 0 {
            tracing::warn!("{left_out} apps do not fit on this monitor");
        }
        keys.truncate(layout.keys.len());
        let px = layout.icon;
        let apps = keys.iter().filter(|k| k.id != KeyId::SEARCH).map(|k| (k.pin.path.clone(), px));
        let missing: Vec<String> =
            apps.filter(|of| self.icons_asked.insert(of.clone())).map(|(path, _)| path).collect();

        let shape = raster::bar(&layout);
        let style = self.style();
        let bar = &mut self.bars[b];
        if bar.canvas.is_none() {
            bar.canvas = Some(Canvas::new(&self.gfx, bar.window)?);
        }
        let Some(canvas) = &bar.canvas else { return Ok(()) };
        let scene = Scene::new(&self.gfx, canvas, &layout, &shape, &style.palette)?;
        let region = raster::region(&shape);
        bar.view = Some(View { monitor, layout, style, scene, region, keys, full: left_out > 0 });
        self.dress(b, None);
        self.dim();
        if b == 0 {
            self.show_clock();
            self.show_battery();
        }
        self.show_lights_on(b);
        self.bars[b].draw(&self.gfx, |s, _| {
            s.animate(style.animate);
            Ok(())
        });
        if !missing.is_empty() {
            icons::load(missing, px, self.icon_cache.clone(), icons::Again::Always, Sender::new(self.host));
        }
        Ok(())
    }
}
