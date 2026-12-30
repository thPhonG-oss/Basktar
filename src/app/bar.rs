//! What belongs to one bar: its window, what is drawn on it, and the space it holds.
use super::View;
use crate::{
    model::{
        apps::{Key, KeyId},
        pointer::Pointer,
    },
    platform::{
        access::{Access, Kind},
        appbar::{self, AppBar},
        monitor,
        window::{self, Sender},
    },
    ui::scene::{Canvas, Scene, gfx::Gfx},
};
use ::windows::{Win32::Foundation::HWND, core::Result};

/// Height of the strip that keeps the mouse off the hidden Windows taskbar.
const EDGE: f32 = 2.0;

pub struct Bar {
    pub window: HWND,
    /// The strip on the screen edge. Only when the Windows taskbar hides itself.
    pub edge: Option<HWND>,
    /// The main bar takes all events, and its windows stay for as long as Frame runs.
    main: bool,
    pub canvas: Option<Canvas>,
    pub view: Option<View>,
    pub space: Option<AppBar>,
    /// Where the space reserved for the bar ends.
    pub granted: Option<i32>,
    /// The window that covers the whole monitor. The bar stays out of its way.
    pub full_screen: Option<HWND>,
    pub pointer: Pointer,
    /// What a screen reader sees of it.
    pub access: Option<Access>,
}

impl Bar {
    pub fn main(window: HWND, edge: Option<HWND>) -> Self {
        Self::new(window, edge, window, true)
    }

    /// A bar on another monitor, with windows of its own.
    pub fn side(main: &Self) -> Result<Self> {
        let window = window::create_side_bar(main.window)?;
        // From here on `drop` takes care of the window.
        let mut me = Self::new(window, None, main.window, false);
        if main.edge.is_some() {
            me.edge = Some(window::create_edge(window::instance()?)?);
        }
        Ok(me)
    }

    fn new(window: HWND, edge: Option<HWND>, listener: HWND, main: bool) -> Self {
        let access = Access::new(window, Kind::Bar, Sender::new(listener))
            .inspect_err(|e| tracing::error!("screen readers cannot read the bar: {e}"))
            .ok();
        Self {
            window,
            edge,
            main,
            canvas: None,
            view: None,
            space: None,
            granted: None,
            full_screen: None,
            pointer: Pointer::default(),
            access,
        }
    }

    pub fn ids(&self) -> Vec<KeyId> {
        self.keys().iter().map(|k| k.id).collect()
    }

    pub fn keys(&self) -> &[Key] {
        self.view.as_ref().map_or(&[], |v| &v.keys)
    }

    /// The place of an app's key, if it has one here.
    pub fn position(&self, id: KeyId) -> Option<usize> {
        self.keys().iter().position(|k| k.id == id)
    }

    /// Changes something small on screen. A failure is logged; the next rebuild puts it right.
    pub fn draw(&mut self, g: &Gfx, change: impl FnOnce(&mut Scene, &Gfx) -> Result<()>) {
        if let Some(v) = &mut self.view
            && let Err(e) = change(&mut v.scene, g)
        {
            tracing::error!("not drawn: {e}");
        }
    }

    /// Reserves space under the bar and moves to where it was given.
    pub fn reserve(&mut self) {
        let Some(v) = &self.view else { return };
        // Two halves of a monitor would both ask for its one edge, and end up on top of each other.
        if v.monitor.whole {
            let space = self.space.get_or_insert_with(|| AppBar::register(self.window));
            self.granted = Some(space.update(v.monitor.rect, v.layout.body.h));
        }
        self.place();
    }

    pub fn place(&self) {
        let Some(v) = &self.view else { return };
        let screen = v.monitor.rect;
        // Before anything is reserved, the end of the work area is where it will be.
        let bottom = match self.edge {
            Some(_) => screen.bottom,
            None => self.granted.unwrap_or_else(|| monitor::work_bottom(&screen)),
        };
        if let Err(e) = window::place(self.window, v.layout.w, v.layout.h, &v.region, &screen, bottom) {
            tracing::error!("the bar could not be moved: {e}");
        }
        if let Some(edge) = self.edge
            && let Err(e) = window::place_edge(edge, self.window, &screen, (EDGE * v.layout.scale).round() as i32)
        {
            tracing::error!("the edge could not be moved: {e}");
        }
    }

    /// Shows the bar, unless something is full screen on its monitor. `front` is the window in front.
    pub fn reveal(&mut self, front: HWND) {
        self.full_screen =
            self.view.as_ref().and_then(|v| appbar::full_screen_on(&v.monitor.rect, front, self.full_screen));
        // Without any key there is nothing to show either.
        let show = self.full_screen.is_none() && !self.keys().is_empty();
        self.show(show);
    }

    pub fn show(&self, on: bool) {
        let change = if on { window::show } else { window::hide };
        change(self.window);
        if let Some(edge) = self.edge {
            change(edge);
        }
    }
}

impl Drop for Bar {
    fn drop(&mut self) {
        // All of these need the window, so they go before it.
        (self.access, self.view, self.canvas, self.space) = (None, None, None, None);
        if !self.main {
            if let Some(edge) = self.edge {
                window::destroy(edge);
            }
            window::destroy(self.window);
        }
    }
}
