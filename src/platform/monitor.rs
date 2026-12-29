//! Which monitors exist, and which one Frame lives on.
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
    found.into_iter().filter_map(Monitor::read).collect()
}

/// Where the space for ordinary windows ends on this screen, as reserved by everyone together.
pub fn work_bottom(screen: &RECT) -> i32 {
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    // SAFETY: the struct states its own size.
    let known = unsafe { GetMonitorInfoW(MonitorFromRect(screen, MONITOR_DEFAULTTONEAREST), &mut info) };
    if known.as_bool() { info.rcWork.bottom } else { screen.bottom }
}

/// The wanted monitor, or the primary one while it is away.
pub fn choose<'a>(all: &'a [Monitor], wanted: &str) -> Option<&'a Monitor> {
    all.iter().find(|m| m.id == wanted).or_else(|| all.iter().find(|m| m.primary)).or(all.first())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn two() -> Vec<Monitor> {
        let m = |id: &str, primary| Monitor { id: id.into(), rect: RECT::default(), dpi: 96, primary };
        vec![m("side", false), m("main", true)]
    }

    #[test]
    fn primary_by_default() {
        assert_eq!(choose(&two(), "primary").unwrap().id, "main");
    }

    #[test]
    fn a_named_monitor_when_connected() {
        assert_eq!(choose(&two(), "side").unwrap().id, "side");
    }

    #[test]
    fn primary_while_the_named_one_is_away() {
        assert_eq!(choose(&two(), "gone").unwrap().id, "main");
    }

    #[test]
    fn nothing_when_no_monitor_is_connected() {
        assert_eq!(choose(&[], "primary"), None);
    }
}
