//! Where everything goes, in physical pixels relative to the bar's window.
use crate::ui::tokens::*;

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
    pub fn new(monitor_w: i32, scale: f32, m: Metrics, keys: usize) -> Self {
        let px = |v: f32| (v * scale).round() as i32;
        let (bar, key_w, key_h, gap, joint) = (px(m.bar), px(m.key_w), px(m.key_h), px(KEY_GAP), px(JOINT));
        let side = px(SIDE_PADDING + SIDE_GROUP_MVP + SIDE_INNER);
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{config::SizeChoice, ui::tokens::metrics};

    fn at_100(keys: usize) -> Layout {
        Layout::new(1920, 1.0, metrics(SizeChoice::Auto, 1080.0), keys)
    }
    fn at_125(keys: usize) -> Layout {
        Layout::new(1920, 1.25, metrics(SizeChoice::Auto, 864.0), keys)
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

    #[test]
    fn gaps_between_keys_hit_nothing() {
        let l = at_100(5);
        assert_eq!(
            (l.key_at(116, 7), l.key_at(163, 50), l.key_at(164, 20), l.key_at(116, 6)),
            (Some(0), Some(0), None, None)
        );
    }
}
