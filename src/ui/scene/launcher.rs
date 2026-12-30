//! The contents of the launcher: a grid of apps over a search field.
use super::{
    Canvas, at, fade,
    gfx::{Gfx, TextStyle},
    span,
};
use crate::{
    model::menu::Glyph,
    platform::typing::Text,
    ui::{
        layout::{LauncherLayout, RectI},
        raster::{self, Image},
        tokens::*,
    },
};
use windows::{Foundation::TimeSpan, UI::Composition::*, core::*};
use windows_numerics::Vector2;

const GROW_MS: u64 = 340;
const FADE_MS: u64 = 160;
const REDUCED_MS: u64 = 80;

/// One result, as it is drawn.
pub struct Shown<'a> {
    pub name: &'a str,
    /// Premultiplied BGRA at the size of `LauncherLayout::icon`, or None if the app has none.
    /// Nothing at all until the answer has arrived.
    pub icon: Option<Option<&'a [u8]>>,
}

pub struct LauncherScene {
    grid: ContainerVisual,
    text: ContainerVisual,
    /// Under the chosen app.
    mark: SpriteVisual,
    cells: usize,
}

impl LauncherScene {
    /// `from` is the bar, in the coordinates of the launcher's window: that is what it grows out of.
    pub fn new(
        g: &Gfx,
        canvas: &Canvas,
        l: &LauncherLayout,
        from: &RectI,
        animate: bool,
        entering: bool,
    ) -> Result<Self> {
        let c = &g.compositor;
        let layer = || -> Result<ContainerVisual> {
            let v = c.CreateContainerVisual()?;
            v.SetSize(Vector2 { x: l.w as f32, y: l.h as f32 })?;
            Ok(v)
        };
        let (root, inside) = (layer()?, layer()?);
        let panel = raster::launcher(l);
        let ground = g.sprite(&g.image(&panel)?, panel.w, panel.h)?;
        root.Children()?.InsertAtTop(&ground)?;
        root.Children()?.InsertAtTop(&inside)?;

        let px = |v: f32| (v * l.scale).round() as i32;
        let put = |i: &Image, x: i32, y: i32| -> Result<SpriteVisual> {
            let v = g.sprite(&g.image(i)?, i.w, i.h)?;
            v.SetOffset(at(x, y))?;
            inside.Children()?.InsertAtTop(&v)?;
            Ok(v)
        };
        let mark = put(&raster::plate(l.cell_w, px(CELL_H), CELL_RADIUS * l.scale, CONTROL), 0, 0)?;
        mark.SetOpacity(0.0)?;
        let f = l.field;
        put(&raster::plate(f.w, f.h, FIELD_RADIUS * l.scale, CONTROL), f.x, f.y)?;
        let glass = raster::glyph(Glyph::Search, l.scale, TEXT_MUTED);
        put(&glass, f.x + px(18.0), f.y + (f.h - glass.h) / 2)?;

        let (grid, text) = (layer()?, c.CreateContainerVisual()?);
        inside.Children()?.InsertAtTop(&grid)?;
        // The text scrolls inside the field and must not run over its end.
        text.SetSize(Vector2 { x: text_room(l) as f32, y: f.h as f32 })?;
        text.SetOffset(at(f.x + px(50.0), f.y))?;
        text.SetClip(&c.CreateInsetClip()?)?;
        inside.Children()?.InsertAtTop(&text)?;

        if entering && animate {
            grow(g, &root, &ground, l, from)?;
            fade_in(g, &inside, FADE_MS)?;
        } else if entering {
            fade_in(g, &root, REDUCED_MS)?;
        }
        canvas.0.SetRoot(&root)?;
        Ok(Self { grid, text, mark, cells: 0 })
    }

