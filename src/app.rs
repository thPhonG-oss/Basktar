//! Owns everything and routes events. Runs only on the UI thread.
use crate::{
    config::Config,
    home::Home,
    model::pointer::{Input, Pointer},
    platform::{
        appbar::{self, AppBar, FrontWatch},
        icons,
        launch::{self, Outcome},
        monitor::{self, Monitor},
        status::{self, BatteryNotice},
        taskbar::Guard,
        window::{self, Mouse, Sender},
    },
    ui::{
        layout::{Layout, RectI},
        raster,
        scene::{Scene, gfx::Gfx},
        tokens::{self, Palette},
    },
};
use std::{ops::ControlFlow, path::PathBuf};
use windows::{
    Win32::{
        Foundation::HWND,
        UI::Shell::{ABN_FULLSCREENAPP, ABN_POSCHANGED, ABN_STATECHANGE},
    },
    core::Result,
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
    ShellRestarted,
    /// Another window came to the front.
    FrontChanged,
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
    },
    Launched {
        key: usize,
        outcome: Outcome,
    },
    /// Premultiplied BGRA, or why there is none.
    Icon {
        generation: u32,
        key: usize,
        result: std::result::Result<Vec<u8>, String>,
    },
}

const TIMER_SETTLE: usize = 1;
const TIMER_MINUTE: usize = 2;
const TIMER_SPACE: usize = 3;
/// A timer only fires once the queue is empty, so cached icons come first however short this is.
const SPACE_MS: u32 = 50;
/// Plus the key. One timer for each light.
const TIMER_LIGHT: usize = 1000;
/// How long a clicked app may take to open before its light goes out.
const LAUNCH_MS: u32 = 8000;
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
    /// Which keys show an icon or its stand-in.
    dressed: Vec<bool>,
}

/// What the bar takes from Windows settings.
#[derive(Clone, Copy, PartialEq)]
struct Style {
    palette: Palette,
    animate: bool,
}

pub struct App {
    config: Config,
    bar: HWND,
    gfx: Gfx,
    view: Option<View>,
    space: Option<AppBar>,
    /// Where the space reserved for the bar ends.
    granted: Option<i32>,
    /// The strip on the screen edge. Only when the Windows taskbar hides itself.
    edge: Option<HWND>,
    guard: Option<Guard>,
    _battery: Option<BatteryNotice>,
    /// The window that covers the whole monitor. The bar stays out of its way.
    full_screen: Option<HWND>,
    _front: Option<FrontWatch>,
    pointer: Pointer,
    /// Goes up with every rebuild, so that late icons of an older size are recognised.
    generation: u32,
    icon_cache: PathBuf,
}

impl App {
    /// With an `edge` window the bar takes the very edge of the screen. Without one it sits above the Windows taskbar.
    pub fn new(home: &Home, config: Config, bar: HWND, edge: Option<HWND>) -> Result<Self> {
        let mut app = Self {
            config,
            bar,
            gfx: Gfx::new()?,
            view: None,
            space: None,
            granted: None,
            edge,
            guard: None,
            _battery: BatteryNotice::new(bar)
                .inspect_err(|e| tracing::error!("the battery level will not be updated: {e}"))
                .ok(),
            full_screen: None,
            _front: FrontWatch::new(Sender::new(bar))
                .inspect_err(|e| tracing::error!("full screen windows may go unnoticed: {e}"))
                .ok(),
            pointer: Pointer::default(),
            generation: 0,
            icon_cache: home.data.join("icons"),
        };
        app.rebuild()?;
        window::wait_for_frame();
        tracing::info!("visible_ms={}", status::age_ms());
        Ok(app)
    }

