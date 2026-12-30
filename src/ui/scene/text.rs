//! Lines of text in Inter.
use windows::{
    Win32::{Foundation::E_FAIL, Graphics::DirectWrite::*},
    core::*,
};

static INTER: &[u8] = include_bytes!("../../../assets/InterVariable.ttf");

/// The fonts, ready to lay out lines.
pub struct Type {
    write: IDWriteFactory6,
    /// Inter, or none if it could not be loaded and Windows' own font stands in.
    inter: Option<IDWriteFontCollection2>,
}

/// One laid out line and its size in whole pixels.
pub struct Line {
    pub layout: IDWriteTextLayout,
    pub w: i32,
    pub h: i32,
}

impl Line {
    /// Where the text is after this many UTF-16 units, from its start.
    pub fn x_after(&self, units: usize) -> Result<i32> {
        let (mut x, mut y, mut m) = (0.0, 0.0, DWRITE_HIT_TEST_METRICS::default());
        // SAFETY: out parameters only. A place beyond the end counts as the end.
        unsafe { self.layout.HitTestTextPosition(units as u32, false, &mut x, &mut y, &mut m)? };
        Ok(x.round() as i32)
    }
}

impl Type {
    pub fn new() -> Result<Self> {
        // SAFETY: plain object creation.
        let write: IDWriteFactory6 = unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)? };
        let inter = load(&write).inspect_err(|e| tracing::warn!("Inter could not be loaded, using Segoe UI: {e}")).ok();
        Ok(Self { write, inter })
    }

    #[cfg(test)]
    fn is_inter(&self) -> bool {
        self.inter.is_some()
    }

    /// `size` is in physical pixels and is not rounded. Longer than `most` pixels, the line ends in an ellipsis.
    pub fn line(&self, text: &str, size: f32, weight: f32, tracking_em: f32, most: Option<i32>) -> Result<Line> {
        let wide: Vec<u16> = text.encode_utf16().collect();
        let all = DWRITE_TEXT_RANGE { startPosition: 0, length: wide.len() as u32 };
        let axes = [DWRITE_FONT_AXIS_VALUE { axisTag: DWRITE_FONT_AXIS_TAG_WEIGHT, value: weight }];
        // SAFETY: the layout copies the text; ranges stay inside it.
        unsafe {
            let (family, fonts) = match &self.inter {
                Some(c) => (w!("Inter Variable"), Some(c.cast::<IDWriteFontCollection>()?)),
                None => (w!("Segoe UI Variable Text"), None),
            };
            let format = self.write.CreateTextFormat(family, fonts.as_ref(), &axes, size, w!("en-us"))?;
            // Lets Inter pick the shapes drawn for this size.
            format.SetAutomaticFontAxes(DWRITE_AUTOMATIC_FONT_AXES_OPTICAL_SIZE)?;
            format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            if most.is_some() {
                let sign = self.write.CreateEllipsisTrimmingSign(&format)?;
                let cut = DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, ..Default::default() };
                format.SetTrimming(&cut, &sign)?;
            }
            let room = most.map_or(f32::MAX, |m| m as f32);
            let layout = self.write.CreateTextLayout(&wide, &format, room, f32::MAX)?;
            layout.cast::<IDWriteTextLayout1>()?.SetCharacterSpacing(0.0, tracking_em * size, 0.0, all)?;
            // Digits of equal width, so that a changing number does not move.
            let digits = self.write.CreateTypography()?;
            digits.AddFontFeature(DWRITE_FONT_FEATURE {
                nameTag: DWRITE_FONT_FEATURE_TAG_TABULAR_FIGURES,
                parameter: 1,
            })?;
            layout.SetTypography(&digits, all)?;
            let mut m = DWRITE_TEXT_METRICS::default();
            layout.GetMetrics(&mut m)?;
            let whole = |v: f32| (v.ceil() as i32).max(1);
            Ok(Line { layout, w: whole(m.widthIncludingTrailingWhitespace), h: whole(m.height) })
        }
    }
}

