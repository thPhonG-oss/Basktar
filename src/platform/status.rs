//! Small facts about the PC and this process.
use crate::model::clock::ms_to_next_minute;
use windows::{
    Win32::{
        Foundation::*,
        Globalization::*,
        System::{
            Power::*, Registry::*, SystemInformation::*, SystemServices::GUID_BATTERY_PERCENTAGE_REMAINING,
            Threading::*,
        },
        UI::WindowsAndMessaging::*,
    },
    core::*,
};

/// Whether Windows itself (taskbar, Start) is set to light.
pub fn windows_is_light() -> bool {
    let key = w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
    let (mut value, mut size) = (0u32, 4u32);
    // SAFETY: the buffer is a u32 and `size` says so.
    let r = unsafe {
        let out = Some((&raw mut value).cast());
        RegGetValueW(HKEY_CURRENT_USER, key, w!("SystemUsesLightTheme"), RRF_RT_REG_DWORD, None, out, Some(&mut size))
    };
    r.is_ok() && value != 0
}

/// Whether the person wants things to move. A Windows accessibility setting.
pub fn animations_on() -> bool {
    let mut on = BOOL::from(true);
    // SAFETY: the out parameter is a BOOL, as this setting requires.
    let asked =
        unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some((&raw mut on).cast()), Default::default()) };
    asked.is_err() || on.as_bool()
}

/// Milliseconds since this process was created. That is what a person waits for.
pub fn age_ms() -> u64 {
    let ticks = |f: FILETIME| (u64::from(f.dwHighDateTime) << 32) | u64::from(f.dwLowDateTime);
    let (mut born, mut a, mut b, mut c) = Default::default();
    // SAFETY: out parameters only.
    unsafe {
        if GetProcessTimes(GetCurrentProcess(), &mut born, &mut a, &mut b, &mut c).is_err() {
            return 0;
        }
        ticks(GetSystemTimePreciseAsFileTime()).saturating_sub(ticks(born)) / 10_000
    }
}

/// The time as this person writes it, without seconds or AM and PM, and how long it stays true.
pub fn clock() -> (String, u32) {
    let mut text = [0u16; 16];
    // SAFETY: the buffer carries its length. No locale means the person's own. The count includes the final zero.
    let (n, now) = unsafe {
        let flags = TIME_NOSECONDS | TIME_NOTIMEMARKER;
        (GetTimeFormatEx(PCWSTR::null(), flags, None, None, Some(&mut text)), GetLocalTime())
    };
    if n == 0 {
        tracing::warn!("no time from Windows: {}", Error::from_thread());
    }
    let text = String::from_utf16_lossy(&text[..(n as usize).saturating_sub(1)]);
    (text.trim().to_owned(), ms_to_next_minute(now.wSecond, now.wMilliseconds))
}

/// Charge in percent, or none without a battery.
pub fn battery() -> Option<u8> {
    let mut s = SYSTEM_POWER_STATUS::default();
    // SAFETY: out parameter only.
    if let Err(e) = unsafe { GetSystemPowerStatus(&mut s) } {
        tracing::warn!("no battery state from Windows: {e}");
        return None;
    }
    // 255 means unknown, for the flags as well as for the level.
    let (absent, unknown) = (s.BatteryFlag & 128 != 0, s.BatteryLifePercent > 100);
    (!absent && !unknown).then_some(s.BatteryLifePercent)
}

/// While held, Windows tells the window whenever the battery level changes.
pub struct BatteryNotice(HPOWERNOTIFY);

impl BatteryNotice {
    pub fn new(window: HWND) -> Result<Self> {
        // SAFETY: the window outlives the notice.
        unsafe {
            let level = &GUID_BATTERY_PERCENTAGE_REMAINING;
            RegisterPowerSettingNotification(window.into(), level, DEVICE_NOTIFY_WINDOW_HANDLE).map(Self)
        }
    }
}

impl Drop for BatteryNotice {
    fn drop(&mut self) {
        // SAFETY: registered above, given back once.
        if let Err(e) = unsafe { UnregisterPowerSettingNotification(self.0) } {
            tracing::warn!("battery notice: {e}");
        }
    }
}
