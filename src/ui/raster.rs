//! Shapes drawn by formula into premultiplied BGRA pixels.
use crate::model::menu::Glyph;
use crate::ui::{
    layout::{LauncherLayout, Layout, PopupLayout, RectI},
    tokens::*,
};

/// Premultiplied BGRA, row by row from the top.
#[derive(Clone, Debug, PartialEq)]
pub struct Image {
    pub w: i32,
    pub h: i32,
    pub px: Vec<u8>,
}

impl Image {
    pub fn at(&self, x: i32, y: i32) -> [u8; 4] {
        let i = ((y * self.w + x) * 4) as usize;
        [self.px[i], self.px[i + 1], self.px[i + 2], self.px[i + 3]]
    }
}

struct RectF {
    cx: f32,
    cy: f32,
    hw: f32,
    hh: f32,
}

/// Calls `f` at every pixel centre. It returns straight red, green, blue (0 to 255) and alpha (0 to 1).
fn draw(w: i32, h: i32, f: impl Fn(f32, f32) -> [f32; 4]) -> Image {
    let mut px = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let [r, g, b, a] = f(x as f32 + 0.5, y as f32 + 0.5);
            px.extend([b * a, g * a, r * a, 255.0 * a].map(|v| v.round() as u8));
        }
    }
    Image { w, h, px }
}

/// How much of a pixel lies inside an edge at signed distance `d`.
fn cover(d: f32) -> f32 {
    (0.5 - d).clamp(0.0, 1.0)
}

/// Signed distance to a rounded rectangle whose corners are superellipses. Negative is inside.
fn rounded(x: f32, y: f32, r: &RectF, rad: f32) -> f32 {
    let (qx, qy) = ((x - r.cx).abs() - r.hw + rad, (y - r.cy).abs() - r.hh + rad);
    if qx <= 0.0 || qy <= 0.0 {
        return qx.max(qy) - rad;
    }
    let (u, v) = (qx / rad, qy / rad);
    let f = (u.powf(CORNER_N) + v.powf(CORNER_N)).powf(1.0 / CORNER_N);
    let slope = (u / f).powf(CORNER_N - 1.0).hypot((v / f).powf(CORNER_N - 1.0));
    (f - 1.0) * rad / slope
}

/// Signed distance to a plain rectangle given by its left, top, width and height.
fn boxed(x: f32, y: f32, [l, t, w, h]: [f32; 4]) -> f32 {
    let (qx, qy) = ((x - l - w / 2.0).abs() - w / 2.0, (y - t - h / 2.0).abs() - h / 2.0);
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0)
}

/// Black inside an edge at signed distance `d`, and a hairline just outside it.
fn black(d: f32, scale: f32) -> [f32; 4] {
    let black = cover(d);
    let line = HAIRLINE_ALPHA * cover(d - HAIRLINE * scale) * (1.0 - black);
    let alpha = black + line;
    let white = if alpha > 0.0 { 255.0 * line / alpha } else { 0.0 };
    [white, white, white, alpha]
}

/// Black that stands on an edge below it: rounded on top, with a concave joint on each side of its foot.
fn standing(w: i32, h: i32, body: &RectI, joint: i32, scale: f32) -> Image {
    let (wide, high, joint) = (w as f32, h as f32, joint as f32);
    // The body runs on below, so it has no bottom edge.
    let (top, bottom) = (body.y as f32, high + 100.0);
    let body = RectF { cx: wide / 2.0, cy: (top + bottom) / 2.0, hw: body.w as f32 / 2.0, hh: (bottom - top) / 2.0 };
    draw(w, h, |x, y| {
        let mut d = rounded(x, y, &body, BAR_RADIUS * scale);
        let from_side = x.min(wide - x);
        if from_side < joint && y >= high - joint {
            d = d.min(joint - from_side.hypot(y - (high - joint)));
        }
        black(d, scale)
    })
}

