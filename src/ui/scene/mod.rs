//! What is on screen, as a tree of composition visuals. DWM draws and animates it; we only change properties.
pub mod gfx;
pub mod launcher;
pub mod popup;
mod text;

use crate::{
    model::{apps::Light, menu::Glyph, pointer::Look},
    ui::{
        layout::{Layout, RectI},
        raster::{self, Image},
        tokens::{Palette, WHITE},
    },
};
use gfx::{Gfx, TextStyle};
use windows::{
    UI::Composition::{Desktop::DesktopWindowTarget, *},
    Win32::{
        Foundation::{E_INVALIDARG, HWND},
        System::WinRT::Composition::ICompositorDesktopInterop,
    },
    core::*,
};
use windows_numerics::{Vector2, Vector3};

/// Opacity of an app that is missing or did not open.
const MISSING: f32 = 0.4;

/// The connection between a window and what is drawn on it. A window can have only one at a time.
pub struct Canvas(DesktopWindowTarget);

impl Canvas {
    pub fn new(g: &Gfx, window: HWND) -> Result<Self> {
        let interop: ICompositorDesktopInterop = g.compositor.cast()?;
        // SAFETY: the window belongs to this thread and outlives the canvas.
        Ok(Self(unsafe { interop.CreateDesktopWindowTarget(window, false)? }))
    }
}

/// Everything on the bar for one row of keys. Making another on the same canvas replaces it at once.
pub struct Scene {
    keys: Vec<Key>,
    children: VisualCollection,
    clock: Side,
    battery: Side,
    scale: f32,
    /// Off until the first state is set, so that a new scene appears as it is.
    animate: bool,
    /// One light for the whole bar. It moves from key to key.
    ring: SpriteVisual,
    ring_pad: i32,
    active: Option<usize>,
    /// Around the key that has the keyboard.
    outline: SpriteVisual,
    outline_pad: i32,
}

/// A group beside the keys, replaced as a whole when it changes.
struct Side {
    at: RectI,
    shown: Option<ContainerVisual>,
}

struct Key {
    /// Moves the key and its icon together.
    all: ContainerVisual,
    home: RectI,
    /// The lighter face, faded in on hover.
    hover: SpriteVisual,
    light: SpriteVisual,
    lit: Light,
    look: Look,
    dimmed: bool,
    /// Where the icon goes, inside the key.
    icon_at: RectI,
    icon: Option<SpriteVisual>,
}

impl Scene {
    pub fn new(g: &Gfx, canvas: &Canvas, l: &Layout, bar: &Image, p: &Palette) -> Result<Self> {
        let root = g.compositor.CreateContainerVisual()?;
        root.SetSize(Vector2 { x: l.w as f32, y: l.h as f32 })?;
        let children = root.Children()?;
        children.InsertAtTop(&g.sprite(&g.image(bar)?, bar.w, bar.h)?)?;

        let (face, lit) = (g.image(&raster::key(l, false))?, g.image(&raster::key(l, true))?);
        let strip = raster::strip(l.scale, p.glow);
        let glow = g.image(&strip)?;
        let picture = raster::ring(l, p);
        let ring = g.sprite(&g.image(&picture)?, picture.w, picture.h)?;
        ring.SetOpacity(0.0)?;
        children.InsertAtTop(&ring)?;
        let mut keys = vec![];
        for (i, k) in l.keys.iter().enumerate() {
            let all = g.compositor.CreateContainerVisual()?;
            all.SetOffset(at(k.x, k.y))?;
            all.Children()?.InsertAtTop(&g.sprite(&face, k.w, k.h)?)?;
            let hover = g.sprite(&lit, k.w, k.h)?;
            hover.SetOpacity(0.0)?;
            all.Children()?.InsertAtTop(&hover)?;
            let light = g.sprite(&glow, strip.w, strip.h)?;
            light.SetOffset(at(k.x + (k.w - strip.w) / 2, k.y + k.h))?;
            light.SetOpacity(0.0)?;
            children.InsertAtTop(&light)?;
            children.InsertAtTop(&all)?;
            let icon = l.icon_rect(i);
            let icon_at = RectI { x: icon.x - k.x, y: icon.y - k.y, ..icon };
            keys.push(Key {
                all,
                home: *k,
                hover,
                light,
                lit: Light::Off,
                look: Look::Normal,
                dimmed: false,
                icon_at,
                icon: None,
            });
        }
        let picture = raster::outline(l);
        let outline = g.sprite(&g.image(&picture)?, picture.w, picture.h)?;
        outline.SetOpacity(0.0)?;
        children.InsertAtTop(&outline)?;
        canvas.0.SetRoot(&root)?;
        let side = |at| Side { at, shown: None };
        Ok(Self {
            keys,
            clock: side(l.left),
            battery: side(l.right),
            children,
            scale: l.scale,
            animate: false,
            ring,
            ring_pad: raster::ring_pad(l.scale),
            active: None,
            outline,
            outline_pad: raster::outline_pad(l.scale),
        })
    }