/// Makes the font that is built into the program available to this program only.
fn load(write: &IDWriteFactory6) -> Result<IDWriteFontCollection2> {
    // SAFETY: the font data is static, so it outlives every object that reads it.
    unsafe {
        let loader = write.CreateInMemoryFontFileLoader()?;
        write.RegisterFontFileLoader(&loader)?;
        // Naming an owner tells DirectWrite that the data stays, which saves a copy. Any object will do.
        let owner = write.CreateTypography()?;
        let (data, size) = (INTER.as_ptr().cast(), INTER.len() as u32);
        let file = loader.CreateInMemoryFontFileReference(write, data, size, &owner)?;
        let set: IDWriteFontSetBuilder1 = write.cast::<IDWriteFactory5>()?.CreateFontSetBuilder()?;
        set.AddFontFile(&file)?;
        let set = set.CreateFontSet()?;
        let fonts = write.CreateFontCollectionFromFontSet(&set, DWRITE_FONT_FAMILY_MODEL_TYPOGRAPHIC)?;
        let (mut index, mut found) = (0, BOOL::default());
        fonts.FindFamilyName(w!("Inter Variable"), &mut index, &mut found)?;
        if found.as_bool() { Ok(fonts) } else { Err(Error::new(E_FAIL, "the family has another name")) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn width(t: &Type, text: &str) -> i32 {
        t.line(text, 14.0, 600.0, -0.006, None).unwrap().w
    }

    #[test]
    fn inter_is_built_in() {
        assert!(Type::new().unwrap().is_inter());
    }

    #[test]
    fn digits_are_equally_wide() {
        let t = Type::new().unwrap();
        assert_eq!(width(&t, "11:11"), width(&t, "20:48"));
    }

    #[test]
    fn clock_and_battery_fit_their_groups() {
        // 72 wide; the battery shares it with a 20 px glyph and a 6 px gap.
        let t = Type::new().unwrap();
        assert!(width(&t, "12:59") <= 72 && width(&t, "100%") <= 46, "{} {}", width(&t, "12:59"), width(&t, "100%"));
    }

    #[test]
    fn weight_changes_the_letters() {
        let t = Type::new().unwrap();
        let w = |weight| t.line("Notepad Notepad Notepad", 14.0, weight, 0.0, None).unwrap().w;
        assert!(w(600.0) > w(400.0), "{} {}", w(600.0), w(400.0));
    }

    #[test]
    fn the_caret_stands_where_the_letters_end() {
        let t = Type::new().unwrap();
        let line = t.line("Ghi chú ", 17.0, 400.0, 0.0, None).unwrap();
        let x: Vec<i32> = (0..=8).map(|i| line.x_after(i).unwrap()).collect();
        assert!(x[0] == 0 && x.windows(2).all(|w| w[0] < w[1]), "{x:?}");
        assert!((x[8] - line.w).abs() <= 1, "a space at the end counts: {x:?}, {}", line.w);
    }

    #[test]
    fn a_long_line_is_cut_to_its_width() {
        let t = Type::new().unwrap();
        for text in [
            "A very long title that goes on and on",
            "Tiêu đề rất dài với 🦊 emoji ở giữa",
            "عنوان طويل جدا لا ينتهي أبدا",
        ] {
            let cut = t.line(text, 14.0, 550.0, 0.0, Some(80)).unwrap();
            assert!(cut.w <= 80 && cut.w > 50, "{text}: {}", cut.w);
            assert_eq!(cut.h, t.line("A", 14.0, 550.0, 0.0, None).unwrap().h.max(cut.h), "one line");
        }
        assert_eq!(t.line("A", 14.0, 550.0, 0.0, Some(80)).unwrap().w, t.line("A", 14.0, 550.0, 0.0, None).unwrap().w);
    }
}
