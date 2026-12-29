//! Small facts about the PC and this process.
use windows::{
    Win32::{
        Foundation::*,
        System::{Registry::*, SystemInformation::*, Threading::*},
    },
    core::*,
};

/// Whether Windows itself (taskbar, Start) is set to light.
#[allow(dead_code)] // until task 7 picks the light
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
