//! Design values, in px at 96 DPI. The source is `docs/design/tokens.json`; a test keeps the two equal.
use crate::config::{SceneChoice, SizeChoice};

pub const KEY_RADIUS: f32 = 11.0;
pub const KEY_GAP: f32 = 6.0;
pub const BAR_RADIUS: f32 = 24.0;
/// Concave corner where the bar meets the screen edge.
pub const JOINT: f32 = 22.0;
pub const SIDE_PADDING: f32 = 13.0;
/// Width of the clock and battery groups until the full side groups exist.
pub const SIDE_GROUP_MVP: f32 = 72.0;
pub const SIDE_INNER: f32 = 9.0;
/// Free width that must remain when the bar is full: 24 on each side.
pub const SCREEN_MARGIN: f32 = 48.0;
/// Width of the app menu and of the window list.
pub const MENU_W: f32 = 248.0;
pub const LIST_W: f32 = 320.0;
pub const ROW_H: f32 = 38.0;
pub const ROW_RADIUS: f32 = 12.0;
/// Room for a dividing line, and for a note above the commands.
pub const LINE_H: f32 = 13.0;
pub const NOTE_H: f32 = 30.0;
/// Around the rows: top and sides, then bottom.
pub const MENU_PAD: f32 = 12.0;
pub const MENU_PAD_BOTTOM: f32 = 10.0;
/// Between the bar and what floats above it.
pub const FLOAT_GAP: f32 = 8.0;
/// The launcher: its least width, and its height above the bar.
pub const LAUNCHER_W: f32 = 640.0;
pub const LAUNCHER_H: f32 = 308.0;
pub const LAUNCHER_SIDE: f32 = 24.0;
pub const LAUNCHER_TOP: f32 = 22.0;
pub const LAUNCHER_BOTTOM: f32 = 10.0;
/// One app in it: height, distance, and the picture inside.
pub const CELL_H: f32 = 104.0;
pub const CELL_GAP: f32 = 4.0;
pub const CELL_RADIUS: f32 = 16.0;
pub const CELL_TOP: f32 = 14.0;
pub const CELL_ICON: f32 = 52.0;
pub const FIELD_H: f32 = 50.0;
pub const FIELD_RADIUS: f32 = 16.0;
/// The name of an app above its key.
pub const TIP_H: f32 = 29.0;
pub const TIP_SIDE: f32 = 11.0;
pub const TIP_RADIUS: f32 = 9.0;
pub const TIP_MOST: f32 = 400.0;
pub const WHITE: Rgb = Rgb([255; 3]);
pub const TEXT_SECONDARY: Rgb = Rgb([0xB9, 0xBB, 0xC1]);
pub const TEXT_MUTED: Rgb = Rgb([0x9A, 0x9C, 0xA2]);
pub const WARNING: Rgb = Rgb([0xFF, 0x7A, 0x66]);
pub const CONTROL: Rgb = Rgb([0x1E, 0x1F, 0x22]);
pub const TRACK: Rgb = Rgb([0x30, 0x31, 0x37]);
pub const HAIRLINE: f32 = 0.8;
pub const HAIRLINE_ALPHA: f32 = 0.34;
/// Exponent of the superellipse corners: 2^1.35.
pub const CORNER_N: f32 = 2.549;
/// Line around the active key.
pub const RING_WIDTH: f32 = 1.25;
pub const HALO_BLUR: f32 = 13.0;
pub const HALO_SPREAD: f32 = 1.5;
/// The outline of the key that has the keyboard: its width, and its distance from the key.
pub const FOCUS_WIDTH: f32 = 2.0;
pub const FOCUS_GAP: f32 = 3.0;
pub const LIGHT_W: f32 = 28.0;
pub const LIGHT_H: f32 = 1.2;
pub const LIGHT_FALLOFF: f32 = 3.0;
pub const LIGHT_OFFSET: f32 = 1.0;
/// Colour stops from top to bottom.
pub const KEY_GRADIENT: [(Rgb, f32); 3] =
    [(Rgb([0x2A, 0x2C, 0x30]), 0.0), (Rgb([0x1D, 0x1F, 0x22]), 0.6), (Rgb([0x18, 0x19, 0x1C]), 1.0)];