/// The bar with its joints and hairline, as large as the window.
pub fn bar(l: &Layout) -> Image {
    standing(l.w, l.h, &l.body, l.joint, l.scale)
}

/// The ground of a menu or list, as large as its window.
pub fn popup(l: &PopupLayout) -> Image {
    if l.attached {
        return standing(l.w, l.h, &l.body, l.joint, l.scale);
    }
    floating(l.w, l.h, &l.body, BAR_RADIUS, l.scale)
}

/// Black that touches nothing, with its hairline.
fn floating(w: i32, h: i32, body: &RectI, radius: f32, scale: f32) -> Image {
    let (hw, hh) = (body.w as f32 / 2.0, body.h as f32 / 2.0);
    let shape = RectF { cx: body.x as f32 + hw, cy: body.y as f32 + hh, hw, hh };
    draw(w, h, |x, y| black(rounded(x, y, &shape, radius * scale), scale))
}

/// The ground of a name, around a text of this size. Returns it with the place of the text inside.
pub fn tip(text_w: i32, text_h: i32, scale: f32) -> (Image, i32, i32) {
    let px = |v: f32| (v * scale).round() as i32;
    let pad = (HAIRLINE * scale).ceil() as i32;
    let body = RectI { x: pad, y: pad, w: text_w + 2 * px(TIP_SIDE), h: px(TIP_H) };
    let image = floating(body.w + 2 * pad, body.h + 2 * pad, &body, TIP_RADIUS, scale);
    (image, pad + px(TIP_SIDE), pad + (body.h - text_h) / 2)
}

/// A round dot.
pub fn dot(size: i32, Rgb([r, g, b]): Rgb) -> Image {
    let half = size as f32 / 2.0;
    draw(size, size, |x, y| [f32::from(r), f32::from(g), f32::from(b), cover((x - half).hypot(y - half) - half)])
}

/// The black corner between a panel and the screen edge, beside its foot.
pub fn joint(size: i32, mirrored: bool) -> Image {
    let r = size as f32;
    draw(size, size, |x, y| {
        let x = if mirrored { r - x } else { x };
        [0.0, 0.0, 0.0, cover(r - x.hypot(y))]
    })
}

/// The whole launcher: it stands on the screen edge, behind the bar.
pub fn launcher(l: &LauncherLayout) -> Image {
    standing(l.w, l.h, &l.body, l.joint, l.scale)
}

/// The visible part of `outer` as rectangles, without the solid part of `inner`, which lies at `at` in it.
///
/// The bar keeps its keys, while its hairline disappears under the launcher, so that the two become one shape.
pub fn region_around(outer: &Image, inner: &Image, at: (i32, i32)) -> Vec<RectI> {
    let solid = |x: i32, y: i32| {
        let (x, y) = (x - at.0, y - at.1);
        (0..inner.w).contains(&x) && (0..inner.h).contains(&y) && inner.at(x, y) == [0, 0, 0, 255]
    };
    region_where(outer.w, outer.h, |x, y| outer.at(x, y)[3] > 0 && !solid(x, y))
}

/// A plain shape in one colour, with superellipse corners.
pub fn plate(w: i32, h: i32, radius: f32, Rgb([r, g, b]): Rgb) -> Image {
    let (hw, hh) = (w as f32 / 2.0, h as f32 / 2.0);
    let shape = RectF { cx: hw, cy: hh, hw, hh };
    let radius = radius.min(hw).min(hh);
    draw(w, h, |x, y| [f32::from(r), f32::from(g), f32::from(b), cover(rounded(x, y, &shape, radius))])
}

