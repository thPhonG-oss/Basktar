//! The contents of a menu or a list of windows.
use super::{
    Canvas, at, fade,
    gfx::{Gfx, TextStyle},
    span,
};
use crate::{
    model::menu::{Glyph, Menu, Row, WindowState},
    ui::{
        layout::{PopupLayout, RectI},
        raster::{self, Image},
        tokens::*,
    },
};
use windows::{UI::Composition::*, core::*};
use windows_numerics::Vector2;

const RISE_MS: u64 = 300;
const FADE_MS: u64 = 160;
const REDUCED_MS: u64 = 80;
const TIP_MS: u64 = 120;

pub struct PopupScene {
    rows: Vec<RectI>,
    first: usize,
    scale: f32,
    /// Under the row that is marked.
    mark: SpriteVisual,
    close: SpriteVisual,
    /// "Minimized", where a row says so. Makes way for the close button.
    captions: Vec<(usize, SpriteVisual)>,
}

impl PopupScene {
    /// `entering` plays the opening motion. Off when the contents of an open menu change.
    pub fn new(
        g: &Gfx,
        canvas: &Canvas,
        l: &PopupLayout,
        menu: &Menu,
        p: &Palette,
        animate: bool,
        entering: bool,
    ) -> Result<Self> {
        let root = g.compositor.CreateContainerVisual()?;
        root.SetSize(Vector2 { x: l.w as f32, y: l.h as f32 })?;
        let all = root.Children()?;
        let show = |i: &Image, x: i32, y: i32| -> Result<SpriteVisual> {
            let v = g.sprite(&g.image(i)?, i.w, i.h)?;
            v.SetOffset(at(x, y))?;
            Ok(v)
        };
        let ground = raster::popup(l);
        all.InsertAtTop(&show(&ground, 0, 0)?)?;

        let px = |v: f32| (v * l.scale).round() as i32;
        let row_w = l.rows.first().map_or(1, |r| r.w);
        let plate = raster::plate(row_w, px(ROW_H), ROW_RADIUS * l.scale, CONTROL);
        let mark = show(&plate, 0, 0)?;
        mark.SetOpacity(0.0)?;
        all.InsertAtTop(&mark)?;

        let style = |size: f32, weight, color, most| TextStyle {
            size: size * l.scale,
            weight,
            tracking: if size == 14.0 { -0.006 } else { 0.0 },
            color,
            most,
        };
        let mut captions = vec![];
        for (i, (row, r)) in menu.rows.iter().skip(l.first).zip(&l.rows).enumerate() {
            let middle = |h: i32| r.y + (r.h - h) / 2;
            let write = |text: &str, s: TextStyle, x: i32| -> Result<SpriteVisual> {
                let t = g.text(text, s)?;
                let v = g.sprite(&t.brush, t.w, t.h)?;
                v.SetOffset(at(if x < 0 { r.x + r.w + x - t.w } else { r.x + x }, middle(t.h)))?;
                all.InsertAtTop(&v)?;
                Ok(v)
            };
            match row {
                Row::Item { text, glyph, warning, .. } => {
                    let (ink, dim) = if *warning { (WARNING, WARNING) } else { (WHITE, TEXT_SECONDARY) };
                    let picture = raster::glyph(*glyph, 0.9 * l.scale, dim);
                    all.InsertAtTop(&show(&picture, r.x + px(12.0), middle(picture.h))?)?;
                    write(text, style(14.0, 550.0, ink, Some(r.w - px(54.0))), px(42.0))?;
                }
                Row::Window { title, state, .. } => {
                    if *state == WindowState::Front {
                        let dot = raster::dot(px(7.0), p.glow);
                        all.InsertAtTop(&show(&dot, r.x + px(12.0), middle(dot.h))?)?;
                    }
                    let away = *state == WindowState::Minimized;
                    if away {
                        captions.push((i, write("Minimized", style(12.0, 500.0, TEXT_MUTED, None), -px(12.0))?));
                    }
                    let ink = if away { TEXT_SECONDARY } else { WHITE };
                    let room = r.w - px(29.0) - px(if away { 82.0 } else { 40.0 });
                    write(title, style(14.0, 550.0, ink, Some(room)), px(29.0))?;
                }
                Row::Line => {
                    let line = raster::plate(r.w - 2 * px(12.0), px(1.0).max(1), 0.5, TRACK);
                    all.InsertAtTop(&show(&line, r.x + px(12.0), middle(line.h))?)?;
                }
                Row::Note(text) => {
                    write(text, style(13.0, 500.0, TEXT_SECONDARY, Some(r.w - px(24.0))), px(12.0))?;
                }
            }
        }
        let cross = raster::glyph(Glyph::Close, 0.8 * l.scale, TEXT_SECONDARY);
        let close = show(&cross, 0, 0)?;
        close.SetOpacity(0.0)?;
        all.InsertAtTop(&close)?;

        if entering {
            enter(g, &root, l, animate)?;
        }
        canvas.0.SetRoot(&root)?;
        let mut me = Self { rows: l.rows.clone(), first: l.first, scale: l.scale, mark, close, captions };
        me.mark(menu)?;
        Ok(me)
    }

