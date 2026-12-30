//! App icons from the Windows shell. Slow (tens of milliseconds each), so they load on a worker and are cached.
use crate::{
    app::Event,
    platform::window::Sender,
    ui::raster::{lift_black_ink, premultiply},
};
use std::{
    fs, io,
    path::{Path, PathBuf},
    time::Duration,
};
use windows::{
    Win32::{Foundation::*, Graphics::Gdi::*, Storage::EnhancedStorage::*, System::Com::*, UI::Shell::*},
    core::*,
};

const WEEK: Duration = Duration::from_secs(7 * 24 * 60 * 60);

/// When to ask the shell although the cache has an answer.
#[derive(Clone, Copy, PartialEq)]
pub enum Again {
    /// For the few apps on the bar, whose names are wanted too.
    Always,
    /// For the many in the launcher. Each question leaves some of the shell's own cache in our memory for good.
    Weekly,
}

/// Loads the icon of every app at `px` and sends each as `Event::Icon`: first what the cache holds, then what the
/// shell says now, if that differs. A changed icon therefore corrects itself.
pub fn load(paths: Vec<String>, px: i32, dir: PathBuf, again: Again, to: Sender) {
    let work = move || {
        let send = |path: &String, result| to.send(Event::Icon { path: path.clone(), px, result });
        let cached: Vec<_> = paths.iter().map(|p| read_cached(&dir, p, px)).collect();
        for (path, bits) in paths.iter().zip(&cached) {
            if let Some(bits) = bits {
                send(path, Ok(bits.clone()));
            }
        }
        let is_due = |path: &String| again == Again::Always || !is_recent(&dir, path, px);
        let due: Vec<_> = paths.iter().zip(&cached).filter(|(p, _)| is_due(p)).collect();
        if due.is_empty() {
            return;
        }
        // SAFETY: paired with CoUninitialize below; every shell object is dropped before that.
        let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        for (path, old) in due {
            match from_shell(path, px) {
                Ok(bits) => {
                    if let Err(e) = write_cached(&dir, path, px, &bits) {
                        tracing::warn!("icon of {path} not cached: {e}");
                    }
                    if old.as_ref() != Some(&bits) {
                        send(path, Ok(bits));
                    }
                }
                Err(e) => send(path, Err(e.message())),
            }
        }
        for path in paths.iter().filter(|_| again == Again::Always) {
            if let Some(name) = name_of(path) {
                to.send(Event::Name { path: path.clone(), name });
            }
        }
        if com.is_ok() {
            // SAFETY: see above.
            unsafe { CoUninitialize() };
        }
    };
    if let Err(e) = std::thread::Builder::new().name("icons".into()).spawn(work) {
        tracing::error!("icons not loaded: {e}");
    }
}

/// What the app calls itself: the name in Start, or the description in its program file.
fn name_of(path: &str) -> Option<String> {
    // SAFETY: COM is ready on this thread. The string is ours, and is freed once.
    unsafe {
        let item: IShellItem2 = SHCreateItemFromParsingName(&HSTRING::from(path), None).ok()?;
        let raw = match path.to_lowercase().starts_with("shell:") {
            true => item.GetDisplayName(SIGDN_NORMALDISPLAY).ok()?,
            false => item.GetString(&PKEY_FileDescription).ok()?,
        };
        let text = raw.to_string().ok();
        CoTaskMemFree(Some(raw.0.cast()));
        text.filter(|t| !t.trim().is_empty())
    }
}

/// Premultiplied BGRA, `px` by `px`.
fn from_shell(path: &str, px: i32) -> Result<Vec<u8>> {
    // SAFETY: the bitmap is ours and is deleted once; every buffer has the size its header states.
    unsafe {
        let item: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(path), None)?;
        let bitmap = item.GetImage(SIZE { cx: px, cy: px }, SIIGBF_ICONONLY)?;
        let read = read_bitmap(bitmap);
        let _ = DeleteObject(bitmap.into());
        let (mut bits, w, h) = read?;
        premultiply(&mut bits);
        lift_black_ink(&mut bits);
        if w > px || h > px {
            return Err(Error::new(E_UNEXPECTED, format!("the shell returned {w} x {h} for {px}")));
        }
        Ok(if (w, h) == (px, px) { bits } else { centred(&bits, w, h, px) })
    }
}

