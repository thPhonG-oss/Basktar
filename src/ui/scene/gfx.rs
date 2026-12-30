//! The drawing device, and pictures handed to the compositor.
use super::text::{Line, Type};
use crate::ui::{raster::Image, tokens::Rgb};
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
    text: Type,
}

/// How a line of text looks. Sizes are in physical pixels and are not rounded.
#[derive(Clone, Copy, Debug)]
pub struct TextStyle {
    pub size: f32,
    pub weight: f32,
    pub tracking: f32,
    pub color: Rgb,
    /// Cut with an ellipsis beyond this width.
    pub most: Option<i32>,
}

/// A line of text, drawn and measured.
pub struct TextSurface {
    pub brush: CompositionSurfaceBrush,
    pub w: i32,
    pub h: i32,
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
        Ok(Self { compositor, ease, device, text: Type::new()? })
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

    /// One line of text. See `Type::line` for the measures.
    pub fn text(&self, text: &str, style: TextStyle) -> Result<TextSurface> {
        self.draw_line(&self.text.line(text, style.size, style.weight, style.tracking, style.most)?, style.color)
    }

    /// Also tells how far from the start two places in the text are, counted in UTF-16 units.
    pub fn text_with_marks(&self, text: &str, style: TextStyle, a: usize, b: usize) -> Result<(i32, i32, TextSurface)> {
        let line = self.text.line(text, style.size, style.weight, style.tracking, style.most)?;
        Ok((line.x_after(a)?, line.x_after(b)?, self.draw_line(&line, style.color)?))
    }

    fn draw_line(&self, line: &Line, Rgb([r, g, b]): Rgb) -> Result<TextSurface> {
        let brush = self.surface(line.w, line.h, |dc, at| {
            let color = [r, g, b].map(|c| f32::from(c) / 255.0);
            let color = D2D1_COLOR_F { r: color[0], g: color[1], b: color[2], a: 1.0 };
            // SAFETY: called between BeginDraw and EndDraw, on the context they gave out.
            unsafe {
                // Coloured fringes would be wrong once DWM moves or fades the text.
                dc.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
                let ink = dc.CreateSolidColorBrush(&color, None)?;
                dc.DrawTextLayout(at, &line.layout, &ink, D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT);
            }
            Ok(())
        })?;
        Ok(TextSurface { brush, w: line.w, h: line.h })
    }

    pub fn sprite(&self, brush: &CompositionSurfaceBrush, w: i32, h: i32) -> Result<SpriteVisual> {
        let v = self.compositor.CreateSpriteVisual()?;
        v.SetSize(Vector2 { x: w as f32, y: h as f32 })?;
        v.SetBrush(brush)?;
        Ok(v)
    }
}
