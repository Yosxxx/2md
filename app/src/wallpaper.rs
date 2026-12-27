//! The picture on the desktop. The window shows it blurred behind its pages, like frosted glass.
//! Windows can do this too, but shows plain grey on some computers and whenever the window is not in front.

use std::{fs, path::PathBuf, time::UNIX_EPOCH};

use crate::dirs;

/// Nobody has a wallpaper this large, and it all has to fit in memory.
const LIMIT: u64 = 100 * 1024 * 1024;

/// The copy that Windows makes of the current picture, in the size of the screen.
fn file() -> Option<PathBuf> {
    if dirs::test_home().is_none() && !has_picture() {
        return None;
    }
    let file = dirs::roaming()?.join("Microsoft").join("Windows").join("Themes").join("TranscodedWallpaper");
    file.is_file().then_some(file)
}

/// With a plain colour as the background, Windows leaves the old copy where it was.
fn has_picture() -> bool {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn SystemParametersInfoW(action: u32, size: u32, buffer: *mut u16, flags: u32) -> i32;
    }
    const GET_WALLPAPER: u32 = 0x73;
    let mut path = [0u16; 1024];
    // SAFETY: Windows writes at most `size` characters into the buffer.
    let ok = unsafe { SystemParametersInfoW(GET_WALLPAPER, path.len() as u32, path.as_mut_ptr(), 0) };
    ok != 0 && path[0] != 0
}

/// Changes when the picture does. `None` when there is no picture.
pub fn version() -> Option<u64> {
    let info = fs::metadata(file()?).ok()?;
    let modified = info.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
    (info.len() <= LIMIT).then_some(modified.as_millis() as u64)
}

pub fn read() -> Option<Vec<u8>> {
    version()?;
    fs::read(file()?).ok()
}
