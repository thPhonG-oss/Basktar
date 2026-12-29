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

/// Dropping it takes everything off the window. A window can have only one, so drop the old one first.
pub struct Scene {
    _target: DesktopWindowTarget,
}

impl Scene {
    pub fn new(g: &Gfx, window: HWND, l: &Layout, bar: &Image) -> Result<Self> {
        // SAFETY: the window belongs to this thread and outlives the scene.
        let target =
            unsafe { g.compositor.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(window, false)? };
        let root = g.compositor.CreateContainerVisual()?;
        root.SetSize(Vector2 { x: l.w as f32, y: l.h as f32 })?;
        target.SetRoot(&root)?;
        let all = root.Children()?;
        all.InsertAtTop(&g.sprite(&g.image(bar)?, bar.w, bar.h)?)?;

        let face = g.image(&raster::key(l, false))?;
        for k in &l.keys {
            let v = g.sprite(&face, k.w, k.h)?;
            put(&v, k)?;
            all.InsertAtTop(&v)?;
        }
        Ok(Self { _target: target })
    }
}

fn put(v: &SpriteVisual, at: &RectI) -> Result<()> {
    v.SetOffset(Vector3 { x: at.x as f32, y: at.y as f32, z: 0.0 })
}
