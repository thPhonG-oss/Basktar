//! Owns everything and routes events. Runs only on the UI thread.
use crate::{
    config::{self, Config},
    home::Home,
    platform::{
        icons,
        monitor::{self, Monitor},
        status,
        window::{self, Sender},
    },
    ui::{
        layout::Layout,
        raster,
        scene::{Scene, gfx::Gfx},
        tokens,
    },
};
use std::{ops::ControlFlow, path::PathBuf};
use windows::{Win32::Foundation::HWND, core::Result};

/// Everything that can happen to Frame. Sent through the UI thread's own Windows queue.
#[derive(Debug)]
pub enum Event {
    Quit,
    DisplayChanged,
    Timer(usize),
    /// Premultiplied BGRA, or why there is none.
    Icon {
        generation: u32,
        key: usize,
        result: std::result::Result<Vec<u8>, String>,
    },
}

const TIMER_SETTLE: usize = 1;
/// Displays arrive one message at a time. Wait until they stop.
const SETTLE_MS: u32 = 300;

/// The bar as it is drawn now, and what it was drawn for.
struct View {
    monitor: Monitor,
    #[allow(dead_code)] // until task 7 looks up keys
    layout: Layout,
    scene: Scene,
    /// Which keys show an icon or its stand-in.
    dressed: Vec<bool>,
}

pub struct App {
    config: Config,
    bar: HWND,
    gfx: Gfx,
    view: Option<View>,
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
                window::after(self.bar, TIMER_SETTLE, SETTLE_MS);
            }
            Event::Timer(TIMER_SETTLE) => {
                if let Err(e) = self.settle() {
                    return ControlFlow::Break(Err(e));
                }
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
            window::show(self.bar);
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
        let scene = Scene::new(&self.gfx, self.bar, &layout, &shape)?;
        window::place(self.bar, layout.w, layout.h, &raster::region(&shape), &monitor.rect, monitor.rect.bottom)?;
        window::show(self.bar);
        self.generation += 1;
        let pins = self.config.pinned[..layout.keys.len()].to_vec();
        icons::load(pins, layout.icon, self.icon_cache.clone(), self.generation, Sender::new(self.bar));
        self.view = Some(View { monitor, dressed: vec![false; layout.keys.len()], layout, scene });
        Ok(())
    }
}