pub const KEY_HOVER: [(Rgb, f32); 2] = [(Rgb([0x34, 0x36, 0x3B]), 0.0), (Rgb([0x26, 0x28, 0x2C]), 1.0)];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rgb(pub [u8; 3]);

/// What changes with the scene.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub glow: Rgb,
    pub halo: Halo,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Halo {
    pub rgb: Rgb,
    pub alpha: f32,
}

pub fn palette(scene: SceneChoice, windows_is_light: bool) -> Palette {
    let (glow, halo, alpha) = match (scene, windows_is_light) {
        (SceneChoice::Sky, _) | (SceneChoice::Auto, true) => ([0xCD, 0xEE, 0xFF], [150, 220, 255], 0.60),
        (SceneChoice::Dune, _) => ([0xFF, 0xF1, 0xDF], [255, 222, 184], 0.55),
        (SceneChoice::Tide, _) => ([0xA6, 0xF5, 0xDD], [90, 232, 190], 0.55),
        (SceneChoice::Ember, _) | (SceneChoice::Auto, false) => ([0xFF, 0xD2, 0xA8], [255, 150, 75], 0.62),
    };
    Palette { glow: Rgb(glow), halo: Halo { rgb: Rgb(halo), alpha } }
}

/// The dimensions that change with the bar's size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Metrics {
    pub bar: f32,
    pub key_w: f32,
    pub key_h: f32,
    pub icon: f32,
}