    /// Left aligned.
    pub fn set_clock(&mut self, g: &Gfx, text: &str) -> Result<()> {
        let t = g.text(text, side_text(self.scale))?;
        let group = g.compositor.CreateContainerVisual()?;
        let v = g.sprite(&t.brush, t.w, t.h)?;
        v.SetOffset(at(0, (self.clock.at.h - t.h) / 2))?;
        group.Children()?.InsertAtTop(&v)?;
        self.clock.replace(&self.children, Some(group))
    }

    /// Right aligned: the glyph, then the number. Nothing without a battery.
    pub fn set_battery(&mut self, g: &Gfx, percent: Option<u8>) -> Result<()> {
        let Some(percent) = percent else { return self.battery.replace(&self.children, None) };
        let t = g.text(&format!("{percent}%"), side_text(self.scale))?;
        let glyph = raster::battery(self.scale, percent);
        let group = g.compositor.CreateContainerVisual()?;
        let (w, h) = (self.battery.at.w, self.battery.at.h);
        let number = g.sprite(&t.brush, t.w, t.h)?;
        number.SetOffset(at(w - t.w, (h - t.h) / 2))?;
        group.Children()?.InsertAtTop(&number)?;
        let picture = g.sprite(&g.image(&glyph)?, glyph.w, glyph.h)?;
        let gap = (6.0 * self.scale).round() as i32;
        picture.SetOffset(at(w - t.w - gap - glyph.w, (h - glyph.h) / 2))?;
        group.Children()?.InsertAtTop(&picture)?;
        self.battery.replace(&self.children, Some(group))
    }

    /// `bits` is premultiplied BGRA of exactly the icon's size.
    pub fn set_icon(&mut self, g: &Gfx, key: usize, bits: Vec<u8>) -> Result<()> {
        let k = &mut self.keys[key];
        let v = g.sprite(&g.image(&Image { w: k.icon_at.w, h: k.icon_at.h, px: bits })?, k.icon_at.w, k.icon_at.h)?;
        v.SetOffset(at(k.icon_at.x, k.icon_at.y))?;
        v.SetOpacity(if k.dimmed { MISSING } else { 1.0 })?;
        k.replace_icon(v)
    }

    /// A sign instead of an icon.
    pub fn set_glyph(&mut self, g: &Gfx, key: usize, glyph: Glyph) -> Result<()> {
        let i = raster::glyph(glyph, self.scale, WHITE);
        let k = &mut self.keys[key];
        let v = g.sprite(&g.image(&i)?, i.w, i.h)?;
        v.SetOffset(at(k.icon_at.x + (k.icon_at.w - i.w) / 2, k.icon_at.y + (k.icon_at.h - i.h) / 2))?;
        k.replace_icon(v)
    }

    /// An app that cannot be found shows the first letter of its name, dimmed.
    pub fn set_missing(&mut self, g: &Gfx, key: usize, name: &str) -> Result<()> {
        let letter = name.chars().next().unwrap_or('?').to_uppercase().to_string();
        let t = g.text(&letter, side_text(self.scale))?;
        let k = &mut self.keys[key];
        let v = g.sprite(&t.brush, t.w, t.h)?;
        v.SetOffset(at(k.icon_at.x + (k.icon_at.w - t.w) / 2, k.icon_at.y + (k.icon_at.h - t.h) / 2))?;
        v.SetOpacity(MISSING)?;
        k.dimmed = true;
        k.replace_icon(v)
    }

    pub fn set_look(&mut self, g: &Gfx, key: usize, look: Look) -> Result<()> {
        let animate = self.animate;
        let (scale, k) = (self.scale, &mut self.keys[key]);
        let old = std::mem::replace(&mut k.look, look);
        if old == look {
            return Ok(());
        }
        let down = if look == Look::Pressed { scale.round() as i32 } else { 0 };
        k.all.SetOffset(at(k.home.x, k.home.y + down))?;
        // A pressed key keeps the lighter face.
        if (old == Look::Normal) != (look == Look::Normal) {
            fade(g, &k.hover, if look == Look::Normal { 0.0 } else { 1.0 }, HOVER_MS, animate)?;
        }
        Ok(())
    }

    /// From now on, changes are animated if `on`.
    pub fn animate(&mut self, on: bool) {
        self.animate = on;
    }