/// # Safety
/// `bitmap` must be a valid bitmap that is not selected into a device context.
unsafe fn read_bitmap(bitmap: HBITMAP) -> Result<(Vec<u8>, i32, i32)> {
    unsafe {
        let mut b = BITMAP::default();
        if GetObjectW(bitmap.into(), size_of::<BITMAP>() as i32, Some((&raw mut b).cast())) == 0 {
            return Err(Error::from_thread());
        }
        let (w, h) = (b.bmWidth, b.bmHeight);
        let header = BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h, // top row first
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        };
        let mut info = BITMAPINFO { bmiHeader: header, ..Default::default() };
        let mut bits = vec![0u8; (w * h * 4) as usize];
        let dc = GetDC(None);
        let rows = GetDIBits(dc, bitmap, 0, h as u32, Some(bits.as_mut_ptr().cast()), &mut info, DIB_RGB_COLORS);
        ReleaseDC(None, dc);
        if rows == h { Ok((bits, w, h)) } else { Err(Error::new(E_UNEXPECTED, "the icon could not be read")) }
    }
}

/// Some apps only have a small icon. Keep it sharp in the middle rather than stretch it.
fn centred(bits: &[u8], w: i32, h: i32, px: i32) -> Vec<u8> {
    let mut out = vec![0; (px * px * 4) as usize];
    let (left, top, row) = ((px - w) / 2, (px - h) / 2, (w * 4) as usize);
    for y in 0..h {
        let to = (((top + y) * px + left) * 4) as usize;
        let from = y as usize * row;
        out[to..to + row].copy_from_slice(&bits[from..from + row]);
    }
    out
}

fn cache_file(dir: &Path, path: &str, px: i32) -> PathBuf {
    // FNV-1a: short, and stable between versions, unlike the standard library's hasher.
    let hash = path
        .to_lowercase()
        .bytes()
        .fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
    dir.join(format!("{hash:016x}-{px}.bgra"))
}

/// Whether the cache holds an answer from the last week.
fn is_recent(dir: &Path, path: &str, px: i32) -> bool {
    let written = fs::metadata(cache_file(dir, path, px)).and_then(|m| m.modified());
    written.is_ok_and(|t| t.elapsed().is_ok_and(|e| e < WEEK))
}

pub fn read_cached(dir: &Path, path: &str, px: i32) -> Option<Vec<u8>> {
    fs::read(cache_file(dir, path, px)).ok().filter(|b| b.len() == (px * px * 4) as usize)
}

pub fn write_cached(dir: &Path, path: &str, px: i32, bits: &[u8]) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let file = cache_file(dir, path, px);
    let next = file.with_extension("tmp");
    fs::write(&next, bits)?;
    fs::rename(next, file)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("frame-icons-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn an_icon_reads_back_the_same() {
        let (d, bits) = (folder("same"), vec![7u8; 30 * 30 * 4]);
        write_cached(&d, r"C:\a.exe", 30, &bits).unwrap();
        assert_eq!(read_cached(&d, r"C:\a.exe", 30), Some(bits));
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_damaged_file_is_ignored() {
        let d = folder("damaged");
        write_cached(&d, "a", 30, &[1, 2, 3]).unwrap();
        assert_eq!(read_cached(&d, "a", 30), None);
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn each_size_has_its_own_file_and_case_does_not_matter() {
        let d = folder("size");
        write_cached(&d, r"C:\A.exe", 30, &vec![1; 3600]).unwrap();
        write_cached(&d, r"c:\a.EXE", 38, &vec![2; 5776]).unwrap();
        assert_eq!(read_cached(&d, r"c:\a.exe", 30).unwrap()[0], 1);
        assert_eq!(read_cached(&d, r"c:\a.exe", 38).unwrap()[0], 2);
        assert_eq!(fs::read_dir(&d).unwrap().count(), 2);
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_small_icon_is_centred() {
        // One opaque pixel in a 4 by 4 square.
        let out = centred(&[9, 9, 9, 255], 1, 1, 4);
        assert_eq!(out.len(), 64);
        assert_eq!(&out[(4 + 1) * 4..][..4], &[9, 9, 9, 255]);
        assert_eq!(out.iter().filter(|v| **v > 0).count(), 4);
    }

    #[test]
    fn an_answer_is_recent_for_a_week() {
        let d = folder("recent");
        assert!(!is_recent(&d, "a", 30), "nothing is there");
        write_cached(&d, "a", 30, &vec![1; 3600]).unwrap();
        assert!(is_recent(&d, "a", 30));
        let file = fs::File::options().write(true).open(cache_file(&d, "a", 30)).unwrap();
        file.set_modified(std::time::SystemTime::now() - WEEK - Duration::from_secs(60)).unwrap();
        drop(file);
        assert!(!is_recent(&d, "a", 30));
        fs::remove_dir_all(d).unwrap();
    }
}