/// `effective_height` is the monitor's height in px at 96 DPI.
pub fn metrics(size: SizeChoice, effective_height: f32) -> Metrics {
    let size = match size {
        SizeChoice::Auto if effective_height < 800.0 => SizeChoice::Compact,
        SizeChoice::Auto if effective_height < 1300.0 => SizeChoice::Regular,
        SizeChoice::Auto => SizeChoice::Large,
        fixed => fixed,
    };
    let (bar, key_w, key_h, icon) = match size {
        SizeChoice::Compact => (48.0, 42.0, 38.0, 26.0),
        SizeChoice::Large => (64.0, 56.0, 52.0, 36.0),
        SizeChoice::Regular | SizeChoice::Auto => (56.0, 48.0, 44.0, 30.0),
    };
    Metrics { bar, key_w, key_h, icon }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn near(name: &str, ours: f32, file: &Value) {
        let file = file.as_f64().unwrap_or_else(|| panic!("{name} is not in tokens.json")) as f32;
        assert!((ours - file).abs() < 0.005, "{name}: {ours} here, {file} in tokens.json");
    }

    fn hex(v: &Value) -> Rgb {
        let s = v.as_str().unwrap();
        Rgb([1, 3, 5].map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()))
    }

    #[test]
    fn constants_match_the_design_file() {
        let t: Value = serde_json::from_str(include_str!("../../docs/design/tokens.json")).unwrap();
        let bar = &t["bar"];
        for (name, ours, file) in [
            ("KEY_RADIUS", KEY_RADIUS, &bar["keyRadius"]),
            ("KEY_GAP", KEY_GAP, &bar["keyGap"]),
            ("BAR_RADIUS", BAR_RADIUS, &bar["radius"]),
            ("JOINT", JOINT, &bar["joint"]),
            ("SIDE_PADDING", SIDE_PADDING, &bar["sidePadding"]),
            ("SIDE_GROUP_MVP", SIDE_GROUP_MVP, &bar["sideGroupMvp"]),
            ("SIDE_INNER", SIDE_INNER, &bar["sideInner"]),
            ("HAIRLINE", HAIRLINE, &t["hairline"]["width"]),
            ("CORNER_N", CORNER_N, &t["cornerShape"]["exponent"]),
            ("RING_WIDTH", RING_WIDTH, &t["light"]["ringWidth"]),
            ("HALO_BLUR", HALO_BLUR, &t["light"]["haloBlur"]),
            ("HALO_SPREAD", HALO_SPREAD, &t["light"]["haloSpread"]),
            ("LIGHT_W", LIGHT_W, &t["light"]["running"]["width"]),
            ("LIGHT_H", LIGHT_H, &t["light"]["running"]["height"]),
            ("LIGHT_FALLOFF", LIGHT_FALLOFF, &t["light"]["running"]["falloff"]),
            ("LIGHT_OFFSET", LIGHT_OFFSET, &t["light"]["running"]["offset"]),
        ] {
            near(name, ours, file);
        }
        assert_eq!(
            t["hairline"]["color"],
            format!("rgba(255,255,255,{})", HAIRLINE_ALPHA.to_string().trim_start_matches('0'))
        );
        for (ours, name) in [
            (WHITE, "text"),
            (TEXT_SECONDARY, "text-secondary"),
            (TEXT_MUTED, "text-muted"),
            (WARNING, "warning"),
            (CONTROL, "control"),
            (TRACK, "track"),
        ] {
            assert_eq!(ours, hex(&t["color"][name]), "{name}");
        }
        near("ROW_RADIUS", ROW_RADIUS, &t["radius"]["row"]);
        near("LAUNCHER_H", LAUNCHER_H + 56.0, &t["panel"]["launcher"]["height"]);
        near("FIELD_RADIUS", FIELD_RADIUS, &t["radius"]["field"]);
        near("CELL_RADIUS", CELL_RADIUS, &t["radius"]["tile"]);
        near("TIP_RADIUS", TIP_RADIUS, &t["radius"]["tooltip"]);
        for (choice, name) in
            [(SizeChoice::Compact, "compact"), (SizeChoice::Regular, "regular"), (SizeChoice::Large, "large")]
        {
            let (m, f) = (metrics(choice, 1000.0), &bar["sizes"][name]);
            near(name, m.bar, &f["height"]);
            near(name, m.key_w, &f["key"][0]);
            near(name, m.key_h, &f["key"][1]);
            near(name, m.icon, &f["icon"]);
        }
        for (choice, name) in [
            (SceneChoice::Sky, "sky"),
            (SceneChoice::Dune, "dune"),
            (SceneChoice::Tide, "tide"),
            (SceneChoice::Ember, "ember"),
        ] {
            let p = palette(choice, false);
            assert_eq!(p.glow, hex(&t["scene"][name]["glow"]), "{name}");
            let Halo { rgb: Rgb([r, g, b]), alpha } = p.halo;
            assert_eq!(t["scene"][name]["halo"], format!("rgba({r},{g},{b},.{:.0})", alpha * 100.0), "{name}");
        }
        for (stops, name) in [(&KEY_GRADIENT[..], "gradient"), (&KEY_HOVER[..], "hover")] {
            let file = t["key"][name].as_array().unwrap();
            assert_eq!(stops.len(), file.len());
            for (s, f) in stops.iter().zip(file) {
                assert_eq!(s.0, hex(&f[0]));
                near(name, s.1, &f[1]);
            }
        }
    }

    #[test]
    fn auto_scene_follows_windows() {
        assert_eq!(palette(SceneChoice::Auto, true), palette(SceneChoice::Sky, false));
        assert_eq!(palette(SceneChoice::Auto, false), palette(SceneChoice::Ember, false));
    }

    #[test]
    fn size_follows_effective_height() {
        for (h, bar) in [(799.0, 48.0), (800.0, 56.0), (1299.0, 56.0), (1300.0, 64.0)] {
            assert_eq!(metrics(SizeChoice::Auto, h).bar, bar, "at {h}");
        }
        assert_eq!(metrics(SizeChoice::Large, 700.0).bar, 64.0);
    }
}
