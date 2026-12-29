//! Owns everything and routes events. Runs only on the UI thread.
use crate::{
    config::{self, Config},
    home::Home,
    model::pointer::{Input, Pointer},
    platform::{
        appbar::{self, AppBar},
        icons, launch,
        monitor::{self, Monitor},
        status,
        window::{self, Mouse, Sender},
    },
    ui::{
        layout::{Layout, RectI},
        raster,
        scene::{Scene, gfx::Gfx},
        tokens,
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
        on: bool,
    },
    ShellRestarted,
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
        error: Option<String>,
    },
    /// Premultiplied BGRA, or why there is none.
    Icon {
        generation: u32,
        key: usize,
        result: std::result::Result<Vec<u8>, String>,
    },
}

const TIMER_SETTLE: usize = 1;
/// Plus the key. One timer for each light.
const TIMER_LIGHT: usize = 1000;
/// How long a clicked app may take to open before its light goes out.
const LAUNCH_MS: u32 = 8000;
/// Displays arrive one message at a time. Wait until they stop.
const SETTLE_MS: u32 = 300;

/// The bar as it is drawn now, and what it was drawn for.
struct View {
    monitor: Monitor,
    layout: Layout,
    scene: Scene,
    /// The visible part of the window.
    region: Vec<RectI>,
    /// Which keys show an icon or its stand-in.
    dressed: Vec<bool>,
}

pub struct App {
    config: Config,
    bar: HWND,
    gfx: Gfx,
    view: Option<View>,
    space: Option<AppBar>,
    /// Something covers the whole monitor, so the bar stays out of the way.
    full_screen: bool,
    pointer: Pointer,
    /// Goes up with every rebuild, so that late icons of an older size are recognised.
    generation: u32,
    icon_cache: PathBuf,
}

impl App {
    pub fn new(home: &Home, bar: HWND) -> Result<Self> {
        let loaded = config::load(&home.config);
        if let Some(p) = &loaded.problem {
            tracing::warn!("settings not used, defaults apply until the file is fixed: {p}");
        }
        let mut app = Self {
            config: loaded.config,
            bar,
            gfx: Gfx::new()?,
            view: None,
            space: None,
            full_screen: false,
            pointer: Pointer::default(),
            generation: 0,
            icon_cache: home.data.join("icons"),
        };
        app.rebuild()?;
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
            Event::AppBar { code: ABN_FULLSCREENAPP, on } => {
                self.full_screen = on && self.view.as_ref().is_some_and(|v| appbar::front_covers(&v.monitor.rect));
                self.reveal();
            }
            Event::AppBar { code: ABN_POSCHANGED | ABN_STATECHANGE, .. } => self.place(),
            Event::AppBar { .. } => {}
            Event::ShellRestarted => {
                tracing::info!("the Windows shell has restarted");
                self.space = None;
                self.place();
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
            Event::Launched { key, error: None } => self.draw(|s, _| s.set_dimmed(key, false)),
            Event::Launched { key, error: Some(e) } => {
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

    /// Reserves space and puts the bar on it.
    fn place(&mut self) {
        let Some(v) = &self.view else { return };
        let space = self.space.get_or_insert_with(|| AppBar::register(self.bar));
        let bottom = space.update(v.monitor.rect, v.layout.body.h);
        if let Err(e) = window::place(self.bar, v.layout.w, v.layout.h, &v.region, &v.monitor.rect, bottom) {
            tracing::error!("the bar could not be moved: {e}");
        }
    }

    fn reveal(&self) {
        if self.full_screen || self.view.is_none() {
            window::hide(self.bar);
        } else {
            window::show(self.bar);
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
        if now.is_some() && now == self.view.as_ref().map(|v| v.monitor.clone()) {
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
        let palette = tokens::palette(self.config.scene, status::windows_is_light());
        let scene = Scene::new(&self.gfx, self.bar, &layout, &shape, &palette, status::animations_on())?;
        self.generation += 1;
        let pins = self.config.pinned[..layout.keys.len()].to_vec();
        icons::load(pins, layout.icon, self.icon_cache.clone(), self.generation, Sender::new(self.bar));
        self.view = Some(View {
            monitor,
            dressed: vec![false; layout.keys.len()],
            region: raster::region(&shape),
            layout,
            scene,
        });
        self.place();
        self.reveal();
        Ok(())
    }
}