    pub fn handle(&mut self, e: Event) -> ControlFlow<Result<()>> {
        match e {
            Event::Quit => return ControlFlow::Break(Ok(())),
            Event::DisplayChanged => {
                if self.wanted_monitor() != self.view.as_ref().map(|v| v.monitor.clone()) {
                    window::hide(self.bar);
                }
                self.pointer.on(Input::Cancel, 0);
                self.show_looks();
                window::after(self.bar, TIMER_SETTLE, SETTLE_MS);
            }
            Event::AppBar { code: ABN_FULLSCREENAPP } | Event::FrontChanged => {
                self.reveal();
            }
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
            Event::Timer(id) if id >= TIMER_LIGHT => {
                let key = id - TIMER_LIGHT;
                self.draw(|s, g| s.set_light(g, key, false));
            }
            Event::Mouse { kind, x, y, at } => self.mouse(kind, x, y, at),
            Event::Launched { key, outcome: Outcome::Started } => self.draw(|s, _| s.set_dimmed(key, false)),
            Event::Launched { key, outcome: Outcome::Cancelled } => self.draw(|s, g| s.set_light(g, key, false)),
            Event::Launched { key, outcome: Outcome::Failed(e) } => {
                let pin = &self.config.pinned[key];
                tracing::warn!("{} did not launch ({}): {e}", pin.name, pin.path);
                self.draw(|s, g| s.set_light(g, key, false).and_then(|()| s.set_dimmed(key, true)));
            }
            Event::Icon { generation, key, result } if generation == self.generation => {
                if let Err(e) = self.dress(key, result) {
                    tracing::error!("icon {key} not shown: {e}");
                }
            }
            Event::Icon { .. } => {}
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
    }

    /// Shows the bar, unless something is full screen on its monitor. Called whenever that may have changed.
    fn reveal(&mut self) {
        self.full_screen = self.view.as_ref().and_then(|v| appbar::full_screen_on(&v.monitor.rect, self.full_screen));
        let change = if self.full_screen.is_some() || self.view.is_none() { window::hide } else { window::show };
        change(self.bar);
        if let Some(edge) = self.edge {
            change(edge);
        }
    }

    fn mouse(&mut self, kind: Mouse, x: i32, y: i32, at: u32) {
        let Some(v) = &self.view else { return };
        let key = v.layout.key_at(x, y);
        let clicked = self.pointer.on(
            match kind {
                Mouse::Move => Input::Move(key),
                Mouse::Leave => Input::Leave,
                Mouse::Down => Input::Down(key),
                Mouse::Up => Input::Up(key),
                Mouse::Cancel => Input::Cancel,
            },
            at,
        );
        self.show_looks();
        if let Some(key) = clicked {
            self.draw(|s, g| s.set_light(g, key, true));
            window::after(self.bar, TIMER_LIGHT + key, LAUNCH_MS);
            launch::start(key, self.config.pinned[key].path.clone(), Sender::new(self.bar));
        }
    }

    fn show_looks(&mut self) {
        let Some(v) = &mut self.view else { return };
        for key in 0..v.layout.keys.len() {
            if let Err(e) = v.scene.set_look(&self.gfx, key, self.pointer.look(key)) {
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

    fn dress(&mut self, key: usize, icon: std::result::Result<Vec<u8>, String>) -> Result<()> {
        let Some(v) = &mut self.view else { return Ok(()) };
        match icon {
            Ok(bits) => v.scene.set_icon(&self.gfx, key, bits)?,
            Err(e) => {
                let pin = &self.config.pinned[key];
                tracing::warn!("no icon for {} ({}): {e}", pin.name, pin.path);
                v.scene.set_missing(&self.gfx, key, &pin.name)?;
            }
        }
        let first = !std::mem::replace(&mut v.dressed[key], true);
        if first && v.dressed.iter().all(|d| *d) {
            tracing::info!("icons_ms={}", status::age_ms());
        }
        Ok(())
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
        self.rebuild().or_else(|e| {
            // The device may be lost. Start over once; if that fails too, give up and let the caller clean up.
            tracing::error!("drawing failed, starting over: {e}");
            self.view = None;
            self.gfx = Gfx::new()?;
            self.rebuild()
        })
    }

    /// Draws the bar for the monitors as they are now. Without any monitor it stays hidden until one appears.
    fn rebuild(&mut self) -> Result<()> {
        self.view = None;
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
            self.space = None;
            window::hide(self.bar);
            return Ok(());
        };
        let scale = monitor.scale();
        let metrics = tokens::metrics(self.config.size, monitor.height() as f32 / scale);
        let layout = Layout::new(monitor.width(), scale, metrics, self.config.pinned.len());
        let left_out = self.config.pinned.len() - layout.keys.len();
        if left_out > 0 {
            tracing::warn!("{left_out} pinned apps do not fit on this monitor");
        }
        let shape = raster::bar(&layout);
        let style = self.style();
        let scene = Scene::new(&self.gfx, self.bar, &layout, &shape, &style.palette, style.animate)?;
        self.generation += 1;
        let pins = self.config.pinned[..layout.keys.len()].to_vec();
        icons::load(pins, layout.icon, self.icon_cache.clone(), self.generation, Sender::new(self.bar));
        self.view = Some(View {
            monitor,
            dressed: vec![false; layout.keys.len()],
            region: raster::region(&shape),
            layout,
            style,
            scene,
        });
        self.show_clock();
        self.show_battery();
        self.place();
        self.reveal();
        window::after(self.bar, TIMER_SPACE, SPACE_MS);
        Ok(())
    }
}
