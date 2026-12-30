//! Which monitors exist, and which one Frame lives on.
use crate::model::apps::Screen;
use std::path::Path;
use windows::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        UI::{HiDpi::*, WindowsAndMessaging::*},
    },
    core::*,
};

#[derive(Clone, Debug, PartialEq)]
pub struct Monitor {
    /// Device path. Stays the same when other monitors come and go.
    pub id: String,
    pub rect: RECT,
    pub dpi: u32,
    pub primary: bool,
    /// Not a half that was cut for a test.
    pub whole: bool,
}

impl Monitor {
    pub fn scale(&self) -> f32 {
        self.dpi as f32 / 96.0
    }

    pub fn width(&self) -> i32 {
        self.rect.right - self.rect.left
    }

    pub fn height(&self) -> i32 {
        self.rect.bottom - self.rect.top
    }

    /// Its place, for the model.
    pub fn screen(&self) -> Screen {
        let r = self.rect;
        Screen { left: r.left, top: r.top, right: r.right, bottom: r.bottom }
    }

    /// Two monitors out of one, so that a test needs only one.
    fn halves(self) -> [Self; 2] {
        let middle = (self.rect.left + self.rect.right) / 2;
        let half = |n: u8, primary, rect| Self { id: format!("{}/{n}", self.id), rect, primary, whole: false, ..self };
        [half(1, self.primary, RECT { right: middle, ..self.rect }), half(2, false, RECT { left: middle, ..self.rect })]
    }

    fn read(m: HMONITOR) -> Option<Self> {
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        let mut device = DISPLAY_DEVICEW { cb: size_of::<DISPLAY_DEVICEW>() as u32, ..Default::default() };
        let (mut dpi, mut same) = (96, 96);
        // SAFETY: each struct carries its own size, and the handle comes from the enumeration below.
        unsafe {
            GetMonitorInfoW(m, (&raw mut info).cast()).ok().ok()?;
            let name = PCWSTR(info.szDevice.as_ptr());
            // Without a device path the display name still works until the next restart.
            let known = EnumDisplayDevicesW(name, 0, &mut device, EDD_GET_DEVICE_INTERFACE_NAME).as_bool();
            let id = if known { &device.DeviceID[..] } else { &info.szDevice[..] };
            if let Err(e) = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut dpi, &mut same) {
                tracing::warn!("scale of a monitor is unknown, using 100%: {e}");
            }
            Some(Self {
                id: String::from_utf16_lossy(id).trim_end_matches('\0').to_owned(),
                rect: info.monitorInfo.rcMonitor,
                dpi,
                primary: info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0,
                whole: true,
            })
        }
    }
}

pub fn list() -> Vec<Monitor> {
    extern "system" fn each(m: HMONITOR, _: HDC, _: *mut RECT, out: LPARAM) -> BOOL {
        // SAFETY: `out` is the vector below, alive and not otherwise used while the enumeration runs.
        unsafe { (*(out.0 as *mut Vec<HMONITOR>)).push(m) };
        true.into()
    }
    let mut found: Vec<HMONITOR> = vec![];
    // SAFETY: see `each`. The call returns only after the last callback.
    if !unsafe { EnumDisplayMonitors(None, None, Some(each), LPARAM(&raw mut found as isize)) }.as_bool() {
        tracing::warn!("could not list the monitors");
    }
    let all = found.into_iter().filter_map(Monitor::read);
    // For tests: while the file with this name exists. So a monitor can also seem to go and come back.
    if std::env::var_os("FRAME_SPLIT").is_some_and(|f| Path::new(&f).exists()) {
        all.flat_map(Monitor::halves).collect()
    } else {
        all.collect()
    }
}

/// Where the space for ordinary windows ends on this screen, as reserved by everyone together.
pub fn work_bottom(screen: &RECT) -> i32 {
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    // SAFETY: the struct states its own size.
    let known = unsafe { GetMonitorInfoW(MonitorFromRect(screen, MONITOR_DEFAULTTONEAREST), &mut info) };
    if known.as_bool() { info.rcWork.bottom } else { screen.bottom }
}

/// The monitors that get a bar, the one for the main bar first: the wanted one, or the primary one while that is away.
pub fn choose(mut all: Vec<Monitor>, wanted: &str, every: bool) -> Vec<Monitor> {
    let found = all.iter().position(|m| m.id == wanted).or_else(|| all.iter().position(|m| m.primary));
    if let Some(main) = found {
        all[..=main].rotate_right(1);
    }
    all.truncate(if every { all.len() } else { 1 });
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    fn monitor(id: &str, primary: bool) -> Monitor {
        let rect = RECT { left: 0, top: 0, right: 1920, bottom: 1080 };
        Monitor { id: id.into(), rect, dpi: 96, primary, whole: true }
    }

    fn chosen(wanted: &str, every: bool) -> Vec<String> {
        let all = vec![monitor("side", false), monitor("main", true), monitor("third", false)];
        choose(all, wanted, every).into_iter().map(|m| m.id).collect()
    }

    #[test]
    fn primary_by_default() {
        assert_eq!(chosen("primary", false), ["main"]);
    }

    #[test]
    fn a_named_monitor_when_connected() {
        assert_eq!(chosen("third", false), ["third"]);
    }

    #[test]
    fn primary_while_the_named_one_is_away() {
        assert_eq!(chosen("gone", false), ["main"]);
    }

    #[test]
    fn with_every_monitor_the_main_one_comes_first() {
        assert_eq!(chosen("primary", true), ["main", "side", "third"]);
        assert_eq!(chosen("third", true), ["third", "side", "main"]);
    }

    #[test]
    fn nothing_when_no_monitor_is_connected() {
        assert!(choose(vec![], "primary", true).is_empty());
    }

    #[test]
    fn halves_cover_the_monitor_and_only_one_is_primary() {
        let [a, b] = monitor("m", true).halves();
        assert_eq!((a.rect.left, a.rect.right, b.rect.left, b.rect.right), (0, 960, 960, 1920));
        assert!(a.primary && !b.primary && a.id != b.id && !a.whole);
    }
}