    pub fn show_results(&mut self, g: &Gfx, l: &LauncherLayout, results: &[Shown], over: usize) -> Result<()> {
        let all = self.grid.Children()?;
        all.RemoveAll()?;
        self.cells = l.cells.len();
        let px = |v: f32| (v * l.scale).round() as i32;
        for (i, (r, cell)) in results.iter().zip(&l.cells).enumerate() {
            if let Some(icon) = r.icon {
                all.InsertAtTop(&picture(g, l, i, icon, r.name)?)?;
            }
            let most = Some(cell.w);
            let t =
                g.text(r.name, TextStyle { size: 13.0 * l.scale, weight: 500.0, tracking: 0.0, color: WHITE, most })?;
            let v = g.sprite(&t.brush, t.w, t.h)?;
            v.SetOffset(at(cell.x + (cell.w - t.w) / 2, cell.y + px(CELL_TOP + CELL_ICON + 10.0)))?;
            all.InsertAtTop(&v)?;
        }
        if results.is_empty() {
            let style = TextStyle { size: 22.0 * l.scale, weight: 600.0, tracking: -0.02, color: WHITE, most: None };
            let t = g.text("No app by that name", style)?;
            let v = g.sprite(&t.brush, t.w, t.h)?;
            v.SetOffset(at((l.w - t.w) / 2, l.body.y + (l.field.y - l.body.y - t.h) / 2))?;
            all.InsertAtTop(&v)?;
        }
        self.set_over(l, over)
    }

    /// Adds the icon of one result that has just arrived.
    pub fn add_icon(&self, g: &Gfx, l: &LauncherLayout, cell: usize, icon: Option<&[u8]>, name: &str) -> Result<()> {
        if cell < self.cells { self.grid.Children()?.InsertAtTop(&picture(g, l, cell, icon, name)?) } else { Ok(()) }
    }

    pub fn set_over(&self, l: &LauncherLayout, over: usize) -> Result<()> {
        match l.cells.get(over) {
            Some(c) => {
                self.mark.SetOffset(at(c.x, c.y))?;
                self.mark.SetOpacity(1.0)
            }
            None => self.mark.SetOpacity(0.0),
        }
    }

    /// Draws the text with its caret, which stands still: nothing here moves by itself.
    pub fn show_text(&self, g: &Gfx, l: &LauncherLayout, t: &Text) -> Result<()> {
        let all = self.text.Children()?;
        all.RemoveAll()?;
        let (px, h) = (|v: f32| (v * l.scale).round() as i32, l.field.h);
        let style = |color| TextStyle { size: 17.0 * l.scale, weight: 400.0, tracking: -0.01, color, most: None };
        let put = |v: &SpriteVisual, x: i32, y: i32| -> Result<()> {
            v.SetOffset(at(x, y))?;
            all.InsertAtTop(v)
        };
        let (from, to, caret, line) = if t.text.is_empty() {
            (0, 0, 0, g.text("Search apps", style(TEXT_MUTED))?)
        } else {
            let (from, to, line) = g.text_with_marks(&t.text, style(WHITE), t.from, t.to)?;
            (from, to, if t.caret == t.from { from } else { to }, line)
        };
        let (caret_w, caret_h) = (px(2.0).max(1), px(22.0));
        // Scrolls only as far as the caret needs it.
        let scroll = (caret + caret_w - text_room(l)).max(0);
        if to > from {
            let i = raster::plate(to - from, px(26.0), 4.0 * l.scale, TRACK);
            put(&g.sprite(&g.image(&i)?, i.w, i.h)?, from - scroll, (h - i.h) / 2)?;
        }
        // The hint makes room for the caret in front of it.
        let hint = if t.text.is_empty() { caret_w + px(1.0) } else { 0 };
        put(&g.sprite(&line.brush, line.w, line.h)?, hint - scroll, (h - line.h) / 2)?;
        let i = raster::plate(caret_w, caret_h, 1.0, WHITE);
        put(&g.sprite(&g.image(&i)?, i.w, i.h)?, caret - scroll, (h - caret_h) / 2)
    }
}

/// Width of the text inside the field.
fn text_room(l: &LauncherLayout) -> i32 {
    l.field.w - (68.0 * l.scale).round() as i32
}