/// Distance to a line from `a` to `b`.
fn line(x: f32, y: f32, a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let t = (((x - a.0) * dx + (y - a.1) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    (x - a.0 - t * dx).hypot(y - a.1 - t * dy)
}

/// A glyph in a 20 by 20 box, drawn with a round pen 1.6 wide.
pub fn glyph(which: Glyph, scale: f32, Rgb([r, g, b]): Rgb) -> Image {
    let strokes: &[&[(f32, f32)]] = match which {
        Glyph::Search => &[&[(12.8, 12.8), (17.2, 17.2)]],
        Glyph::Plus => &[&[(10.0, 3.6), (10.0, 16.4)], &[(3.6, 10.0), (16.4, 10.0)]],
        Glyph::Close => &[&[(5.0, 5.0), (15.0, 15.0)], &[(15.0, 5.0), (5.0, 15.0)]],
        Glyph::Pin => &[
            &[(6.8, 2.8), (13.2, 2.8), (13.2, 8.8), (15.4, 12.2), (4.6, 12.2), (6.8, 8.8), (6.8, 2.8)],
            &[(10.0, 12.4), (10.0, 17.6)],
        ],
    };
    let size = (20.0 * scale).round() as i32;
    draw(size, size, |x, y| {
        let (x, y) = (x / scale, y / scale);
        let pairs = strokes.iter().flat_map(|s| s.windows(2));
        let mut d = pairs.map(|p| line(x, y, p[0], p[1])).fold(f32::MAX, f32::min);
        if which == Glyph::Search {
            d = d.min(((x - 8.6).hypot(y - 8.6) - 5.4).abs());
        }
        [f32::from(r), f32::from(g), f32::from(b), cover((d - 0.8) * scale)]
    })
}

fn gradient(stops: &[(Rgb, f32)], at: f32) -> [f32; 3] {
    let i = stops.iter().skip(1).position(|s| at <= s.1).unwrap_or(stops.len() - 2);
    let ((Rgb(a), from), (Rgb(b), to)) = (stops[i], stops[i + 1]);
    let t = ((at - from) / (to - from)).clamp(0.0, 1.0);
    [0, 1, 2].map(|c| a[c] as f32 + (b[c] as f32 - a[c] as f32) * t)
}

pub fn key(l: &Layout, hover: bool) -> Image {
    let (w, h) = (l.key.0 as f32, l.key.1 as f32);
    let shape = RectF { cx: w / 2.0, cy: h / 2.0, hw: w / 2.0, hh: h / 2.0 };
    let stops: &[(Rgb, f32)] = if hover { &KEY_HOVER } else { &KEY_GRADIENT };
    draw(l.key.0, l.key.1, |x, y| {
        let top_line = 0.2 * cover(y - 0.5 * l.scale);
        let [r, g, b] = gradient(stops, y / h).map(|c| c + (255.0 - c) * top_line);
        [r, g, b, cover(rounded(x, y, &shape, KEY_RADIUS * l.scale))]
    })
}

/// Room around the key for the ring and its halo.
pub fn ring_pad(scale: f32) -> i32 {
    ((HALO_BLUR + HALO_SPREAD) * scale).ceil() as i32
}

/// The light around the active app's key: a thin line and a soft halo, only outside the key.
pub fn ring(l: &Layout, p: &Palette) -> Image {
    let (pad, s) = (ring_pad(l.scale), l.scale);
    let (w, h) = (l.key.0 + 2 * pad, l.key.1 + 2 * pad);
    let (cx, cy) = (w as f32 / 2.0, h as f32 / 2.0);
    let key = RectF { cx, cy, hw: l.key.0 as f32 / 2.0, hh: l.key.1 as f32 / 2.0 };
    let (Rgb(line_rgb), Rgb(halo_rgb)) = (p.glow, p.halo.rgb);
    draw(w, h, |x, y| {
        let d = rounded(x, y, &key, KEY_RADIUS * s);
        let outside = 1.0 - cover(d);
        let line = cover(d - RING_WIDTH * s) * outside;
        // A blurred edge: half strength at the edge of the spread. The curve is close to a Gaussian's.
        let sigma = HALO_BLUR * s / 2.0;
        let halo = p.halo.alpha * outside / (1.0 + (1.7 * (d - HALO_SPREAD * s) / sigma).exp());
        let alpha = line + halo * (1.0 - line);
        let mix = |i: usize| {
            let sum = f32::from(line_rgb[i]) * line + f32::from(halo_rgb[i]) * halo * (1.0 - line);
            if alpha > 0.0 { sum / alpha } else { 0.0 }
        };
        [mix(0), mix(1), mix(2), alpha]
    })
}

/// Room around the key for the keyboard outline.
pub fn outline_pad(scale: f32) -> i32 {
    ((FOCUS_GAP + FOCUS_WIDTH) * scale).ceil() as i32
}

/// The outline around the key that has the keyboard. Its corners run parallel to those of the key.
pub fn outline(l: &Layout) -> Image {
    let (pad, s) = (outline_pad(l.scale), l.scale);
    let (w, h) = (l.key.0 + 2 * pad, l.key.1 + 2 * pad);
    let gap = FOCUS_GAP * s;
    let inner = RectF {
        cx: w as f32 / 2.0,
        cy: h as f32 / 2.0,
        hw: l.key.0 as f32 / 2.0 + gap,
        hh: l.key.1 as f32 / 2.0 + gap,
    };
    draw(w, h, |x, y| {
        let d = rounded(x, y, &inner, (KEY_RADIUS + FOCUS_GAP) * s);
        [255.0, 255.0, 255.0, cover(d - FOCUS_WIDTH * s) * (1.0 - cover(d))]
    })
}

/// Light leaking out from under a running app's key. Its top edge belongs at the key's bottom edge.
pub fn strip(scale: f32, glow: Rgb) -> Image {
    let reach = 2.0 * LIGHT_FALLOFF;
    let (w, h) = (LIGHT_W + 2.0 * reach, LIGHT_OFFSET + LIGHT_H + reach);
    let [r, g, b] = glow.0.map(f32::from);
    draw((w * scale).round() as i32, (h * scale).round() as i32, |x, y| {
        let d = boxed(x / scale, y / scale, [reach, LIGHT_OFFSET, LIGHT_W, LIGHT_H]).max(0.0);
        [r, g, b, (-3.0 * d / LIGHT_FALLOFF).exp()]
    })
}

/// Battery glyph in a 20 by 20 box.
pub fn battery(scale: f32, percent: u8) -> Image {
    let size = (20.0 * scale).round() as i32;
    let level = 10.4 * f32::from(percent.min(100)) / 100.0;
    draw(size, size, |x, y| {
        let (x, y) = (x / scale, y / scale);
        let outline = boxed(x, y, [1.8, 6.0, 14.0, 8.0]).abs() - 0.8;
        let tip = boxed(x, y, [18.2, 8.6, 0.0, 2.8]) - 0.8;
        let fill = boxed(x, y, [3.6, 7.8, level, 4.4]);
        [255.0, 255.0, 255.0, cover(outline.min(tip).min(fill) * scale)]
    })
}

/// The visible part as rectangles, for a window region.
pub fn region(i: &Image) -> Vec<RectI> {
    region_where(i.w, i.h, |x, y| i.at(x, y)[3] > 0)
}

fn region_where(w: i32, h: i32, is_in: impl Fn(i32, i32) -> bool) -> Vec<RectI> {
    let mut out: Vec<RectI> = vec![];
    // Where the runs of the row above start in `out`. A run that repeats makes its rectangle taller.
    let mut above = 0;
    for y in 0..h {
        let (row, mut x) = (out.len(), 0);
        let mut grown = vec![];
        while x < w {
            let start = x;
            while x < w && is_in(x, y) {
                x += 1;
            }
            if x > start {
                let same = |r: &RectI| (r.x, r.w, r.y + r.h) == (start, x - start, y);
                match out[above..row].iter().position(same) {
                    Some(i) => grown.push(above + i),
                    None => out.push(RectI { x: start, y, w: x - start, h: 1 }),
                }
            }
            x += 1;
        }
        for i in &grown {
            out[*i].h += 1;
        }
        above = grown.into_iter().min().unwrap_or(row);
    }
    out
}

/// Makes an icon that is drawn in black alone white, or it would be lost on black. Takes premultiplied pixels.
pub fn lift_black_ink(px: &mut [u8]) {
    let (mut solid, mut bright) = (0, 0);
    for p in px.as_chunks::<4>().0.iter().filter(|p| p[3] > 128) {
        solid += 1;
        bright += usize::from(p[..3].iter().any(|c| u32::from(*c) * 255 / u32::from(p[3]) > 70));
    }
    // A square that is black all over is a ground, and has something else on it.
    if solid > 0 && bright * 50 <= solid && solid * 10 < px.len() / 4 * 9 {
        for p in px.as_chunks_mut::<4>().0 {
            *p = [p[3]; 4];
        }
    }
}

/// Some shell icons come back with straight alpha. A colour brighter than its alpha proves it.
pub fn premultiply(px: &mut [u8]) {
    if px.as_chunks::<4>().0.iter().any(|p| p[..3].iter().any(|c| *c > p[3])) {
        for p in px.as_chunks_mut::<4>().0 {
            let a = u32::from(p[3]);
            for c in &mut p[..3] {
                *c = (u32::from(*c) * a / 255) as u8;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{config::SizeChoice, ui::tokens::metrics};

    const BLACK: [u8; 4] = [0, 0, 0, 255];
    const CLEAR: [u8; 4] = [0; 4];

    fn five_keys() -> Layout {
        Layout::new(1920, 1.0, metrics(SizeChoice::Auto, 1080.0), 5, true)
    }

    #[test]
    fn bar_is_black_down_to_the_screen_edge() {
        let b = bar(&five_keys());
        assert_eq!((b.at(248, 56), b.at(248, 1)), (BLACK, BLACK));
    }

    #[test]
    fn hairline_sits_just_outside() {
        assert_eq!(bar(&five_keys()).at(248, 0), [69; 4]);
    }

    #[test]
    fn joints_curve_into_the_edge() {
        let b = bar(&five_keys());
        assert_eq!((b.at(21, 56), b.at(0, 40)), (BLACK, CLEAR));
    }

    #[test]
    fn left_and_right_mirror() {
        let b = bar(&five_keys());
        for y in 0..b.h {
            for x in 0..b.w {
                assert_eq!(b.at(x, y), b.at(b.w - 1 - x, y), "at {x},{y}");
            }
        }
    }

    #[test]
    fn corners_are_squarer_than_a_circle() {
        // The edge of a 24 px corner crosses the diagonal 18.29 from its centre. A circle would cross at 16.97.
        let d = |v: f32| rounded(24.0 - v, 24.0 - v, &RectF { cx: 50.0, cy: 50.0, hw: 50.0, hh: 50.0 }, 24.0);
        assert!(d(18.2) < 0.0 && d(18.4) > 0.0, "{} {}", d(18.2), d(18.4));
    }

    #[test]
    fn key_gradient_passes_through_its_middle_stop() {
        let p = key(&five_keys(), false).at(24, 26);
        for (a, b) in p.iter().zip([0x22u8, 0x1F, 0x1D, 255]) {
            assert!(a.abs_diff(b) <= 1, "{p:?}");
        }
    }

    #[test]
    fn hovered_key_is_lighter() {
        let l = five_keys();
        assert!(key(&l, true).at(24, 20)[0] > key(&l, false).at(24, 20)[0] + 5);
    }

    #[test]
    fn region_covers_exactly_what_is_visible() {
        let b = bar(&five_keys());
        let rects = region(&b);
        for y in 0..b.h {
            for x in 0..b.w {
                assert_eq!(rects.iter().any(|r| r.contains(x, y)), b.at(x, y)[3] > 0, "at {x},{y}");
            }
        }
        assert!(rects.len() < 60, "{}", rects.len());
    }

    #[test]
    fn the_launcher_leaves_the_bar_free_but_covers_its_hairline() {
        let bar_l = five_keys();
        let l = LauncherLayout::new(&bar_l, 1920, 12);
        let (panel, bar) = (launcher(&l), bar(&bar_l));
        let holes = region_around(&panel, &bar, (-l.x, -l.y));
        let has = |x: i32, y: i32| holes.iter().any(|r| r.contains(x - l.x, y - l.y));
        // In the bar's own coordinates: a key belongs to the bar, its hairline and all above it to the launcher.
        assert!(!has(bar_l.keys[0].x + 5, bar_l.keys[0].y + 5));
        assert!(has(bar_l.w / 2, 0) && has(bar_l.w / 2, -50));
        assert!(!has(l.x - 5, 0) && !has(l.x + 2, -300), "nothing outside the shape");
        assert_eq!(panel.at(l.w / 2, 0), [69; 4]);
    }

    #[test]
    fn the_search_glyph_is_a_ring_with_a_handle() {
        use crate::model::menu::Glyph;
        let g = glyph(Glyph::Search, 5.0, WHITE);
        // The ring is centred on 8.6 with a radius of 5.4; the handle ends at 17.2.
        assert!(g.at(43, 43)[3] == 0 && g.at(43, 16)[3] > 200 && g.at(80, 80)[3] > 200);
    }

    #[test]
    fn a_popup_joins_the_bar_and_has_a_hairline() {
        use crate::model::menu::Menu;
        let bar = five_keys();
        let p = PopupLayout::new(&bar, 2, &Menu::app(true, 1, false), MENU_W);
        let i = popup(&p);
        let (mid, bottom) = (p.w / 2, p.h - 1);
        assert_eq!((i.w, i.h), (p.w, p.h));
        assert_eq!((i.at(mid, 0), i.at(mid, bottom), i.at(p.joint - 1, bottom)), ([69; 4], BLACK, BLACK));
        assert_eq!(i.at(0, p.h / 2), CLEAR);
    }

    #[test]
    fn a_popup_that_floats_is_closed_all_around() {
        use crate::model::menu::Menu;
        let bar = Layout::new(1920, 1.0, metrics(SizeChoice::Auto, 1080.0), 1, true);
        let i = popup(&PopupLayout::new(&bar, 0, &Menu::app(true, 1, false), LIST_W));
        assert_eq!((i.at(i.w / 2, 0), i.at(i.w / 2, i.h - 1)), ([69; 4], [69; 4]));
        assert_eq!((i.at(0, 0), i.at(i.w - 1, i.h - 1)), (CLEAR, CLEAR));
    }

    #[test]
    fn a_name_has_room_around_its_text() {
        let (i, x, y) = tip(50, 16, 1.0);
        assert_eq!((i.w, i.h, x, y), (50 + 22 + 2, 29 + 2, 12, 7));
        assert_eq!((i.at(i.w / 2, i.h / 2), i.at(0, 0)), (BLACK, CLEAR));
    }

    #[test]
    fn a_dot_is_round() {
        let d = dot(70, WHITE);
        // On the diagonal a circle ends 14.6 % of its size before the corner of its box.
        assert!(d.at(9, 9)[3] == 0 && d.at(12, 12)[3] == 255);
    }

    #[test]
    fn glyphs_are_drawn_where_the_design_has_them() {
        use crate::model::menu::Glyph;
        let on = |g, x, y| glyph(g, 5.0, WHITE).at(x, y)[3] > 200; // 100 px for a 20 px box
        assert!(on(Glyph::Plus, 50, 50) && on(Glyph::Plus, 50, 25) && !on(Glyph::Plus, 30, 30));
        assert!(on(Glyph::Close, 50, 50) && on(Glyph::Close, 32, 32) && !on(Glyph::Close, 50, 30));
        assert!(!on(Glyph::Pin, 5, 5));
    }

    #[test]
    fn the_keyboard_outline_leaves_a_gap_around_the_key() {
        let l = five_keys();
        let o = outline(&l);
        assert_eq!((o.w, o.h), (48 + 10, 44 + 10));
        let row: Vec<u8> = (0..7).map(|x| o.at(x, o.h / 2)[3]).collect();
        assert_eq!(row, [255, 255, 0, 0, 0, 0, 0], "2 wide, then 3 free");
        // It must not touch the next key, nor leave the bar.
        assert!(outline_pad(1.0) < l.keys[1].x - l.keys[0].x - l.key.0 && outline_pad(1.0) < l.keys[0].y);
    }

    #[test]
    fn ring_is_a_thin_line_with_a_soft_halo() {
        let l = five_keys();
        let r = ring(&l, &crate::ui::tokens::palette(crate::config::SceneChoice::Ember, false));
        let pad = ring_pad(l.scale);
        assert_eq!((r.w, r.h), (48 + 2 * pad, 44 + 2 * pad));
        let y = r.h / 2;
        // Just outside the key's left edge the line is at full strength; inside there is nothing.
        assert_eq!(r.at(pad - 1, y), [168, 210, 255, 255]);
        assert_eq!(r.at(pad + 1, y), CLEAR);
        let halo = |d: i32| r.at(pad - 1 - d, y)[3];
        assert!(halo(3) > 50 && halo(3) > halo(6) && halo(12) < 13, "{} {} {}", halo(3), halo(6), halo(12));
        assert_eq!(r.at(0, y)[3], r.at(r.w - 1, y)[3]);
    }

    #[test]
    fn running_light_is_brightest_under_the_key() {
        let s = strip(1.0, Rgb([255, 210, 168]));
        let alpha = |y| s.at(s.w / 2, y)[3];
        assert!(
            alpha(1) > 240 && alpha(1) > alpha(4) && alpha(s.h - 1) < 12,
            "{:?}",
            (0..s.h).map(alpha).collect::<Vec<_>>()
        );
        assert!(alpha(3) < 110, "a soft glow, not a bar: {}", alpha(3));
        assert!(s.at(0, 1)[3] < 12);
    }

    #[test]
    fn battery_level_fills_left_to_right() {
        // At scale 5 the level is x 18..70, y 39..61.
        let half = battery(5.0, 50);
        assert_eq!((half.at(30, 50), half.at(60, 50)), ([255; 4], CLEAR));
        let full = battery(5.0, 100);
        assert_eq!((full.at(30, 50), full.at(60, 50)), ([255; 4], [255; 4]));
    }

    #[test]
    fn straight_alpha_is_premultiplied_once() {
        let mut a = [200, 100, 50, 128];
        premultiply(&mut a);
        assert_eq!(a, [100, 50, 25, 128]);
        premultiply(&mut a);
        assert_eq!(a, [100, 50, 25, 128]);
    }

    #[test]
    fn only_an_icon_in_black_alone_turns_white() {
        let icon = |ink: [u8; 4], other: [u8; 4]| [[[0; 4]; 40], [ink; 40], [other; 40]].concat().concat();
        let mut logo = icon([0, 0, 0, 255], [10, 10, 10, 130]);
        lift_black_ink(&mut logo);
        assert_eq!(logo, icon([255; 4], [130; 4]), "and its soft edges stay soft");
        for keep in [icon([0, 0, 0, 255], [0, 90, 200, 255]), icon([20, 20, 20, 255], [250, 250, 250, 255])] {
            let mut now = keep.clone();
            lift_black_ink(&mut now);
            assert_eq!(now, keep, "colours stay");
        }
        let mut full = [[0u8, 0, 0, 255]; 100].concat();
        lift_black_ink(&mut full);
        assert_eq!(full, [[0u8, 0, 0, 255]; 100].concat(), "so does a black square");
        lift_black_ink(&mut [0; 40]);
    }
}