    /// The light under a key. It comes on at once and goes out gently. The active app has the ring instead.
    pub fn set_light(&mut self, g: &Gfx, key: usize, light: Light) -> Result<()> {
        let Some(k) = self.keys.get_mut(key) else { return Ok(()) };
        if std::mem::replace(&mut k.lit, light) == light {
            return Ok(());
        }
        match light {
            Light::Running => fade(g, &k.light, 1.0, 0, false),
            Light::Minimized => fade(g, &k.light, MINIMIZED, LIGHT_MS, self.animate),
            Light::Off | Light::Active => fade(g, &k.light, 0.0, LIGHT_MS, self.animate),
        }
    }

    /// Moves the ring to a key, or puts it out.
    pub fn set_active(&mut self, g: &Gfx, key: Option<usize>) -> Result<()> {
        let old = std::mem::replace(&mut self.active, key);
        if old == key {
            return Ok(());
        }
        let Some(to) = key.and_then(|k| self.keys.get(k)) else {
            return fade(g, &self.ring, 0.0, LIGHT_MS, self.animate);
        };
        let place = at(to.home.x - self.ring_pad, to.home.y - self.ring_pad);
        let near = old.zip(key).is_some_and(|(a, b)| a.abs_diff(b) <= SLIDE_KEYS);
        if near && self.animate {
            let a = g.compositor.CreateVector3KeyFrameAnimation()?;
            a.InsertKeyFrameWithEasingFunction(1.0, place, &g.ease)?;
            a.SetDuration(span(LIGHT_MS)?)?;
            self.ring.StartAnimation(h!("Offset"), &a)?;
        } else {
            self.ring.StopAnimation(h!("Offset"))?;
            self.ring.SetOffset(place)?;
            if self.animate {
                fade(g, &self.ring, 0.0, 0, false)?;
            }
        }
        fade(g, &self.ring, 1.0, LIGHT_MS, self.animate)
    }

    /// Shows which key has the keyboard. At once, because it follows key presses.
    pub fn set_focus(&mut self, key: Option<usize>) -> Result<()> {
        if let Some(k) = key.and_then(|k| self.keys.get(k)) {
            self.outline.SetOffset(at(k.home.x - self.outline_pad, k.home.y - self.outline_pad))?;
        }
        self.outline.SetOpacity(if key.is_some() { 1.0 } else { 0.0 })
    }

    pub fn set_dimmed(&mut self, key: usize, on: bool) -> Result<()> {
        let Some(k) = self.keys.get_mut(key) else { return Ok(()) };
        k.dimmed = on;
        match &k.icon {
            Some(v) => v.SetOpacity(if on { MISSING } else { 1.0 }),
            None => Ok(()),
        }
    }
}

const HOVER_MS: u64 = 120;
const LIGHT_MS: u64 = 180;
/// Strength of the light when every window is minimized.
const MINIMIZED: f32 = 0.45;
/// The ring slides this far. Beyond, it would only be a blur, so it fades over instead.
const SLIDE_KEYS: usize = 4;

fn span(ms: u64) -> Result<windows::Foundation::TimeSpan> {
    std::time::Duration::from_millis(ms).try_into().map_err(|_| E_INVALIDARG.into())
}

/// Starts from whatever the opacity is now, so it can be turned around halfway.
fn fade(g: &Gfx, v: &impl Interface, to: f32, ms: u64, animate: bool) -> Result<()> {
    let v: Visual = v.cast()?;
    if !animate {
        v.StopAnimation(h!("Opacity"))?;
        return v.SetOpacity(to);
    }
    let a = g.compositor.CreateScalarKeyFrameAnimation()?;
    a.InsertKeyFrameWithEasingFunction(1.0, to, &g.ease)?;
    a.SetDuration(span(ms)?)?;
    v.StartAnimation(h!("Opacity"), &a)
}

/// Type style `body` at the weight of the clock.
fn side_text(scale: f32) -> TextStyle {
    TextStyle { size: 14.0 * scale, weight: 600.0, tracking: -0.006, color: WHITE, most: None }
}

impl Side {
    fn replace(&mut self, children: &VisualCollection, new: Option<ContainerVisual>) -> Result<()> {
        if let Some(v) = &new {
            v.SetOffset(at(self.at.x, self.at.y))?;
            children.InsertAtTop(v)?;
        }
        match std::mem::replace(&mut self.shown, new) {
            Some(old) => children.Remove(&old),
            None => Ok(()),
        }
    }
}

impl Key {
    fn replace_icon(&mut self, v: SpriteVisual) -> Result<()> {
        let children = self.all.Children()?;
        children.InsertAtTop(&v)?;
        if let Some(old) = self.icon.replace(v) {
            children.Remove(&old)?;
        }
        Ok(())
    }
}

fn at(x: i32, y: i32) -> Vector3 {
    Vector3 { x: x as f32, y: y as f32, z: 0.0 }
}
