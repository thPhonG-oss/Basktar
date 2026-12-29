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

    /// `size` is in physical pixels and is not rounded.
    pub fn line(&self, text: &str, size: f32, weight: f32, tracking_em: f32) -> Result<Line> {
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
            let layout = self.write.CreateTextLayout(&wide, &format, f32::MAX, f32::MAX)?;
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
        t.line(text, 14.0, 600.0, -0.006).unwrap().w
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
        let w = |weight| t.line("Notepad Notepad Notepad", 14.0, weight, 0.0).unwrap().w;
        assert!(w(600.0) > w(400.0), "{} {}", w(600.0), w(400.0));
    }
}
