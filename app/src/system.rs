//! Small questions for Windows.

use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError};
use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowW, IsIconic, SW_RESTORE, SetForegroundWindow, ShowWindow};

pub const TITLE: &str = "2md";

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

/// False when the app is open already. Then that window comes to the front.
pub fn is_only_one() -> bool {
    let name = wide("app.2md.desktop.one");
    // SAFETY: the names end with a zero and live until the end of the calls. The mutex is kept until the program ends.
    unsafe {
        CreateMutexW(std::ptr::null(), 0, name.as_ptr());
        if GetLastError() != ERROR_ALREADY_EXISTS {
            return true;
        }
        let window = FindWindowW(std::ptr::null(), wide(TITLE).as_ptr());
        if !window.is_null() {
            if IsIconic(window) != 0 {
                ShowWindow(window, SW_RESTORE);
            }
            SetForegroundWindow(window);
        }
    }
    false
}

/// The size of text that people chose in Windows, from 1 to 2.25.
pub fn text_scale() -> f32 {
    if let (true, Ok(scale)) = (cfg!(feature = "driver"), std::env::var("TWOMD_TEXT")) {
        return scale.parse().unwrap_or(1.);
    }
    let (key, name) = (wide("Software\\Microsoft\\Accessibility"), wide("TextScaleFactor"));
    let (mut value, mut size) = (0u32, 4u32);
    // SAFETY: Windows writes at most `size` bytes into the value.
    let result = unsafe { RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), RRF_RT_REG_DWORD, std::ptr::null_mut(), (&raw mut value).cast(), &mut size) };
    if result == 0 { (value as f32 / 100.).clamp(1., 2.25) } else { 1. }
}
