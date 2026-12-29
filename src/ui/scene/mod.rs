//! What is on screen, as a tree of composition visuals. DWM draws and animates it; we only change properties.
pub mod gfx;

use crate::ui::{
    layout::{Layout, RectI},
    raster::{self, Image},
};
use gfx::Gfx;
use windows::{
    UI::Composition::{Desktop::DesktopWindowTarget, *},
    Win32::{Foundation::HWND, System::WinRT::Composition::ICompositorDesktopInterop},
    core::*,
};
use windows_numerics::{Vector2, Vector3};

/// Opacity of the letter that stands in for a missing icon.
const MISSING: f32 = 0.4;

/// Dropping it takes everything off the window. A window can have only one, so drop the old one first.
pub struct Scene {
    keys: Vec<Key>,
    scale: f32,
    _target: DesktopWindowTarget,
}

struct Key {
    /// Moves the key and its icon together.
    all: ContainerVisual,
    /// Where the icon goes, inside the key.
    icon_at: RectI,
    icon: Option<SpriteVisual>,
}

impl Scene {
    pub fn new(g: &Gfx, window: HWND, l: &Layout, bar: &Image) -> Result<Self> {
        // SAFETY: the window belongs to this thread and outlives the scene.
        let target =
            unsafe { g.compositor.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(window, false)? };
        let root = g.compositor.CreateContainerVisual()?;
        root.SetSize(Vector2 { x: l.w as f32, y: l.h as f32 })?;
        target.SetRoot(&root)?;
        let children = root.Children()?;
        children.InsertAtTop(&g.sprite(&g.image(bar)?, bar.w, bar.h)?)?;

        let face = g.image(&raster::key(l, false))?;
        let mut keys = vec![];
        for (i, k) in l.keys.iter().enumerate() {
            let all = g.compositor.CreateContainerVisual()?;
            all.SetOffset(at(k.x, k.y))?;
            all.Children()?.InsertAtTop(&g.sprite(&face, k.w, k.h)?)?;
            children.InsertAtTop(&all)?;
            let icon = l.icon_rect(i);
            keys.push(Key { all, icon_at: RectI { x: icon.x - k.x, y: icon.y - k.y, ..icon }, icon: None });
        }
        Ok(Self { keys, scale: l.scale, _target: target })
    }

    /// `bits` is premultiplied BGRA of exactly the icon's size.
    pub fn set_icon(&mut self, g: &Gfx, key: usize, bits: Vec<u8>) -> Result<()> {
        let k = &mut self.keys[key];
        let v = g.sprite(&g.image(&Image { w: k.icon_at.w, h: k.icon_at.h, px: bits })?, k.icon_at.w, k.icon_at.h)?;
        v.SetOffset(at(k.icon_at.x, k.icon_at.y))?;
        k.replace_icon(v)
    }

    /// An app that cannot be found shows the first letter of its name, dimmed.
    pub fn set_missing(&mut self, g: &Gfx, key: usize, name: &str) -> Result<()> {
        let letter = name.chars().next().unwrap_or('?').to_uppercase().to_string();
        let t = g.text(&letter, 14.0 * self.scale, 600, 0.0)?;
        let k = &mut self.keys[key];
        let v = g.sprite(&t.brush, t.w, t.h)?;
        v.SetOffset(at(k.icon_at.x + (k.icon_at.w - t.w) / 2, k.icon_at.y + (k.icon_at.h - t.h) / 2))?;
        v.SetOpacity(MISSING)?;
        k.replace_icon(v)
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
