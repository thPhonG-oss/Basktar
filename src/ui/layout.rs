//! Where everything goes, in physical pixels relative to the bar's window.
use crate::{
    model::{
        menu::{Menu, Row},
        search::{COLUMNS, MOST},
    },
    ui::tokens::*,
};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RectI {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl RectI {
    pub fn contains(&self, x: i32, y: i32) -> bool {
        (self.x..self.x + self.w).contains(&x) && (self.y..self.y + self.h).contains(&y)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    pub scale: f32,
    /// Size of the window: the body, a joint on each side, and `pad` rows above for the hairline.
    pub w: i32,
    pub h: i32,
    pub pad: i32,
    pub joint: i32,
    pub body: RectI,
    pub keys: Vec<RectI>,
    /// Size of every key, also when there are none.
    pub key: (i32, i32),
    pub icon: i32,
    /// Clock.
    pub left: RectI,
    /// Battery.
    pub right: RectI,
}

impl Layout {
    /// Lays out as many of `keys` as fit. Each size is rounded once, so keys and gaps are all equal.
    /// `groups` leaves room for the clock and the battery on the sides.
    pub fn new(monitor_w: i32, scale: f32, m: Metrics, keys: usize, groups: bool) -> Self {
        let px = |v: f32| (v * scale).round() as i32;
        let (bar, key_w, key_h, gap, joint) = (px(m.bar), px(m.key_w), px(m.key_h), px(KEY_GAP), px(JOINT));
        let side = px(if groups { SIDE_PADDING + SIDE_GROUP_MVP + SIDE_INNER } else { SIDE_PADDING });
        let pad = (HAIRLINE * scale).ceil() as i32;

        let room = monitor_w - px(SCREEN_MARGIN) - 2 * side + gap;
        let keys = keys.min((room / (key_w + gap)).max(0) as usize) as i32;
        let row = (keys * (key_w + gap) - gap).max(0);
        let body = RectI { x: joint, y: pad, w: 2 * side + row, h: bar };

        let y = pad + (bar - key_h) / 2;
        let group = px(SIDE_GROUP_MVP);
        Self {
            scale,
            w: body.w + 2 * joint,
            h: bar + pad,
            pad,
            joint,
            keys: (0..keys).map(|i| RectI { x: joint + side + i * (key_w + gap), y, w: key_w, h: key_h }).collect(),
            key: (key_w, key_h),
            icon: px(m.icon),
            left: RectI { x: joint + px(SIDE_PADDING), y, w: group, h: key_h },
            right: RectI { x: joint + body.w - px(SIDE_PADDING) - group, y, w: group, h: key_h },
            body,
        }
    }

    pub fn key_at(&self, x: i32, y: i32) -> Option<usize> {
        self.keys.iter().position(|k| k.contains(x, y))
    }

    pub fn icon_rect(&self, key: usize) -> RectI {
        let k = self.keys[key];
        RectI { x: k.x + (k.w - self.icon) / 2, y: k.y + (k.h - self.icon) / 2, w: self.icon, h: self.icon }
    }
}

/// A menu or list above a key. Rises out of the bar, or floats above it if the bar is too short to carry it.
#[derive(Clone, Debug, PartialEq)]
pub struct PopupLayout {
    pub scale: f32,
    /// Its window, relative to the bar's window.
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub pad: i32,
    pub joint: i32,
    pub attached: bool,
    /// The rest is relative to its own window.
    pub body: RectI,
    /// The rows in view.
    pub rows: Vec<RectI>,
    /// The first row in view.
    pub first: usize,
}

impl PopupLayout {
    pub fn new(bar: &Layout, key: usize, menu: &Menu, width: f32) -> Self {
        let px = |v: f32| (v * bar.scale).round() as i32;
        let (w, side, joint) = (px(width), px(MENU_PAD), bar.joint);

        let mut y = bar.pad + side;
        let mut rows = vec![];
        for row in menu.rows.iter().skip(menu.first).take(menu.shown()) {
            let h = px(match row {
                Row::Item { .. } | Row::Window { .. } => ROW_H,
                Row::Line => LINE_H,
                Row::Note(_) => NOTE_H,
            });
            rows.push(RectI { x: side, y, w: w - 2 * side, h });
            y += h;
        }
        let height = y - bar.pad + px(MENU_PAD_BOTTOM);

        // It may only stand on the flat part of the bar's top edge.
        let inset = px(BAR_RADIUS) + joint;
        let (from, to) = (bar.body.x + inset, bar.body.x + bar.body.w - inset - w);
        let attached = from <= to;
        let left = match bar.keys.get(key) {
            Some(k) if attached => (k.x + k.w / 2 - w / 2).clamp(from, to),
            _ => bar.body.x + (bar.body.w - w) / 2,
        };
        // Beside the body: the joints, or only the hairline.
        let beside = if attached { joint } else { bar.pad };
        for r in &mut rows {
            r.x += beside;
        }
        let h = bar.pad + height + if attached { 0 } else { bar.pad };
        // Attached, it covers the hairline of the bar, so that the two become one shape.
        let bottom = if attached { bar.pad } else { 2 * bar.pad - px(FLOAT_GAP) };
        Self {
            scale: bar.scale,
            x: left - beside,
            y: bottom - h,
            w: w + 2 * beside,
            h,
            pad: bar.pad,
            joint,
            attached,
            body: RectI { x: beside, y: bar.pad, w, h: height },
            rows,
            first: menu.first,
        }
    }

    /// The row at a point, counted from the top of the whole list.
    pub fn row_at(&self, x: i32, y: i32) -> Option<usize> {
        self.rows.iter().position(|r| r.contains(x, y)).map(|i| i + self.first)
    }

    /// Whether a point is on the close button at the end of this row.
    pub fn close_at(&self, x: i32, y: i32, row: usize) -> bool {
        let r = row.checked_sub(self.first).and_then(|i| self.rows.get(i));
        r.is_some_and(|r| r.contains(x, y) && x >= r.x + r.w - (ROW_H * self.scale).round() as i32)
    }
}

/// The launcher. Its window reaches from its top down to the foot of the bar, behind the keys.
#[derive(Clone, Debug, PartialEq)]
pub struct LauncherLayout {
    pub scale: f32,
    /// Its window, relative to the bar's window.
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub joint: i32,
    /// The rest is relative to its own window.
    pub body: RectI,
    /// How wide an app is, also while there are none.
    pub cell_w: i32,
    pub cells: Vec<RectI>,
    pub field: RectI,
}

impl LauncherLayout {
    pub fn new(bar: &Layout, monitor_w: i32, results: usize) -> Self {
        let px = |v: f32| (v * bar.scale).round() as i32;
        let w = bar.body.w.max(px(LAUNCHER_W)).min(monitor_w - px(SCREEN_MARGIN));
        let (joint, above) = (bar.joint, px(LAUNCHER_H));
        let body = RectI { x: joint, y: bar.pad, w, h: above + bar.body.h };
        let (side, gap, cell_h) = (px(LAUNCHER_SIDE), px(CELL_GAP), px(CELL_H));
        let (left, inner) = (body.x + side, w - 2 * side);
        let columns = COLUMNS as i32;
        let cell_w = (inner - (columns - 1) * gap) / columns;
        let results = results.min(MOST) as i32;
        // A single row stands on the field, not under the ceiling.
        let first = if results > columns { 0 } else { 1 };
        let cell = |i: i32| RectI {
            x: left + i % columns * (cell_w + gap),
            y: body.y + px(LAUNCHER_TOP) + (first + i / columns) * (cell_h + gap),
            w: cell_w,
            h: cell_h,
        };
        let field_h = px(FIELD_H);
        Self {
            scale: bar.scale,
            x: bar.body.x + (bar.body.w - w) / 2 - joint,
            y: -above,
            w: w + 2 * joint,
            h: above + bar.h,
            joint,
            cell_w,
            cells: (0..results).map(cell).collect(),
            field: RectI { x: left, y: body.y + above - px(LAUNCHER_BOTTOM) - field_h, w: inner, h: field_h },
            body,
        }
    }

    pub fn cell_at(&self, x: i32, y: i32) -> Option<usize> {
        self.cells.iter().position(|c| c.contains(x, y))
    }

    /// The size of an icon, also while no app is found.
    pub fn icon_px(&self) -> i32 {
        (CELL_ICON * self.scale).round() as i32
    }

    pub fn icon(&self, cell: usize) -> RectI {
        let (c, size) = (self.cells[cell], self.icon_px());
        RectI { x: c.x + (c.w - size) / 2, y: c.y + (CELL_TOP * self.scale).round() as i32, w: size, h: size }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::SizeChoice;

    fn at_100(keys: usize) -> Layout {
        Layout::new(1920, 1.0, metrics(SizeChoice::Auto, 1080.0), keys, true)
    }
    fn at_125(keys: usize) -> Layout {
        Layout::new(1920, 1.25, metrics(SizeChoice::Auto, 864.0), keys, true)
    }

    #[test]
    fn regular_bar_at_100_percent() {
        let l = at_100(5);
        assert_eq!((l.w, l.h, l.pad, l.joint), (496, 57, 1, 22));
        assert_eq!(l.body, RectI { x: 22, y: 1, w: 452, h: 56 });
        assert_eq!(l.keys[0], RectI { x: 116, y: 7, w: 48, h: 44 });
        assert_eq!(l.keys[4].x, 332);
        assert_eq!(l.icon_rect(0), RectI { x: 125, y: 14, w: 30, h: 30 });
        assert_eq!(l.left, RectI { x: 35, y: 7, w: 72, h: 44 });
        assert_eq!(l.right, RectI { x: 389, y: 7, w: 72, h: 44 });
    }

    #[test]
    fn regular_bar_at_125_percent() {
        let l = at_125(5);
        assert_eq!((l.w, l.h, l.pad, l.joint), (624, 71, 1, 28));
        assert_eq!(l.keys[0], RectI { x: 146, y: 8, w: 60, h: 55 });
        assert_eq!(l.keys[1].x, 214);
        assert_eq!(l.icon, 38);
    }

    #[test]
    fn keys_that_do_not_fit_are_left_out() {
        assert_eq!((at_100(99).keys.len(), at_125(99).keys.len()), (31, 24));
    }

    #[test]
    fn no_keys_is_fine() {
        assert_eq!(at_100(0).body.w, 188);
    }

    fn menu() -> crate::model::menu::Menu {
        crate::model::menu::Menu::app(true, 3, false) // item, item, line, item
    }

    #[test]
    fn the_launcher_is_as_wide_as_a_long_bar() {
        let bar = at_100(12); // body 830
        let l = LauncherLayout::new(&bar, 1920, 12);
        assert_eq!((l.body.w, l.x, l.w), (bar.body.w, 0, bar.w));
        assert_eq!((l.y, l.h), (-308, 308 + bar.h), "it reaches down to the foot of the bar");
        assert_eq!(l.cells.len(), 12);
        assert_eq!(l.cells[0], RectI { x: 22 + 24, y: 1 + 22, w: (830 - 48 - 20) / 6, h: 104 });
        assert_eq!((l.cells[1].x - l.cells[0].x - l.cells[0].w, l.cells[6].y - l.cells[0].y), (4, 108));
        assert_eq!(l.field, RectI { x: 46, y: 1 + 308 - 60, w: 782, h: 50 });
        assert_eq!(l.icon(0), RectI { x: 46 + (127 - 52) / 2, y: 23 + 14, w: 52, h: 52 });
    }

    #[test]
    fn over_a_short_bar_it_is_wider_than_the_bar() {
        for (bar, wide) in [(at_100(3), 640), (at_125(3), 800)] {
            let l = LauncherLayout::new(&bar, 1920, 12);
            assert_eq!(l.body.w, wide);
            assert!((l.x + l.w / 2 - bar.w / 2).abs() <= 1, "in the middle of the bar");
        }
        assert!(LauncherLayout::new(&at_100(3), 600, 12).body.w <= 552, "but never wider than the screen");
    }

    #[test]
    fn a_single_row_of_results_stands_on_the_field() {
        let bar = at_100(12);
        let (one, two) = (LauncherLayout::new(&bar, 1920, 4), LauncherLayout::new(&bar, 1920, 12));
        assert_eq!((one.cells.len(), one.cells[0].y), (4, two.cells[6].y));
        assert_eq!(two.cell_at(two.cells[7].x, two.cells[7].y), Some(7));
        assert_eq!(two.cell_at(two.cells[7].x - 1, two.cells[7].y), None);
    }

    #[test]
    fn a_menu_rises_over_its_key() {
        let bar = at_100(5);
        let p = PopupLayout::new(&bar, 2, &menu(), MENU_W);
        // Key 2 is at 224..272, so its middle is 248 from the left of the bar's window.
        assert!(p.attached);
        assert_eq!((p.body.w, p.body.x + p.x + 124), (248, 248));
        assert_eq!(p.rows[0], RectI { x: p.body.x + 12, y: p.body.y + 12, w: 224, h: 38 });
        assert_eq!((p.rows[1].y - p.rows[0].y, p.rows[3].y - p.rows[2].y), (38, 13));
        assert_eq!(p.body.h, 12 + 38 + 38 + 13 + 38 + 10);
        // It covers the bar's hairline, so that the two become one shape.
        assert_eq!(p.y + p.h, bar.pad);
    }

    #[test]
    fn a_menu_over_the_first_key_stays_on_the_flat_part_of_the_bar() {
        for bar in [at_100(6), at_125(6)] {
            let px = |v: f32| (v * bar.scale).round() as i32;
            let p = PopupLayout::new(&bar, 0, &menu(), MENU_W);
            assert_eq!(p.x + p.body.x, bar.body.x + px(BAR_RADIUS) + p.joint);
            let key = bar.keys[0];
            assert!((p.x + p.body.x..p.x + p.body.x + p.body.w).contains(&(key.x + key.w / 2)));
            let p = PopupLayout::new(&bar, 5, &menu(), LIST_W);
            assert_eq!(p.x + p.body.x + p.body.w, bar.body.x + bar.body.w - px(BAR_RADIUS) - p.joint);
        }
    }

    #[test]
    fn a_menu_wider_than_the_bar_floats_above_it() {
        let bar = at_100(1);
        let p = PopupLayout::new(&bar, 0, &menu(), LIST_W);
        assert!(!p.attached);
        assert_eq!(p.x + p.w / 2, bar.w / 2);
        assert_eq!(p.y + p.h, bar.pad - 8 + p.pad);
    }

    #[test]
    fn rows_know_what_the_mouse_is_on() {
        let p = PopupLayout::new(&at_100(5), 2, &menu(), MENU_W);
        let r = p.rows[1];
        assert_eq!((p.row_at(r.x, r.y), p.row_at(r.x - 1, r.y), p.row_at(r.x, r.y + r.h)), (Some(1), None, Some(2)));
        assert!(p.close_at(r.x + r.w - 5, r.y + 5, 1) && !p.close_at(r.x + 5, r.y + 5, 1));
    }

    #[test]
    fn only_rows_in_view_are_laid_out() {
        use crate::model::{apps::WindowId, menu::*};
        let mut m = Menu::list("A", (0..25).map(|i| (WindowId(i), i.to_string(), WindowState::Open)).collect());
        m.key(Key::End);
        let p = PopupLayout::new(&at_100(8), 3, &m, LIST_W);
        assert_eq!((p.rows.len(), p.body.h), (10, 12 + 380 + 10));
        assert_eq!(p.row_at(p.rows[0].x, p.rows[0].y), Some(15), "rows count from the top of the whole list");
    }

    #[test]
    fn gaps_between_keys_hit_nothing() {
        let l = at_100(5);
        assert_eq!(
            (l.key_at(116, 7), l.key_at(163, 50), l.key_at(164, 20), l.key_at(116, 6)),
            (Some(0), Some(0), None, None)
        );
    }

    #[test]
    fn the_launcher_knows_the_size_of_an_app_before_any_is_found() {
        let bar = Layout::new(1920, 1.25, crate::ui::tokens::metrics(Default::default(), 1080.0), 6, true);
        let (none, some) = (LauncherLayout::new(&bar, 1920, 0), LauncherLayout::new(&bar, 1920, 3));
        assert!(none.cells.is_empty() && none.cell_w == some.cells[0].w && none.cell_w > 100);
    }
}