/// The icon of an app, or the first letter of its name.
fn picture(g: &Gfx, l: &LauncherLayout, cell: usize, icon: Option<&[u8]>, name: &str) -> Result<SpriteVisual> {
    let r = l.icon(cell);
    let (v, w, h) = match icon {
        Some(bits) => (g.sprite(&g.image(&Image { w: r.w, h: r.h, px: bits.to_vec() })?, r.w, r.h)?, r.w, r.h),
        None => {
            let letter = name.chars().next().unwrap_or('?').to_uppercase().to_string();
            let style = TextStyle { size: 22.0 * l.scale, weight: 600.0, tracking: 0.0, color: TEXT_MUTED, most: None };
            let t = g.text(&letter, style)?;
            (g.sprite(&t.brush, t.w, t.h)?, t.w, t.h)
        }
    };
    v.SetOffset(at(r.x + (r.w - w) / 2, r.y + (r.h - h) / 2))?;
    Ok(v)
}

fn fade_in(g: &Gfx, v: &ContainerVisual, ms: u64) -> Result<()> {
    v.SetOpacity(0.0)?;
    fade(g, v, 1.0, ms, true)
}

/// Grows out of the bar. A black body with rounded corners opens from the bar to its full size, with a joint moving
/// along on each side. The finished picture, with its hairline, takes over at the end.
fn grow(g: &Gfx, root: &ContainerVisual, finished: &SpriteVisual, l: &LauncherLayout, from: &RectI) -> Result<()> {
    let c = &g.compositor;
    let all = root.Children()?;
    let (w, h, corner) = (l.w as f32, l.h as f32, BAR_RADIUS * l.scale);
    let run = |target: &CompositionObject, what: &HSTRING, to: f32| -> Result<()> {
        let a = c.CreateScalarKeyFrameAnimation()?;
        a.InsertKeyFrameWithEasingFunction(1.0, to, &g.ease)?;
        a.SetDuration(span(GROW_MS)?)?;
        target.StartAnimation(what, &a)
    };

    let black = c.CreateSpriteVisual()?;
    black.SetSize(Vector2 { x: w, y: h })?;
    black.SetBrush(&c.CreateColorBrushWithColor(windows::UI::Color { A: 255, R: 0, G: 0, B: 0 })?)?;
    let (round, square) = (Vector2 { x: corner, y: corner }, Vector2 { x: 0.0, y: 0.0 });
    let (left, right) = (from.x as f32, (from.x + from.w) as f32);
    let clip = c.CreateRectangleClipWithSidesAndRadius(left, from.y as f32, right, h, round, round, square, square)?;
    black.SetClip(&clip)?;
    all.InsertAtBottom(&black)?;
    let moving: CompositionObject = clip.cast()?;
    run(&moving, h!("Top"), l.body.y as f32)?;
    run(&moving, h!("Left"), l.body.x as f32)?;
    run(&moving, h!("Right"), (l.body.x + l.body.w) as f32)?;

    for (mirrored, start, end) in
        [(false, from.x - l.joint, l.body.x - l.joint), (true, from.x + from.w, l.body.x + l.body.w)]
    {
        if start != end {
            let i = raster::joint(l.joint, mirrored);
            let v = g.sprite(&g.image(&i)?, i.w, i.h)?;
            v.SetOffset(at(start, l.h - l.joint))?;
            all.InsertAtBottom(&v)?;
            run(&v.cast()?, h!("Offset.X"), end as f32)?;
        }
    }

    finished.SetOpacity(0.0)?;
    let a = c.CreateScalarKeyFrameAnimation()?;
    a.InsertKeyFrame(1.0, 1.0)?;
    a.SetDuration(span(FADE_MS)?)?;
    // The curve has almost arrived by then.
    let wait: TimeSpan = span(GROW_MS - FADE_MS)?;
    a.SetDelayTime(wait)?;
    finished.StartAnimation(h!("Opacity"), &a)
}
