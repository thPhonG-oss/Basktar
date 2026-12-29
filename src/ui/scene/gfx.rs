//! The drawing device, and pictures handed to the compositor.
use crate::ui::raster::Image;
use windows::{
    Graphics::{
        DirectX::{DirectXAlphaMode, DirectXPixelFormat},
        SizeInt32,
    },
    System::DispatcherQueueController,
    UI::Composition::*,
    Win32::{
        Foundation::*,
        Graphics::{
            Direct2D::{Common::*, *},
            Direct3D::*,
            Direct3D11::*,
            Dxgi::{Common::*, *},
        },
        System::{
            Com::*,
            WinRT::{Composition::*, *},
        },
    },
    core::*,
};
use windows_numerics::Vector2;

/// The compositor needs COM and a dispatcher queue on its thread. Keep the result alive until the loop ends.
pub fn prepare_thread() -> Result<DispatcherQueueController> {
    // SAFETY: called once, first thing on the UI thread.
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        CreateDispatcherQueueController(DispatcherQueueOptions {
            dwSize: size_of::<DispatcherQueueOptions>() as u32,
            threadType: DQTYPE_THREAD_CURRENT,
            apartmentType: DQTAT_COM_NONE,
        })
    }
}

pub struct Gfx {
    pub compositor: Compositor,
    /// The one curve all motion uses.
    pub ease: CubicBezierEasingFunction,
    device: CompositionGraphicsDevice,
}

impl Gfx {
    pub fn new() -> Result<Self> {
        let compositor = Compositor::new()?;
        // SAFETY: plain object creation; every result is checked.
        let device = unsafe {
            // Pictures are uploaded once and composited by DWM on the GPU. The software device saves
            // loading the graphics driver into this process, which costs more memory than all of Frame.
            let mut d3d = None;
            let flags = D3D11_CREATE_DEVICE_BGRA_SUPPORT;
            let module = HMODULE::default();
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_WARP,
                module,
                flags,
                None,
                D3D11_SDK_VERSION,
                Some(&mut d3d),
                None,
                None,
            )?;
            let dxgi: IDXGIDevice = d3d.ok_or(E_POINTER)?.cast()?;
            let d2d: ID2D1Factory1 = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            compositor.cast::<ICompositorInterop>()?.CreateGraphicsDevice(&d2d.CreateDevice(&dxgi)?)?
        };
        let ease =
            compositor.CreateCubicBezierEasingFunction(Vector2 { x: 0.22, y: 1.0 }, Vector2 { x: 0.36, y: 1.0 })?;
        Ok(Self { compositor, ease, device })
    }

    /// Uploads a picture.
    pub fn image(&self, i: &Image) -> Result<CompositionSurfaceBrush> {
        self.surface(i.w, i.h, |dc, at| {
            let format = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: 96.0,
                dpiY: 96.0,
                ..Default::default()
            };
            assert_eq!(i.px.len(), (i.w * i.h * 4) as usize, "the picture must match its size");
            let size = D2D_SIZE_U { width: i.w as u32, height: i.h as u32 };
            let to = D2D_RECT_F { left: at.x, top: at.y, right: at.x + i.w as f32, bottom: at.y + i.h as f32 };
            // SAFETY: the length was just checked, and the bitmap copies the pixels.
            unsafe {
                let b = dc.CreateBitmap(size, Some(i.px.as_ptr().cast()), i.w as u32 * 4, &format)?;
                dc.DrawBitmap(&b, Some(&to), 1.0, D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR, None, None);
            }
            Ok(())
        })
    }

    /// A new surface, filled by `paint`, which must stay inside the size, starting at the point it is given.
    pub fn surface(
        &self,
        w: i32,
        h: i32,
        paint: impl FnOnce(&ID2D1DeviceContext, Vector2) -> Result<()>,
    ) -> Result<CompositionSurfaceBrush> {
        let size = SizeInt32 { Width: w, Height: h };
        let (format, alpha) = (DirectXPixelFormat::B8G8R8A8UIntNormalized, DirectXAlphaMode::Premultiplied);
        let surface = self.device.CreateDrawingSurface2(size, format, alpha)?;
        let target: ICompositionDrawingSurfaceInterop = surface.cast()?;
        // SAFETY: BeginDraw and EndDraw are paired, also when painting fails.
        unsafe {
            let mut at = POINT::default();
            let dc: ID2D1DeviceContext = target.BeginDraw(None, &mut at)?;
            dc.Clear(None);
            let painted = paint(&dc, Vector2 { x: at.x as f32, y: at.y as f32 });
            target.EndDraw()?;
            painted?;
        }
        self.compositor.CreateSurfaceBrushWithSurface(&surface)
    }

    pub fn sprite(&self, brush: &CompositionSurfaceBrush, w: i32, h: i32) -> Result<SpriteVisual> {
        let v = self.compositor.CreateSpriteVisual()?;
        v.SetSize(Vector2 { x: w as f32, y: h as f32 })?;
        v.SetBrush(brush)?;
        Ok(v)
    }
}