    /// Shows which row is marked.
    pub fn mark(&mut self, menu: &Menu) -> Result<()> {
        let row = menu.over.and_then(|o| o.checked_sub(self.first)).filter(|i| *i < self.rows.len());
        let closes = row.is_some_and(|i| matches!(menu.rows[i + self.first], Row::Window { .. }));
        self.mark.SetOpacity(if row.is_some() { 1.0 } else { 0.0 })?;
        self.close.SetOpacity(if closes { 1.0 } else { 0.0 })?;
        for (i, caption) in &self.captions {
            caption.SetOpacity(if row == Some(*i) { 0.0 } else { 1.0 })?;
        }
        if let Some(r) = row.map(|i| self.rows[i]) {
            self.mark.SetOffset(at(r.x, r.y))?;
            let size = (16.0 * self.scale).round() as i32;
            let end = (12.0 * self.scale).round() as i32;
            self.close.SetOffset(at(r.x + r.w - end - size, r.y + (r.h - size) / 2))?;
        }
        Ok(())
    }
}

/// Draws the name of an app. Returns the size its window needs.
pub fn tip(g: &Gfx, canvas: &Canvas, name: &str, scale: f32, animate: bool) -> Result<(i32, i32)> {
    let most = Some((TIP_MOST * scale) as i32);
    let t = g.text(name, TextStyle { size: 13.0 * scale, weight: 500.0, tracking: 0.0, color: WHITE, most })?;
    let (ground, x, y) = raster::tip(t.w, t.h, scale);
    let root = g.compositor.CreateContainerVisual()?;
    root.SetSize(Vector2 { x: ground.w as f32, y: ground.h as f32 })?;
    root.Children()?.InsertAtTop(&g.sprite(&g.image(&ground)?, ground.w, ground.h)?)?;
    let text = g.sprite(&t.brush, t.w, t.h)?;
    text.SetOffset(at(x, y))?;
    root.Children()?.InsertAtTop(&text)?;
    if animate {
        root.SetOpacity(0.0)?;
        fade(g, &root, 1.0, TIP_MS, true)?;
    }
    canvas.0.SetRoot(&root)?;
    Ok((ground.w, ground.h))
}

/// Rises out of the bar behind a clip that opens upwards. Without motion, or when it floats, it only fades in.
fn enter(g: &Gfx, root: &ContainerVisual, l: &PopupLayout, animate: bool) -> Result<()> {
    root.SetOpacity(0.0)?;
    if !animate || !l.attached {
        return fade(g, root, 1.0, if animate { FADE_MS } else { REDUCED_MS }, true);
    }
    let clip = g.compositor.CreateInsetClipWithInsets(0.0, l.h as f32, 0.0, 0.0)?;
    root.SetClip(&clip)?;
    let rise = g.compositor.CreateScalarKeyFrameAnimation()?;
    rise.InsertKeyFrameWithEasingFunction(1.0, 0.0, &g.ease)?;
    rise.SetDuration(span(RISE_MS)?)?;
    clip.StartAnimation(h!("TopInset"), &rise)?;
    root.SetOpacity(1.0)
}
